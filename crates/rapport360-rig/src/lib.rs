//! Talking to the radio and to digital-mode programs.
//!
//! * [`rigctld`]: Hamlib's network daemon (hundreds of radios; Rapport360 can
//!   start it for you),
//! * [`flrig`]: W1HKJ's rig control program (XML-RPC),
//! * [`wsjtx`]: the UDP messages of WSJT-X, JTDX and MSHV (logged QSOs, status).
//!
//! [`poller`] keeps the current frequency and mode up to date and reconnects
//! by itself, so a radio that is switched on later simply appears.

pub mod flrig;
pub mod poller;
pub mod rigctld;
pub mod wsjtx;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What the radio reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RigState {
    pub connected: bool,
    pub freq_hz: Option<u64>,
    /// ADIF mode derived from the radio's mode (`None` for data modes: the
    /// digital program knows better, e.g. FT8).
    pub mode: Option<String>,
    pub submode: Option<String>,
    /// Mode as the radio calls it (USB, PKTUSB, DATA-U, …).
    pub radio_mode: Option<String>,
    pub transmitting: Option<bool>,
    pub name: Option<String>,
    pub error: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    #[default]
    None,
    Rigctld,
    Flrig,
}

/// Rig control settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RigSettings {
    pub backend: Backend,
    pub host: String,
    pub port: u16,
    /// Start `rigctld` with the values below instead of connecting to a running one.
    pub start_rigctld: bool,
    pub model: Option<u32>,
    pub device: Option<String>,
    pub baud: Option<u32>,
    pub poll_ms: u64,
}

impl Default for RigSettings {
    fn default() -> Self {
        Self {
            backend: Backend::None,
            host: "127.0.0.1".into(),
            port: 4532,
            start_rigctld: false,
            model: None,
            device: None,
            baud: None,
            poll_ms: 700,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RigError {
    #[error("connection: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Protocol(String),
    #[error("timeout")]
    Timeout,
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
}

/// Radio mode names (Hamlib and flrig spellings) → ADIF mode and submode.
/// Data modes return `None`: the digital program decides (FT8, RTTY, …).
pub fn radio_mode_to_adif(mode: &str) -> Option<(String, Option<String>)> {
    let m = mode.trim().to_ascii_uppercase();
    let pair = |mode: &str, sub: Option<&str>| Some((mode.to_string(), sub.map(str::to_string)));
    match m.as_str() {
        "USB" => pair("SSB", Some("USB")),
        "LSB" => pair("SSB", Some("LSB")),
        "CW" | "CWR" | "CW-U" | "CW-L" | "CW-R" => pair("CW", None),
        "AM" | "SAM" | "AMS" | "AM-N" => pair("AM", None),
        "FM" | "FMN" | "WFM" | "FM-N" | "NFM" => pair("FM", None),
        "RTTY" | "RTTYR" | "RTTY-R" | "FSK" | "FSK-R" => pair("RTTY", None),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes() {
        assert_eq!(
            radio_mode_to_adif("usb"),
            Some(("SSB".into(), Some("USB".into())))
        );
        assert_eq!(radio_mode_to_adif("CWR"), Some(("CW".into(), None)));
        assert_eq!(radio_mode_to_adif("FMN"), Some(("FM".into(), None)));
        assert_eq!(radio_mode_to_adif("PKTUSB"), None);
        assert_eq!(radio_mode_to_adif("DATA-U"), None);
    }
}
