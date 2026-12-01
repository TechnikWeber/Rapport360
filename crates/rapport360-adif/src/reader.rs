use crate::{AdifFile, Field, Header, Record, SourceEncoding, Warning, WarningKind};

/// Reads an ADI file from raw bytes. Never fails and never panics; every repaired
/// irregularity is reported in [`AdifFile::warnings`].
pub fn read_adi(input: &[u8]) -> AdifFile {
    let bytes = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(input);
    let mut warnings = Vec::new();
    let (text, encoding) = match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_owned(), SourceEncoding::Utf8),
        Err(_) => {
            let (decoded, _, _) = encoding_rs::WINDOWS_1252.decode(bytes);
            warnings.push(Warning {
                kind: WarningKind::NotUtf8,
                record: None,
                offset: 0,
                detail: "file is not UTF-8, decoded as Windows-1252/Latin-1".into(),
            });
            (decoded.into_owned(), SourceEncoding::Windows1252)
        }
    };

    let mut parser = Parser {
        s: &text,
        pos: 0,
        warnings,
        // In a single-byte source encoding, byte counts and character counts are identical.
        bytes_are_chars: encoding == SourceEncoding::Windows1252,
    };
    let (header, records) = parser.run();
    AdifFile {
        header,
        records,
        warnings: parser.warnings,
        encoding,
    }
}

struct Parser<'a> {
    s: &'a str,
    pos: usize,
    warnings: Vec<Warning>,
    bytes_are_chars: bool,
}

enum Tag {
    Eoh,
    Eor,
    Field {
        name: String,
        len: usize,
        type_indicator: Option<char>,
    },
}

impl Parser<'_> {
    fn run(&mut self) -> (Option<Header>, Vec<Record>) {
        let mut header: Option<Header> = None;
        let mut records: Vec<Record> = Vec::new();
        let mut current = Record::new();
        let mut preamble = String::new();
        let mut seen_any_tag = false;

        while self.pos < self.s.len() {
            let Some(rel) = self.s[self.pos..].find('<') else {
                if !seen_any_tag {
                    preamble.push_str(&self.s[self.pos..]);
                }
                self.pos = self.s.len();
                break;
            };
            if !seen_any_tag {
                preamble.push_str(&self.s[self.pos..self.pos + rel]);
            }
            self.pos += rel;
            let tag_offset = self.pos;
            let Some(tag) = self.parse_tag(records.len()) else {
                continue;
            };
            seen_any_tag = true;
            match tag {
                Tag::Eoh => {
                    if header.is_none() && records.is_empty() {
                        header = Some(Header {
                            preamble: std::mem::take(&mut preamble).trim().to_owned(),
                            fields: std::mem::take(&mut current),
                        });
                    } else {
                        self.warn(
                            WarningKind::UnexpectedEoh,
                            Some(records.len()),
                            tag_offset,
                            "additional <EOH> ignored",
                        );
                    }
                }
                Tag::Eor => {
                    if current.is_empty() {
                        self.warn(
                            WarningKind::EmptyRecord,
                            Some(records.len()),
                            tag_offset,
                            "<EOR> without fields ignored",
                        );
                    } else {
                        records.push(std::mem::take(&mut current));
                    }
                }
                Tag::Field {
                    name,
                    len,
                    type_indicator,
                } => {
                    let value = self.take_value(len, records.len(), &name);
                    let record_idx = records.len();
                    self.add_field(
                        &mut current,
                        Field {
                            name,
                            value,
                            type_indicator,
                        },
                        record_idx,
                        tag_offset,
                    );
                }
            }
        }

        if !current.is_empty() {
            let idx = records.len();
            self.warn(
                WarningKind::MissingEor,
                Some(idx),
                self.s.len(),
                "last record had no <EOR>; kept",
            );
            records.push(current);
        }

        // A file without <EOH> has no header; text before the first tag is ignored.
        (header, records)
    }

    /// Parses the tag starting at `self.pos` (which points at '<').
    /// Returns `None` (after skipping) for malformed or unknown tags.
    fn parse_tag(&mut self, record_idx: usize) -> Option<Tag> {
        let start = self.pos;
        let after_lt = start + 1;
        let rest = &self.s[after_lt..];
        let close = rest.find('>');
        let next_open = rest.find('<');
        let close = match (close, next_open) {
            (Some(c), Some(o)) if o < c => None,
            (c, _) => c,
        };
        let Some(close) = close else {
            self.warn(
                WarningKind::MalformedTag,
                Some(record_idx),
                start,
                "'<' without matching '>' skipped",
            );
            self.pos = after_lt;
            return None;
        };
        let inner = &rest[..close];
        self.pos = after_lt + close + 1;

        let mut parts = inner.splitn(3, ':');
        let name = parts.next().unwrap_or("").trim();
        let len_part = parts.next();
        let type_part = parts.next();

        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_graphic()) {
            self.warn(
                WarningKind::MalformedTag,
                Some(record_idx),
                start,
                format!("invalid tag <{}> skipped", shorten(inner)),
            );
            return None;
        }

        let Some(len_part) = len_part else {
            return if name.eq_ignore_ascii_case("EOH") {
                Some(Tag::Eoh)
            } else if name.eq_ignore_ascii_case("EOR") {
                Some(Tag::Eor)
            } else {
                self.warn(
                    WarningKind::UnknownTag,
                    Some(record_idx),
                    start,
                    format!("tag <{}> without length skipped", shorten(inner)),
                );
                None
            };
        };

        let Ok(len) = len_part.trim().parse::<usize>() else {
            self.warn(
                WarningKind::MalformedTag,
                Some(record_idx),
                start,
                format!("tag <{}> has an invalid length; skipped", shorten(inner)),
            );
            return None;
        };

        Some(Tag::Field {
            name: name.to_ascii_uppercase(),
            len,
            type_indicator: type_part
                .and_then(|t| t.trim().chars().next())
                .map(|c| c.to_ascii_uppercase()),
        })
    }

    /// Takes `len` units of data after a tag. ADI defines the length in characters,
    /// but many programs count UTF-8 bytes. When the two interpretations differ,
    /// the one that ends at a plausible boundary (next tag or end of input) wins.
    fn take_value(&mut self, len: usize, record_idx: usize, field: &str) -> String {
        let rest = &self.s[self.pos..];
        let (end, warning) = choose_value_end(rest, len, self.bytes_are_chars);
        match warning {
            Some(WarningKind::ByteLength) => self.warn(
                WarningKind::ByteLength,
                Some(record_idx),
                self.pos,
                format!("{field}: length counted in bytes, value recovered"),
            ),
            Some(kind) => self.warn(
                kind,
                Some(record_idx),
                self.pos,
                format!("{field}: length {len} exceeds the end of the file; value truncated"),
            ),
            None => {}
        }
        let value = rest[..end].to_owned();
        self.pos += end;
        value
    }

    fn add_field(&mut self, record: &mut Record, field: Field, record_idx: usize, offset: usize) {
        if let Some(existing) = record.fields.iter_mut().find(|f| f.name == field.name) {
            let replace = existing.value.trim().is_empty() && !field.value.trim().is_empty();
            let detail = format!(
                "{} appears more than once; kept {:?}",
                field.name,
                if replace {
                    &field.value
                } else {
                    &existing.value
                }
            );
            if replace {
                *existing = field;
            }
            self.warn(
                WarningKind::DuplicateField,
                Some(record_idx),
                offset,
                detail,
            );
        } else {
            record.fields.push(field);
        }
    }

    fn warn(
        &mut self,
        kind: WarningKind,
        record: Option<usize>,
        offset: usize,
        detail: impl Into<String>,
    ) {
        self.warnings.push(Warning {
            kind,
            record,
            offset,
            detail: detail.into(),
        });
    }
}

/// Decides where a value of declared length `len` ends in `rest` (byte index).
///
/// ADI defines the length in characters, but many programs count UTF-8 bytes.
/// Both interpretations are computed; if they differ, the one that ends at a
/// plausible boundary (next tag or end of input) wins. If both are plausible and
/// only whitespace separates them, the writer counted bytes and the whitespace is
/// the separator, not part of the value.
fn choose_value_end(rest: &str, len: usize, bytes_are_chars: bool) -> (usize, Option<WarningKind>) {
    let mut char_end = rest.len();
    let mut chars_available = 0usize;
    for (count, (i, _)) in rest.char_indices().enumerate() {
        if count == len {
            char_end = i;
            break;
        }
        chars_available = count + 1;
    }
    let char_overflow = char_end == rest.len() && chars_available < len;
    let overflow = char_overflow.then_some(WarningKind::LengthOverflow);

    if bytes_are_chars {
        return (char_end, overflow);
    }
    let byte_end = (len <= rest.len() && rest.is_char_boundary(len)).then_some(len);
    match byte_end {
        None => (char_end, overflow),
        Some(b) if b == char_end => {
            if char_overflow {
                // Multi-byte characters whose byte count reaches exactly the end.
                (b, Some(WarningKind::ByteLength))
            } else {
                (b, None)
            }
        }
        Some(b) => {
            let char_ok = !char_overflow && plausible_boundary(rest, char_end);
            let byte_ok = plausible_boundary(rest, b);
            let gap_is_space = rest[b..char_end].chars().all(char::is_whitespace);
            if byte_ok && (!char_ok || gap_is_space) {
                (b, Some(WarningKind::ByteLength))
            } else {
                (char_end, overflow)
            }
        }
    }
}

/// True if `end` is at the end of input or only whitespace separates it from the next tag.
fn plausible_boundary(s: &str, end: usize) -> bool {
    match s[end..].trim_start().chars().next() {
        None => true,
        Some(c) => c == '<',
    }
}

fn shorten(s: &str) -> String {
    let mut out: String = s.chars().take(40).collect();
    if s.chars().count() > 40 {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(f: &AdifFile) -> Vec<WarningKind> {
        f.warnings.iter().map(|w| w.kind).collect()
    }

    #[test]
    fn reads_header_and_records() {
        let src = "Exported by Test\n<ADIF_VER:5>3.1.4 <PROGRAMID:4>TEST <EOH>\n\
                   <CALL:6>DL1ABC <QSO_DATE:8>20261201 <TIME_ON:4>1203 <BAND:3>40m <MODE:3>SSB <EOR>\n\
                   <call:5>OK1RR <qso_date:8>20261201 <time_on:6>120500 <band:3>20M <mode:2>CW <eor>\n";
        let f = read_adi(src.as_bytes());
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
        let h = f.header.unwrap();
        assert_eq!(h.preamble, "Exported by Test");
        assert_eq!(h.fields.get("ADIF_VER"), Some("3.1.4"));
        assert_eq!(f.records.len(), 2);
        assert_eq!(f.records[0].get("CALL"), Some("DL1ABC"));
        assert_eq!(f.records[1].get("call"), Some("OK1RR"));
        assert_eq!(f.records[1].fields[0].name, "CALL");
        assert_eq!(f.encoding, SourceEncoding::Utf8);
    }

    #[test]
    fn file_without_header() {
        let f = read_adi(b"<CALL:4>W1AW<BAND:3>20M<MODE:2>CW<EOR>");
        assert!(f.header.is_none());
        assert_eq!(f.records.len(), 1);
        assert_eq!(f.records[0].get("MODE"), Some("CW"));
    }

    #[test]
    fn header_that_starts_with_a_tag() {
        let f = read_adi(b"<ADIF_VER:5>3.1.0<EOH><CALL:4>W1AW<EOR>");
        assert_eq!(f.header.unwrap().fields.get("ADIF_VER"), Some("3.1.0"));
        assert_eq!(f.records.len(), 1);
    }

    #[test]
    fn type_indicator_and_leading_zeros() {
        let f = read_adi(b"<FREQ:006:N>14.074<CALL:4>W1AW<EOR>");
        assert_eq!(f.records[0].fields[0].type_indicator, Some('N'));
        assert_eq!(f.records[0].get("FREQ"), Some("14.074"));
    }

    #[test]
    fn utf8_with_character_length() {
        let f = read_adi("<NAME:6>Jürgen<QTH:7>München<EOR>".as_bytes());
        assert!(f.warnings.is_empty(), "{:?}", f.warnings);
        assert_eq!(f.records[0].get("NAME"), Some("Jürgen"));
        assert_eq!(f.records[0].get("QTH"), Some("München"));
    }

    #[test]
    fn utf8_with_byte_length_is_recovered() {
        // "Jürgen" is 6 characters but 7 bytes; some programs write 7.
        let f = read_adi("<NAME:7>Jürgen <QTH:8>München <EOR>".as_bytes());
        assert_eq!(f.records[0].get("NAME"), Some("Jürgen"));
        assert_eq!(f.records[0].get("QTH"), Some("München"));
        assert_eq!(
            kinds(&f),
            vec![WarningKind::ByteLength, WarningKind::ByteLength]
        );
    }

    #[test]
    fn windows_1252_input() {
        let mut bytes = b"<NAME:6>J".to_vec();
        bytes.push(0xFC); // ü in Windows-1252
        bytes.extend_from_slice(b"rgen<EOR>");
        let f = read_adi(&bytes);
        assert_eq!(f.encoding, SourceEncoding::Windows1252);
        assert_eq!(f.records[0].get("NAME"), Some("Jürgen"));
        assert_eq!(kinds(&f), vec![WarningKind::NotUtf8]);
    }

    #[test]
    fn missing_final_eor_keeps_record() {
        let f = read_adi(b"<CALL:4>W1AW<EOR><CALL:5>DL1AB");
        assert_eq!(f.records.len(), 2);
        assert_eq!(f.records[1].get("CALL"), Some("DL1AB"));
        assert_eq!(kinds(&f), vec![WarningKind::MissingEor]);
    }

    #[test]
    fn duplicate_field_keeps_first_nonempty() {
        let f = read_adi(b"<CALL:0><CALL:4>W1AW<CALL:5>DL1AB<EOR>");
        assert_eq!(f.records[0].get("CALL"), Some("W1AW"));
        assert_eq!(
            kinds(&f),
            vec![WarningKind::DuplicateField, WarningKind::DuplicateField]
        );
    }

    #[test]
    fn length_beyond_end_is_truncated() {
        let f = read_adi(b"<CALL:20>W1AW");
        assert_eq!(f.records[0].get("CALL"), Some("W1AW"));
        assert!(kinds(&f).contains(&WarningKind::LengthOverflow));
    }

    #[test]
    fn malformed_and_unknown_tags_are_skipped() {
        let f = read_adi(b"<CALL:x>abc <CALL:4>W1AW <FOO> <BAND:3>20M <EOR>");
        assert_eq!(f.records[0].get("CALL"), Some("W1AW"));
        assert_eq!(f.records[0].get("BAND"), Some("20M"));
        assert_eq!(
            kinds(&f),
            vec![WarningKind::MalformedTag, WarningKind::UnknownTag]
        );
    }

    #[test]
    fn text_between_fields_is_ignored() {
        let f = read_adi(b"<CALL:4>W1AW this is a comment <BAND:3>20M\r\n<EOR>");
        assert_eq!(f.records[0].len(), 2);
        assert!(f.warnings.is_empty());
    }

    #[test]
    fn bom_and_empty_input() {
        let f = read_adi(b"\xEF\xBB\xBF<CALL:4>W1AW<EOR>");
        assert_eq!(f.records.len(), 1);
        let empty = read_adi(b"");
        assert!(empty.records.is_empty() && empty.warnings.is_empty());
    }

    #[test]
    fn multiline_value_is_preserved() {
        let f = read_adi(b"<NOTES:12>line1\r\nline2<EOR>");
        assert_eq!(f.records[0].get("NOTES"), Some("line1\r\nline2"));
    }

    #[test]
    fn never_panics_on_garbage() {
        for input in [
            &b"<"[..],
            b"<<<<>>>>",
            b"<EOR",
            b"<CALL:",
            b"<CALL:4",
            b"<:4>abcd<EOR>",
            b"<CALL:99999999999999999999999>x",
            b"\xff\xfe<CALL:2>\xff\xff<EOR>",
            "<NAME:1>ü<EOR>".as_bytes(),
            "<NAME:2>ü".as_bytes(),
        ] {
            let _ = read_adi(input);
        }
    }
}
