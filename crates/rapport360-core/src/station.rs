//! Station profiles: who and where you are operating from (home, portable, club station…).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::qso::Qso;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationProfile {
    pub id: Uuid,
    /// Display name, e.g. "Home", "Portable DLFF-0123", "Club station DL0XYZ".
    pub name: String,
    pub station_callsign: String,
    /// Operator, if different from the station callsign (club stations, training).
    #[serde(default)]
    pub operator: Option<String>,
    #[serde(default)]
    pub my_gridsquare: Option<String>,
    #[serde(default)]
    pub my_dok: Option<String>,
    #[serde(default)]
    pub my_city: Option<String>,
    #[serde(default)]
    pub my_pota_ref: Option<String>,
    #[serde(default)]
    pub my_sota_ref: Option<String>,
    #[serde(default)]
    pub my_wwff_ref: Option<String>,
    #[serde(default)]
    pub tx_pwr: Option<String>,
    #[serde(default)]
    pub rig: Option<String>,
    #[serde(default)]
    pub antenna: Option<String>,
    /// Shortwave listener: no own callsign; QSOs are logged as SWL reports.
    #[serde(default)]
    pub swl: bool,
    /// Licence class `A`, `E` or `N`, for the warnings about bands and power.
    #[serde(default)]
    pub licence_class: Option<String>,
    /// `home`, `portable`, `club` or `training`; club and training ask for the operator.
    #[serde(default)]
    pub kind: Option<String>,
}

impl StationProfile {
    pub fn new(name: impl Into<String>, station_callsign: impl Into<String>) -> Self {
        Self {
            id: Uuid::now_v7(),
            name: name.into(),
            station_callsign: crate::callsign::normalize(&station_callsign.into()),
            operator: None,
            my_gridsquare: None,
            my_dok: None,
            my_city: None,
            my_pota_ref: None,
            my_sota_ref: None,
            my_wwff_ref: None,
            tx_pwr: None,
            rig: None,
            antenna: None,
            swl: false,
            licence_class: None,
            kind: None,
        }
    }

    /// Fills the station fields of a QSO that are still empty.
    pub fn apply_to(&self, qso: &mut Qso) {
        fn fill(target: &mut Option<String>, value: &Option<String>) {
            if target.as_deref().is_none_or(str::is_empty) {
                target.clone_from(value);
            }
        }
        if qso.station_callsign.is_none() {
            qso.station_callsign = Some(self.station_callsign.clone());
        }
        fill(&mut qso.operator, &self.operator);
        fill(&mut qso.my_gridsquare, &self.my_gridsquare);
        fill(&mut qso.my_dok, &self.my_dok);
        fill(&mut qso.my_pota_ref, &self.my_pota_ref);
        fill(&mut qso.my_sota_ref, &self.my_sota_ref);
        fill(&mut qso.my_wwff_ref, &self.my_wwff_ref);
        fill(&mut qso.tx_pwr, &self.tx_pwr);
        if self.swl {
            qso.extra.insert("SWL".into(), "Y".into());
        }
        qso.station_profile_id = Some(self.id);
    }
}
