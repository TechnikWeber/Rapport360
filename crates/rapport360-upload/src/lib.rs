//! Uploads to the QSL and log services.
//!
//! Every service gets a batch of QSOs and answers per QSO with one of three
//! outcomes: sent (also when the service already had it), retry later
//! (network, server trouble) or rejected (bad data). Problems that affect the
//! whole account (wrong password, missing key) are reported as a [`BatchError`]
//! so the caller can stop instead of hammering the service.

pub mod clublog;
pub mod dcl;
pub mod eqsl;
pub mod lotw;
pub mod qrz;

use std::path::PathBuf;

use rapport360_adif::{Charset, Record, WriteOptions};
use rapport360_core::Qso;
use rapport360_lookup::Credentials;
use serde::{Deserialize, Serialize};

pub const USER_AGENT: &str = concat!(
    "Rapport360/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/TechnikWeber/rapport360)"
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Lotw,
    Eqsl,
    Qrz,
    Clublog,
    Dcl,
}

impl Service {
    pub const ALL: [Service; 5] = [
        Service::Lotw,
        Service::Eqsl,
        Service::Qrz,
        Service::Clublog,
        Service::Dcl,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Service::Lotw => "lotw",
            Service::Eqsl => "eqsl",
            Service::Qrz => "qrz",
            Service::Clublog => "clublog",
            Service::Dcl => "dcl",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Key under which the account is kept in the credential store.
    pub fn credential_key(self) -> &'static str {
        match self {
            Service::Lotw => "lotw",
            Service::Eqsl => "eqsl",
            Service::Qrz => "qrz_logbook",
            Service::Clublog => "clublog",
            Service::Dcl => "dcl",
        }
    }

    /// ADIF status and date fields set when the service accepted a QSO.
    pub fn sent_fields(self) -> (&'static str, &'static str) {
        match self {
            Service::Lotw => ("LOTW_QSL_SENT", "LOTW_QSLSDATE"),
            Service::Eqsl => ("EQSL_QSL_SENT", "EQSL_QSLSDATE"),
            Service::Qrz => ("QRZCOM_QSO_UPLOAD_STATUS", "QRZCOM_QSO_UPLOAD_DATE"),
            Service::Clublog => ("CLUBLOG_QSO_UPLOAD_STATUS", "CLUBLOG_QSO_UPLOAD_DATE"),
            Service::Dcl => ("DCL_QSL_SENT", "DCL_QSLSDATE"),
        }
    }

    /// How many QSOs one upload run handles.
    pub fn batch_size(self) -> usize {
        match self {
            Service::Lotw | Service::Dcl => 500,
            Service::Clublog => 200,
            Service::Eqsl | Service::Qrz => 50,
        }
    }
}

/// Non-secret settings of one service.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceSettings {
    pub enabled: bool,
    /// Queue every new QSO automatically.
    pub auto: bool,
    /// LoTW: path to `tqsl` if not found automatically.
    pub tqsl_path: Option<String>,
    /// LoTW: TQSL station location to sign with.
    pub station_location: Option<String>,
    /// eQSL: QTH nickname, if the account has several.
    pub qth_nickname: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UploadSettings {
    pub lotw: ServiceSettings,
    pub eqsl: ServiceSettings,
    pub qrz: ServiceSettings,
    pub clublog: ServiceSettings,
    pub dcl: ServiceSettings,
}

impl UploadSettings {
    pub fn get(&self, s: Service) -> &ServiceSettings {
        match s {
            Service::Lotw => &self.lotw,
            Service::Eqsl => &self.eqsl,
            Service::Qrz => &self.qrz,
            Service::Clublog => &self.clublog,
            Service::Dcl => &self.dcl,
        }
    }

    pub fn get_mut(&mut self, s: Service) -> &mut ServiceSettings {
        match s {
            Service::Lotw => &mut self.lotw,
            Service::Eqsl => &mut self.eqsl,
            Service::Qrz => &mut self.qrz,
            Service::Clublog => &mut self.clublog,
            Service::Dcl => &mut self.dcl,
        }
    }
}

/// Result for one QSO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum ItemResult {
    /// Accepted. `note` says e.g. that the service already had the QSO.
    Sent(Option<String>),
    /// Try again later (service unreachable, overloaded, timeout).
    Retry(String),
    /// The service refuses this QSO; it needs a correction.
    Rejected(String),
}

/// A problem with the whole account or setup.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize, Deserialize)]
pub enum BatchError {
    /// Wrong or missing login, key or certificate: needs the user.
    #[error("{0}")]
    Account(String),
    /// The service is not reachable right now: retry everything later.
    #[error("{0}")]
    Unavailable(String),
}

/// Everything an upload needs.
pub struct Ctx<'a> {
    pub http: &'a reqwest::Client,
    pub credentials: Option<Credentials>,
    pub settings: &'a ServiceSettings,
    /// Directory for temporary files (TQSL needs a file).
    pub temp_dir: PathBuf,
}

/// Uploads a batch to a service. Returns one result per QSO (same order).
pub async fn upload(
    service: Service,
    ctx: &Ctx<'_>,
    qsos: &[Qso],
) -> Result<Vec<ItemResult>, BatchError> {
    if qsos.is_empty() {
        return Ok(Vec::new());
    }
    match service {
        Service::Lotw => lotw::upload(ctx, qsos).await,
        Service::Eqsl => eqsl::upload(ctx, qsos).await,
        Service::Qrz => qrz::upload(ctx, qsos).await,
        Service::Clublog => clublog::upload(ctx, qsos).await,
        Service::Dcl => dcl::upload(ctx, qsos).await,
    }
}

/// HTTP client suitable for the services.
pub fn http_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(60))
        .build()
}

/// ADIF with only the fields services need, ASCII-safe.
pub(crate) fn adif_records(qsos: &[Qso], extra: impl Fn(&Qso, &mut Record)) -> Vec<Record> {
    qsos.iter()
        .map(|q| {
            let mut rec = q.to_adif();
            // Never send our internal id or other programs' private fields.
            rec.fields.retain(|f| !f.name.starts_with("APP_"));
            extra(q, &mut rec);
            rec
        })
        .collect()
}

pub(crate) fn adif_text(records: &[Record]) -> String {
    rapport360_adif::write_adi(
        records,
        &WriteOptions {
            charset: Charset::AsciiTransliterate,
            ..Default::default()
        },
    )
}

/// Error for transport problems: timeouts and connection errors are temporary.
pub(crate) fn transport_error(e: reqwest::Error) -> BatchError {
    BatchError::Unavailable(if e.is_timeout() {
        "timeout".into()
    } else if e.is_connect() {
        "no connection".into()
    } else {
        e.to_string()
    })
}

/// Maps an HTTP status that is not a success: 5xx and 429 are temporary.
pub(crate) fn status_error(status: reqwest::StatusCode, body: &str) -> BatchError {
    let snippet: String = body.chars().take(200).collect();
    if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        BatchError::Unavailable(format!("HTTP {status}"))
    } else if status == reqwest::StatusCode::UNAUTHORIZED
        || status == reqwest::StatusCode::FORBIDDEN
    {
        BatchError::Account(format!("HTTP {status}: {snippet}"))
    } else {
        BatchError::Unavailable(format!("HTTP {status}: {snippet}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_ids_round_trip() {
        for s in Service::ALL {
            assert_eq!(Service::from_id(s.id()), Some(s));
        }
        assert_eq!(Service::Qrz.credential_key(), "qrz_logbook");
        assert_eq!(Service::Dcl.sent_fields().0, "DCL_QSL_SENT");
    }

    #[test]
    fn records_omit_private_fields() {
        let (q, _) = rapport360_core::QsoDraft {
            call: "DL1ABC".into(),
            band: Some("40m".into()),
            mode: Some("SSB".into()),
            ..Default::default()
        }
        .into_qso(None, chrono::Utc::now())
        .unwrap();
        let recs = adif_records(&[q], |_, r| r.set("EXTRA", "1"));
        assert!(recs[0].get("APP_RAPPORT360_QSO_ID").is_none());
        assert_eq!(recs[0].get("EXTRA"), Some("1"));
        let text = adif_text(&recs);
        assert!(text.contains("<CALL:6>DL1ABC"));
    }
}
