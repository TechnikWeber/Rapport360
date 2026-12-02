//! The QSO record, conversion from/to ADIF and building a QSO from the logging form.

use std::collections::BTreeMap;

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, Timelike, Utc};
use rapport360_adif::Record;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    band, bandplan, callsign, freq, mode,
    station::StationProfile,
    validate::{Issue, IssueCode, has_errors},
};

/// App-defined ADIF field that carries the internal id, so re-importing an
/// exported file recognises the same QSOs.
pub const APP_ID_FIELD: &str = "APP_RAPPORT360_QSO_ID";

/// One contact. Commonly used ADIF fields are typed; every other field is kept
/// verbatim in [`Qso::extra`], so nothing is lost between import and export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Qso {
    pub id: Uuid,
    pub call: String,
    pub start: DateTime<Utc>,
    #[serde(default)]
    pub end: Option<DateTime<Utc>>,
    #[serde(default)]
    pub band: Option<String>,
    #[serde(default)]
    pub freq_hz: Option<u64>,
    #[serde(default)]
    pub band_rx: Option<String>,
    #[serde(default)]
    pub freq_rx_hz: Option<u64>,
    pub mode: String,
    #[serde(default)]
    pub submode: Option<String>,
    #[serde(default)]
    pub rst_sent: Option<String>,
    #[serde(default)]
    pub rst_rcvd: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub qth: Option<String>,
    #[serde(default)]
    pub gridsquare: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub dxcc: Option<u16>,
    #[serde(default)]
    pub cq_zone: Option<u8>,
    #[serde(default)]
    pub itu_zone: Option<u8>,
    #[serde(default)]
    pub continent: Option<String>,
    #[serde(default)]
    pub dok: Option<String>,
    #[serde(default)]
    pub iota: Option<String>,
    #[serde(default)]
    pub pota_ref: Option<String>,
    #[serde(default)]
    pub sota_ref: Option<String>,
    #[serde(default)]
    pub wwff_ref: Option<String>,
    #[serde(default)]
    pub prop_mode: Option<String>,
    #[serde(default)]
    pub sat_name: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub station_callsign: Option<String>,
    #[serde(default)]
    pub operator: Option<String>,
    #[serde(default)]
    pub my_gridsquare: Option<String>,
    #[serde(default)]
    pub my_dok: Option<String>,
    #[serde(default)]
    pub my_pota_ref: Option<String>,
    #[serde(default)]
    pub my_sota_ref: Option<String>,
    #[serde(default)]
    pub my_wwff_ref: Option<String>,
    #[serde(default)]
    pub tx_pwr: Option<String>,
    /// Internal link to the station profile used (not exported).
    #[serde(default)]
    pub station_profile_id: Option<Uuid>,
    /// All other ADIF fields (QSL status, contest exchange, app fields, …), upper-case names.
    #[serde(default)]
    pub extra: BTreeMap<String, String>,
}

/// Plain string fields: (ADIF name, accessor).
type Accessor = fn(&mut Qso) -> &mut Option<String>;
const STRING_FIELDS: &[(&str, Accessor)] = &[
    ("RST_SENT", |q| &mut q.rst_sent),
    ("RST_RCVD", |q| &mut q.rst_rcvd),
    ("NAME", |q| &mut q.name),
    ("QTH", |q| &mut q.qth),
    ("GRIDSQUARE", |q| &mut q.gridsquare),
    ("COUNTRY", |q| &mut q.country),
    ("CONT", |q| &mut q.continent),
    ("DARC_DOK", |q| &mut q.dok),
    ("IOTA", |q| &mut q.iota),
    ("POTA_REF", |q| &mut q.pota_ref),
    ("SOTA_REF", |q| &mut q.sota_ref),
    ("WWFF_REF", |q| &mut q.wwff_ref),
    ("PROP_MODE", |q| &mut q.prop_mode),
    ("SAT_NAME", |q| &mut q.sat_name),
    ("COMMENT", |q| &mut q.comment),
    ("NOTES", |q| &mut q.notes),
    ("STATION_CALLSIGN", |q| &mut q.station_callsign),
    ("OPERATOR", |q| &mut q.operator),
    ("MY_GRIDSQUARE", |q| &mut q.my_gridsquare),
    ("MY_DARC_DOK", |q| &mut q.my_dok),
    ("MY_POTA_REF", |q| &mut q.my_pota_ref),
    ("MY_SOTA_REF", |q| &mut q.my_sota_ref),
    ("MY_WWFF_REF", |q| &mut q.my_wwff_ref),
    ("TX_PWR", |q| &mut q.tx_pwr),
];

/// Fields handled explicitly (not via [`STRING_FIELDS`] and not stored in `extra`).
const SPECIAL_FIELDS: &[&str] = &[
    "CALL",
    "QSO_DATE",
    "TIME_ON",
    "QSO_DATE_OFF",
    "TIME_OFF",
    "BAND",
    "FREQ",
    "BAND_RX",
    "FREQ_RX",
    "MODE",
    "SUBMODE",
    "DXCC",
    "CQZ",
    "ITUZ",
    APP_ID_FIELD,
];

/// Fields whose values are upper-cased on input.
const UPPERCASE_FIELDS: &[&str] = &[
    "DARC_DOK",
    "MY_DARC_DOK",
    "POTA_REF",
    "SOTA_REF",
    "WWFF_REF",
    "MY_POTA_REF",
    "MY_SOTA_REF",
    "MY_WWFF_REF",
    "IOTA",
    "CONT",
    "STATION_CALLSIGN",
    "OPERATOR",
    "PROP_MODE",
];

impl Qso {
    /// Base call of the contacted station (for history and lookups).
    pub fn base_call(&self) -> String {
        callsign::base_call(&self.call)
    }

    /// Converts an ADIF record into a QSO. Returns `Err` with the issues if the
    /// record cannot be used (missing call, date, time or mode); otherwise the
    /// QSO plus informational issues and warnings.
    pub fn from_adif(rec: &Record) -> Result<(Qso, Vec<Issue>), Vec<Issue>> {
        let mut issues = Vec::new();

        let call = match rec.get_nonempty("CALL") {
            Some(c) => callsign::normalize(c),
            None => {
                issues.push(Issue::error(IssueCode::MissingCall, Some("CALL"), ""));
                String::new()
            }
        };
        if !call.is_empty() && callsign::parse(&call).is_err() {
            issues.push(Issue::warning(
                IssueCode::InvalidCall,
                Some("CALL"),
                call.clone(),
            ));
        }

        let date = match rec.get_nonempty("QSO_DATE") {
            Some(d) => parse_adif_date(d).or_else(|| {
                issues.push(Issue::error(IssueCode::InvalidDate, Some("QSO_DATE"), d));
                None
            }),
            None => {
                issues.push(Issue::error(IssueCode::MissingDate, Some("QSO_DATE"), ""));
                None
            }
        };
        let time_on = match rec.get_nonempty("TIME_ON") {
            Some(t) => parse_adif_time(t).or_else(|| {
                issues.push(Issue::error(IssueCode::InvalidTime, Some("TIME_ON"), t));
                None
            }),
            None => {
                issues.push(Issue::error(
                    IssueCode::InvalidTime,
                    Some("TIME_ON"),
                    "missing",
                ));
                None
            }
        };

        let mut extra = BTreeMap::new();

        let freq_hz = parse_freq_field(rec, "FREQ", &mut issues, &mut extra);
        let freq_rx_hz = parse_freq_field(rec, "FREQ_RX", &mut issues, &mut extra);
        let band = resolve_band(
            rec.get_nonempty("BAND"),
            freq_hz,
            "BAND",
            &mut issues,
            &mut extra,
        );
        let band_rx = resolve_band(
            rec.get_nonempty("BAND_RX"),
            freq_rx_hz,
            "BAND_RX",
            &mut issues,
            &mut extra,
        );

        let raw_mode = rec.get_nonempty("MODE").unwrap_or("");
        let raw_sub = rec.get_nonempty("SUBMODE");
        let (mode_name, submode) = match mode::normalize(raw_mode, raw_sub) {
            Some(n) => {
                if n.changed {
                    issues.push(Issue::info(
                        IssueCode::ModeNormalized,
                        Some("MODE"),
                        format!(
                            "{raw_mode}/{} → {}/{}",
                            raw_sub.unwrap_or(""),
                            n.mode,
                            n.submode.as_deref().unwrap_or("")
                        ),
                    ));
                }
                (n.mode, n.submode)
            }
            None if !raw_mode.is_empty() => {
                issues.push(Issue::warning(
                    IssueCode::UnknownMode,
                    Some("MODE"),
                    raw_mode,
                ));
                (
                    raw_mode.to_ascii_uppercase(),
                    raw_sub.map(|s| s.to_ascii_uppercase()),
                )
            }
            None => {
                issues.push(Issue::error(IssueCode::MissingMode, Some("MODE"), ""));
                (String::new(), None)
            }
        };

        if has_errors(&issues) {
            return Err(issues);
        }
        let (Some(date), Some(time_on)) = (date, time_on) else {
            return Err(issues);
        };
        let start = date.and_time(time_on).and_utc();

        let end = rec
            .get_nonempty("TIME_OFF")
            .and_then(parse_adif_time)
            .map(|t| {
                let end_date = rec
                    .get_nonempty("QSO_DATE_OFF")
                    .and_then(parse_adif_date)
                    .unwrap_or(date);
                let mut end = end_date.and_time(t).and_utc();
                if end < start && rec.get_nonempty("QSO_DATE_OFF").is_none() {
                    end += Duration::days(1);
                }
                end
            });

        let mut qso = Qso {
            id: rec
                .get_nonempty(APP_ID_FIELD)
                .and_then(|s| Uuid::parse_str(s).ok())
                .unwrap_or_else(Uuid::now_v7),
            call,
            start,
            end,
            band,
            freq_hz,
            band_rx,
            freq_rx_hz,
            mode: mode_name,
            submode,
            rst_sent: None,
            rst_rcvd: None,
            name: None,
            qth: None,
            gridsquare: None,
            country: None,
            dxcc: parse_number(rec, "DXCC", &mut issues, &mut extra),
            cq_zone: parse_number(rec, "CQZ", &mut issues, &mut extra),
            itu_zone: parse_number(rec, "ITUZ", &mut issues, &mut extra),
            continent: None,
            dok: None,
            iota: None,
            pota_ref: None,
            sota_ref: None,
            wwff_ref: None,
            prop_mode: None,
            sat_name: None,
            comment: None,
            notes: None,
            station_callsign: None,
            operator: None,
            my_gridsquare: None,
            my_dok: None,
            my_pota_ref: None,
            my_sota_ref: None,
            my_wwff_ref: None,
            tx_pwr: None,
            station_profile_id: None,
            extra,
        };

        for field in &rec.fields {
            let name = field.name.as_str();
            if SPECIAL_FIELDS.contains(&name) {
                continue;
            }
            let value = field.value.trim();
            if value.is_empty() {
                continue;
            }
            match STRING_FIELDS.iter().find(|(n, _)| *n == name) {
                Some((_, accessor)) => {
                    let v = if UPPERCASE_FIELDS.contains(&name) {
                        value.to_ascii_uppercase()
                    } else {
                        value.to_string()
                    };
                    *accessor(&mut qso) = Some(v);
                }
                None => {
                    qso.extra.insert(name.to_string(), field.value.clone());
                }
            }
        }
        Ok((qso, issues))
    }

    /// Converts the QSO into an ADIF record (lossless for fields read by [`Qso::from_adif`]).
    pub fn to_adif(&self) -> Record {
        let mut rec = Record::new();
        let mut push = |name: &str, value: Option<String>| {
            if let Some(v) = value.filter(|v| !v.is_empty()) {
                rec.fields.push(rapport360_adif::Field::new(name, v));
            }
        };
        push("CALL", Some(self.call.clone()));
        push("QSO_DATE", Some(self.start.format("%Y%m%d").to_string()));
        push("TIME_ON", Some(self.start.format("%H%M%S").to_string()));
        if let Some(end) = self.end {
            push("QSO_DATE_OFF", Some(end.format("%Y%m%d").to_string()));
            push("TIME_OFF", Some(end.format("%H%M%S").to_string()));
        }
        push("BAND", self.band.clone());
        push("FREQ", self.freq_hz.map(freq::format_mhz));
        push("BAND_RX", self.band_rx.clone());
        push("FREQ_RX", self.freq_rx_hz.map(freq::format_mhz));
        push("MODE", Some(self.mode.clone()));
        push("SUBMODE", self.submode.clone());
        push("DXCC", self.dxcc.map(|v| v.to_string()));
        push("CQZ", self.cq_zone.map(|v| v.to_string()));
        push("ITUZ", self.itu_zone.map(|v| v.to_string()));
        let mut copy = self.clone();
        for (name, accessor) in STRING_FIELDS {
            push(name, accessor(&mut copy).clone());
        }
        for (name, value) in &self.extra {
            push(name, Some(value.clone()));
        }
        push(APP_ID_FIELD, Some(self.id.to_string()));
        rec
    }

    /// Distance and bearing to the contacted station if both locators are known.
    pub fn path(&self) -> Option<(f64, f64)> {
        let mine = rapport360_geo::parse_locator(self.my_gridsquare.as_deref()?).ok()?;
        let theirs = rapport360_geo::parse_locator(self.gridsquare.as_deref()?).ok()?;
        let (a, b) = (mine.center(), theirs.center());
        Some((
            rapport360_geo::distance_km(a, b),
            rapport360_geo::bearing_deg(a, b),
        ))
    }
}

/// What the logging form submits. Only the call is required; everything else
/// is prefilled (time = now, report from the mode, mode from the frequency, …).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct QsoDraft {
    pub call: String,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    /// Frequency as typed ("14,074", "7074").
    pub freq: Option<String>,
    /// Frequency from rig control, takes precedence over `freq`.
    pub freq_hz: Option<u64>,
    pub band: Option<String>,
    pub mode: Option<String>,
    pub submode: Option<String>,
    pub rst_sent: Option<String>,
    pub rst_rcvd: Option<String>,
    pub name: Option<String>,
    pub qth: Option<String>,
    pub gridsquare: Option<String>,
    pub dok: Option<String>,
    pub pota_ref: Option<String>,
    pub sota_ref: Option<String>,
    pub wwff_ref: Option<String>,
    pub comment: Option<String>,
    pub notes: Option<String>,
    /// Who operated (club station, training operation); else the station profile's.
    #[serde(default)]
    pub operator: Option<String>,
    pub tx_pwr: Option<String>,
}

fn clean(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl QsoDraft {
    /// Builds a QSO, filling gaps sensibly. Errors (no call, no band, no mode)
    /// are returned as issues; prefilled values are reported as `Info` issues
    /// so the UI can show what it assumed.
    pub fn into_qso(
        self,
        station: Option<&StationProfile>,
        now: DateTime<Utc>,
    ) -> Result<(Qso, Vec<Issue>), Vec<Issue>> {
        let mut issues = Vec::new();

        let call = callsign::normalize(&self.call);
        if call.is_empty() {
            issues.push(Issue::error(IssueCode::MissingCall, Some("CALL"), ""));
        } else if callsign::parse(&call).is_err() {
            issues.push(Issue::error(
                IssueCode::InvalidCall,
                Some("CALL"),
                call.clone(),
            ));
        }

        let freq_hz = match (self.freq_hz, clean(&self.freq)) {
            (Some(hz), _) => Some(hz),
            (None, Some(text)) => match freq::parse_user_freq(&text) {
                Some(hz) => Some(hz),
                None => {
                    issues.push(Issue::error(IssueCode::InvalidFreq, Some("FREQ"), text));
                    None
                }
            },
            (None, None) => None,
        };

        let band = match clean(&self.band) {
            Some(b) => match band::canonical_band(&b) {
                Some(canon) => Some(canon.to_string()),
                None => {
                    issues.push(Issue::error(IssueCode::UnknownBand, Some("BAND"), b));
                    None
                }
            },
            None => match freq_hz.and_then(band::band_for_hz) {
                Some(b) => Some(b.name.clone()),
                None if freq_hz.is_some() => {
                    issues.push(Issue::warning(
                        IssueCode::UnknownBand,
                        Some("FREQ"),
                        freq::format_mhz(freq_hz.unwrap_or_default()),
                    ));
                    None
                }
                None => {
                    issues.push(Issue::error(IssueCode::MissingBand, Some("BAND"), ""));
                    None
                }
            },
        };
        if let (Some(b), Some(hz)) = (&band, freq_hz) {
            if !band::hz_in_band(hz, b) {
                issues.push(Issue::warning(
                    IssueCode::BandFreqMismatch,
                    Some("FREQ"),
                    format!("{b} / {}", freq::format_mhz(hz)),
                ));
            }
        }

        let (mode_name, submode) = match clean(&self.mode) {
            Some(m) => match mode::normalize(&m, self.submode.as_deref()) {
                Some(n) => (n.mode, n.submode),
                None => {
                    issues.push(Issue::error(IssueCode::UnknownMode, Some("MODE"), m));
                    (String::new(), None)
                }
            },
            None => match freq_hz.and_then(bandplan::suggest_mode) {
                Some(s) => {
                    issues.push(Issue::info(IssueCode::ModeSuggested, Some("MODE"), s.mode));
                    (s.mode.to_string(), s.submode.map(str::to_string))
                }
                None => {
                    issues.push(Issue::error(IssueCode::MissingMode, Some("MODE"), ""));
                    (String::new(), None)
                }
            },
        };

        if has_errors(&issues) {
            return Err(issues);
        }

        // "SSB" without sideband: use the convention for the band (LSB below 10 MHz).
        let submode = match submode {
            None if mode_name == "SSB" => freq_hz
                .or_else(|| {
                    band.as_deref()
                        .and_then(band::band_by_name)
                        .map(|b| b.lower_hz)
                })
                .map(|hz| bandplan::sideband(hz).to_string()),
            other => other,
        };

        let default_rst = mode::default_report(&mode_name, submode.as_deref());
        let rst_sent = clean(&self.rst_sent).or_else(|| {
            issues.push(Issue::info(
                IssueCode::ReportPrefilled,
                Some("RST_SENT"),
                default_rst,
            ));
            Some(default_rst.to_string())
        });
        let rst_rcvd = clean(&self.rst_rcvd).or_else(|| {
            issues.push(Issue::info(
                IssueCode::ReportPrefilled,
                Some("RST_RCVD"),
                default_rst,
            ));
            Some(default_rst.to_string())
        });

        let gridsquare = clean(&self.gridsquare);
        if let Some(g) = &gridsquare {
            if !rapport360_geo::is_valid_locator(g) {
                issues.push(Issue::warning(
                    IssueCode::InvalidGrid,
                    Some("GRIDSQUARE"),
                    g.clone(),
                ));
            }
        }

        let start = self.start.unwrap_or(now).with_nanosecond(0).unwrap_or(now);
        let upper = |v: &Option<String>| clean(v).map(|s| s.to_ascii_uppercase());
        let mut qso = Qso {
            id: Uuid::now_v7(),
            call,
            start,
            end: self.end,
            band,
            freq_hz,
            band_rx: None,
            freq_rx_hz: None,
            mode: mode_name,
            submode,
            rst_sent,
            rst_rcvd,
            name: clean(&self.name),
            qth: clean(&self.qth),
            gridsquare,
            country: None,
            dxcc: None,
            cq_zone: None,
            itu_zone: None,
            continent: None,
            dok: upper(&self.dok),
            iota: None,
            pota_ref: upper(&self.pota_ref),
            sota_ref: upper(&self.sota_ref),
            wwff_ref: upper(&self.wwff_ref),
            prop_mode: None,
            sat_name: None,
            comment: clean(&self.comment),
            notes: clean(&self.notes),
            station_callsign: None,
            operator: clean(&self.operator),
            my_gridsquare: None,
            my_dok: None,
            my_pota_ref: None,
            my_sota_ref: None,
            my_wwff_ref: None,
            tx_pwr: clean(&self.tx_pwr),
            station_profile_id: None,
            extra: BTreeMap::new(),
        };
        if let Some(st) = station {
            st.apply_to(&mut qso);
        }
        Ok((qso, issues))
    }
}

fn parse_adif_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    if s.len() != 8 || !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    NaiveDate::from_ymd_opt(
        s[0..4].parse().ok()?,
        s[4..6].parse().ok()?,
        s[6..8].parse().ok()?,
    )
}

fn parse_adif_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim();
    if !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match s.len() {
        4 => NaiveTime::from_hms_opt(s[0..2].parse().ok()?, s[2..4].parse().ok()?, 0),
        6 => NaiveTime::from_hms_opt(
            s[0..2].parse().ok()?,
            s[2..4].parse().ok()?,
            s[4..6].parse().ok()?,
        ),
        _ => None,
    }
}

fn parse_freq_field(
    rec: &Record,
    field: &str,
    issues: &mut Vec<Issue>,
    extra: &mut BTreeMap<String, String>,
) -> Option<u64> {
    let raw = rec.get_nonempty(field)?;
    // Some programs write a decimal comma.
    match freq::parse_mhz(&raw.replace(',', ".")) {
        Some(hz) => Some(hz),
        None => {
            issues.push(Issue::warning(IssueCode::InvalidFreq, Some(field), raw));
            extra.insert(field.to_string(), raw.to_string());
            None
        }
    }
}

fn resolve_band(
    raw: Option<&str>,
    freq_hz: Option<u64>,
    field: &str,
    issues: &mut Vec<Issue>,
    extra: &mut BTreeMap<String, String>,
) -> Option<String> {
    if let Some(raw) = raw {
        if let Some(canon) = band::canonical_band(raw) {
            if let Some(hz) = freq_hz {
                if !band::hz_in_band(hz, canon) {
                    issues.push(Issue::warning(
                        IssueCode::BandFreqMismatch,
                        Some(field),
                        format!("{canon} / {}", freq::format_mhz(hz)),
                    ));
                }
            }
            return Some(canon.to_string());
        }
        issues.push(Issue::warning(IssueCode::UnknownBand, Some(field), raw));
        extra.insert(field.to_string(), raw.to_string());
    }
    let derived = freq_hz.and_then(band::band_for_hz)?;
    issues.push(Issue::info(
        IssueCode::BandDerived,
        Some(field),
        derived.name.clone(),
    ));
    Some(derived.name.clone())
}

fn parse_number<T: std::str::FromStr>(
    rec: &Record,
    field: &str,
    issues: &mut Vec<Issue>,
    extra: &mut BTreeMap<String, String>,
) -> Option<T> {
    let raw = rec.get_nonempty(field)?;
    match raw.parse::<T>() {
        Ok(v) => Some(v),
        Err(_) => {
            issues.push(Issue::warning(IssueCode::InvalidNumber, Some(field), raw));
            extra.insert(field.to_string(), raw.to_string());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::Severity;
    use chrono::TimeZone;
    use rapport360_adif::read_adi;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 1, 12, 30, 15).unwrap()
    }

    fn codes(issues: &[Issue]) -> Vec<IssueCode> {
        issues.iter().map(|i| i.code).collect()
    }

    #[test]
    fn draft_with_only_call_and_frequency_is_prefilled() {
        let draft = QsoDraft {
            call: "dl1abc".into(),
            freq: Some("14,074".into()),
            ..Default::default()
        };
        let (q, issues) = draft.into_qso(None, now()).unwrap();
        assert_eq!(q.call, "DL1ABC");
        assert_eq!(q.band.as_deref(), Some("20m"));
        assert_eq!(q.freq_hz, Some(14_074_000));
        assert_eq!(q.mode, "FT8");
        assert_eq!(q.rst_sent.as_deref(), Some("-10"));
        assert_eq!(q.start, now());
        assert!(codes(&issues).contains(&IssueCode::ModeSuggested));
        assert!(issues.iter().all(|i| i.severity == Severity::Info));
    }

    #[test]
    fn draft_ssb_gets_59_and_station_fields() {
        let mut station = StationProfile::new("Home", "dk9xx");
        station.my_gridsquare = Some("JO62QM".into());
        station.my_dok = Some("D01".into());
        let draft = QsoDraft {
            call: "OK1RR".into(),
            band: Some("40M".into()),
            mode: Some("lsb".into()),
            gridsquare: Some("JN79".into()),
            ..Default::default()
        };
        let (q, _) = draft.into_qso(Some(&station), now()).unwrap();
        assert_eq!(
            (q.mode.as_str(), q.submode.as_deref()),
            ("SSB", Some("LSB"))
        );
        assert_eq!(q.rst_rcvd.as_deref(), Some("59"));
        assert_eq!(q.band.as_deref(), Some("40m"));
        assert_eq!(q.station_callsign.as_deref(), Some("DK9XX"));
        assert_eq!(q.my_dok.as_deref(), Some("D01"));
        let (km, _) = q.path().unwrap();
        assert!(km > 100.0 && km < 400.0, "{km}");
    }

    #[test]
    fn draft_errors_are_reported() {
        let err = QsoDraft::default().into_qso(None, now()).unwrap_err();
        assert!(codes(&err).contains(&IssueCode::MissingCall));
        assert!(codes(&err).contains(&IssueCode::MissingBand));
        let err = QsoDraft {
            call: "DL1ABC".into(),
            band: Some("40m".into()),
            ..Default::default()
        }
        .into_qso(None, now())
        .unwrap_err();
        assert_eq!(codes(&err), vec![IssueCode::MissingMode]);
    }

    #[test]
    fn adif_round_trip_is_lossless() {
        let src = "<CALL:6>dl1abc <QSO_DATE:8>20261201 <TIME_ON:4>2355 <TIME_OFF:4>0005 \
                   <FREQ:6>14,074 <MODE:3>USB <RST_SENT:2>57 <NAME:6>Jürgen <DARC_DOK:3>p05 \
                   <QSL_RCVD:1>Y <APP_N1MM_EXCHANGE1:3>abc <DXCC:3>230 <CQZ:2>14 <EOR>";
        let file = read_adi(src.as_bytes());
        let (q, issues) = Qso::from_adif(&file.records[0]).unwrap();
        assert_eq!(q.call, "DL1ABC");
        assert_eq!(
            (q.mode.as_str(), q.submode.as_deref()),
            ("SSB", Some("USB"))
        );
        assert_eq!(q.band.as_deref(), Some("20m"));
        assert_eq!(q.dok.as_deref(), Some("P05"));
        assert_eq!(q.dxcc, Some(230));
        assert_eq!(q.end.unwrap() - q.start, Duration::minutes(10));
        assert_eq!(q.extra.get("QSL_RCVD").map(String::as_str), Some("Y"));
        assert_eq!(
            q.extra.get("APP_N1MM_EXCHANGE1").map(String::as_str),
            Some("abc")
        );
        assert!(codes(&issues).contains(&IssueCode::ModeNormalized));
        assert!(codes(&issues).contains(&IssueCode::BandDerived));

        let rec = q.to_adif();
        let (again, _) = Qso::from_adif(&rec).unwrap();
        assert_eq!(again, q);
    }

    #[test]
    fn broken_records_are_rejected_with_reasons() {
        let file = read_adi(b"<CALL:4>W1AW<QSO_DATE:8>20261341<TIME_ON:4>1200<MODE:2>CW<EOR>");
        let err = Qso::from_adif(&file.records[0]).unwrap_err();
        assert_eq!(codes(&err), vec![IssueCode::InvalidDate]);
        let file = read_adi(b"<CALL:4>W1AW<QSO_DATE:8>20261201<TIME_ON:4>1200<BAND:3>20m<EOR>");
        let err = Qso::from_adif(&file.records[0]).unwrap_err();
        assert_eq!(codes(&err), vec![IssueCode::MissingMode]);
    }

    #[test]
    fn unknown_values_are_kept() {
        let file = read_adi(
            b"<CALL:4>W1AW<QSO_DATE:8>20261201<TIME_ON:4>1200<BAND:4>11m?<FREQ:3>abc<MODE:9>SUPERMODE<CQZ:2>xx<EOR>",
        );
        let (q, issues) = Qso::from_adif(&file.records[0]).unwrap();
        assert_eq!(q.mode, "SUPERMODE");
        assert_eq!(q.extra.get("BAND").map(String::as_str), Some("11m?"));
        assert_eq!(q.extra.get("FREQ").map(String::as_str), Some("abc"));
        assert_eq!(q.extra.get("CQZ").map(String::as_str), Some("xx"));
        assert!(codes(&issues).contains(&IssueCode::UnknownMode));
        let back = q.to_adif();
        assert_eq!(back.get("BAND"), Some("11m?"));
    }
}
