//! The German call list of the Bundesnetzagentur ("Rufzeichenliste").
//!
//! BNetzA publishes all assigned German amateur callsigns with the holder's
//! name and (unless the holder objected under § 15 AFuV) address as a PDF of
//! roughly 700 pages. Rapport360 downloads it on request, extracts the entries
//! once (a few seconds) and keeps a compact tab-separated copy for instant,
//! offline lookups and callsign suggestions.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::LookupError;

pub const PDF_URL: &str = "https://data.bundesnetzagentur.de/Bundesnetzagentur/SharedDocs/Downloads/DE/Sachgebiete/Telekommunikation/Unternehmen_Institutionen/Frequenzen/Amateurfunk/Rufzeichenliste/rufzeichenliste_afu.pdf";

const TSV_FILE: &str = "bnetza.tsv";
const META_FILE: &str = "bnetza.json";

/// One assigned callsign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub call: String,
    /// Licence class: `A`, `E` or `N`.
    pub class: String,
    pub name: String,
    /// Full address text as published, if the holder did not object.
    pub address: Option<String>,
    pub zip: Option<String>,
    pub city: Option<String>,
}

/// Information about the local copy.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Meta {
    pub entries: usize,
    /// Date printed in the list ("vom 23. November 2026"), if found.
    pub list_date: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// True for German callsigns (prefixes DA–DR).
pub fn is_german(call: &str) -> bool {
    let b = call.as_bytes();
    b.len() >= 3 && b[0] == b'D' && (b'A'..=b'R').contains(&b[1])
}

fn is_entry_call(token: &str) -> bool {
    is_german(token) && rapport360_core::callsign::looks_like_call(token)
}

/// Splits extracted PDF text into entries. Each entry starts on a new line as
/// `CALL, CLASS, Name; Street, ZIP City` and may continue on the next lines.
pub fn parse_text(text: &str) -> (Vec<Entry>, Option<String>) {
    let mut entries = Vec::new();
    let mut current: Option<(String, String, String)> = None;
    let mut list_date = None;

    let flush = |cur: Option<(String, String, String)>, out: &mut Vec<Entry>| {
        if let Some((call, class, rest)) = cur {
            out.push(make_entry(call, class, &rest));
        }
    };

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if list_date.is_none() {
            if let Some(d) = line.strip_prefix("vom ") {
                list_date = Some(d.trim().to_string());
            }
        }
        if is_page_noise(line) {
            continue;
        }
        if let Some((call, class, rest)) = split_entry_start(line) {
            flush(current.take(), &mut entries);
            current = Some((call, class, rest));
        } else if let Some((_, _, rest)) = current.as_mut() {
            if rest.ends_with('-') {
                rest.push_str(line);
            } else {
                rest.push(' ');
                rest.push_str(line);
            }
        }
    }
    flush(current, &mut entries);
    (entries, list_date)
}

fn is_page_noise(line: &str) -> bool {
    let lower = line.to_lowercase();
    (lower.starts_with("seite ") && lower[6..].trim().chars().all(|c| c.is_ascii_digit()))
        || (line.chars().next().is_some_and(|c| c.is_ascii_digit())
            && lower.contains(" liste der "))
        || lower.starts_with("amateurfunkgesetzes")
}

fn split_entry_start(line: &str) -> Option<(String, String, String)> {
    let (call, rest) = line.split_once(", ")?;
    if !is_entry_call(call) {
        return None;
    }
    let (class, rest) = rest.split_once(',').map_or((rest, ""), |(c, r)| (c, r));
    let class = class.trim();
    if class.is_empty() || class.len() > 2 || !class.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    Some((call.to_string(), class.to_string(), rest.trim().to_string()))
}

fn make_entry(call: String, class: String, rest: &str) -> Entry {
    let rest = rest.trim().trim_end_matches(',').trim();
    let (name, address) = match rest.split_once(';') {
        Some((n, a)) => (
            n.trim().to_string(),
            Some(a.trim().to_string()).filter(|a| !a.is_empty()),
        ),
        None => (rest.to_string(), None),
    };
    let (zip, city) = address.as_deref().and_then(first_zip_city).unzip();
    Entry {
        call,
        class,
        name,
        address,
        zip,
        city,
    }
}

/// First "12345 City" in an address.
fn first_zip_city(address: &str) -> Option<(String, String)> {
    let bytes = address.as_bytes();
    let mut i = 0;
    while i + 6 <= bytes.len() {
        let five_digits = bytes[i..i + 5].iter().all(u8::is_ascii_digit);
        let boundary_before = i == 0 || !bytes[i - 1].is_ascii_digit();
        if five_digits && boundary_before && bytes[i + 5] == b' ' {
            let zip = &address[i..i + 5];
            let tail = &address[i + 6..];
            let city = tail.split(',').next().unwrap_or("").trim();
            if !city.is_empty() {
                return Some((zip.to_string(), city.to_string()));
            }
        }
        i += 1;
    }
    None
}

/// Extracts the entries from the PDF (takes a few seconds for the full list).
pub fn parse_pdf(bytes: &[u8]) -> Result<(Vec<Entry>, Option<String>), LookupError> {
    let text = pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| LookupError::Parse(format!("PDF: {e}")))?;
    let (entries, date) = parse_text(&text);
    if entries.len() < 1000 {
        return Err(LookupError::Parse(format!(
            "only {} entries found – has the list format changed?",
            entries.len()
        )));
    }
    Ok((entries, date))
}

fn clean(field: &str) -> String {
    field.replace(['\t', '\n', '\r'], " ")
}

/// Writes the compact local copy.
pub fn write_tsv(dir: &Path, entries: &[Entry], meta: &Meta) -> Result<(), LookupError> {
    std::fs::create_dir_all(dir)?;
    let mut out = String::with_capacity(entries.len() * 80);
    for e in entries {
        out.push_str(&clean(&e.call));
        out.push('\t');
        out.push_str(&clean(&e.class));
        out.push('\t');
        out.push_str(&clean(&e.name));
        out.push('\t');
        out.push_str(&clean(e.address.as_deref().unwrap_or("")));
        out.push('\n');
    }
    let tmp = dir.join(format!("{TSV_FILE}.part"));
    std::fs::write(&tmp, out)?;
    std::fs::rename(&tmp, dir.join(TSV_FILE))?;
    let meta_json =
        serde_json::to_string_pretty(meta).map_err(|e| LookupError::Parse(e.to_string()))?;
    std::fs::write(dir.join(META_FILE), meta_json)?;
    Ok(())
}

/// The loaded list, keyed by callsign.
#[derive(Debug, Default)]
pub struct List {
    pub entries: HashMap<String, Entry>,
}

impl List {
    pub fn get(&self, call: &str) -> Option<&Entry> {
        self.entries.get(call)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub fn tsv_path(dir: &Path) -> PathBuf {
    dir.join(TSV_FILE)
}

pub fn read_meta(dir: &Path) -> Option<Meta> {
    serde_json::from_slice(&std::fs::read(dir.join(META_FILE)).ok()?).ok()
}

/// Parses the local copy.
pub fn parse_tsv(bytes: &[u8]) -> List {
    let text = String::from_utf8_lossy(bytes);
    let mut entries = HashMap::with_capacity(80_000);
    for line in text.lines() {
        let mut parts = line.split('\t');
        let (Some(call), Some(class), Some(name)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let address = parts
            .next()
            .map(str::trim)
            .filter(|a| !a.is_empty())
            .map(str::to_string);
        let (zip, city) = address.as_deref().and_then(first_zip_city).unzip();
        entries.insert(
            call.to_string(),
            Entry {
                call: call.to_string(),
                class: class.to_string(),
                name: name.to_string(),
                address,
                zip,
                city,
            },
        );
    }
    List { entries }
}

/// Downloads the PDF if it changed since the last time and rebuilds the local
/// copy. Returns the new metadata, or `None` if the local copy is current.
pub async fn update(
    http: &reqwest::Client,
    dir: &Path,
    force: bool,
) -> Result<Option<Meta>, LookupError> {
    let old = read_meta(dir).filter(|_| tsv_path(dir).exists());
    let mut req = http.get(PDF_URL);
    if let (Some(m), false) = (&old, force) {
        if let Some(etag) = &m.etag {
            req = req.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        if let Some(lm) = &m.last_modified {
            req = req.header(reqwest::header::IF_MODIFIED_SINCE, lm);
        }
    }
    let resp = req.send().await?;
    if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    let resp = resp.error_for_status()?;
    let header = |name: reqwest::header::HeaderName| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let etag = header(reqwest::header::ETAG);
    let last_modified = header(reqwest::header::LAST_MODIFIED);
    let bytes = resp.bytes().await?;
    let (entries, list_date) = tokio::task::spawn_blocking(move || parse_pdf(&bytes))
        .await
        .map_err(|e| LookupError::Parse(e.to_string()))??;
    let meta = Meta {
        entries: entries.len(),
        list_date,
        updated_at: Some(Utc::now()),
        etag,
        last_modified,
    };
    write_tsv(dir, &entries, &meta)?;
    Ok(Some(meta))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Verzeichnis der zugeteilten
vom 23. November 2026
1  Liste der personengebundenen Rufzeichen gemäß § 3 Abs. 1 und Abs. 3 Nr. 1 des
Amateurfunkgesetzes
 Seite 3
DA1AD, A, Miriam Diana Albrecht;
Abteihofstr. 27, 40221 Düsseldorf
DA1AF, A, Robert T. Crockett
DA1AP, A, Manuel Reckenbeil; Hotzelgasse
18 a, 36456 Barchfeld-Immelborn,
Diakonissenweg 1, 36456 Barchfeld-
Immelborn
 Seite 4
DO1XYZ, E, Erika Musterfrau; Am Hang 3,
01234 Dresden
DN1ABC, N, Jan Neu
";

    #[test]
    fn parses_entries_across_lines_and_pages() {
        let (entries, date) = parse_text(SAMPLE);
        assert_eq!(date.as_deref(), Some("23. November 2026"));
        assert_eq!(entries.len(), 5);
        let ad = &entries[0];
        assert_eq!(
            (ad.call.as_str(), ad.class.as_str(), ad.name.as_str()),
            ("DA1AD", "A", "Miriam Diana Albrecht")
        );
        assert_eq!(ad.city.as_deref(), Some("Düsseldorf"));
        assert_eq!(ad.zip.as_deref(), Some("40221"));
        assert_eq!(entries[1].address, None);
        let ap = &entries[2];
        assert_eq!(ap.city.as_deref(), Some("Barchfeld-Immelborn"));
        assert!(
            ap.address
                .as_deref()
                .unwrap()
                .ends_with("36456 Barchfeld-Immelborn")
        );
        assert_eq!(entries[3].class, "E");
        assert_eq!(entries[4].class, "N");
    }

    #[test]
    fn tsv_round_trip() {
        let (entries, date) = parse_text(SAMPLE);
        let dir = std::env::temp_dir().join(format!("r360-bnetza-{}", std::process::id()));
        let meta = Meta {
            entries: entries.len(),
            list_date: date,
            ..Default::default()
        };
        write_tsv(&dir, &entries, &meta).unwrap();
        let list = parse_tsv(&std::fs::read(tsv_path(&dir)).unwrap());
        assert_eq!(list.len(), 5);
        assert_eq!(list.get("DO1XYZ").unwrap().city.as_deref(), Some("Dresden"));
        assert_eq!(read_meta(&dir).unwrap().entries, 5);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn german_prefixes() {
        assert!(is_german("DL4PW") && is_german("DR1A") && is_german("DA0HQ"));
        assert!(!is_german("DS1ABC") && !is_german("OK1RR") && !is_german("D2"));
    }
}
