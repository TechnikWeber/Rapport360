use crate::{ADIF_VERSION, Record};

/// How non-ASCII text (umlauts, accents, Cyrillic, …) is written to an ADI file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Charset {
    /// Specification compliant and safest for exchange: text is transliterated to
    /// ASCII ("Jürgen Müller" → "Juergen Mueller"); `*_INTL` fields are omitted
    /// because the specification allows them only in ADX files.
    #[default]
    AsciiTransliterate,
    /// UTF-8 text, data length counted in characters.
    Utf8CharLength,
    /// UTF-8 text, data length counted in bytes (what many C programs expect).
    Utf8ByteLength,
}

/// Options for [`write_adi`].
#[derive(Debug, Clone)]
pub struct WriteOptions {
    pub program_id: String,
    pub program_version: String,
    pub charset: Charset,
    /// `YYYYMMDD HHMMSS` in UTC; written as `CREATED_TIMESTAMP` when set.
    pub created_timestamp: Option<String>,
    /// Free text written before the header fields.
    pub preamble: String,
}

impl Default for WriteOptions {
    fn default() -> Self {
        Self {
            program_id: "Rapport360".into(),
            program_version: env!("CARGO_PKG_VERSION").into(),
            charset: Charset::default(),
            created_timestamp: None,
            preamble: "ADIF export from Rapport360".into(),
        }
    }
}

/// Writes records as an ADI file. Empty values are skipped.
pub fn write_adi(records: &[Record], opts: &WriteOptions) -> String {
    let mut out = String::with_capacity(records.len() * 220 + 256);
    out.push_str(&opts.preamble.replace('<', "("));
    out.push('\n');
    push_field(&mut out, "ADIF_VER", ADIF_VERSION, opts.charset);
    if let Some(ts) = &opts.created_timestamp {
        push_field(&mut out, "CREATED_TIMESTAMP", ts, opts.charset);
    }
    push_field(&mut out, "PROGRAMID", &opts.program_id, opts.charset);
    push_field(
        &mut out,
        "PROGRAMVERSION",
        &opts.program_version,
        opts.charset,
    );
    out.push_str("<EOH>\n\n");

    for record in records {
        let mut wrote_any = false;
        for field in &record.fields {
            if field.value.is_empty() {
                continue;
            }
            if opts.charset == Charset::AsciiTransliterate && field.name.ends_with("_INTL") {
                continue;
            }
            push_field(&mut out, &field.name, &field.value, opts.charset);
            wrote_any = true;
        }
        if wrote_any {
            out.push_str("<EOR>\n");
        }
    }
    out
}

fn push_field(out: &mut String, name: &str, value: &str, charset: Charset) {
    let value = match charset {
        Charset::AsciiTransliterate => std::borrow::Cow::Owned(transliterate(value)),
        _ => std::borrow::Cow::Borrowed(value),
    };
    let len = match charset {
        Charset::Utf8ByteLength => value.len(),
        _ => value.chars().count(),
    };
    out.push('<');
    out.push_str(&name.to_ascii_uppercase());
    out.push(':');
    out.push_str(&len.to_string());
    out.push('>');
    out.push_str(&value);
    out.push(' ');
}

/// Converts text to printable ASCII. German umlauts follow German convention
/// (ä → ae, ß → ss); everything else uses a generic transliteration. Line breaks
/// are kept (multi-line fields), other control characters become spaces.
pub fn transliterate(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'Ä' => out.push_str("Ae"),
            'Ö' => out.push_str("Oe"),
            'Ü' => out.push_str("Ue"),
            'ß' => out.push_str("ss"),
            'ẞ' => out.push_str("SS"),
            '\r' | '\n' => out.push(c),
            c if c.is_ascii_control() => out.push(' '),
            c if c.is_ascii() => out.push(c),
            c => {
                let t = deunicode::deunicode_char(c).unwrap_or("?");
                out.extend(
                    t.chars()
                        .filter(|ch| ch.is_ascii() && !ch.is_ascii_control()),
                );
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, read_adi};

    fn record(fields: &[(&str, &str)]) -> Record {
        Record {
            fields: fields.iter().map(|(n, v)| Field::new(*n, *v)).collect(),
        }
    }

    #[test]
    fn transliterates_german_and_other_scripts() {
        assert_eq!(transliterate("Jürgen Müßig"), "Juergen Muessig");
        assert_eq!(transliterate("ÄÖÜ äöü"), "AeOeUe aeoeue");
        assert_eq!(transliterate("Łódź"), "Lodz");
        assert_eq!(transliterate("Příbram"), "Pribram");
        assert_eq!(transliterate("a\tb\r\nc"), "a b\r\nc");
    }

    #[test]
    fn writes_header_and_skips_empty_values() {
        let recs = vec![record(&[("CALL", "DL1ABC"), ("NAME", ""), ("BAND", "40m")])];
        let out = write_adi(
            &recs,
            &WriteOptions {
                program_version: "0.1.0".into(),
                ..Default::default()
            },
        );
        assert!(out.contains("<ADIF_VER:5>3.1.8 "));
        assert!(out.contains("<PROGRAMID:10>Rapport360 "));
        assert!(out.contains("<CALL:6>DL1ABC <BAND:3>40m <EOR>"));
        assert!(!out.contains("NAME"));
    }

    #[test]
    fn ascii_mode_drops_intl_fields() {
        let recs = vec![record(&[("NAME", "Jürgen"), ("NAME_INTL", "Jürgen")])];
        let out = write_adi(&recs, &WriteOptions::default());
        assert!(out.contains("<NAME:7>Juergen "));
        assert!(!out.contains("NAME_INTL"));
    }

    #[test]
    fn round_trip_in_every_charset() {
        let recs = vec![
            record(&[("CALL", "DL1ABC"), ("NAME", "Jürgen"), ("QTH", "München")]),
            record(&[("CALL", "OK1RR"), ("NOTES", "line1\r\nline2")]),
        ];
        for charset in [Charset::Utf8CharLength, Charset::Utf8ByteLength] {
            let text = write_adi(
                &recs,
                &WriteOptions {
                    charset,
                    ..Default::default()
                },
            );
            let back = read_adi(text.as_bytes());
            assert_eq!(back.records, recs, "{charset:?}");
            let byte_warnings = back
                .warnings
                .iter()
                .filter(|w| w.kind == crate::WarningKind::ByteLength)
                .count();
            assert_eq!(
                byte_warnings,
                if charset == Charset::Utf8ByteLength {
                    2
                } else {
                    0
                }
            );
        }
        let ascii = read_adi(write_adi(&recs, &WriteOptions::default()).as_bytes());
        assert!(ascii.warnings.is_empty());
        assert_eq!(ascii.records[0].get("NAME"), Some("Juergen"));
        assert_eq!(ascii.records[0].get("QTH"), Some("Muenchen"));
    }
}
