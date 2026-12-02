//! The individual sources.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use rapport360_core::callsign::Callsign;

use crate::bulk::{BulkFile, Loaded};
use crate::xml::{child_text, section, tags_with_attributes};
use crate::{
    Activity, ActivityKind, Ctx, LookupConfig, LookupError, PartialProfile, Provider, Source,
    SourceResult,
};

/// All providers in their default configuration.
pub fn default_providers() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(Qrz::default()),
        Box::new(HamQth::default()),
        Box::new(Bnetza::default()),
        Box::new(Pota),
        Box::new(PskReporter),
        Box::new(Lotw::default()),
        Box::new(EqslAg::default()),
        Box::new(CountryFile::default()),
        Box::new(Wwff::default()),
        Box::new(Aprs),
    ]
}

fn result(source: Source, profile: PartialProfile, activities: Vec<Activity>) -> SourceResult {
    SourceResult {
        source,
        profile,
        activities,
        fetched_at: Utc::now(),
    }
}

fn nonempty(v: Option<String>) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn yes(v: Option<String>) -> Option<bool> {
    match v?.trim().to_ascii_uppercase().as_str() {
        "Y" | "YES" | "1" => Some(true),
        "N" | "NO" | "0" => Some(false),
        _ => None,
    }
}

fn date_at_midnight(d: NaiveDate) -> DateTime<Utc> {
    Utc.from_utc_datetime(&d.and_hms_opt(0, 0, 0).unwrap_or_default())
}

// ------------------------------------------------------------------ POTA

/// Parks on the Air: profile, statistics and recent activations (public API).
pub struct Pota;

#[async_trait]
impl Provider for Pota {
    fn source(&self) -> Source {
        Source::Pota
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::hours(6))
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let url = format!("https://api.pota.app/profile/{}", call.base);
        let resp = ctx.http.get(url).send().await?;
        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None); // not a POTA participant
        }
        let text = resp.error_for_status()?.text().await?;
        parse_pota(&text)
    }
}

pub(crate) fn parse_pota(text: &str) -> Result<Option<SourceResult>, LookupError> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| LookupError::Parse(e.to_string()))?;
    if !v.is_object() {
        return Ok(None); // "Callsign not found"
    }
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let mut profile = PartialProfile {
        name: nonempty(s("name")),
        qth: nonempty(s("qth")),
        gridsquare: nonempty(s("grid")),
        ..Default::default()
    };
    profile.other_calls = v
        .get("other_callsigns")
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let activator = v.pointer("/stats/activator");
    profile.pota_activations = activator
        .and_then(|a| a.get("activations"))
        .and_then(|x| x.as_u64())
        .map(|n| n as u32);
    profile.pota_parks = activator
        .and_then(|a| a.get("parks"))
        .and_then(|x| x.as_u64())
        .map(|n| n as u32);

    let mut activities = Vec::new();
    if let Some(upload) =
        s("last_upload").and_then(|t| NaiveDateTime::parse_from_str(&t, "%Y-%m-%dT%H:%M:%S").ok())
    {
        activities.push(Activity {
            at: Utc.from_utc_datetime(&upload),
            date_only: false,
            source: Source::Pota,
            kind: ActivityKind::PotaLogUpload,
            title: "POTA log upload".into(),
            band: None,
            mode: None,
            freq_hz: None,
            reference: None,
            url: None,
        });
    }
    for a in v
        .pointer("/recent_activity/activations")
        .and_then(|x| x.as_array())
        .into_iter()
        .flatten()
    {
        let Some(date) = a
            .get("date")
            .and_then(|d| d.as_str())
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        else {
            continue;
        };
        let reference = a
            .get("reference")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let park = a.get("park").and_then(|x| x.as_str()).unwrap_or("");
        let total = a.get("total").and_then(|x| x.as_u64()).unwrap_or(0);
        let mut modes = Vec::new();
        for (key, label) in [("cw", "CW"), ("phone", "SSB"), ("data", "DATA")] {
            if a.get(key).and_then(|x| x.as_u64()).unwrap_or(0) > 0 {
                modes.push(label);
            }
        }
        activities.push(Activity {
            at: date_at_midnight(date),
            date_only: true,
            source: Source::Pota,
            kind: ActivityKind::PotaActivation,
            title: format!("{reference} {park} – {total} QSOs"),
            band: None,
            mode: (!modes.is_empty()).then(|| modes.join("/")),
            freq_hz: None,
            url: Some(format!("https://pota.app/#/park/{reference}")),
            reference: Some(reference),
        });
    }
    Ok(Some(result(Source::Pota, profile, activities)))
}

// ------------------------------------------------------------------- WWFF

/// Current spots from WWFF references (spots.wwff.co). The list is small and the same for
/// every callsign, so it is fetched at most every two minutes and searched locally.
#[derive(Default)]
pub struct Wwff {
    spots: tokio::sync::Mutex<Option<(std::time::Instant, Vec<WwffSpot>)>>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub(crate) struct WwffSpot {
    #[serde(default)]
    activator: String,
    #[serde(default)]
    frequency_khz: Option<f64>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    reference: Option<String>,
    #[serde(default)]
    reference_name: Option<String>,
    #[serde(default)]
    spot_time: Option<i64>,
}

#[async_trait]
impl Provider for Wwff {
    fn source(&self) -> Source {
        Source::Wwff
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::minutes(5))
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let mut guard = self.spots.lock().await;
        let fresh = guard
            .as_ref()
            .is_some_and(|(at, _)| at.elapsed() < Duration::from_secs(120));
        if !fresh {
            let text = ctx
                .http
                .get("https://spots.wwff.co/static/spots.json")
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            *guard = Some((std::time::Instant::now(), parse_wwff_spots(&text)?));
        }
        let spots = guard
            .as_ref()
            .map(|(_, s)| s.as_slice())
            .unwrap_or_default();
        Ok(wwff_activities(spots, &call.base))
    }
}

pub(crate) fn parse_wwff_spots(json: &str) -> Result<Vec<WwffSpot>, LookupError> {
    serde_json::from_str(json).map_err(|e| LookupError::Parse(e.to_string()))
}

pub(crate) fn wwff_activities(spots: &[WwffSpot], base: &str) -> Option<SourceResult> {
    let activities: Vec<Activity> = spots
        .iter()
        .filter(|s| rapport360_core::callsign::base_call(&s.activator.to_ascii_uppercase()) == base)
        .filter_map(|s| {
            let at = Utc.timestamp_opt(s.spot_time?, 0).single()?;
            let hz = s.frequency_khz.map(|k| (k * 1000.0).round() as u64);
            Some(Activity {
                at,
                date_only: false,
                source: Source::Wwff,
                kind: ActivityKind::WwffSpot,
                title: format!(
                    "WWFF {}{}",
                    s.reference.clone().unwrap_or_default(),
                    s.reference_name
                        .as_deref()
                        .map(|n| format!(" {n}"))
                        .unwrap_or_default()
                ),
                band: hz.and_then(|h| {
                    rapport360_core::band::band_for_hz(h).map(|b| b.name.to_string())
                }),
                mode: s.mode.clone(),
                freq_hz: hz,
                reference: s.reference.clone(),
                url: s
                    .reference
                    .as_deref()
                    .map(|r| format!("https://wwff.co/directory/?showRef={r}")),
            })
        })
        .collect();
    (!activities.is_empty()).then(|| result(Source::Wwff, PartialProfile::default(), activities))
}

// ------------------------------------------------------------------ aprs.fi

/// Last APRS position, with the user's own aprs.fi key (aprs.fi asks every user of a
/// distributed program to apply for one). Asked only when a callsign is looked up.
pub struct Aprs;

#[async_trait]
impl Provider for Aprs {
    fn source(&self) -> Source {
        Source::Aprs
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::minutes(5))
    }
    fn configured(&self, config: &LookupConfig) -> bool {
        config
            .aprs_key
            .as_deref()
            .is_some_and(|k| !k.trim().is_empty())
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let key = ctx.config.aprs_key.clone().unwrap_or_default();
        // The station's own call and its usual SSIDs (-9 car, -7 handheld, -10 …).
        let names: Vec<String> = std::iter::once(call.base.clone())
            .chain(
                ["-5", "-7", "-9", "-10"]
                    .iter()
                    .map(|s| format!("{}{s}", call.base)),
            )
            .collect();
        let resp = ctx
            .http
            .get("https://api.aprs.fi/api/get")
            .query(&[
                ("name", names.join(",").as_str()),
                ("what", "loc"),
                ("apikey", key.trim()),
                ("format", "json"),
            ])
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        parse_aprs(&resp)
    }
}

pub(crate) fn parse_aprs(json: &str) -> Result<Option<SourceResult>, LookupError> {
    #[derive(serde::Deserialize)]
    struct Answer {
        result: String,
        #[serde(default)]
        description: Option<String>,
        #[serde(default)]
        entries: Vec<Entry>,
    }
    #[derive(serde::Deserialize)]
    struct Entry {
        name: String,
        #[serde(default)]
        lasttime: Option<String>,
        #[serde(default)]
        lat: Option<String>,
        #[serde(default)]
        lng: Option<String>,
        #[serde(default)]
        comment: Option<String>,
    }
    let a: Answer = serde_json::from_str(json).map_err(|e| LookupError::Parse(e.to_string()))?;
    if a.result != "ok" {
        return Err(LookupError::Service(a.description.unwrap_or(a.result)));
    }
    let mut best: Option<(DateTime<Utc>, &Entry)> = None;
    for e in &a.entries {
        let Some(t) = e.lasttime.as_deref().and_then(|t| t.parse::<i64>().ok()) else {
            continue;
        };
        let Some(at) = Utc.timestamp_opt(t, 0).single() else {
            continue;
        };
        if best.as_ref().is_none_or(|(b, _)| at > *b) {
            best = Some((at, e));
        }
    }
    let Some((at, e)) = best else { return Ok(None) };
    let (lat, lon) = (
        e.lat.as_deref().and_then(|v| v.parse::<f64>().ok()),
        e.lng.as_deref().and_then(|v| v.parse::<f64>().ok()),
    );
    let grid = match (lat, lon) {
        (Some(la), Some(lo)) => Some(rapport360_geo::to_locator(
            rapport360_geo::LatLon { lat: la, lon: lo },
            6,
        )),
        _ => None,
    };
    let title = match (&grid, &e.comment) {
        (Some(g), Some(c)) if !c.trim().is_empty() => format!("APRS {} {g} – {}", e.name, c.trim()),
        (Some(g), _) => format!("APRS {} {g}", e.name),
        _ => format!("APRS {}", e.name),
    };
    let activity = Activity {
        at,
        date_only: false,
        source: Source::Aprs,
        kind: ActivityKind::AprsPosition,
        title,
        band: None,
        mode: None,
        freq_hz: None,
        reference: grid,
        url: Some(format!("https://aprs.fi/#!call=a%2F{}", e.name)),
    };
    Ok(Some(result(
        Source::Aprs,
        PartialProfile::default(),
        vec![activity],
    )))
}

// ----------------------------------------------------------- PSK Reporter

/// Where the station was heard in the last 6 hours (digital modes and CW skimmers).
pub struct PskReporter;

#[async_trait]
impl Provider for PskReporter {
    fn source(&self) -> Source {
        Source::PskReporter
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::minutes(15))
    }
    fn min_interval(&self) -> Option<std::time::Duration> {
        // "Users are encouraged to retrieve reception data no more often than once every
        // five minutes" (pskreporter.info/pskdev).
        Some(std::time::Duration::from_secs(5 * 60))
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let url = format!(
            "https://retrieve.pskreporter.info/query?senderCallsign={}&flowStartSeconds=-21600&rronly=1&noactive=1",
            call.full
        );
        let text = ctx
            .http
            .get(url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;
        Ok(parse_pskreporter(&text))
    }
}

pub(crate) fn parse_pskreporter(xml: &str) -> Option<SourceResult> {
    let mut reports: Vec<Activity> = tags_with_attributes(xml, "receptionReport")
        .into_iter()
        .filter_map(|a| {
            let at = a
                .get("flowStartSeconds")?
                .parse::<i64>()
                .ok()
                .and_then(|s| Utc.timestamp_opt(s, 0).single())?;
            let receiver = a.get("receiverCallsign")?.clone();
            let freq_hz = a.get("frequency").and_then(|f| f.parse::<u64>().ok());
            let band = freq_hz
                .and_then(rapport360_core::band::band_for_hz)
                .map(|b| b.name.clone());
            let snr = a.get("sNR").cloned();
            let locator = a.get("receiverLocator").cloned().unwrap_or_default();
            Some(Activity {
                at,
                date_only: false,
                source: Source::PskReporter,
                kind: ActivityKind::Heard,
                title: format!(
                    "heard by {receiver} {}{}",
                    locator.chars().take(6).collect::<String>(),
                    snr.map(|s| format!(" ({s} dB)")).unwrap_or_default()
                ),
                band,
                mode: a.get("mode").cloned(),
                freq_hz,
                reference: Some(receiver),
                url: None,
            })
        })
        .collect();
    if reports.is_empty() {
        return None;
    }
    reports.sort_by_key(|a| std::cmp::Reverse(a.at));
    reports.truncate(50);
    Some(result(
        Source::PskReporter,
        PartialProfile::default(),
        reports,
    ))
}

// ------------------------------------------------------------------ LoTW

const LOTW_FILE: BulkFile = BulkFile {
    url: "https://lotw.arrl.org/lotw-user-activity.csv",
    file_name: "lotw-user-activity.csv",
    max_age: Duration::from_secs(24 * 3600),
};

/// Logbook of the World: date of the last upload (public daily list).
#[derive(Default)]
pub struct Lotw {
    loaded: Loaded<HashMap<String, DateTime<Utc>>>,
}

#[async_trait]
impl Provider for Lotw {
    fn source(&self) -> Source {
        Source::Lotw
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        None
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let path = LOTW_FILE.ensure(ctx).await?;
        let map = self.loaded.get_or_load(&path, |b| Ok(parse_lotw_csv(b)))?;
        let last = map.get(&call.full).or_else(|| map.get(&call.base)).copied();
        Ok(last.map(|at| {
            let profile = PartialProfile {
                lotw_user: Some(true),
                lotw_last_upload: Some(at),
                ..Default::default()
            };
            let activity = Activity {
                at,
                date_only: false,
                source: Source::Lotw,
                kind: ActivityKind::LotwUpload,
                title: "LoTW upload".into(),
                band: None,
                mode: None,
                freq_hz: None,
                reference: None,
                url: None,
            };
            result(Source::Lotw, profile, vec![activity])
        }))
    }
}

pub fn parse_lotw_csv(bytes: &[u8]) -> HashMap<String, DateTime<Utc>> {
    let text = String::from_utf8_lossy(bytes);
    let mut map = HashMap::with_capacity(200_000);
    for line in text.lines() {
        let mut parts = line.split(',');
        let (Some(call), Some(date), Some(time)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if let Ok(dt) =
            NaiveDateTime::parse_from_str(&format!("{date} {time}"), "%Y-%m-%d %H:%M:%S")
        {
            map.insert(call.trim().to_ascii_uppercase(), Utc.from_utc_datetime(&dt));
        }
    }
    map
}

// ------------------------------------------------------------------ eQSL

const EQSL_AG_FILE: BulkFile = BulkFile {
    url: "https://www.eqsl.cc/qslcard/DownloadedFiles/AGMemberList.txt",
    file_name: "eqsl-ag-members.txt",
    max_age: Duration::from_secs(7 * 24 * 3600),
};

/// eQSL "Authenticity Guaranteed" membership (public list).
#[derive(Default)]
pub struct EqslAg {
    loaded: Loaded<HashSet<String>>,
}

#[async_trait]
impl Provider for EqslAg {
    fn source(&self) -> Source {
        Source::Eqsl
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        None
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let path = EQSL_AG_FILE.ensure(ctx).await?;
        let set = self.loaded.get_or_load(&path, |b| Ok(parse_eqsl_ag(b)))?;
        let member = set.contains(&call.full) || set.contains(&call.base);
        Ok(member.then(|| {
            result(
                Source::Eqsl,
                PartialProfile {
                    eqsl_user: Some(true),
                    eqsl_ag: Some(true),
                    ..Default::default()
                },
                Vec::new(),
            )
        }))
    }
}

pub fn parse_eqsl_ag(bytes: &[u8]) -> HashSet<String> {
    String::from_utf8_lossy(bytes)
        .lines()
        .skip(1) // "List of AG members as of …"
        .map(|l| l.trim().to_ascii_uppercase())
        .filter(|l| !l.is_empty())
        .collect()
}

// ---------------------------------------------------------- country file

const CTY_FILE: BulkFile = BulkFile {
    url: rapport360_dxcc::CTY_CSV_URL,
    file_name: "cty.csv",
    max_age: Duration::from_secs(7 * 24 * 3600),
};

/// Country, zones, continent and approximate position from the AD1C country file.
#[derive(Default)]
pub struct CountryFile {
    loaded: Loaded<rapport360_dxcc::CtyDb>,
}

#[async_trait]
impl Provider for CountryFile {
    fn source(&self) -> Source {
        Source::CountryFile
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        None
    }
    fn needs_network(&self) -> bool {
        false
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let path = CTY_FILE.ensure(ctx).await?;
        let db = self.loaded.get_or_load(&path, |b| {
            rapport360_dxcc::CtyDb::parse_csv(&String::from_utf8_lossy(b))
                .map_err(|e| LookupError::Parse(e.to_string()))
        })?;
        Ok(db.resolve(&call.full).map(|r| {
            result(
                Source::CountryFile,
                PartialProfile {
                    country: Some(r.entity.name.clone()),
                    dxcc: Some(r.entity.dxcc),
                    cq_zone: Some(r.cq_zone),
                    itu_zone: Some(r.itu_zone),
                    continent: Some(r.continent.clone()),
                    lat: Some(r.lat),
                    lon: Some(r.lon),
                    utc_offset: Some(r.utc_offset),
                    ..Default::default()
                },
                Vec::new(),
            )
        }))
    }
}

// ---------------------------------------------------------------- HamQTH

/// HamQTH.com callbook (free account required).
#[derive(Default)]
pub struct HamQth {
    session: tokio::sync::Mutex<Option<String>>,
}

#[async_trait]
impl Provider for HamQth {
    fn source(&self) -> Source {
        Source::HamQth
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::days(7))
    }
    fn configured(&self, config: &LookupConfig) -> bool {
        config.hamqth.is_some()
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let Some(creds) = &ctx.config.hamqth else {
            return Ok(None);
        };
        for attempt in 0..2 {
            let mut session = self.session.lock().await;
            if session.is_none() {
                let xml = ctx
                    .http
                    .get("https://www.hamqth.com/xml.php")
                    .query(&[
                        ("u", creds.username.as_str()),
                        ("p", creds.password.as_str()),
                    ])
                    .send()
                    .await?
                    .text()
                    .await?;
                match child_text(&xml, "session_id") {
                    Some(id) if !id.is_empty() => *session = Some(id),
                    _ => {
                        return Err(LookupError::Service(
                            child_text(&xml, "error")
                                .unwrap_or_else(|| "HamQTH login failed".into()),
                        ));
                    }
                }
            }
            let id = session.clone().unwrap_or_default();
            drop(session);
            let xml = ctx
                .http
                .get("https://www.hamqth.com/xml.php")
                .query(&[
                    ("id", id.as_str()),
                    ("callsign", call.base.as_str()),
                    ("prg", "Rapport360"),
                ])
                .send()
                .await?
                .text()
                .await?;
            match parse_hamqth(&xml) {
                HamQthAnswer::Found(r) => return Ok(Some(*r)),
                HamQthAnswer::NotFound => return Ok(None),
                HamQthAnswer::SessionExpired if attempt == 0 => {
                    *self.session.lock().await = None;
                }
                HamQthAnswer::SessionExpired => break,
                HamQthAnswer::Error(e) => return Err(LookupError::Service(e)),
            }
        }
        Err(LookupError::Service(
            "HamQTH session could not be renewed".into(),
        ))
    }
}

pub(crate) enum HamQthAnswer {
    Found(Box<SourceResult>),
    NotFound,
    SessionExpired,
    Error(String),
}

pub(crate) fn parse_hamqth(xml: &str) -> HamQthAnswer {
    if let Some(err) = child_text(xml, "error") {
        let lower = err.to_ascii_lowercase();
        return if lower.contains("not found") {
            HamQthAnswer::NotFound
        } else if lower.contains("session") {
            HamQthAnswer::SessionExpired
        } else {
            HamQthAnswer::Error(err)
        };
    }
    let Some(s) = section(xml, "search") else {
        return HamQthAnswer::Error("no <search> element".into());
    };
    let t = |n: &str| nonempty(child_text(s, n));
    let address = [
        t("adr_name"),
        t("adr_street1"),
        t("adr_zip")
            .zip(t("adr_city"))
            .map(|(z, c)| format!("{z} {c}")),
        t("adr_country"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    let profile = PartialProfile {
        name: t("nick").or_else(|| t("adr_name")),
        qth: t("qth").or_else(|| t("adr_city")),
        address: (!address.is_empty()).then_some(address),
        gridsquare: t("grid"),
        country: t("country"),
        dxcc: t("adif").and_then(|v| v.parse().ok()),
        cq_zone: t("cq").and_then(|v| v.parse().ok()),
        itu_zone: t("itu").and_then(|v| v.parse().ok()),
        continent: t("continent"),
        lat: t("latitude").and_then(|v| v.parse().ok()),
        lon: t("longitude").and_then(|v| v.parse().ok()),
        utc_offset: t("utc_offset")
            .and_then(|v| v.parse::<f32>().ok())
            .map(|v| -v),
        qsl_via: t("qsl_via"),
        email: t("email"),
        web: t("web"),
        image_url: t("picture"),
        lotw_user: yes(t("lotw")),
        eqsl_user: yes(t("eqsl")),
        paper_qsl: yes(t("qsl")),
        ..Default::default()
    };
    HamQthAnswer::Found(Box::new(result(Source::HamQth, profile, Vec::new())))
}

// ------------------------------------------------------------------ QRZ

/// QRZ.com XML callbook (full data requires an XML subscription).
#[derive(Default)]
pub struct Qrz {
    session: tokio::sync::Mutex<Option<String>>,
}

const QRZ_URL: &str = "https://xmldata.qrz.com/xml/current/";

#[async_trait]
impl Provider for Qrz {
    fn source(&self) -> Source {
        Source::Qrz
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        Some(chrono::Duration::days(7))
    }
    fn configured(&self, config: &LookupConfig) -> bool {
        config.qrz.is_some()
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        let Some(creds) = &ctx.config.qrz else {
            return Ok(None);
        };
        let agent = concat!("Rapport360-", env!("CARGO_PKG_VERSION"));
        for attempt in 0..2 {
            let mut session = self.session.lock().await;
            if session.is_none() {
                let xml = ctx
                    .http
                    .get(QRZ_URL)
                    .query(&[
                        ("username", creds.username.as_str()),
                        ("password", creds.password.as_str()),
                        ("agent", agent),
                    ])
                    .send()
                    .await?
                    .text()
                    .await?;
                match child_text(&xml, "Key") {
                    Some(k) if !k.is_empty() => *session = Some(k),
                    _ => {
                        return Err(LookupError::Service(
                            child_text(&xml, "Error")
                                .unwrap_or_else(|| "QRZ.com login failed".into()),
                        ));
                    }
                }
            }
            let key = session.clone().unwrap_or_default();
            drop(session);
            let xml = ctx
                .http
                .get(QRZ_URL)
                .query(&[
                    ("s", key.as_str()),
                    ("callsign", call.base.as_str()),
                    ("agent", agent),
                ])
                .send()
                .await?
                .text()
                .await?;
            match parse_qrz(&xml) {
                QrzAnswer::Found(r) => return Ok(Some(*r)),
                QrzAnswer::NotFound => return Ok(None),
                QrzAnswer::SessionExpired if attempt == 0 => {
                    *self.session.lock().await = None;
                }
                QrzAnswer::SessionExpired => break,
                QrzAnswer::Error(e) => return Err(LookupError::Service(e)),
            }
        }
        Err(LookupError::Service(
            "QRZ.com session could not be renewed".into(),
        ))
    }
}

pub(crate) enum QrzAnswer {
    Found(Box<SourceResult>),
    NotFound,
    SessionExpired,
    Error(String),
}

pub(crate) fn parse_qrz(xml: &str) -> QrzAnswer {
    let Some(c) = section(xml, "Callsign") else {
        let err = section(xml, "Session")
            .and_then(|s| child_text(s, "Error"))
            .unwrap_or_else(|| "no <Callsign> element".into());
        let lower = err.to_ascii_lowercase();
        return if lower.starts_with("not found") {
            QrzAnswer::NotFound
        } else if lower.contains("session") || lower.contains("invalid session key") {
            QrzAnswer::SessionExpired
        } else {
            QrzAnswer::Error(err)
        };
    };
    let t = |n: &str| nonempty(child_text(c, n));
    let name = match (t("fname"), t("name")) {
        (Some(f), Some(l)) => Some(format!("{f} {l}")),
        (f, l) => f.or(l),
    };
    let address = [
        t("addr1"),
        t("zip")
            .zip(t("addr2"))
            .map(|(z, c)| format!("{z} {c}"))
            .or_else(|| t("addr2")),
        t("country"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ");
    let profile = PartialProfile {
        name: t("nickname").filter(|n| n.len() > 1).or(name),
        qth: t("addr2"),
        address: (!address.is_empty()).then_some(address),
        gridsquare: t("grid"),
        country: t("country"),
        dxcc: t("dxcc").and_then(|v| v.parse().ok()),
        cq_zone: t("cqzone").and_then(|v| v.parse().ok()),
        itu_zone: t("ituzone").and_then(|v| v.parse().ok()),
        lat: t("lat").and_then(|v| v.parse().ok()),
        lon: t("lon").and_then(|v| v.parse().ok()),
        utc_offset: t("GMTOffset").and_then(|v| v.parse().ok()),
        qsl_via: t("qslmgr").filter(|q| !q.eq_ignore_ascii_case("none")),
        email: t("email"),
        web: t("url"),
        image_url: t("image"),
        license_class: t("class"),
        lotw_user: yes(t("lotw")),
        eqsl_user: yes(t("eqsl")),
        paper_qsl: yes(t("mqsl")),
        other_calls: t("aliases")
            .map(|a| {
                a.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        ..Default::default()
    };
    QrzAnswer::Found(Box::new(result(Source::Qrz, profile, Vec::new())))
}

/// Loads the LoTW activity list from the data directory (if downloaded).
pub fn load_lotw(dir: &std::path::Path) -> Option<HashMap<String, DateTime<Utc>>> {
    std::fs::read(dir.join(LOTW_FILE.file_name))
        .ok()
        .map(|b| parse_lotw_csv(&b))
}

/// Loads the eQSL AG member list from the data directory (if downloaded).
pub fn load_eqsl_ag(dir: &std::path::Path) -> Option<HashSet<String>> {
    std::fs::read(dir.join(EQSL_AG_FILE.file_name))
        .ok()
        .map(|b| parse_eqsl_ag(&b))
}

// ---------------------------------------------------------------- BNetzA

/// The German call list (name, licence class, address); local after download.
#[derive(Default)]
pub struct Bnetza {
    loaded: Loaded<crate::bnetza::List>,
}

#[async_trait]
impl Provider for Bnetza {
    fn source(&self) -> Source {
        Source::Bnetza
    }
    fn ttl(&self) -> Option<chrono::Duration> {
        None
    }
    fn needs_network(&self) -> bool {
        false
    }
    fn configured(&self, config: &LookupConfig) -> bool {
        crate::bnetza::tsv_path(&config.data_dir).exists()
    }
    async fn fetch(
        &self,
        call: &Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError> {
        if !crate::bnetza::is_german(&call.base) {
            return Ok(None);
        }
        let path = crate::bnetza::tsv_path(&ctx.config.data_dir);
        let list = self
            .loaded
            .get_or_load(&path, |b| Ok(crate::bnetza::parse_tsv(b)))?;
        Ok(list.get(&call.base).map(|e| {
            result(
                Source::Bnetza,
                PartialProfile {
                    name: Some(e.name.clone()),
                    qth: e.city.clone(),
                    address: e.address.clone(),
                    license_class: Some(e.class.clone()),
                    ..Default::default()
                },
                Vec::new(),
            )
        }))
    }
}
