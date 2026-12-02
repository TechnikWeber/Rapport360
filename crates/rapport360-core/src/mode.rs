//! Modes, submodes, mode categories and prefilled signal reports.

use serde::{Deserialize, Serialize};

use crate::adif_data::data;

/// Broad mode category, used for prefilled reports, statistics and award slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeCategory {
    Phone,
    Cw,
    Digital,
    Image,
}

/// A normalised mode/submode pair as ADIF expects it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NormalizedMode {
    pub mode: String,
    pub submode: Option<String>,
    /// True if the input was not ADIF-conformant and had to be rewritten.
    pub changed: bool,
}

/// True if `mode` is an ADIF mode (case-insensitive).
pub fn is_known_mode(mode: &str) -> bool {
    data()
        .modes
        .iter()
        .any(|m| m.name.eq_ignore_ascii_case(mode))
}

/// The ADIF mode a submode belongs to ("FT4" → "MFSK", "USB" → "SSB").
pub fn mode_for_submode(submode: &str) -> Option<&'static str> {
    data()
        .submode_to_mode
        .get(&submode.trim().to_ascii_uppercase())
        .map(String::as_str)
}

/// Turns what operators and other programs commonly write into ADIF mode/submode.
///
/// `USB` → `SSB`/`USB`, `FT4` → `MFSK`/`FT4`, `DMR` → `DIGITALVOICE`/`DMR`,
/// `PSK31` → `PSK`/`PSK31`. Valid pairs are returned unchanged (upper-cased).
pub fn normalize(mode: &str, submode: Option<&str>) -> Option<NormalizedMode> {
    let mode_uc = mode.trim().to_ascii_uppercase();
    let sub_uc = submode
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());

    if mode_uc.is_empty() {
        let sub = sub_uc?;
        let parent = mode_for_submode(&sub)?;
        return Some(NormalizedMode {
            mode: parent.to_string(),
            submode: Some(sub),
            changed: true,
        });
    }
    let current_mode = data()
        .modes
        .iter()
        .any(|m| m.name == mode_uc && !m.import_only);
    if !current_mode {
        // Deprecated (import-only) modes like PSK31, JT65A or C4FM are submodes today.
        if let Some(parent) = mode_for_submode(&mode_uc) {
            return Some(NormalizedMode {
                mode: parent.to_string(),
                submode: Some(mode_uc),
                changed: true,
            });
        }
    }
    if is_known_mode(&mode_uc) {
        // Keep a submode only if it belongs to this mode.
        let result_sub = sub_uc.filter(|s| mode_for_submode(s) == Some(mode_uc.as_str()));
        let original_sub = submode.map(str::trim).filter(|s| !s.is_empty());
        return Some(NormalizedMode {
            changed: mode.trim() != mode_uc || original_sub != result_sub.as_deref(),
            mode: mode_uc,
            submode: result_sub,
        });
    }
    // The "mode" is really a submode (very common: USB, LSB, FT4, PSK31, DMR, JS8, Q65).
    if let Some(parent) = mode_for_submode(&mode_uc) {
        return Some(NormalizedMode {
            mode: parent.to_string(),
            submode: Some(mode_uc),
            changed: true,
        });
    }
    // Frequent non-ADIF spellings.
    let alias = match mode_uc.as_str() {
        "PHONE" | "SSB/USB" => Some(("SSB", None)),
        "FT-8" => Some(("FT8", None)),
        "FT-4" => Some(("MFSK", Some("FT4"))),
        "D-STAR" | "DSTAR" => Some(("DIGITALVOICE", Some("DSTAR"))),
        "YSF" | "FUSION" | "SYSTEM FUSION" => Some(("DIGITALVOICE", Some("C4FM"))),
        "BPSK31" | "PSK-31" => Some(("PSK", Some("PSK31"))),
        "WSPR2" => Some(("WSPR", None)),
        _ => None,
    };
    alias.map(|(m, s)| NormalizedMode {
        mode: m.to_string(),
        submode: s.map(str::to_string),
        changed: true,
    })
}

/// Modes whose reports are signal-to-noise ratios in dB (WSJT family).
fn is_snr_mode(mode: &str, submode: Option<&str>) -> bool {
    const SNR_MODES: &[&str] = &[
        "FT8", "JT65", "JT9", "JT4", "JT44", "MSK144", "ISCAT", "QRA64", "WSPR", "Q65", "FST4",
    ];
    const SNR_SUBMODES: &[&str] = &["FT4", "FT2", "JS8", "Q65", "FST4", "FST4W", "JTMS"];
    SNR_MODES.iter().any(|m| m.eq_ignore_ascii_case(mode))
        || submode.is_some_and(|s| SNR_SUBMODES.iter().any(|m| m.eq_ignore_ascii_case(s)))
}

/// Category of a mode, `Digital` for anything unknown.
pub fn category(mode: &str, _submode: Option<&str>) -> ModeCategory {
    match mode.trim().to_ascii_uppercase().as_str() {
        "SSB" | "AM" | "FM" | "DIGITALVOICE" => ModeCategory::Phone,
        "CW" => ModeCategory::Cw,
        "SSTV" | "ATV" | "FAX" => ModeCategory::Image,
        _ => ModeCategory::Digital,
    }
}

/// The report to prefill for a mode: `59` for phone, `599` for CW and keyboard
/// digital modes, `-10` dB for the WSJT family, `595` for SSTV/image modes.
pub fn default_report(mode: &str, submode: Option<&str>) -> &'static str {
    if is_snr_mode(mode, submode) {
        return "-10";
    }
    match category(mode, submode) {
        ModeCategory::Phone => "59",
        ModeCategory::Cw | ModeCategory::Digital => "599",
        ModeCategory::Image => "595",
    }
}

/// Modes offered for quick selection in the logging form.
pub const QUICK_MODES: &[(&str, Option<&str>)] = &[
    ("SSB", None),
    ("CW", None),
    ("FT8", None),
    ("MFSK", Some("FT4")),
    ("FM", None),
    ("RTTY", None),
    ("AM", None),
    ("DIGITALVOICE", Some("DMR")),
    ("SSTV", None),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn n(mode: &str, sub: Option<&str>) -> (String, Option<String>) {
        let r = normalize(mode, sub).unwrap();
        (r.mode, r.submode)
    }

    #[test]
    fn normalizes_common_spellings() {
        assert_eq!(n("USB", None), ("SSB".into(), Some("USB".into())));
        assert_eq!(n("ft4", None), ("MFSK".into(), Some("FT4".into())));
        assert_eq!(n("PSK31", None), ("PSK".into(), Some("PSK31".into())));
        assert_eq!(n("DMR", None), ("DIGITALVOICE".into(), Some("DMR".into())));
        assert_eq!(n("", Some("JS8")), ("MFSK".into(), Some("JS8".into())));
        assert_eq!(n("ssb", Some("lsb")), ("SSB".into(), Some("LSB".into())));
        assert_eq!(n("SSB", Some("FT4")), ("SSB".into(), None));
        assert_eq!(n("FT-8", None), ("FT8".into(), None));
        assert!(normalize("SUPERMODE", None).is_none());
        assert!(!normalize("CW", None).unwrap().changed);
        assert!(normalize("usb", None).unwrap().changed);
    }

    #[test]
    fn prefilled_reports() {
        assert_eq!(default_report("SSB", Some("USB")), "59");
        assert_eq!(default_report("FM", None), "59");
        assert_eq!(default_report("DIGITALVOICE", Some("DMR")), "59");
        assert_eq!(default_report("CW", None), "599");
        assert_eq!(default_report("RTTY", None), "599");
        assert_eq!(default_report("FT8", None), "-10");
        assert_eq!(default_report("MFSK", Some("FT4")), "-10");
        assert_eq!(default_report("MFSK", Some("MFSK16")), "599");
        assert_eq!(default_report("SSTV", None), "595");
    }

    #[test]
    fn quick_modes_are_valid() {
        for (m, s) in QUICK_MODES {
            assert!(is_known_mode(m), "{m}");
            if let Some(s) = s {
                assert_eq!(mode_for_submode(s), Some(*m));
            }
        }
    }
}

#[cfg(test)]
mod newer_modes {
    use super::*;

    #[test]
    fn adif_3_1_x_modes_are_known() {
        for (m, s) in [
            ("MFSK", "FT2"),
            ("MFSK", "FST4"),
            ("MFSK", "JTTY"),
            ("DYNAMIC", "VARA HF"),
            ("DYNAMIC", "VARA FM 1200"),
            ("DYNAMIC", "FREEDATA"),
            ("FSK", "SCAMP_FAST"),
            ("DIGITALVOICE", "M17"),
            ("DIGITALVOICE", "FREEDV"),
        ] {
            let n = normalize(m, Some(s)).unwrap_or_else(|| panic!("{m}/{s} unknown"));
            assert_eq!((n.mode.as_str(), n.submode.as_deref()), (m, Some(s)));
        }
    }
}
