//! Validation results ("issues") and the log-doctor checks for stored QSOs.
//!
//! Issues carry a stable [`IssueCode`]; the UI translates codes into the
//! user's language, `detail` only adds context (values, field names).

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::{band, qso::Qso};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Something was adjusted automatically (e.g. a mode spelling).
    Info,
    /// Probably wrong, but the QSO is kept as entered.
    Warning,
    /// The QSO cannot be stored or imported without a fix.
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueCode {
    MissingCall,
    InvalidCall,
    MissingDate,
    InvalidDate,
    InvalidTime,
    MissingMode,
    UnknownMode,
    ModeNormalized,
    ModeSuggested,
    MissingBand,
    UnknownBand,
    BandDerived,
    BandFreqMismatch,
    InvalidFreq,
    InvalidGrid,
    FutureTime,
    EndBeforeStart,
    InvalidNumber,
    UnknownDxcc,
    DeletedDxcc,
    ReportPrefilled,
    PossibleDuplicate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Issue {
    pub severity: Severity,
    pub code: IssueCode,
    /// ADIF field name the issue refers to, if any.
    pub field: Option<String>,
    pub detail: String,
}

impl Issue {
    pub fn new(
        severity: Severity,
        code: IssueCode,
        field: Option<&str>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code,
            field: field.map(str::to_string),
            detail: detail.into(),
        }
    }

    pub fn error(code: IssueCode, field: Option<&str>, detail: impl Into<String>) -> Self {
        Self::new(Severity::Error, code, field, detail)
    }

    pub fn warning(code: IssueCode, field: Option<&str>, detail: impl Into<String>) -> Self {
        Self::new(Severity::Warning, code, field, detail)
    }

    pub fn info(code: IssueCode, field: Option<&str>, detail: impl Into<String>) -> Self {
        Self::new(Severity::Info, code, field, detail)
    }
}

/// True if any issue is an error.
pub fn has_errors(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.severity == Severity::Error)
}

/// Log-doctor checks for a stored QSO: plausibility problems that do not block
/// storing but deserve a look (future time, band/frequency mismatch, …).
pub fn check(qso: &Qso, now: DateTime<Utc>) -> Vec<Issue> {
    let mut issues = Vec::new();
    if crate::callsign::parse(&qso.call).is_err() {
        issues.push(Issue::warning(
            IssueCode::InvalidCall,
            Some("CALL"),
            qso.call.clone(),
        ));
    }
    if qso.start > now + Duration::minutes(10) {
        issues.push(Issue::warning(
            IssueCode::FutureTime,
            Some("TIME_ON"),
            qso.start.to_rfc3339(),
        ));
    }
    if let Some(end) = qso.end {
        if end < qso.start {
            issues.push(Issue::warning(
                IssueCode::EndBeforeStart,
                Some("TIME_OFF"),
                end.to_rfc3339(),
            ));
        }
    }
    if let (Some(b), Some(hz)) = (&qso.band, qso.freq_hz) {
        if !band::hz_in_band(hz, b) {
            issues.push(Issue::warning(
                IssueCode::BandFreqMismatch,
                Some("FREQ"),
                format!("{} / {}", b, crate::freq::format_mhz(hz)),
            ));
        }
    }
    if qso.band.is_none() && qso.freq_hz.is_none() {
        issues.push(Issue::warning(IssueCode::MissingBand, Some("BAND"), ""));
    }
    for (field, value) in [
        ("GRIDSQUARE", &qso.gridsquare),
        ("MY_GRIDSQUARE", &qso.my_gridsquare),
    ] {
        if let Some(g) = value {
            if !rapport360_geo::is_valid_locator(g) {
                issues.push(Issue::warning(
                    IssueCode::InvalidGrid,
                    Some(field),
                    g.clone(),
                ));
            }
        }
    }
    if let Some(code) = qso.dxcc {
        match crate::adif_data::data().dxcc.get(&code) {
            None => issues.push(Issue::warning(
                IssueCode::UnknownDxcc,
                Some("DXCC"),
                code.to_string(),
            )),
            Some(d) if d.deleted => issues.push(Issue::info(
                IssueCode::DeletedDxcc,
                Some("DXCC"),
                format!("{code} {}", d.name),
            )),
            Some(_) => {}
        }
    }
    issues
}
