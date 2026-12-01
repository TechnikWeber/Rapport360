//! Simplified IARU Region 1 band plan, used to *suggest* a mode when the
//! operator (or the rig) sets a frequency. Suggestions never overwrite a mode
//! the operator chose; they only prefill an empty form or follow a band change.
//!
//! The license-class and band-plan guard (planned) will use a complete,
//! data-driven plan; this table covers the common segments only.

use serde::{Deserialize, Serialize};

/// A suggested mode for a frequency, with the reason shown in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeSuggestion {
    pub mode: &'static str,
    pub submode: Option<&'static str>,
    pub reason: SuggestionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuggestionReason {
    /// Within 3 kHz above a well-known digital dial frequency (FT8, FT4, JS8, WSPR).
    DigitalDialFrequency,
    /// Inside the CW segment of the band plan.
    CwSegment,
    /// Inside a phone segment; sideband by convention (LSB below 10 MHz except 60 m).
    PhoneSegment,
    /// Inside an FM channel range (10 m, 2 m, 70 cm).
    FmSegment,
}

/// (dial kHz, mode, submode)
const DIGITAL_DIALS: &[(u64, &str, Option<&str>)] = &[
    (1840, "FT8", None),
    (3573, "FT8", None),
    (5357, "FT8", None),
    (7074, "FT8", None),
    (10136, "FT8", None),
    (14074, "FT8", None),
    (18100, "FT8", None),
    (21074, "FT8", None),
    (24915, "FT8", None),
    (28074, "FT8", None),
    (50313, "FT8", None),
    (144174, "FT8", None),
    (432174, "FT8", None),
    (3575, "MFSK", Some("FT4")),
    (7047, "MFSK", Some("FT4")),
    (10140, "MFSK", Some("FT4")),
    (14080, "MFSK", Some("FT4")),
    (18104, "MFSK", Some("FT4")),
    (21140, "MFSK", Some("FT4")),
    (24919, "MFSK", Some("FT4")),
    (28180, "MFSK", Some("FT4")),
    (50318, "MFSK", Some("FT4")),
    (144170, "MFSK", Some("FT4")),
    (3578, "MFSK", Some("JS8")),
    (7078, "MFSK", Some("JS8")),
    (14078, "MFSK", Some("JS8")),
    (21078, "MFSK", Some("JS8")),
    (28078, "MFSK", Some("JS8")),
    (474, "WSPR", None),
    (1836, "WSPR", None),
    (3568, "WSPR", None),
    (7038, "WSPR", None),
    (10138, "WSPR", None),
    (14095, "WSPR", None),
    (18104, "WSPR", None),
    (21094, "WSPR", None),
    (24924, "WSPR", None),
    (28124, "WSPR", None),
];

/// CW segments in kHz (IARU Region 1).
const CW: &[(u64, u64)] = &[
    (1810, 1838),
    (3500, 3570),
    (7000, 7040),
    (10100, 10130),
    (14000, 14070),
    (18068, 18095),
    (21000, 21070),
    (24890, 24915),
    (28000, 28070),
    (50000, 50100),
    (144000, 144150),
    (432000, 432100),
];

/// Phone segments in kHz (IARU Region 1, simplified).
const PHONE: &[(u64, u64)] = &[
    (1843, 2000),
    (3600, 3800),
    (5354, 5366),
    (7060, 7200),
    (14112, 14350),
    (18111, 18168),
    (21151, 21450),
    (24931, 24990),
    (28225, 29200),
    (50100, 50500),
    (144150, 144400),
    (432100, 432400),
];

/// FM ranges in kHz (simplex and repeaters; IARU Region 1, simplified).
const FM: &[(u64, u64)] = &[
    (29520, 29700),
    (51410, 51590),
    (144990, 145194),
    (145194, 145594),
    (145594, 145794),
    (433000, 434600),
    (438650, 439425),
];

/// Suggests a mode for a frequency in Hz, or `None` if the plan has no opinion.
pub fn suggest_mode(hz: u64) -> Option<ModeSuggestion> {
    // Digital dial frequencies: audio passband up to 3 kHz above the dial.
    for &(dial_khz, mode, submode) in DIGITAL_DIALS {
        let dial = dial_khz * 1000;
        if hz >= dial && hz <= dial + 3000 {
            return Some(ModeSuggestion {
                mode,
                submode,
                reason: SuggestionReason::DigitalDialFrequency,
            });
        }
    }
    let khz_in = |ranges: &[(u64, u64)]| {
        ranges
            .iter()
            .any(|&(lo, hi)| hz >= lo * 1000 && hz <= hi * 1000)
    };
    if khz_in(CW) {
        return Some(ModeSuggestion {
            mode: "CW",
            submode: None,
            reason: SuggestionReason::CwSegment,
        });
    }
    if khz_in(FM) {
        return Some(ModeSuggestion {
            mode: "FM",
            submode: None,
            reason: SuggestionReason::FmSegment,
        });
    }
    if khz_in(PHONE) {
        return Some(ModeSuggestion {
            mode: "SSB",
            submode: Some(sideband(hz)),
            reason: SuggestionReason::PhoneSegment,
        });
    }
    None
}

/// Conventional sideband: LSB below 10 MHz, except 60 m which uses USB.
pub fn sideband(hz: u64) -> &'static str {
    let is_60m = (5_060_000..=5_450_000).contains(&hz);
    if hz < 10_000_000 && !is_60m {
        "LSB"
    } else {
        "USB"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(hz: u64) -> Option<(&'static str, Option<&'static str>)> {
        suggest_mode(hz).map(|s| (s.mode, s.submode))
    }

    #[test]
    fn suggestions() {
        assert_eq!(m(14_074_000), Some(("FT8", None)));
        assert_eq!(m(14_075_500), Some(("FT8", None)));
        assert_eq!(m(7_047_500), Some(("MFSK", Some("FT4"))));
        assert_eq!(m(14_025_000), Some(("CW", None)));
        assert_eq!(m(3_700_000), Some(("SSB", Some("LSB"))));
        assert_eq!(m(5_360_000), Some(("FT8", None)));
        assert_eq!(m(5_363_000), Some(("SSB", Some("USB"))));
        assert_eq!(m(14_250_000), Some(("SSB", Some("USB"))));
        assert_eq!(m(145_500_000), Some(("FM", None)));
        assert_eq!(m(144_300_000), Some(("SSB", Some("USB"))));
        assert_eq!(m(144_050_000), Some(("CW", None)));
        assert_eq!(m(100_000_000), None);
    }
}
