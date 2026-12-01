//! Amateur radio bands as defined by ADIF.

use crate::adif_data::{BandDef, data};

/// The band a frequency belongs to, if any (edges inclusive).
pub fn band_for_hz(hz: u64) -> Option<&'static BandDef> {
    data()
        .bands
        .iter()
        .find(|b| hz >= b.lower_hz && hz <= b.upper_hz)
}

/// Looks up a band by name, case-insensitive ("40M", "40m", "70CM").
pub fn band_by_name(name: &str) -> Option<&'static BandDef> {
    let name = name.trim();
    data()
        .bands
        .iter()
        .find(|b| b.name.eq_ignore_ascii_case(name))
}

/// Canonical spelling of a band name ("40M" → "40m"), `None` if unknown.
pub fn canonical_band(name: &str) -> Option<&'static str> {
    band_by_name(name).map(|b| b.name.as_str())
}

/// True if `hz` lies inside the named band.
pub fn hz_in_band(hz: u64, band: &str) -> bool {
    band_by_name(band).is_some_and(|b| hz >= b.lower_hz && hz <= b.upper_hz)
}

/// Bands typically offered for quick selection in the logging form, HF first.
pub const QUICK_BANDS: &[&str] = &[
    "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "4m", "2m",
    "70cm", "23cm",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_bands() {
        assert_eq!(band_for_hz(14_074_000).unwrap().name, "20m");
        assert_eq!(band_for_hz(1_840_000).unwrap().name, "160m");
        assert_eq!(band_for_hz(144_300_000).unwrap().name, "2m");
        assert_eq!(band_for_hz(432_200_000).unwrap().name, "70cm");
        assert!(band_for_hz(100_000_000).is_none());
        assert_eq!(canonical_band("40M"), Some("40m"));
        assert_eq!(canonical_band("70CM"), Some("70cm"));
        assert!(hz_in_band(7_074_000, "40M"));
        assert!(!hz_in_band(7_074_000, "20m"));
        for b in QUICK_BANDS {
            assert!(band_by_name(b).is_some(), "{b}");
        }
    }
}
