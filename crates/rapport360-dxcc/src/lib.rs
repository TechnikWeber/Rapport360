//! Resolves a callsign to its DXCC entity, CQ/ITU zone, continent and
//! approximate position, using the country files by AD1C (`cty.csv`,
//! <https://www.country-files.com/>). The file is downloaded and refreshed
//! at runtime; this crate only parses and queries it.

use std::collections::HashMap;

use rapport360_core::callsign;
use serde::{Deserialize, Serialize};

/// Where `cty.csv` is published.
pub const CTY_CSV_URL: &str = "https://www.country-files.com/cty/cty.csv";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub name: String,
    pub primary_prefix: String,
    /// ADIF/ARRL DXCC entity code.
    pub dxcc: u16,
    pub continent: String,
    pub cq_zone: u8,
    pub itu_zone: u8,
    pub lat: f64,
    /// East positive (the file uses west positive; converted on load).
    pub lon: f64,
    /// Offset from UTC in hours, east positive.
    pub utc_offset: f32,
    /// Only an entity for the WAE award (e.g. "European Turkey"), not for DXCC.
    pub wae_only: bool,
}

/// Values that differ from the entity defaults for a specific prefix or call.
#[derive(Debug, Clone, Default, PartialEq)]
struct Overrides {
    cq_zone: Option<u8>,
    itu_zone: Option<u8>,
    lat_lon: Option<(f64, f64)>,
    continent: Option<String>,
    utc_offset: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resolved {
    pub entity: Entity,
    pub cq_zone: u8,
    pub itu_zone: u8,
    pub continent: String,
    pub lat: f64,
    pub lon: f64,
    pub utc_offset: f32,
    /// The prefix or exact call that matched.
    pub matched: String,
    /// True if the call is listed individually (exact match).
    pub exact: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum CtyError {
    #[error("line {line}: {msg}")]
    Parse { line: usize, msg: String },
    #[error("the file contains no entities")]
    Empty,
}

/// Parsed country file.
#[derive(Debug, Clone, Default)]
pub struct CtyDb {
    entities: Vec<Entity>,
    prefixes: HashMap<String, (usize, Overrides)>,
    exact: HashMap<String, (usize, Overrides)>,
    max_prefix_len: usize,
}

impl CtyDb {
    /// Parses the content of `cty.csv`.
    pub fn parse_csv(text: &str) -> Result<Self, CtyError> {
        let mut db = CtyDb::default();
        for (idx, raw) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split(',').collect();
            let n = parts.len();
            if n < 10 {
                return Err(CtyError::Parse {
                    line: line_no,
                    msg: format!("expected 10 columns, found {n}"),
                });
            }
            let err = |msg: &str| CtyError::Parse {
                line: line_no,
                msg: msg.to_string(),
            };
            let primary = parts[0].trim();
            let wae_only = primary.starts_with('*');
            let entity = Entity {
                name: parts[1..n - 8].join(",").trim().to_string(),
                primary_prefix: primary.trim_start_matches('*').to_string(),
                dxcc: parts[n - 8]
                    .trim()
                    .parse()
                    .map_err(|_| err("invalid DXCC code"))?,
                continent: parts[n - 7].trim().to_string(),
                cq_zone: parts[n - 6]
                    .trim()
                    .parse()
                    .map_err(|_| err("invalid CQ zone"))?,
                itu_zone: parts[n - 5]
                    .trim()
                    .parse()
                    .map_err(|_| err("invalid ITU zone"))?,
                lat: parts[n - 4]
                    .trim()
                    .parse()
                    .map_err(|_| err("invalid latitude"))?,
                lon: -parts[n - 3]
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| err("invalid longitude"))?,
                utc_offset: -parts[n - 2]
                    .trim()
                    .parse::<f32>()
                    .map_err(|_| err("invalid time offset"))?,
                wae_only,
            };
            let entity_idx = db.entities.len();
            db.entities.push(entity);

            for token in parts[n - 1].trim().trim_end_matches(';').split_whitespace() {
                let (is_exact, rest) = match token.strip_prefix('=') {
                    Some(r) => (true, r),
                    None => (false, token),
                };
                let (key, overrides) = parse_token(rest);
                if key.is_empty() {
                    continue;
                }
                if is_exact {
                    db.exact.insert(key, (entity_idx, overrides));
                } else {
                    db.max_prefix_len = db.max_prefix_len.max(key.len());
                    // WAE-only entities share prefixes with their DXCC entity;
                    // the more specific entry (listed later or WAE) wins only if new.
                    db.prefixes.entry(key).or_insert((entity_idx, overrides));
                }
            }
        }
        if db.entities.is_empty() {
            return Err(CtyError::Empty);
        }
        Ok(db)
    }

    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    /// Resolves a callsign. Returns `None` for /MM and /AM operation and for
    /// calls that match no prefix.
    pub fn resolve(&self, call: &str) -> Option<Resolved> {
        let full = callsign::normalize(call);
        if let Some(hit) = self.exact.get(&full) {
            return Some(self.build(hit, &full, true));
        }
        let parsed = callsign::parse(&full).ok()?;
        if parsed.is_maritime_or_air() {
            return None;
        }
        if parsed.prefix.is_none() {
            if let Some(hit) = self.exact.get(&parsed.base) {
                return Some(self.build(hit, &parsed.base, true));
            }
        }
        let search = match (
            &parsed.prefix,
            parsed.suffixes.iter().find(|s| is_area_digit(s)),
        ) {
            (Some(prefix), _) => prefix.clone(),
            (None, Some(digit)) => replace_area_digit(&parsed.base, digit),
            (None, None) => parsed.base.clone(),
        };
        let max = self.max_prefix_len.min(search.len());
        (1..=max).rev().find_map(|len| {
            let candidate = search.get(..len)?;
            self.prefixes
                .get(candidate)
                .map(|hit| self.build(hit, candidate, false))
        })
    }

    fn build(&self, (idx, ov): &(usize, Overrides), matched: &str, exact: bool) -> Resolved {
        let e = &self.entities[*idx];
        let (lat, lon) = ov.lat_lon.unwrap_or((e.lat, e.lon));
        Resolved {
            cq_zone: ov.cq_zone.unwrap_or(e.cq_zone),
            itu_zone: ov.itu_zone.unwrap_or(e.itu_zone),
            continent: ov.continent.clone().unwrap_or_else(|| e.continent.clone()),
            utc_offset: ov.utc_offset.unwrap_or(e.utc_offset),
            lat,
            lon,
            matched: matched.to_string(),
            exact,
            entity: e.clone(),
        }
    }
}

fn is_area_digit(s: &str) -> bool {
    s.len() == 1 && s.chars().all(|c| c.is_ascii_digit())
}

/// `W1AW` + `4` → `W4AW` (US call-area change written as a suffix).
fn replace_area_digit(base: &str, digit: &str) -> String {
    match base.find(|c: char| c.is_ascii_digit()) {
        Some(pos) => format!("{}{}{}", &base[..pos], digit, &base[pos + 1..]),
        None => base.to_string(),
    }
}

/// Splits `R8(17)[30]<55.0/-84.0>{AS}~-7.0~` into the prefix and its overrides.
fn parse_token(token: &str) -> (String, Overrides) {
    let key_end = token.find(['(', '[', '<', '{', '~']).unwrap_or(token.len());
    let key = token[..key_end].to_ascii_uppercase();
    let rest = &token[key_end..];
    let ov = Overrides {
        cq_zone: between(rest, '(', ')').and_then(|s| s.parse().ok()),
        itu_zone: between(rest, '[', ']').and_then(|s| s.parse().ok()),
        lat_lon: between(rest, '<', '>').and_then(|s| {
            let (lat, lon) = s.split_once('/')?;
            Some((lat.parse().ok()?, -lon.parse::<f64>().ok()?))
        }),
        continent: between(rest, '{', '}').map(str::to_string),
        utc_offset: between(rest, '~', '~')
            .and_then(|s| s.parse::<f32>().ok())
            .map(|v| -v),
    };
    (key, ov)
}

fn between(s: &str, open: char, close: char) -> Option<&str> {
    let start = s.find(open)? + open.len_utf8();
    let end = s[start..].find(close)? + start;
    Some(&s[start..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = "\
DL,Fed. Rep. of Germany,230,EU,14,28,51.00,-10.00,-1.0,DA DB DC DD DF DG DH DJ DK DL DM DN DO DP DQ DR;
OK,Czech Republic,503,EU,15,28,50.00,-16.00,-1.0,OK OL;
K,United States,291,NA,5,8,37.60,91.87,5.0,AA AB AC AD AE AF AG AI AJ AK K N W =4U1WB(5)[8];
KH6,Hawaii,110,OC,31,61,21.12,157.48,10.0,AH6 AH7 KH6 KH7 NH6 NH7 WH6 WH7;
UA9,Asiatic Russia,15,AS,17,30,55.88,-84.08,-7.0,R0 R8(17)[30] R9 UA9 UA0(19)[34]<62.0/-130.0>;
*TA1,European Turkey,390,EU,20,39,41.02,-28.97,-2.0,TA1 TB1 TC1 YM1;
TA,Turkey,390,AS,20,39,39.18,-35.65,-2.0,TA TB TC YM;
";

    fn db() -> CtyDb {
        CtyDb::parse_csv(FIXTURE).unwrap()
    }

    fn name(call: &str) -> Option<String> {
        db().resolve(call).map(|r| r.entity.name)
    }

    #[test]
    fn resolves_common_calls() {
        let r = db().resolve("dl1abc").unwrap();
        assert_eq!((r.entity.dxcc, r.cq_zone, r.itu_zone), (230, 14, 28));
        assert_eq!(r.continent, "EU");
        assert!((r.lon - 10.0).abs() < 1e-9 && (r.utc_offset - 1.0).abs() < 1e-6);
        assert_eq!(name("OK1RR").as_deref(), Some("Czech Republic"));
        assert_eq!(name("DL/OK1ABC/P").as_deref(), Some("Fed. Rep. of Germany"));
        assert_eq!(name("KH6/W1AW").as_deref(), Some("Hawaii"));
        assert_eq!(name("W1AW/4").as_deref(), Some("United States"));
    }

    #[test]
    fn overrides_and_exact_calls() {
        let r = db().resolve("R8ABC").unwrap();
        assert_eq!((r.cq_zone, r.itu_zone), (17, 30));
        let r = db().resolve("UA0XYZ").unwrap();
        assert_eq!((r.cq_zone, r.itu_zone), (19, 34));
        assert!((r.lon - 130.0).abs() < 1e-9);
        let r = db().resolve("4U1WB").unwrap();
        assert!(r.exact);
        assert_eq!((r.entity.dxcc, r.cq_zone), (291, 5));
    }

    #[test]
    fn longest_prefix_wins_and_wae() {
        let r = db().resolve("TA1ABC").unwrap();
        assert_eq!(r.entity.name, "European Turkey");
        assert!(r.entity.wae_only);
        assert_eq!(r.entity.dxcc, 390);
        assert_eq!(name("TA2ABC").as_deref(), Some("Turkey"));
    }

    #[test]
    fn maritime_and_unknown() {
        assert!(db().resolve("DL1ABC/MM").is_none());
        assert!(db().resolve("ZZ9ZZZ").is_none());
        assert!(db().resolve("").is_none());
    }

    /// Run with `RAPPORT360_CTY_CSV=/path/to/cty.csv cargo test -p rapport360-dxcc -- --ignored`.
    #[test]
    #[ignore = "needs RAPPORT360_CTY_CSV pointing to a downloaded cty.csv"]
    fn parses_real_country_file() {
        let path = std::env::var("RAPPORT360_CTY_CSV").expect("RAPPORT360_CTY_CSV not set");
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        let db = CtyDb::parse_csv(&text).unwrap();
        assert!(db.entities().len() > 300);
        for (call, dxcc) in [
            ("DL1ABC", 230),
            ("DO7XYZ", 230),
            ("OE1ABC", 206),
            ("HB9ABC", 287),
            ("F5ABC", 227),
            ("G4ABC", 223),
            ("EA8ABC", 29),
            ("JA1ABC", 339),
            ("VK2ABC", 150),
            ("W1AW", 291),
            ("KH6ABC", 110),
            ("UA9ABC", 15),
            ("9A1A", 497),
        ] {
            let r = db
                .resolve(call)
                .unwrap_or_else(|| panic!("{call} not resolved"));
            assert_eq!(r.entity.dxcc, dxcc, "{call} → {}", r.entity.name);
        }
    }

    #[test]
    fn rejects_broken_files() {
        assert!(matches!(CtyDb::parse_csv(""), Err(CtyError::Empty)));
        assert!(matches!(
            CtyDb::parse_csv("DL,Germany,x,EU,14,28,51,-10,-1,DL;"),
            Err(CtyError::Parse { line: 1, .. })
        ));
    }
}
