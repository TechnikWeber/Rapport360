//! Tauri shell: translates UI calls into the shared application core.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rapport360_core::{Qso, QsoDraft, StationProfile};
use rapport360_lookup::Credentials;
use rapport360_lookup::calls::Suggestions;
use rapport360_rig::wsjtx::WsjtxSettings;
use rapport360_rig::{RigSettings, RigState};
use rapport360_service::http::{self, AssetFn, LanInfo, LanServer};
use rapport360_service::{
    AppInfo, BnetzaStatus, CmdError, CmdResult, Core, CredentialStore, LiveState, LocationGuess,
    LogResult, LookupView, MapData, Place, Prefill, ServiceCredentialsForm, ServiceStatus,
    StationSuggestions,
};
use rapport360_store::{ImportReport, Undone};
use rapport360_timeguard::{FixOutcome, FixStep, TimeStatus};
use rapport360_upload::{Service, ServiceSettings};
use tauri::{AppHandle, Manager, State};
use uuid::Uuid;

const KEYRING_SERVICE: &str = "rapport360";

/// Callbook accounts in the operating system's keychain (macOS Keychain,
/// Windows Credential Manager, Secret Service/KWallet/GNOME Keyring on Linux).
/// Read once per session and cached, so the keychain is never asked repeatedly.
/// Every keychain call runs on its own short-lived thread, so it can never
/// collide with the async runtime of the caller.
///
/// The keychain is only touched for services the user actually saved (listed in a
/// small marker file without any secrets), so people without accounts never see a
/// keychain or KWallet prompt when the app starts.
struct KeyringCredentials {
    cache: Mutex<HashMap<String, Option<Credentials>>>,
    marker: PathBuf,
}

impl KeyringCredentials {
    fn new(data_dir: &std::path::Path) -> Self {
        Self {
            cache: Mutex::new(HashMap::new()),
            marker: data_dir.join("keychain-services.txt"),
        }
    }

    fn saved(&self) -> Vec<String> {
        std::fs::read_to_string(&self.marker)
            .map(|s| {
                s.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn write_saved(&self, services: &[String]) {
        let _ = std::fs::write(&self.marker, services.join("\n"));
    }
}

fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    std::thread::spawn(f).join().ok()
}

impl CredentialStore for KeyringCredentials {
    fn get(&self, service: &str) -> Option<Credentials> {
        let mut cache = self.cache.lock().ok()?;
        if let Some(c) = cache.get(service) {
            return c.clone();
        }
        if !self.saved().iter().any(|s| s == service) {
            cache.insert(service.to_string(), None);
            return None;
        }
        let svc = service.to_string();
        let loaded = on_thread(move || {
            let entry = keyring::Entry::new(KEYRING_SERVICE, &svc).ok()?;
            serde_json::from_str::<Credentials>(&entry.get_password().ok()?).ok()
        })
        .flatten();
        cache.insert(service.to_string(), loaded.clone());
        loaded
    }

    fn set(&self, service: &str, credentials: &Credentials) -> Result<(), String> {
        let svc = service.to_string();
        let secret = serde_json::to_string(credentials).map_err(|e| e.to_string())?;
        on_thread(move || -> Result<(), String> {
            keyring::Entry::new(KEYRING_SERVICE, &svc)
                .and_then(|e| e.set_password(&secret))
                .map_err(|e| format!("keychain: {e}"))
        })
        .unwrap_or_else(|| Err("keychain thread failed".into()))?;
        self.cache
            .lock()
            .map_err(|e| e.to_string())?
            .insert(service.to_string(), Some(credentials.clone()));
        let mut saved = self.saved();
        if !saved.iter().any(|s| s == service) {
            saved.push(service.to_string());
            self.write_saved(&saved);
        }
        Ok(())
    }

    fn delete(&self, service: &str) -> Result<(), String> {
        let svc = service.to_string();
        on_thread(move || {
            if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, &svc) {
                let _ = e.delete_credential();
            }
        });
        self.cache
            .lock()
            .map_err(|e| e.to_string())?
            .insert(service.to_string(), None);
        let saved: Vec<String> = self.saved().into_iter().filter(|s| s != service).collect();
        self.write_saved(&saved);
        Ok(())
    }
}

struct AppState {
    core: Arc<Core>,
    lan: Mutex<Option<LanServer>>,
}

fn data_dir() -> PathBuf {
    directories::ProjectDirs::from("de", "Rapport360", "Rapport360")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".rapport360"))
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> CmdResult<AppInfo> {
    state.core.app_info()
}

#[tauri::command]
fn save_station(state: State<'_, AppState>, profile: StationProfile) -> CmdResult<()> {
    state.core.save_station(profile)
}

#[tauri::command]
fn novelty(
    state: State<'_, AppState>,
    args: rapport360_service::NoveltyArgs,
) -> CmdResult<Vec<rapport360_service::Novelty>> {
    state.core.novelty(args)
}

#[tauri::command]
fn set_call_note(state: State<'_, AppState>, callsign: String, note: String) -> CmdResult<()> {
    state.core.set_call_note(&callsign, &note)
}

#[tauri::command]
fn stations(state: State<'_, AppState>) -> CmdResult<Vec<StationProfile>> {
    state.core.stations()
}

#[tauri::command]
fn use_station(state: State<'_, AppState>, id: uuid::Uuid) -> CmdResult<()> {
    state.core.use_station(id)
}

#[tauri::command]
fn delete_station(state: State<'_, AppState>, id: uuid::Uuid) -> CmdResult<()> {
    state.core.delete_station(id)
}

#[tauri::command]
fn prefill(
    state: State<'_, AppState>,
    freq: Option<String>,
    band: Option<String>,
    mode: Option<String>,
    submode: Option<String>,
) -> Prefill {
    state.core.prefill(
        freq.as_deref(),
        band.as_deref(),
        mode.as_deref(),
        submode.as_deref(),
    )
}

#[tauri::command]
fn log_qso(state: State<'_, AppState>, draft: QsoDraft) -> CmdResult<LogResult> {
    state.core.log_qso(draft)
}

#[tauri::command]
fn recent(state: State<'_, AppState>, limit: Option<usize>) -> CmdResult<Vec<Qso>> {
    state.core.recent(limit.unwrap_or(50))
}

#[tauri::command]
fn delete_qso(state: State<'_, AppState>, id: Uuid) -> CmdResult<()> {
    state.core.delete_qso(id)
}

#[tauri::command]
fn undo(state: State<'_, AppState>) -> CmdResult<Option<Undone>> {
    state.core.undo()
}

#[tauri::command]
async fn lookup(state: State<'_, AppState>, callsign: String) -> CmdResult<LookupView> {
    let core = state.core.clone();
    core.lookup(&callsign).await
}

#[tauri::command]
async fn time_status(state: State<'_, AppState>) -> CmdResult<TimeStatus> {
    let core = state.core.clone();
    Ok(core.time_status().await)
}

#[tauri::command]
fn time_fix_steps(state: State<'_, AppState>) -> Vec<FixStep> {
    state.core.time_fix_steps()
}

#[tauri::command]
async fn time_fix(state: State<'_, AppState>, step_id: String) -> CmdResult<FixOutcome> {
    let core = state.core.clone();
    core.time_fix(&step_id).await
}

#[tauri::command]
fn map_data(state: State<'_, AppState>) -> CmdResult<MapData> {
    state.core.map_data()
}

#[tauri::command]
fn set_credentials(
    state: State<'_, AppState>,
    service: String,
    username: String,
    password: String,
) -> CmdResult<()> {
    state.core.set_credentials(&service, &username, &password)
}

#[tauri::command]
fn clear_credentials(state: State<'_, AppState>, service: String) -> CmdResult<()> {
    state.core.clear_credentials(&service)
}

#[tauri::command]
fn import_adif(state: State<'_, AppState>, path: PathBuf) -> CmdResult<ImportReport> {
    state.core.import_adif(&path)
}

#[tauri::command]
fn export_adif(state: State<'_, AppState>, path: PathBuf, charset: String) -> CmdResult<u64> {
    state.core.export_adif(&path, &charset)
}

#[tauri::command]
fn suggest_calls(state: State<'_, AppState>, prefix: String, limit: Option<usize>) -> Suggestions {
    state.core.suggest_calls(&prefix, limit.unwrap_or(8))
}

#[tauri::command]
fn get_qso(state: State<'_, AppState>, id: Uuid) -> CmdResult<Option<Qso>> {
    state.core.get_qso(id)
}

#[tauri::command]
fn update_qso(state: State<'_, AppState>, qso: Qso) -> CmdResult<Qso> {
    state.core.update_qso(qso)
}

#[tauri::command]
fn live_state(state: State<'_, AppState>) -> LiveState {
    state.core.live_state()
}

#[tauri::command]
fn bnetza_status(state: State<'_, AppState>) -> BnetzaStatus {
    state.core.bnetza_status()
}

#[tauri::command]
async fn update_bnetza(state: State<'_, AppState>, force: Option<bool>) -> CmdResult<BnetzaStatus> {
    let core = state.core.clone();
    core.update_bnetza(force.unwrap_or(false)).await
}

#[tauri::command]
async fn station_suggestions(
    state: State<'_, AppState>,
    callsign: String,
) -> CmdResult<StationSuggestions> {
    let core = state.core.clone();
    core.station_suggestions(&callsign).await
}

#[tauri::command]
async fn geolocate_ip(state: State<'_, AppState>) -> CmdResult<LocationGuess> {
    let core = state.core.clone();
    core.geolocate_ip().await
}

#[tauri::command]
async fn geocode(state: State<'_, AppState>, query: String) -> CmdResult<Vec<Place>> {
    let core = state.core.clone();
    core.geocode(&query).await
}

#[tauri::command]
fn upload_states(
    state: State<'_, AppState>,
    ids: Vec<uuid::Uuid>,
) -> CmdResult<Vec<rapport360_service::QsoUploadState>> {
    state.core.upload_states(&ids)
}

#[tauri::command]
fn upload_status(state: State<'_, AppState>) -> CmdResult<Vec<ServiceStatus>> {
    state.core.upload_status()
}

#[tauri::command]
fn save_service_settings(
    state: State<'_, AppState>,
    service: Service,
    settings: ServiceSettings,
) -> CmdResult<()> {
    state.core.save_service_settings(service, settings)
}

#[tauri::command]
fn set_service_credentials(
    state: State<'_, AppState>,
    service: Service,
    form: ServiceCredentialsForm,
) -> CmdResult<()> {
    state.core.set_service_credentials(service, form)
}

#[tauri::command]
fn clear_service_credentials(state: State<'_, AppState>, service: Service) -> CmdResult<()> {
    state.core.clear_service_credentials(service)
}

#[tauri::command]
fn upload_backlog(state: State<'_, AppState>, service: Service) -> CmdResult<usize> {
    state.core.upload_backlog(service)
}

#[tauri::command]
fn retry_uploads(state: State<'_, AppState>, service: Service) -> CmdResult<usize> {
    state.core.retry_uploads(service)
}

#[tauri::command]
async fn upload_now(state: State<'_, AppState>, service: Service) -> CmdResult<Vec<ServiceStatus>> {
    let core = state.core.clone();
    core.upload_now(service).await
}

#[tauri::command]
async fn lotw_download_confirmations(
    state: State<'_, AppState>,
) -> CmdResult<rapport360_service::ConfirmationReport> {
    let core = state.core.clone();
    core.lotw_download_confirmations().await
}

#[tauri::command]
async fn dcl_connect(state: State<'_, AppState>) -> CmdResult<String> {
    let core = state.core.clone();
    core.dcl_connect().await
}

#[tauri::command]
async fn dcl_check(state: State<'_, AppState>) -> CmdResult<rapport360_upload::dcl::TokenInfo> {
    let core = state.core.clone();
    core.dcl_check().await
}

#[tauri::command]
async fn qrz_check(state: State<'_, AppState>) -> CmdResult<String> {
    let core = state.core.clone();
    core.qrz_check().await
}

#[tauri::command]
fn rig_settings(state: State<'_, AppState>) -> RigSettings {
    state.core.rig_settings()
}

#[tauri::command]
async fn save_rig_settings(state: State<'_, AppState>, settings: RigSettings) -> CmdResult<()> {
    let core = state.core.clone();
    core.save_rig_settings(settings)
}

#[tauri::command]
fn rig_state(state: State<'_, AppState>) -> Option<RigState> {
    state.core.rig_state()
}

#[tauri::command]
async fn rig_models(state: State<'_, AppState>) -> CmdResult<Vec<(u32, String, String)>> {
    let core = state.core.clone();
    tokio::task::spawn_blocking(move || core.rig_models())
        .await
        .map_err(|e| CmdError::msg(e.to_string()))
}

#[tauri::command]
fn wsjtx_settings(state: State<'_, AppState>) -> WsjtxSettings {
    state.core.wsjtx_settings()
}

#[tauri::command]
async fn save_wsjtx_settings(state: State<'_, AppState>, settings: WsjtxSettings) -> CmdResult<()> {
    let core = state.core.clone();
    core.save_wsjtx_settings(settings)
}

/// UI files for the LAN page: the app's embedded assets, or `ui/dist` in development.
fn assets(app: &AppHandle) -> AssetFn {
    let handle = app.clone();
    let dev_dist = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/dist");
    let fallback = http::dir_assets(dev_dist);
    Arc::new(move |path: &str| {
        handle
            .asset_resolver()
            .get(path.to_string())
            .map(|a| (a.bytes().to_vec(), a.mime_type().to_string()))
            .or_else(|| fallback(path))
    })
}

#[tauri::command]
async fn lan_start(
    app: AppHandle,
    state: State<'_, AppState>,
    port: Option<u16>,
) -> CmdResult<LanInfo> {
    if let Some(running) = state
        .lan
        .lock()
        .map_err(|e| CmdError::msg(e.to_string()))?
        .as_ref()
    {
        return Ok(running.info.clone());
    }
    let server = http::start(state.core.clone(), port.unwrap_or(3600), assets(&app)).await?;
    let info = server.info.clone();
    *state.lan.lock().map_err(|e| CmdError::msg(e.to_string()))? = Some(server);
    Ok(info)
}

#[tauri::command]
fn lan_stop(state: State<'_, AppState>) -> CmdResult<()> {
    if let Some(server) = state
        .lan
        .lock()
        .map_err(|e| CmdError::msg(e.to_string()))?
        .take()
    {
        server.stop();
    }
    Ok(())
}

#[tauri::command]
fn lan_status(state: State<'_, AppState>) -> CmdResult<Option<LanInfo>> {
    Ok(state
        .lan
        .lock()
        .map_err(|e| CmdError::msg(e.to_string()))?
        .as_ref()
        .map(|s| s.info.clone()))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = data_dir();
            let core = Core::open(dir.clone(), Arc::new(KeyringCredentials::new(&dir)))
                .map_err(|e| Box::<dyn std::error::Error>::from(e.message))?;
            let background = core.clone();
            tauri::async_runtime::spawn(async move { background.start_background() });
            app.manage(AppState {
                core,
                lan: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            save_station,
            stations,
            novelty,
            set_call_note,
            use_station,
            delete_station,
            prefill,
            log_qso,
            recent,
            delete_qso,
            undo,
            lookup,
            time_status,
            time_fix_steps,
            time_fix,
            map_data,
            set_credentials,
            clear_credentials,
            import_adif,
            export_adif,
            lan_start,
            lan_stop,
            lan_status,
            suggest_calls,
            get_qso,
            update_qso,
            live_state,
            bnetza_status,
            update_bnetza,
            station_suggestions,
            geolocate_ip,
            geocode,
            upload_status,
            upload_states,
            save_service_settings,
            set_service_credentials,
            clear_service_credentials,
            upload_backlog,
            retry_uploads,
            upload_now,
            lotw_download_confirmations,
            dcl_connect,
            dcl_check,
            qrz_check,
            rig_settings,
            save_rig_settings,
            rig_state,
            rig_models,
            wsjtx_settings,
            save_wsjtx_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Rapport360");
}
