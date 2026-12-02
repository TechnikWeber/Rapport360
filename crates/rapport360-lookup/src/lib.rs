//! Rufzeichen-360°: everything that can be known about a callsign, from many
//! sources, merged into one profile and one chronological activity timeline.
//!
//! * Sources run concurrently with a timeout; a slow or broken service never
//!   blocks the others.
//! * Results are cached (via the [`Cache`] trait, implemented by the app's
//!   store); when offline, the last known data is shown and marked as stale.
//! * Bulk lists (LoTW activity, eQSL AG, country file) are downloaded once a
//!   day and queried locally.
//! * Your own log (shared history, neighbours, mutual contacts) is added by the
//!   caller, so this crate does not depend on the database.

pub mod bnetza;
mod bulk;
pub mod calls;
mod providers;
pub mod xml;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use rapport360_core::callsign;
use serde::{Deserialize, Serialize};

pub use providers::{default_providers, load_eqsl_ag, load_lotw};

pub const USER_AGENT: &str = concat!(
    "Rapport360/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/TechnikWeber/Rapport360)"
);

/// Where a piece of information came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Qrz,
    HamQth,
    Bnetza,
    Pota,
    PskReporter,
    Lotw,
    Eqsl,
    CountryFile,
    OwnLog,
    Wwff,
    Aprs,
}

impl Source {
    pub fn id(self) -> &'static str {
        match self {
            Source::Qrz => "qrz",
            Source::HamQth => "hamqth",
            Source::Bnetza => "bnetza",
            Source::Pota => "pota",
            Source::PskReporter => "pskreporter",
            Source::Lotw => "lotw",
            Source::Eqsl => "eqsl",
            Source::CountryFile => "cty",
            Source::OwnLog => "log",
            Source::Wwff => "wwff",
            Source::Aprs => "aprs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityKind {
    /// Parks on the Air activation.
    PotaActivation,
    /// Signal received by a PSK Reporter / skimmer station.
    Heard,
    /// Latest upload to Logbook of the World.
    LotwUpload,
    /// Latest log upload to POTA.
    PotaLogUpload,
    /// A QSO in your own log.
    OwnQso,
    /// Spotted from a WWFF reference (World Wide Flora & Fauna).
    WwffSpot,
    /// Last APRS position (aprs.fi).
    AprsPosition,
}

/// One entry of the activity timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Activity {
    pub at: DateTime<Utc>,
    /// Only the date is known (time is 00:00 UTC).
    #[serde(default)]
    pub date_only: bool,
    pub source: Source,
    pub kind: ActivityKind,
    /// Short human-readable summary in English; the UI builds localised text
    /// from the structured fields where possible.
    pub title: String,
    #[serde(default)]
    pub band: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub freq_hz: Option<u64>,
    /// Park/summit reference, receiving station, …
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// Identity data a single source contributes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PartialProfile {
    pub name: Option<String>,
    pub qth: Option<String>,
    pub address: Option<String>,
    pub gridsquare: Option<String>,
    pub country: Option<String>,
    pub dxcc: Option<u16>,
    pub cq_zone: Option<u8>,
    pub itu_zone: Option<u8>,
    pub continent: Option<String>,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
    pub utc_offset: Option<f32>,
    pub qsl_via: Option<String>,
    pub email: Option<String>,
    pub web: Option<String>,
    pub image_url: Option<String>,
    pub license_class: Option<String>,
    pub lotw_user: Option<bool>,
    pub lotw_last_upload: Option<DateTime<Utc>>,
    pub eqsl_user: Option<bool>,
    pub eqsl_ag: Option<bool>,
    pub paper_qsl: Option<bool>,
    #[serde(default)]
    pub other_calls: Vec<String>,
    pub pota_activations: Option<u32>,
    pub pota_parks: Option<u32>,
}

/// What one source returned.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceResult {
    pub source: Source,
    pub profile: PartialProfile,
    pub activities: Vec<Activity>,
    pub fetched_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceState {
    Fresh,
    /// From cache (still valid).
    Cached,
    /// From an expired cache entry because the source failed (offline?).
    Stale,
    /// The source knows nothing about this call.
    NotFound,
    Failed,
    /// Not configured (e.g. no QRZ.com account entered).
    NotConfigured,
    /// Not asked now: the source allows only one request every few minutes (cached data
    /// shown if there is some).
    Throttled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceStatus {
    pub source: Source,
    pub state: SourceState,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub fetched_at: Option<DateTime<Utc>>,
}

/// The merged profile. `field_sources` tells for every filled field where it came from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OmProfile {
    #[serde(flatten)]
    pub data: PartialProfile,
    pub field_sources: BTreeMap<String, Source>,
    /// Position only known from the country (centre of the DXCC entity).
    pub position_is_approximate: bool,
}

/// The full Rufzeichen-360° answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Callsign360 {
    pub call: String,
    pub base_call: String,
    pub profile: OmProfile,
    /// Newest first.
    pub timeline: Vec<Activity>,
    pub sources: Vec<SourceStatus>,
}

impl Callsign360 {
    /// The most recent activity from any source ("zuletzt aktiv").
    pub fn last_activity(&self) -> Option<&Activity> {
        self.timeline.first()
    }

    /// Adds activities (e.g. QSOs from the own log) and keeps the order.
    pub fn add_activities(&mut self, mut activities: Vec<Activity>) {
        self.timeline.append(&mut activities);
        self.timeline.sort_by_key(|a| std::cmp::Reverse(a.at));
    }
}

/// Account data for a source that needs a login.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
    /// Service-specific extras (e.g. a Club Log API key, a certificate password).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct LookupConfig {
    pub qrz: Option<Credentials>,
    pub hamqth: Option<Credentials>,
    /// Personal aprs.fi API key (each user applies for their own, as aprs.fi asks).
    pub aprs_key: Option<String>,
    /// Directory for downloaded bulk lists (LoTW, eQSL, country file).
    pub data_dir: PathBuf,
    /// Timeout per source.
    pub timeout: Duration,
    /// Never touch the network (pure offline mode).
    pub offline: bool,
}

/// Storage for source results; implemented by the app (SQLite) or in memory.
pub trait Cache: Send + Sync {
    fn get(&self, source: &str, key: &str, allow_stale: bool) -> Option<(String, DateTime<Utc>)>;
    fn put(&self, source: &str, key: &str, payload: &str, ttl: chrono::Duration);
}

#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error("network: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{0}")]
    Service(String),
    #[error("unexpected answer: {0}")]
    Parse(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Context handed to every provider.
pub struct Ctx<'a> {
    pub http: &'a reqwest::Client,
    pub config: &'a LookupConfig,
}

/// One data source.
#[async_trait::async_trait]
pub trait Provider: Send + Sync {
    fn source(&self) -> Source;
    /// How long a result stays fresh in the cache. `None`: do not cache (local data).
    fn ttl(&self) -> Option<chrono::Duration>;
    /// Whether the provider can run with the current configuration.
    fn configured(&self, config: &LookupConfig) -> bool {
        let _ = config;
        true
    }
    /// Uses the network (skipped in offline mode).
    fn needs_network(&self) -> bool {
        true
    }
    /// Shortest time between two requests to the source, for all callsigns together
    /// (as the operator of the source asks).
    fn min_interval(&self) -> Option<std::time::Duration> {
        None
    }
    /// `Ok(None)`: the source has no data for this call.
    async fn fetch(
        &self,
        call: &callsign::Callsign,
        ctx: &Ctx<'_>,
    ) -> Result<Option<SourceResult>, LookupError>;
}

/// Runs all providers and merges their answers.
pub struct Engine {
    http: reqwest::Client,
    config: LookupConfig,
    providers: Vec<Box<dyn Provider>>,
    cache: Option<Arc<dyn Cache>>,
}

impl Engine {
    pub fn new(config: LookupConfig, cache: Option<Arc<dyn Cache>>) -> Result<Self, LookupError> {
        Self::with_providers(config, cache, default_providers())
    }

    pub fn with_providers(
        config: LookupConfig,
        cache: Option<Arc<dyn Cache>>,
        providers: Vec<Box<dyn Provider>>,
    ) -> Result<Self, LookupError> {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(config.timeout)
            .build()?;
        Ok(Self {
            http,
            config,
            providers,
            cache,
        })
    }

    pub fn config(&self) -> &LookupConfig {
        &self.config
    }

    /// Looks up a callsign in all sources.
    pub async fn lookup(&self, input: &str) -> Callsign360 {
        let parsed = callsign::parse(input).unwrap_or_else(|_| callsign::Callsign {
            full: callsign::normalize(input),
            base: callsign::normalize(input),
            prefix: None,
            suffixes: Vec::new(),
        });
        let ctx = Ctx {
            http: &self.http,
            config: &self.config,
        };
        let futures = self
            .providers
            .iter()
            .map(|p| self.run_one(p.as_ref(), &parsed, &ctx));
        let outcomes = futures::future::join_all(futures).await;

        let mut results = Vec::new();
        let mut sources = Vec::new();
        for (status, result) in outcomes {
            sources.push(status);
            if let Some(r) = result {
                results.push(r);
            }
        }
        assemble(&parsed, results, sources)
    }

    async fn run_one(
        &self,
        provider: &dyn Provider,
        call: &callsign::Callsign,
        ctx: &Ctx<'_>,
    ) -> (SourceStatus, Option<SourceResult>) {
        let source = provider.source();
        let status = |state, message: Option<String>, fetched_at| SourceStatus {
            source,
            state,
            message,
            fetched_at,
        };
        if !provider.configured(&self.config) {
            return (status(SourceState::NotConfigured, None, None), None);
        }
        let key = call.base.clone();
        let cached = |allow_stale: bool| -> Option<SourceResult> {
            let cache = self.cache.as_ref()?;
            provider.ttl()?;
            let (payload, _) = cache.get(source.id(), &key, allow_stale)?;
            serde_json::from_str::<Option<SourceResult>>(&payload)
                .ok()
                .flatten()
        };
        if let Some(hit) = cached(false) {
            let at = Some(hit.fetched_at);
            return (status(SourceState::Cached, None, at), Some(hit));
        }
        if provider.needs_network() && self.config.offline {
            return match cached(true) {
                Some(hit) => {
                    let at = Some(hit.fetched_at);
                    (
                        status(SourceState::Stale, Some("offline".into()), at),
                        Some(hit),
                    )
                }
                None => (
                    status(SourceState::Failed, Some("offline".into()), None),
                    None,
                ),
            };
        }
        if let Some(gap) = provider.min_interval() {
            if !take_request_slot(source.id(), gap) {
                let stale = cached(true);
                let at = stale.as_ref().map(|h| h.fetched_at);
                return (status(SourceState::Throttled, None, at), stale);
            }
        }
        let fetched = tokio::time::timeout(self.config.timeout, provider.fetch(call, ctx)).await;
        match fetched {
            Ok(Ok(result)) => {
                if let (Some(cache), Some(ttl)) = (&self.cache, provider.ttl()) {
                    if let Ok(payload) = serde_json::to_string(&result) {
                        cache.put(source.id(), &key, &payload, ttl);
                    }
                }
                match result {
                    Some(r) => {
                        let at = Some(r.fetched_at);
                        (status(SourceState::Fresh, None, at), Some(r))
                    }
                    None => (status(SourceState::NotFound, None, Some(Utc::now())), None),
                }
            }
            Ok(Err(e)) => self.fallback(source, e.to_string(), cached(true)),
            Err(_) => self.fallback(source, "timeout".into(), cached(true)),
        }
    }

    fn fallback(
        &self,
        source: Source,
        message: String,
        stale: Option<SourceResult>,
    ) -> (SourceStatus, Option<SourceResult>) {
        match stale {
            Some(hit) => (
                SourceStatus {
                    source,
                    state: SourceState::Stale,
                    message: Some(message),
                    fetched_at: Some(hit.fetched_at),
                },
                Some(hit),
            ),
            None => (
                SourceStatus {
                    source,
                    state: SourceState::Failed,
                    message: Some(message),
                    fetched_at: None,
                },
                None,
            ),
        }
    }
}

/// Whether a request to the source may go out now; remembers it if so. Kept across engine
/// rebuilds (new accounts), as the source counts per client.
fn take_request_slot(source: &'static str, gap: std::time::Duration) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    static LAST: OnceLock<Mutex<HashMap<&'static str, Instant>>> = OnceLock::new();
    let mut last = LAST
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    match last.get(source) {
        Some(t) if now.duration_since(*t) < gap => false,
        _ => {
            last.insert(source, now);
            true
        }
    }
}

/// Merges source results. Identity fields are taken from the most authoritative
/// source that has them (QRZ.com > HamQTH > POTA > country file).
pub fn assemble(
    call: &callsign::Callsign,
    mut results: Vec<SourceResult>,
    sources: Vec<SourceStatus>,
) -> Callsign360 {
    results.sort_by_key(|r| priority(r.source));
    let mut profile = OmProfile::default();
    let mut timeline = Vec::new();

    macro_rules! merge {
        ($($field:ident),* $(,)?) => {
            for r in &results {
                $(
                    if profile.data.$field.is_none() && r.profile.$field.is_some() {
                        profile.data.$field = r.profile.$field.clone();
                        profile.field_sources.insert(stringify!($field).to_string(), r.source);
                    }
                )*
            }
        };
    }
    merge!(
        name,
        qth,
        address,
        gridsquare,
        country,
        dxcc,
        cq_zone,
        itu_zone,
        continent,
        utc_offset,
        qsl_via,
        email,
        web,
        image_url,
        license_class,
        lotw_user,
        lotw_last_upload,
        eqsl_user,
        eqsl_ag,
        paper_qsl,
        pota_activations,
        pota_parks
    );

    // Position: from the locator if known, else from a source, else approximate.
    if let Some(sq) = profile
        .data
        .gridsquare
        .as_deref()
        .and_then(|g| rapport360_geo::parse_locator(g).ok())
    {
        let c = sq.center();
        profile.data.lat = Some(c.lat);
        profile.data.lon = Some(c.lon);
        if let Some(src) = profile.field_sources.get("gridsquare").copied() {
            profile.field_sources.insert("position".into(), src);
        }
    } else if let Some(r) = results.iter().find(|r| {
        r.source != Source::CountryFile && r.profile.lat.is_some() && r.profile.lon.is_some()
    }) {
        profile.data.lat = r.profile.lat;
        profile.data.lon = r.profile.lon;
        profile.field_sources.insert("position".into(), r.source);
    } else if let Some(r) = results.iter().find(|r| r.source == Source::CountryFile) {
        profile.data.lat = r.profile.lat;
        profile.data.lon = r.profile.lon;
        profile.position_is_approximate = profile.data.lat.is_some();
        profile.field_sources.insert("position".into(), r.source);
    }

    for r in &results {
        for c in &r.profile.other_calls {
            if !profile.data.other_calls.contains(c) && *c != call.base {
                profile.data.other_calls.push(c.clone());
            }
        }
        timeline.extend(r.activities.iter().cloned());
    }
    timeline.sort_by_key(|a| std::cmp::Reverse(a.at));

    let mut sources = sources;
    sources.sort_by_key(|s| s.source);
    Callsign360 {
        call: call.full.clone(),
        base_call: call.base.clone(),
        profile,
        timeline,
        sources,
    }
}

fn priority(source: Source) -> u8 {
    match source {
        Source::Qrz => 0,
        Source::HamQth => 1,
        Source::Bnetza => 2,
        Source::Pota => 3,
        Source::Lotw => 4,
        Source::Eqsl => 5,
        Source::PskReporter => 6,
        Source::OwnLog => 7,
        Source::CountryFile => 8,
        Source::Wwff => 9,
        Source::Aprs => 10,
    }
}

#[cfg(test)]
mod tests;
