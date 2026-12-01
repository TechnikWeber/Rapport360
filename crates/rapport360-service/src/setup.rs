//! First start: suggest the station's locator.
//!
//! Sources, most precise first: the callbooks and POTA (if the operator is
//! listed there), the address in the BNetzA list (geocoded), a place or address
//! the user types (OpenStreetMap Nominatim) and, roughly, the location of the
//! internet connection (GeoJS). Every network request happens only on request.

use rapport360_geo::{LatLon, to_locator};
use rapport360_lookup::bnetza;
use serde::{Deserialize, Serialize};

use crate::{CmdError, CmdResult, Core};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocatorSuggestion {
    pub locator: String,
    /// `bnetza`, `qrz`, `ham_qth`, `pota`, `ip`, `search`
    pub source: String,
    pub label: String,
    /// Only roughly right (city level).
    pub approximate: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StationSuggestions {
    pub call: String,
    pub name: Option<String>,
    pub city: Option<String>,
    pub class: Option<String>,
    pub country: Option<String>,
    pub german: bool,
    /// The BNetzA list is available locally.
    pub bnetza_loaded: bool,
    pub locators: Vec<LocatorSuggestion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationGuess {
    pub lat: f64,
    pub lon: f64,
    pub locator: String,
    pub city: Option<String>,
    pub country: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    pub locator: String,
}

fn str_f64(v: Option<&serde_json::Value>) -> Option<f64> {
    match v? {
        serde_json::Value::String(s) => s.trim().parse().ok(),
        serde_json::Value::Number(n) => n.as_f64(),
        _ => None,
    }
}

/// Nominatim answer → places.
pub fn parse_nominatim(json: &str) -> Vec<Place> {
    let Ok(serde_json::Value::Array(items)) = serde_json::from_str::<serde_json::Value>(json)
    else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|it| {
            let lat = str_f64(it.get("lat"))?;
            let lon = str_f64(it.get("lon"))?;
            Some(Place {
                label: it.get("display_name")?.as_str()?.to_string(),
                lat,
                lon,
                locator: to_locator(LatLon::new(lat, lon), 6),
            })
        })
        .collect()
}

/// GeoJS answer → location.
pub fn parse_geojs(json: &str) -> Option<LocationGuess> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let lat = str_f64(v.get("latitude"))?;
    let lon = str_f64(v.get("longitude"))?;
    Some(LocationGuess {
        lat,
        lon,
        locator: to_locator(LatLon::new(lat, lon), 6),
        city: v.get("city").and_then(|c| c.as_str()).map(str::to_string),
        country: v
            .get("country")
            .and_then(|c| c.as_str())
            .map(str::to_string),
    })
}

impl Core {
    /// Roughly where this computer is, from its internet connection.
    pub async fn geolocate_ip(&self) -> CmdResult<LocationGuess> {
        let text = self
            .http
            .get("https://get.geojs.io/v1/ip/geo.json")
            .send()
            .await
            .map_err(|e| CmdError::msg(e.to_string()))?
            .text()
            .await
            .map_err(|e| CmdError::msg(e.to_string()))?;
        parse_geojs(&text).ok_or_else(|| CmdError::msg("location not available"))
    }

    /// Places for a typed place name or address (OpenStreetMap).
    pub async fn geocode(&self, query: &str) -> CmdResult<Vec<Place>> {
        let query = query.trim();
        if query.len() < 3 {
            return Ok(Vec::new());
        }
        let text = self
            .http
            .get("https://nominatim.openstreetmap.org/search")
            .query(&[
                ("q", query),
                ("format", "jsonv2"),
                ("limit", "5"),
                ("accept-language", "de,en"),
            ])
            .send()
            .await
            .map_err(|e| CmdError::msg(e.to_string()))?
            .text()
            .await
            .map_err(|e| CmdError::msg(e.to_string()))?;
        Ok(parse_nominatim(&text))
    }

    /// What we can suggest for the station of `call` (name, locator, …).
    pub async fn station_suggestions(&self, call: &str) -> CmdResult<StationSuggestions> {
        let call = rapport360_core::callsign::base_call(call);
        let mut out = StationSuggestions {
            german: bnetza::is_german(&call),
            call: call.clone(),
            ..Default::default()
        };
        let dir = self.lists_dir();
        if let Ok(bytes) = std::fs::read(bnetza::tsv_path(&dir)) {
            out.bnetza_loaded = true;
            let list = bnetza::parse_tsv(&bytes);
            if let Some(e) = list.get(&call) {
                out.name = Some(e.name.clone());
                out.city = e.city.clone();
                out.class = Some(e.class.clone());
                if let Some(address) = e.address.as_deref() {
                    // The first address is the station's; geocode "street, zip city".
                    let first = address.split(", ").take(2).collect::<Vec<_>>().join(", ");
                    if let Ok(places) = self.geocode(&first).await {
                        if let Some(p) = places.first() {
                            out.locators.push(LocatorSuggestion {
                                locator: p.locator.clone(),
                                source: "bnetza".into(),
                                label: first,
                                approximate: false,
                            });
                        }
                    }
                }
            }
        }
        // The first-start dialog waits for this: callbooks and POTA get a few seconds, not the
        // full lookup timeout.
        let Ok(r) = tokio::time::timeout(
            std::time::Duration::from_secs(4),
            self.engine().lookup(&call),
        )
        .await
        else {
            return Ok(out);
        };
        let p = &r.profile.data;
        out.country = p.country.clone();
        out.name = out.name.or_else(|| p.name.clone());
        out.city = out.city.or_else(|| p.qth.clone());
        if let Some(grid) = p
            .gridsquare
            .as_deref()
            .filter(|g| rapport360_geo::is_valid_locator(g))
        {
            let source = r
                .profile
                .field_sources
                .get("gridsquare")
                .map(|s| s.id().to_string())
                .unwrap_or_default();
            if !out
                .locators
                .iter()
                .any(|l| l.locator.eq_ignore_ascii_case(grid))
            {
                out.locators.push(LocatorSuggestion {
                    locator: grid.to_string(),
                    label: p.qth.clone().unwrap_or_default(),
                    approximate: grid.len() < 6,
                    source,
                });
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_geocoders() {
        let n = r#"[{"place_id":1,"lat":"48.137154","lon":"11.576124","display_name":"München, Bayern, Deutschland"}]"#;
        let places = parse_nominatim(n);
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].locator, "JN58sd");
        assert!(parse_nominatim("{}").is_empty());
        let g = r#"{"latitude":"52.52","longitude":"13.405","city":"Berlin","country":"Germany"}"#;
        let loc = parse_geojs(g).unwrap();
        assert_eq!(loc.locator, "JO62qm");
        assert_eq!(loc.city.as_deref(), Some("Berlin"));
        assert!(parse_geojs("{}").is_none());
    }
}
