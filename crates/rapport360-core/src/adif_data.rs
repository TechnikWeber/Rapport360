//! Reference tables from the ADIF specification (bands, modes, fields, DXCC
//! entity codes, …), embedded at compile time from `data/adif-3.1.8.json`.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

use crate::freq::parse_mhz;

#[derive(Debug, Clone)]
pub struct BandDef {
    /// Canonical ADIF name, lower case as in the specification ("40m", "70cm").
    pub name: String,
    pub lower_hz: u64,
    pub upper_hz: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModeDef {
    pub name: String,
    pub submodes: Vec<String>,
    #[serde(default)]
    pub import_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct FieldDef {
    pub name: String,
    pub data_type: String,
    pub enumeration: String,
    #[serde(default)]
    pub import_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DxccDef {
    pub code: u16,
    pub name: String,
    pub deleted: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CodeDescription {
    #[serde(alias = "id")]
    pub code: String,
    pub description: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StateDef {
    pub code: String,
    pub name: String,
}

#[derive(Debug)]
pub struct AdifData {
    pub adif_version: String,
    pub bands: Vec<BandDef>,
    pub modes: Vec<ModeDef>,
    /// Submode name (upper case) → mode name.
    pub submode_to_mode: HashMap<String, String>,
    pub fields: HashMap<String, FieldDef>,
    pub dxcc: HashMap<u16, DxccDef>,
    pub propagation_modes: Vec<CodeDescription>,
    pub contest_ids: Vec<CodeDescription>,
    /// German federal states (ADIF primary subdivision of DXCC 230).
    pub de_states: Vec<StateDef>,
}

#[derive(Deserialize)]
struct RawBand {
    name: String,
    lower_mhz: String,
    upper_mhz: String,
}

#[derive(Deserialize)]
struct RawSubmode {
    name: String,
    mode: String,
}

#[derive(Deserialize)]
struct Raw {
    adif_version: String,
    bands: Vec<RawBand>,
    modes: Vec<ModeDef>,
    submodes: Vec<RawSubmode>,
    fields: Vec<FieldDef>,
    dxcc: Vec<DxccDef>,
    propagation_modes: Vec<CodeDescription>,
    contest_ids: Vec<CodeDescription>,
    de_states: Vec<StateDef>,
}

static DATA: LazyLock<AdifData> = LazyLock::new(|| {
    let raw: Raw = serde_json::from_str(include_str!("../data/adif-3.1.8.json"))
        .expect("embedded ADIF reference data is valid JSON");
    AdifData {
        adif_version: raw.adif_version,
        bands: raw
            .bands
            .into_iter()
            .map(|b| BandDef {
                lower_hz: parse_mhz(&b.lower_mhz).expect("valid band edge"),
                upper_hz: parse_mhz(&b.upper_mhz).expect("valid band edge"),
                name: b.name,
            })
            .collect(),
        modes: raw.modes,
        submode_to_mode: raw
            .submodes
            .into_iter()
            .map(|s| (s.name.to_ascii_uppercase(), s.mode))
            .collect(),
        fields: raw
            .fields
            .into_iter()
            .map(|f| (f.name.clone(), f))
            .collect(),
        dxcc: raw.dxcc.into_iter().map(|d| (d.code, d)).collect(),
        propagation_modes: raw.propagation_modes,
        contest_ids: raw.contest_ids,
        de_states: raw.de_states,
    }
});

/// The embedded ADIF reference data.
pub fn data() -> &'static AdifData {
    &DATA
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_data_loads() {
        let d = data();
        assert_eq!(d.adif_version, "3.1.8");
        assert!(d.bands.len() >= 30);
        assert!(d.modes.iter().any(|m| m.name == "FT8"));
        assert_eq!(
            d.submode_to_mode.get("FT4").map(String::as_str),
            Some("MFSK")
        );
        assert_eq!(
            d.submode_to_mode.get("USB").map(String::as_str),
            Some("SSB")
        );
        assert!(d.fields.contains_key("DARC_DOK"));
        assert!(d.fields.contains_key("DCL_QSL_RCVD"));
        assert_eq!(d.dxcc[&230].name, "FEDERAL REPUBLIC OF GERMANY");
        assert!(d.dxcc[&81].deleted);
        assert_eq!(d.de_states.len(), 16);
    }
}
