//! Application core shared by every front end: the Tauri desktop/mobile app,
//! the built-in LAN logging page and (later) the headless server mode.
//!
//! All operations of the UI live here once; front ends only translate calls.

mod calls;
pub mod http;
mod radio;
mod setup;
mod uploads;

pub use calls::BnetzaStatus;
pub use radio::{LiveState, WsjtxLive};
pub use setup::{LocationGuess, LocatorSuggestion, Place, StationSuggestions};
pub use uploads::{
    ConfirmationReport, QsoUploadState, ServiceCredentialsForm, ServiceStatus, UploadSummary,
};

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, SystemTime};

use chrono::{DateTime, Utc};
use rapport360_adif::Charset;
use rapport360_core::{
    Issue, Qso, QsoDraft, StationProfile, band, bandplan, callsign, freq, mode,
    validate::{IssueCode, Severity},
};
use rapport360_dxcc::CtyDb;
use rapport360_geo::{LatLon, bearing_deg, distance_km, long_path_km, parse_locator};
use rapport360_lookup::{
    Activity, ActivityKind, Cache, Callsign360, Credentials, Engine, LookupConfig, Source,
};
use rapport360_store::{ImportOptions, ImportReport, Neighbor, SharedHistory, Store, Undone};
use rapport360_timeguard::{FixOutcome, FixStep, TimeStatus};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Error type for every command: a message plus validation issues (if any).
#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct CmdError {
    pub message: String,
    #[serde(default)]
    pub issues: Vec<Issue>,
}

impl CmdError {
    pub fn msg(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            issues: Vec::new(),
        }
    }
}

impl From<rapport360_store::StoreError> for CmdError {
    fn from(e: rapport360_store::StoreError) -> Self {
        Self::msg(e.to_string())
    }
}

impl From<std::io::Error> for CmdError {
    fn from(e: std::io::Error) -> Self {
        Self::msg(e.to_string())
    }
}

pub type CmdResult<T> = Result<T, CmdError>;

/// Where account data for callbooks is kept (OS keychain in the app,
/// environment variables in the CLI, memory in tests).
pub trait CredentialStore: Send + Sync {
    fn get(&self, service: &str) -> Option<Credentials>;
    fn set(&self, service: &str, credentials: &Credentials) -> Result<(), String>;
    fn delete(&self, service: &str) -> Result<(), String>;
}

/// Credentials kept only in memory.
#[derive(Default)]
pub struct MemoryCredentials(Mutex<std::collections::HashMap<String, Credentials>>);

impl CredentialStore for MemoryCredentials {
    fn get(&self, service: &str) -> Option<Credentials> {
        self.0.lock().ok()?.get(service).cloned()
    }
    fn set(&self, service: &str, credentials: &Credentials) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|e| e.to_string())?
            .insert(service.to_string(), credentials.clone());
        Ok(())
    }
    fn delete(&self, service: &str) -> Result<(), String> {
        self.0.lock().map_err(|e| e.to_string())?.remove(service);
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInfo {
    pub version: String,
    pub qso_count: u64,
    pub station: Option<StationProfile>,
    pub credentials: CredentialFlags,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CredentialFlags {
    pub qrz: bool,
    pub hamqth: bool,
    #[serde(default)]
    pub aprsfi: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prefill {
    pub freq_hz: Option<u64>,
    pub band: Option<String>,
    pub mode: Option<String>,
    pub submode: Option<String>,
    pub report: Option<String>,
    pub mode_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogResult {
    pub qso: Qso,
    pub issues: Vec<Issue>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathInfo {
    pub distance_km: f64,
    pub bearing_deg: f64,
    pub long_path_km: f64,
}

/// Arguments of [`Core::novelty`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NoveltyArgs {
    pub call: String,
    pub band: Option<String>,
    pub mode: Option<String>,
    pub submode: Option<String>,
    pub dok: Option<String>,
    pub grid: Option<String>,
}

/// A "new one": `dxcc`, `dxcc_band`, `dxcc_mode`, `dok`, `grid` or `mode`, with what is new.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Novelty {
    pub kind: String,
    pub detail: String,
}

impl Novelty {
    fn new(kind: &str, detail: String) -> Self {
        Self {
            kind: kind.into(),
            detail,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LookupView {
    pub r360: Callsign360,
    pub history: SharedHistory,
    pub neighbors: Vec<Neighbor>,
    pub same_dok: Vec<String>,
    pub heard_by_known: Vec<String>,
    pub path: Option<PathInfo>,
    /// Your own note about the station.
    pub note: Option<String>,
}

/// Notes belong to the base callsign: DL1ABC/P shares DL1ABC's note.
fn note_key(call: &str) -> String {
    format!("note:{}", callsign::base_call(&callsign::normalize(call)))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapPoint {
    pub id: Uuid,
    pub call: String,
    pub lat: f64,
    pub lon: f64,
    pub start: DateTime<Utc>,
    pub band: Option<String>,
    pub mode: String,
    pub distance_km: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapData {
    pub home: Option<LatLon>,
    pub points: Vec<MapPoint>,
}

/// The shared core.
pub struct Core {
    store: Arc<Mutex<Store>>,
    engine: RwLock<Arc<Engine>>,
    credentials: Arc<dyn CredentialStore>,
    data_dir: PathBuf,
    cty: Mutex<Option<(SystemTime, Arc<CtyDb>)>>,
    http: reqwest::Client,
    calls: RwLock<rapport360_lookup::calls::CallIndex>,
    bnetza_job: Mutex<calls::JobState>,
    upload_wake: tokio::sync::Notify,
    upload_errors: Mutex<std::collections::HashMap<rapport360_upload::Service, String>>,
    radio: Mutex<radio::RadioRuntime>,
    log_version: std::sync::atomic::AtomicU64,
}

struct StoreCache(Arc<Mutex<Store>>);

impl Cache for StoreCache {
    fn get(&self, source: &str, key: &str, allow_stale: bool) -> Option<(String, DateTime<Utc>)> {
        self.0
            .lock()
            .ok()?
            .cache_get(source, key, allow_stale)
            .ok()
            .flatten()
    }
    fn put(&self, source: &str, key: &str, payload: &str, ttl: chrono::Duration) {
        if let Ok(s) = self.0.lock() {
            let _ = s.cache_put(source, key, payload, ttl);
        }
    }
}

impl Core {
    /// Opens the log in `data_dir` (created if missing) and makes a daily backup.
    pub fn open(data_dir: PathBuf, credentials: Arc<dyn CredentialStore>) -> CmdResult<Arc<Self>> {
        std::fs::create_dir_all(&data_dir)?;
        let store = Arc::new(Mutex::new(Store::open(&data_dir.join("log.sqlite"))?));
        let engine = build_engine(&data_dir, &store, credentials.as_ref())?;
        let http = rapport360_upload::http_client().map_err(|e| CmdError::msg(e.to_string()))?;
        let core = Arc::new(Self {
            store,
            engine: RwLock::new(Arc::new(engine)),
            credentials,
            data_dir,
            cty: Mutex::new(None),
            http,
            calls: RwLock::new(Default::default()),
            bnetza_job: Mutex::new(Default::default()),
            upload_wake: tokio::sync::Notify::new(),
            upload_errors: Mutex::new(Default::default()),
            radio: Mutex::new(Default::default()),
            log_version: std::sync::atomic::AtomicU64::new(0),
        });
        if let Err(e) = core.backup_if_due(Duration::from_secs(24 * 3600), 14) {
            eprintln!("backup failed: {e}");
        }
        Ok(core)
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn store(&self) -> std::sync::MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn engine(&self) -> Arc<Engine> {
        self.engine
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Reads a JSON setting (default if missing or unreadable).
    fn json_setting<T: serde::de::DeserializeOwned + Default>(&self, key: &str) -> T {
        self.store()
            .setting(key)
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_str(&v).ok())
            .unwrap_or_default()
    }

    fn save_json_setting<T: Serialize>(&self, key: &str, value: &T) -> CmdResult<()> {
        let text = serde_json::to_string(value).map_err(|e| CmdError::msg(e.to_string()))?;
        self.store().set_setting(key, &text)?;
        Ok(())
    }

    /// Something in the log changed: the UI reloads, suggestions learn.
    fn log_changed(&self) {
        self.log_version
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// Starts everything that runs in the background: upload worker, rig
    /// control, WSJT-X listener, the suggestion index and list updates.
    pub fn start_background(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move { me.upload_worker().await });
        let me = self.clone();
        tokio::task::spawn_blocking(move || me.rebuild_call_index());
        self.restart_rig();
        self.restart_wsjtx();
        let me = self.clone();
        tokio::spawn(async move { me.refresh_bnetza_if_old().await });
    }

    pub fn app_info(&self) -> CmdResult<AppInfo> {
        let store = self.store();
        Ok(AppInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            qso_count: store.count()?,
            station: store.default_station()?,
            credentials: CredentialFlags {
                qrz: self.credentials.get("qrz").is_some(),
                hamqth: self.credentials.get("hamqth").is_some(),
                aprsfi: self.credentials.get("aprsfi").is_some(),
            },
            data_dir: self.data_dir.display().to_string(),
        })
    }

    pub fn stations(&self) -> CmdResult<Vec<StationProfile>> {
        Ok(self.store().stations()?)
    }

    /// Switches the profile new QSOs are logged with.
    pub fn use_station(&self, id: Uuid) -> CmdResult<()> {
        if !self.store().set_default_station(id)? {
            return Err(CmdError::msg("unknown station profile"));
        }
        Ok(())
    }

    pub fn delete_station(&self, id: Uuid) -> CmdResult<()> {
        Ok(self.store().delete_station(id)?)
    }

    pub fn save_station(&self, mut profile: StationProfile) -> CmdResult<()> {
        profile.station_callsign = callsign::normalize(&profile.station_callsign);
        if profile.station_callsign.is_empty() {
            return Err(CmdError::msg("station callsign missing"));
        }
        if profile.id.is_nil() {
            profile.id = Uuid::now_v7();
        }
        if let Some(g) = profile.my_gridsquare.as_mut() {
            *g = g.trim().to_string();
        }
        self.store().save_station(&profile, true)?;
        Ok(())
    }

    /// What the form should show for the current frequency/band/mode.
    pub fn prefill(
        &self,
        freq_text: Option<&str>,
        band_name: Option<&str>,
        mode_name: Option<&str>,
        submode: Option<&str>,
    ) -> Prefill {
        let freq_hz = freq_text.and_then(freq::parse_user_freq);
        let band = freq_hz
            .and_then(band::band_for_hz)
            .map(|b| b.name.clone())
            .or_else(|| band_name.and_then(band::canonical_band).map(str::to_string));
        let (mode, submode, reason) = match mode_name.and_then(|m| mode::normalize(m, submode)) {
            Some(n) => (Some(n.mode), n.submode, None),
            None => match freq_hz.and_then(bandplan::suggest_mode) {
                Some(s) => (
                    Some(s.mode.to_string()),
                    s.submode.map(str::to_string),
                    Some(format!("{:?}", s.reason).to_lowercase()),
                ),
                None => (None, None, None),
            },
        };
        let report = mode
            .as_deref()
            .map(|m| mode::default_report(m, submode.as_deref()).to_string());
        Prefill {
            freq_hz,
            band,
            mode,
            submode,
            report,
            mode_reason: reason,
        }
    }

    pub fn log_qso(&self, mut draft: QsoDraft) -> CmdResult<LogResult> {
        // Logged before the lookup answered (a quick Enter): name and QTH from the log and the
        // BNetzA list, which need no network.
        let empty = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
        if empty(&draft.name) || empty(&draft.qth) {
            let base = rapport360_core::callsign::base_call(&draft.call);
            let (name, qth) = self
                .calls
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .known(&base);
            if empty(&draft.name) {
                draft.name = name;
            }
            if empty(&draft.qth) {
                draft.qth = qth;
            }
        }
        let station = self.store().default_station()?;
        let (mut qso, mut issues) =
            draft
                .into_qso(station.as_ref(), Utc::now())
                .map_err(|issues| CmdError {
                    message: "invalid".into(),
                    issues,
                })?;
        self.enrich_dxcc(&mut qso);
        let mut store = self.store();
        if let Some(dup) = store.find_duplicate(&qso, chrono::Duration::minutes(2))? {
            issues.push(Issue::new(
                Severity::Info,
                IssueCode::PossibleDuplicate,
                Some("CALL"),
                format!("possible duplicate of {} at {}", dup.call, dup.start),
            ));
        }
        store.insert_qso(&qso)?;
        drop(store);
        self.after_new_qso(&qso);
        Ok(LogResult { qso, issues })
    }

    pub fn recent(&self, limit: usize) -> CmdResult<Vec<Qso>> {
        Ok(self.store().recent(limit.min(5000))?)
    }

    pub fn delete_qso(&self, id: Uuid) -> CmdResult<()> {
        self.store().delete_qso(id)?;
        self.refresh_worked_calls();
        Ok(())
    }

    pub fn undo(&self) -> CmdResult<Option<Undone>> {
        let undone = self.store().undo()?;
        self.refresh_worked_calls();
        Ok(undone)
    }

    /// Saves an edited QSO (undoable). Services that already have the QSO are
    /// not changed automatically.
    pub fn update_qso(&self, mut qso: Qso) -> CmdResult<Qso> {
        qso.call = callsign::normalize(&qso.call);
        if qso.call.is_empty() {
            return Err(CmdError {
                message: "invalid".into(),
                issues: vec![Issue::error(IssueCode::MissingCall, Some("CALL"), "")],
            });
        }
        if let Some(b) = qso.band.as_deref() {
            match band::canonical_band(b) {
                Some(c) => qso.band = Some(c.to_string()),
                None => {
                    return Err(CmdError {
                        message: "invalid".into(),
                        issues: vec![Issue::error(IssueCode::UnknownBand, Some("BAND"), b)],
                    });
                }
            }
        }
        if let Some(n) = mode::normalize(&qso.mode, qso.submode.as_deref()) {
            qso.mode = n.mode;
            qso.submode = n.submode;
        }
        if let Some(old) = self.store().get_qso(qso.id)? {
            self.reupload_changed(&old, &mut qso);
        }
        self.store().update_qso(&qso)?;
        self.refresh_worked_calls();
        Ok(qso)
    }

    pub fn get_qso(&self, id: Uuid) -> CmdResult<Option<Qso>> {
        Ok(self.store().get_qso(id)?)
    }

    /// Rufzeichen-360° plus everything from the own log.
    pub async fn lookup(self: &Arc<Self>, call: &str) -> CmdResult<LookupView> {
        let engine = self.engine();
        let mut r360 = engine.lookup(call).await;
        // A lookup may have downloaded a list (LoTW, eQSL): refresh the suggestions.
        self.rebuild_index_if_lists_changed();
        let (history, station) = {
            let store = self.store();
            (store.history(call, 10)?, store.default_station()?)
        };

        // Own QSOs become part of the chronological timeline.
        let own: Vec<Activity> = history
            .qsos
            .iter()
            .map(|q| Activity {
                at: q.start,
                date_only: false,
                source: Source::OwnLog,
                kind: ActivityKind::OwnQso,
                title: format!(
                    "QSO {} {} {}/{}",
                    q.band.as_deref().unwrap_or(""),
                    q.submode.as_deref().unwrap_or(&q.mode),
                    q.rst_sent.as_deref().unwrap_or(""),
                    q.rst_rcvd.as_deref().unwrap_or("")
                ),
                band: q.band.clone(),
                mode: Some(q.submode.clone().unwrap_or_else(|| q.mode.clone())),
                freq_hz: q.freq_hz,
                reference: None,
                url: None,
            })
            .collect();
        r360.add_activities(own);

        let their_pos = r360
            .profile
            .data
            .lat
            .zip(r360.profile.data.lon)
            .map(|(lat, lon)| LatLon::new(lat, lon))
            .or_else(|| {
                history
                    .qsos
                    .iter()
                    .find_map(|q| q.gridsquare.as_deref().and_then(|g| parse_locator(g).ok()))
                    .map(|s| s.center())
            });
        let my_pos = station
            .as_ref()
            .and_then(|s| s.my_gridsquare.as_deref())
            .and_then(|g| parse_locator(g).ok())
            .map(|s| s.center());
        let path = my_pos.zip(their_pos).map(|(a, b)| PathInfo {
            distance_km: distance_km(a, b),
            bearing_deg: bearing_deg(a, b),
            long_path_km: long_path_km(a, b),
        });

        let heard_by: Vec<String> = r360
            .timeline
            .iter()
            .filter(|a| a.kind == ActivityKind::Heard)
            .filter_map(|a| a.reference.clone())
            .collect();
        let dok = history.qsos.iter().find_map(|q| q.dok.clone());
        let store = self.store();
        let neighbors = match their_pos.filter(|_| !r360.profile.position_is_approximate) {
            Some(pos) => store.neighbors(pos, 30.0, call, 5)?,
            None => Vec::new(),
        };
        let same_dok = match &dok {
            Some(d) => store.same_dok(d, call, 6)?,
            None => Vec::new(),
        };
        let heard_by_known = store.known_calls(&heard_by)?;
        let note = store
            .setting(&note_key(&r360.call))?
            .filter(|n| !n.trim().is_empty());
        Ok(LookupView {
            r360,
            history,
            neighbors,
            same_dok,
            heard_by_known,
            path,
            note,
        })
    }

    /// Your own note about a station, shown with every lookup ("son is called Max").
    pub fn set_call_note(&self, call: &str, note: &str) -> CmdResult<()> {
        let key = note_key(call);
        let store = self.store();
        if note.trim().is_empty() {
            store.delete_setting(&key)?;
        } else {
            store.set_setting(&key, note.trim())?;
        }
        Ok(())
    }

    pub async fn time_status(&self) -> TimeStatus {
        tokio::task::spawn_blocking(|| {
            rapport360_timeguard::check(
                rapport360_timeguard::DEFAULT_SERVERS,
                Duration::from_secs(3),
            )
        })
        .await
        .unwrap_or_else(|_| TimeStatus {
            offset_ms: None,
            level: rapport360_timeguard::Level::Unknown,
            samples: Vec::new(),
            errors: Vec::new(),
            checked_at: Utc::now(),
        })
    }

    pub fn time_fix_steps(&self) -> Vec<FixStep> {
        rapport360_timeguard::fix_steps(rapport360_timeguard::detect_service())
    }

    /// Runs a fix step by id (never over the network; see [`http`]).
    pub async fn time_fix(&self, step_id: &str) -> CmdResult<FixOutcome> {
        let step = self
            .time_fix_steps()
            .into_iter()
            .find(|s| s.id == step_id)
            .ok_or_else(|| CmdError::msg(format!("unknown fix step {step_id}")))?;
        tokio::task::spawn_blocking(move || rapport360_timeguard::run_fix(&step))
            .await
            .map_err(|e| CmdError::msg(e.to_string()))?
            .map_err(CmdError::from)
    }

    pub fn map_data(&self) -> CmdResult<MapData> {
        let store = self.store();
        let home = store
            .default_station()?
            .and_then(|s| s.my_gridsquare)
            .and_then(|g| parse_locator(&g).ok())
            .map(|s| s.center());
        let points = store
            .all()?
            .into_iter()
            .filter_map(|q| {
                let pos = parse_locator(q.gridsquare.as_deref()?).ok()?.center();
                Some(MapPoint {
                    id: q.id,
                    distance_km: home.map(|h| distance_km(h, pos)),
                    call: q.call,
                    lat: pos.lat,
                    lon: pos.lon,
                    start: q.start,
                    band: q.band,
                    mode: q.submode.unwrap_or(q.mode),
                })
            })
            .collect();
        Ok(MapData { home, points })
    }

    pub fn set_credentials(&self, service: &str, username: &str, password: &str) -> CmdResult<()> {
        if !matches!(service, "qrz" | "hamqth" | "aprsfi") {
            return Err(CmdError::msg("unknown service"));
        }
        self.credentials
            .set(
                service,
                &Credentials {
                    username: username.trim().to_string(),
                    password: password.to_string(),
                    ..Default::default()
                },
            )
            .map_err(CmdError::msg)?;
        self.rebuild_engine()
    }

    pub fn clear_credentials(&self, service: &str) -> CmdResult<()> {
        self.credentials.delete(service).map_err(CmdError::msg)?;
        self.rebuild_engine()
    }

    fn rebuild_engine(&self) -> CmdResult<()> {
        let engine = build_engine(&self.data_dir, &self.store, self.credentials.as_ref())?;
        *self.engine.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(engine);
        Ok(())
    }

    pub fn import_adif(&self, path: &Path) -> CmdResult<ImportReport> {
        let bytes = std::fs::read(path)?;
        let mut store = self.store();
        let station = store.default_station()?;
        let report = store.import_adif(
            &bytes,
            &ImportOptions {
                station,
                skip_duplicates: true,
            },
        )?;
        drop(store);
        self.refresh_worked_calls();
        Ok(report)
    }

    pub fn export_adif(&self, path: &Path, charset: &str) -> CmdResult<u64> {
        let charset = match charset {
            "utf8" => Charset::Utf8CharLength,
            "utf8-bytes" => Charset::Utf8ByteLength,
            _ => Charset::AsciiTransliterate,
        };
        let store = self.store();
        let text = store.export_adif(charset)?;
        let tmp = path.with_extension("adi.part");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(store.count()?)
    }

    /// Keeps `keep` daily backup generations in `<data_dir>/backups`.
    pub fn backup_if_due(&self, every: Duration, keep: usize) -> CmdResult<Option<PathBuf>> {
        let dir = self.data_dir.join("backups");
        std::fs::create_dir_all(&dir)?;
        let mut existing: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(&dir)?
            .filter_map(Result::ok)
            .filter(|e| e.file_name().to_string_lossy().ends_with(".sqlite"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        existing.sort();
        let due = existing
            .last()
            .is_none_or(|(t, _)| SystemTime::now().duration_since(*t).unwrap_or_default() >= every);
        if !due || self.store().count()? == 0 {
            return Ok(None);
        }
        let path = dir.join(format!("log-{}.sqlite", Utc::now().format("%Y%m%d-%H%M%S")));
        self.store().backup_to(&path)?;
        existing.push((SystemTime::now(), path.clone()));
        while existing.len() > keep {
            let (_, old) = existing.remove(0);
            let _ = std::fs::remove_file(old);
        }
        Ok(Some(path))
    }

    /// Fills country, DXCC, zones and continent from the country file, if it
    /// was downloaded already (by a lookup). Never overwrites existing values.
    /// "New one" hints for a station on a band and mode, from the own log only.
    pub fn novelty(&self, q: NoveltyArgs) -> CmdResult<Vec<Novelty>> {
        let call = callsign::normalize(&q.call);
        if call.len() < 3 {
            return Ok(Vec::new());
        }
        let resolved = self.cty().and_then(|db| db.resolve(&call));
        let band = q
            .band
            .as_deref()
            .and_then(band::canonical_band)
            .map(str::to_string);
        let norm = q
            .mode
            .as_deref()
            .and_then(|m| mode::normalize(m, q.submode.as_deref()));
        let grid4 = q
            .grid
            .as_deref()
            .map(str::trim)
            .filter(|g| g.len() >= 4)
            .map(|g| g[..4].to_ascii_uppercase());
        let vhf = matches!(
            band.as_deref(),
            Some("6m" | "4m" | "2m" | "1.25m" | "70cm" | "33cm" | "23cm" | "13cm")
        );
        let counts = self
            .store()
            .novelty_counts(&rapport360_store::NoveltyQuery {
                dxcc: resolved.as_ref().map(|r| r.entity.dxcc),
                band: band.clone(),
                mode: norm.as_ref().map(|n| n.mode.clone()),
                submode: norm.as_ref().and_then(|n| n.submode.clone()),
                dok: q.dok.clone().filter(|d| !d.trim().is_empty()),
                grid4: grid4.clone().filter(|_| vhf),
            })?;
        let mut out = Vec::new();
        if counts.total == 0 {
            return Ok(out); // an empty log: everything would be new
        }
        if let Some(r) = &resolved {
            let country = r.entity.name.clone();
            if counts.dxcc == 0 {
                out.push(Novelty::new("dxcc", country));
            } else {
                if let Some(b) = &band {
                    if counts.dxcc_band == 0 {
                        out.push(Novelty::new("dxcc_band", format!("{country} · {b}")));
                    }
                }
                if let Some(n) = &norm {
                    let cat = mode::category(&n.mode, n.submode.as_deref());
                    if !counts
                        .dxcc_modes
                        .iter()
                        .any(|m| mode::category(m, None) == cat)
                    {
                        out.push(Novelty::new("dxcc_mode", format!("{country} · {cat:?}")));
                    }
                }
            }
        }
        if q.dok.as_deref().is_some_and(|d| !d.trim().is_empty()) && counts.dok == 0 {
            out.push(Novelty::new(
                "dok",
                q.dok.clone().unwrap_or_default().to_uppercase(),
            ));
        }
        if let (Some(g), Some(b)) = (&grid4, &band) {
            if vhf && counts.grid_band == 0 {
                out.push(Novelty::new("grid", format!("{g} · {b}")));
            }
        }
        if let Some(n) = &norm {
            if counts.mode == 0 {
                out.push(Novelty::new(
                    "mode",
                    n.submode.clone().unwrap_or_else(|| n.mode.clone()),
                ));
            }
        }
        Ok(out)
    }

    fn enrich_dxcc(&self, qso: &mut Qso) {
        let Some(db) = self.cty() else { return };
        let Some(r) = db.resolve(&qso.call) else {
            return;
        };
        // WAE-only entities (e.g. European Turkey) carry their DXCC entity's code.
        qso.dxcc.get_or_insert(r.entity.dxcc);
        qso.country.get_or_insert_with(|| r.entity.name.clone());
        qso.cq_zone.get_or_insert(r.cq_zone);
        qso.itu_zone.get_or_insert(r.itu_zone);
        qso.continent.get_or_insert_with(|| r.continent.clone());
    }

    fn cty(&self) -> Option<Arc<CtyDb>> {
        let path = self.data_dir.join("lists").join("cty.csv");
        let modified = std::fs::metadata(&path).ok()?.modified().ok()?;
        let mut guard = self.cty.lock().ok()?;
        if let Some((stamp, db)) = guard.as_ref() {
            if *stamp == modified {
                return Some(db.clone());
            }
        }
        let bytes = std::fs::read(&path).ok()?;
        let db = Arc::new(CtyDb::parse_csv(&String::from_utf8_lossy(&bytes)).ok()?);
        *guard = Some((modified, db.clone()));
        Some(db)
    }
}

fn build_engine(
    data_dir: &Path,
    store: &Arc<Mutex<Store>>,
    credentials: &dyn CredentialStore,
) -> CmdResult<Engine> {
    let config = LookupConfig {
        qrz: credentials.get("qrz"),
        hamqth: credentials.get("hamqth"),
        aprs_key: credentials.get("aprsfi").map(|c| c.password),
        data_dir: data_dir.join("lists"),
        timeout: Duration::from_secs(8),
        offline: false,
    };
    let cache: Arc<dyn Cache> = Arc::new(StoreCache(store.clone()));
    Engine::new(config, Some(cache)).map_err(|e| CmdError::msg(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> (Arc<Core>, PathBuf) {
        let dir = std::env::temp_dir().join(format!("r360-core-{}", Uuid::now_v7()));
        let core = Core::open(dir.clone(), Arc::new(MemoryCredentials::default())).unwrap();
        (core, dir)
    }

    #[test]
    fn prefill_from_frequency_and_mode() {
        let (core, dir) = core();
        let p = core.prefill(Some("14,074"), None, None, None);
        assert_eq!(p.band.as_deref(), Some("20m"));
        assert_eq!(p.mode.as_deref(), Some("FT8"));
        assert_eq!(p.report.as_deref(), Some("-10"));
        let p = core.prefill(None, Some("40M"), Some("cw"), None);
        assert_eq!(
            (p.band.as_deref(), p.mode.as_deref(), p.report.as_deref()),
            (Some("40m"), Some("CW"), Some("599"))
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn log_station_map_and_backup() {
        let (core, dir) = core();
        let mut st = StationProfile::new("Home", "dk9xx");
        st.id = Uuid::nil();
        st.my_gridsquare = Some("JO62QM".into());
        core.save_station(st).unwrap();
        let r = core
            .log_qso(QsoDraft {
                call: "ok1rr".into(),
                band: Some("40m".into()),
                mode: Some("SSB".into()),
                gridsquare: Some("JO70".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(r.qso.station_callsign.as_deref(), Some("DK9XX"));
        let err = core.log_qso(QsoDraft::default()).unwrap_err();
        assert!(!err.issues.is_empty());

        let map = core.map_data().unwrap();
        assert!(map.home.is_some());
        assert_eq!(map.points.len(), 1);
        assert!(map.points[0].distance_km.unwrap() > 200.0);

        let info = core.app_info().unwrap();
        assert_eq!(info.qso_count, 1);
        assert_eq!(info.station.unwrap().station_callsign, "DK9XX");

        let b = core.backup_if_due(Duration::from_secs(0), 2).unwrap();
        assert!(b.unwrap().exists());
        assert_eq!(core.undo().unwrap().unwrap().call, "OK1RR");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn credentials_rebuild_engine() {
        let (core, dir) = core();
        core.set_credentials("hamqth", "me", "secret").unwrap();
        assert!(core.app_info().unwrap().credentials.hamqth);
        core.clear_credentials("hamqth").unwrap();
        assert!(!core.app_info().unwrap().credentials.hamqth);
        assert!(core.set_credentials("other", "a", "b").is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
