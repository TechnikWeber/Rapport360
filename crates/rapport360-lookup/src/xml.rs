//! Tiny, dependency-free helpers for the simple, flat XML answers of QRZ.com,
//! HamQTH and PSK Reporter. Not a general XML parser.

use std::collections::HashMap;

/// Text of the first `<name>…</name>` element (case-insensitive tag), unescaped.
pub fn child_text(xml: &str, name: &str) -> Option<String> {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{}", name.to_ascii_lowercase());
    let mut from = 0;
    while let Some(rel) = lower[from..].find(&open) {
        let start = from + rel;
        let after_name = start + open.len();
        let next = lower[after_name..].chars().next()?;
        if next == '>' || next.is_whitespace() || next == '/' {
            let tag_end = start + lower[start..].find('>')?;
            if lower[..tag_end].ends_with('/') {
                return Some(String::new());
            }
            let close = format!("</{}>", name.to_ascii_lowercase());
            let content_end = tag_end + 1 + lower[tag_end + 1..].find(&close)?;
            return Some(unescape(xml[tag_end + 1..content_end].trim()));
        }
        from = after_name;
    }
    None
}

/// The raw inner XML of the first `<name>…</name>` element.
pub fn section<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let lower = xml.to_ascii_lowercase();
    let open = format!("<{}", name.to_ascii_lowercase());
    let start = lower.find(&open)?;
    let tag_end = start + lower[start..].find('>')?;
    let close = format!("</{}>", name.to_ascii_lowercase());
    let end = tag_end + 1 + lower[tag_end + 1..].find(&close)?;
    Some(&xml[tag_end + 1..end])
}

/// Attributes of every `<name …>` or `<name … />` tag.
pub fn tags_with_attributes(xml: &str, name: &str) -> Vec<HashMap<String, String>> {
    let mut out = Vec::new();
    let open = format!("<{name}");
    let mut from = 0;
    while let Some(rel) = xml[from..].find(&open) {
        let start = from + rel + open.len();
        let Some(end_rel) = xml[start..].find('>') else {
            break;
        };
        let inner = &xml[start..start + end_rel];
        if inner.starts_with(|c: char| c.is_whitespace() || c == '/') || inner.is_empty() {
            out.push(parse_attributes(inner.trim_end_matches('/')));
        }
        from = start + end_rel + 1;
    }
    out
}

fn parse_attributes(s: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut rest = s.trim();
    while let Some(eq) = rest.find('=') {
        let key = rest[..eq].trim().to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(quote) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(close) = after[1..].find(quote) else {
            break;
        };
        map.insert(key, unescape(&after[1..1 + close]));
        rest = after[close + 2..].trim_start();
    }
    map
}

/// Resolves the five predefined entities and numeric character references.
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let tail = &rest[amp..];
        let Some(semi) = tail.find(';').filter(|&i| i <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let entity = &tail[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            e if e.starts_with("#x") || e.starts_with("#X") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &tail[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_text_and_sections() {
        let xml = r#"<?xml version="1.0"?><Root xmlns="x"><Session><Key>abc</Key></Session>
            <Callsign><call>DL1ABC</call><fname>J&#252;rgen &amp; Co</fname><empty/></Callsign></Root>"#;
        assert_eq!(child_text(xml, "key").as_deref(), Some("abc"));
        let cs = section(xml, "Callsign").unwrap();
        assert_eq!(child_text(cs, "call").as_deref(), Some("DL1ABC"));
        assert_eq!(child_text(cs, "fname").as_deref(), Some("Jürgen & Co"));
        assert_eq!(child_text(cs, "empty").as_deref(), Some(""));
        assert_eq!(child_text(cs, "missing"), None);
        // "<call" must not match "<callsign"
        assert_eq!(
            child_text("<callsign>x</callsign><call>y</call>", "call").as_deref(),
            Some("y")
        );
    }

    #[test]
    fn extracts_attributes() {
        let xml = r#"<r><receptionReport receiverCallsign="YO2KAR" sNR="3" mode='CW' />
                     <receptionReport receiverCallsign="DL&amp;X" frequency="7074000"/></r>"#;
        let tags = tags_with_attributes(xml, "receptionReport");
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0]["receiverCallsign"], "YO2KAR");
        assert_eq!(tags[0]["mode"], "CW");
        assert_eq!(tags[1]["receiverCallsign"], "DL&X");
        assert!(tags_with_attributes("<receptionReports/>", "receptionReport").is_empty());
    }

    #[test]
    fn unescape_edge_cases() {
        assert_eq!(unescape("a &amp b"), "a &amp b");
        assert_eq!(unescape("&#x41;&#66;&unknown;"), "AB&unknown;");
    }
}
