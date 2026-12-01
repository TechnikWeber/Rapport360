//! Frequencies are stored as integer Hertz to avoid floating-point surprises.

use crate::band;

/// Parses a decimal MHz string ("14.074", ".1357", "1296") into Hz.
pub fn parse_mhz(s: &str) -> Option<u64> {
    parse_decimal(s.trim(), 6)
}

/// Formats Hz as MHz for ADIF `FREQ` (trailing zeros removed, at most 6 decimals).
pub fn format_mhz(hz: u64) -> String {
    let whole = hz / 1_000_000;
    let frac = hz % 1_000_000;
    if frac == 0 {
        return whole.to_string();
    }
    let frac = format!("{frac:06}");
    format!("{whole}.{}", frac.trim_end_matches('0'))
}

/// Formats Hz the way operators read it: `14.074.000`-style kHz grouping is
/// avoided; instead `14.074` MHz with up to 3 decimals, more only if needed.
pub fn format_display_mhz(hz: u64) -> String {
    let whole = hz / 1_000_000;
    let frac = hz % 1_000_000;
    let s = format!("{frac:06}");
    let trimmed = s.trim_end_matches('0');
    let decimals = trimmed.len().max(3);
    format!("{whole}.{}", &s[..decimals])
}

/// Parses what an operator types into a frequency field.
///
/// Accepts MHz with dot or German decimal comma ("14.074", "14,074", "144,3")
/// and kHz without decimals ("14074", "3573"). Bare integers are interpreted as
/// kHz or MHz depending on which one lands in an amateur band ("1296" → 23 cm,
/// "7074" → 40 m, "7" → 40 m).
pub fn parse_user_freq(input: &str) -> Option<u64> {
    let s: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let s = s
        .trim_end_matches(|c: char| c.is_ascii_alphabetic())
        .to_string();
    let lower = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let explicit_khz = lower.ends_with("khz") || lower.ends_with('k');
    let explicit_mhz = lower.ends_with("mhz") || lower.ends_with('m');

    let commas = s.matches(',').count();
    let dots = s.matches('.').count();
    let normalized = if commas == 1 && dots == 0 {
        s.replace(',', ".")
    } else if dots > 1 && commas == 0 {
        // "14.074.500" written with thousands separators in kHz → 14.074500 MHz
        let mut parts = s.split('.');
        let first = parts.next()?.to_string();
        let rest: String = parts.collect();
        format!("{first}.{rest}")
    } else {
        s.clone()
    };

    if explicit_khz {
        return parse_decimal(&normalized, 3);
    }
    if explicit_mhz || normalized.contains('.') {
        return parse_mhz(&normalized);
    }
    let as_khz = parse_decimal(&normalized, 3);
    let as_mhz = parse_decimal(&normalized, 6);
    match (as_khz, as_mhz) {
        (Some(k), _) if band::band_for_hz(k).is_some() => Some(k),
        (_, Some(m)) if band::band_for_hz(m).is_some() => Some(m),
        (Some(k), _) => Some(k),
        _ => as_mhz,
    }
}

/// Parses a non-negative decimal number and scales it by 10^`scale` into an integer.
fn parse_decimal(s: &str, scale: u32) -> Option<u64> {
    if s.is_empty() || s.starts_with('-') || s.starts_with('+') {
        return None;
    }
    let (int_part, frac_part) = match s.split_once('.') {
        Some((i, f)) => (i, f),
        None => (s, ""),
    };
    if !int_part.chars().all(|c| c.is_ascii_digit())
        || !frac_part.chars().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    if int_part.is_empty() && frac_part.is_empty() {
        return None;
    }
    let int: u64 = if int_part.is_empty() {
        0
    } else {
        int_part.parse().ok()?
    };
    let mut frac_digits: String = frac_part.chars().take(scale as usize).collect();
    while frac_digits.len() < scale as usize {
        frac_digits.push('0');
    }
    let frac: u64 = if frac_digits.is_empty() {
        0
    } else {
        frac_digits.parse().ok()?
    };
    int.checked_mul(10u64.pow(scale))?.checked_add(frac)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mhz_round_trip() {
        assert_eq!(parse_mhz("14.074"), Some(14_074_000));
        assert_eq!(parse_mhz(".1357"), Some(135_700));
        assert_eq!(parse_mhz("1296"), Some(1_296_000_000));
        assert_eq!(parse_mhz("7.0745678"), Some(7_074_567));
        assert_eq!(parse_mhz("abc"), None);
        assert_eq!(format_mhz(14_074_000), "14.074");
        assert_eq!(format_mhz(144_300_000), "144.3");
        assert_eq!(format_mhz(7_000_000), "7");
        assert_eq!(format_display_mhz(144_300_000), "144.300");
        assert_eq!(format_display_mhz(14_074_500), "14.0745");
    }

    #[test]
    fn operator_input() {
        assert_eq!(parse_user_freq("14,074"), Some(14_074_000));
        assert_eq!(parse_user_freq("14074"), Some(14_074_000));
        assert_eq!(parse_user_freq("3573"), Some(3_573_000));
        assert_eq!(parse_user_freq("1296"), Some(1_296_000_000));
        assert_eq!(parse_user_freq("7"), Some(7_000_000));
        assert_eq!(parse_user_freq("144,3"), Some(144_300_000));
        assert_eq!(parse_user_freq("14.074.500"), Some(14_074_500));
        assert_eq!(parse_user_freq("7074 kHz"), Some(7_074_000));
        assert_eq!(parse_user_freq("432.2 MHz"), Some(432_200_000));
        assert_eq!(parse_user_freq(""), None);
        assert_eq!(parse_user_freq("-5"), None);
    }
}
