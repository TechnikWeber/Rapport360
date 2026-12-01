//! Callsign parsing: `DL/OK1ABC/P` → base call `OK1ABC`, prefix `DL`, suffix `P`.

use serde::{Deserialize, Serialize};

/// A parsed callsign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Callsign {
    /// Normalised full callsign as logged ("DL/OK1ABC/P").
    pub full: String,
    /// The operator's own call without prefix or suffix ("OK1ABC"); used to group history.
    pub base: String,
    /// A location prefix written before the call ("DL" in "DL/OK1ABC").
    pub prefix: Option<String>,
    /// Suffixes after the call ("P", "M", "MM", "QRP", a call-area digit, …).
    pub suffixes: Vec<String>,
}

impl Callsign {
    /// True for /MM (maritime mobile) and /AM (aeronautical mobile): no DXCC entity.
    pub fn is_maritime_or_air(&self) -> bool {
        self.suffixes.iter().any(|s| s == "MM" || s == "AM")
    }

    /// True for portable or mobile operation (/P, /M, /MM, /AM).
    pub fn is_portable(&self) -> bool {
        self.suffixes
            .iter()
            .any(|s| matches!(s.as_str(), "P" | "M" | "MM" | "AM"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CallsignError {
    #[error("empty callsign")]
    Empty,
    #[error("no part of {0:?} looks like a callsign")]
    NoBaseCall(String),
}

/// Normalises typed input: trims, upper-cases, removes spaces and maps the
/// slashed zero (Ø, ∅) that some keyboards and programs produce to `0`.
pub fn normalize(input: &str) -> String {
    input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            'Ø' | 'ø' | '∅' | '⌀' => '0',
            '\\' => '/',
            c => c.to_ascii_uppercase(),
        })
        .collect()
}

/// True if a single segment (no slashes) looks like an amateur callsign:
/// 3–12 letters and digits, containing at least one letter and one digit.
pub fn looks_like_call(segment: &str) -> bool {
    let len = segment.chars().count();
    (3..=12).contains(&len)
        && segment.chars().all(|c| c.is_ascii_alphanumeric())
        && segment.chars().any(|c| c.is_ascii_digit())
        && segment.chars().any(|c| c.is_ascii_alphabetic())
}

/// Parses a callsign. The base call is the longest segment that looks like a
/// call; a segment before it is a location prefix, segments after it are suffixes.
pub fn parse(input: &str) -> Result<Callsign, CallsignError> {
    let full = normalize(input);
    if full.is_empty() {
        return Err(CallsignError::Empty);
    }
    let segments: Vec<&str> = full.split('/').filter(|s| !s.is_empty()).collect();
    let base_idx = segments
        .iter()
        .enumerate()
        .filter(|(_, s)| looks_like_call(s) && !is_suffix(s))
        .max_by_key(|(i, s)| (s.len(), usize::MAX - i))
        .map(|(i, _)| i)
        .ok_or_else(|| CallsignError::NoBaseCall(full.clone()))?;

    let prefix = segments[..base_idx].last().map(|s| (*s).to_string());
    let suffixes = segments[base_idx + 1..]
        .iter()
        .map(|s| (*s).to_string())
        .collect();
    Ok(Callsign {
        base: segments[base_idx].to_string(),
        full: segments.join("/"),
        prefix,
        suffixes,
    })
}

/// The base call for grouping history, falling back to the normalised input.
pub fn base_call(input: &str) -> String {
    parse(input)
        .map(|c| c.base)
        .unwrap_or_else(|_| normalize(input))
}

fn is_suffix(s: &str) -> bool {
    matches!(
        s,
        "P" | "M" | "MM" | "AM" | "QRP" | "QRPP" | "A" | "B" | "R"
    ) || (s.len() == 1 && s.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_and_portable() {
        let c = parse(" dl1abc ").unwrap();
        assert_eq!((c.full.as_str(), c.base.as_str()), ("DL1ABC", "DL1ABC"));
        let c = parse("DL1ABC/P").unwrap();
        assert_eq!(c.base, "DL1ABC");
        assert_eq!(c.suffixes, vec!["P"]);
        assert!(c.is_portable());
    }

    #[test]
    fn prefix_and_suffix() {
        let c = parse("DL/OK1ABC/P").unwrap();
        assert_eq!(c.prefix.as_deref(), Some("DL"));
        assert_eq!(c.base, "OK1ABC");
        assert_eq!(c.suffixes, vec!["P"]);
        let c = parse("KH6/W1AW").unwrap();
        assert_eq!(
            (c.prefix.as_deref(), c.base.as_str()),
            (Some("KH6"), "W1AW")
        );
        let c = parse("W1AW/4").unwrap();
        assert_eq!((c.base.as_str(), c.suffixes[0].as_str()), ("W1AW", "4"));
        let c = parse("DL1ABC/MM").unwrap();
        assert!(c.is_maritime_or_air());
    }

    #[test]
    fn slashed_zero_and_errors() {
        assert_eq!(parse("DLØABC").unwrap().base, "DL0ABC");
        assert_eq!(parse("dk\\1xyz").unwrap().full, "DK/1XYZ");
        assert_eq!(parse(""), Err(CallsignError::Empty));
        assert!(matches!(parse("HELLO"), Err(CallsignError::NoBaseCall(_))));
        assert_eq!(base_call("DL1ABC/QRP"), "DL1ABC");
    }

    #[test]
    fn special_event_and_short_calls() {
        assert_eq!(parse("DA0HQ").unwrap().base, "DA0HQ");
        assert_eq!(parse("B1Z").unwrap().base, "B1Z");
        assert_eq!(parse("DL2026X").unwrap().base, "DL2026X");
    }
}
