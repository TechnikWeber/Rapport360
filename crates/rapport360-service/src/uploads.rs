//! Upload centre: settings, accounts, the outage-tolerant queue and its worker.

use std::sync::Arc;
use std::time::Duration;

use chrono::{NaiveDate, Utc};
use rapport360_lookup::Credentials;
use rapport360_store::{QueueCounts, QueueFailure};
use rapport360_upload::{
    BatchError, ItemResult, Service, ServiceSettings, UploadSettings, dcl, lotw, qrz,
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{CmdError, CmdResult, Core};
use rapport360_core::Qso;

const SETTINGS_KEY: &str = "upload";

/// What the UI shows per service.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub service: Service,
    pub settings: ServiceSettings,
    pub counts: QueueCounts,
    pub failures: Vec<QueueFailure>,
    pub account: AccountInfo,
    /// A problem with the account that stops the uploads until it is fixed.
    pub error: Option<String>,
    /// LoTW only: TQSL and its station locations.
    pub tqsl: Option<lotw::TqslInfo>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountInfo {
    pub configured: bool,
    pub username: Option<String>,
    pub has_api_key: bool,
}

/// Account fields from the settings screen; empty fields keep the stored value.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ServiceCredentialsForm {
    pub username: Option<String>,
    pub password: Option<String>,
    pub api_key: Option<String>,
    pub certificate_password: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UploadSummary {
    /// The services switched on.
    pub enabled: Vec<Service>,
    pub pending: u32,
    pub failed: u32,
    pub errors: Vec<(Service, String)>,
}

/// One queue entry of a QSO (`state`: pending, sent or failed).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QsoUploadState {
    pub qso_id: Uuid,
    pub service: String,
    pub state: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ConfirmationReport {
    pub received: usize,
    pub matched: usize,
    pub new_confirmations: usize,
}

fn nonempty(v: &Option<String>) -> Option<String> {
    v.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl Core {
    pub fn upload_settings(&self) -> UploadSettings {
        self.json_setting(SETTINGS_KEY)
    }

    fn service_error(&self, s: Service) -> Option<String> {
        self.upload_errors.lock().ok()?.get(&s).cloned()
    }

    fn set_service_error(&self, s: Service, e: Option<String>) {
        if let Ok(mut m) = self.upload_errors.lock() {
            match e {
                Some(e) => {
                    m.insert(s, e);
                }
                None => {
                    m.remove(&s);
                }
            }
        }
    }

    pub fn upload_status(&self) -> CmdResult<Vec<ServiceStatus>> {
        let settings = self.upload_settings();
        let mut out = Vec::new();
        for s in Service::ALL {
            let creds = self.credentials.get(s.credential_key());
            let (counts, failures) = {
                let store = self.store();
                (
                    store.queue_counts(s.id())?,
                    store.queue_failures(s.id(), 5)?,
                )
            };
            out.push(ServiceStatus {
                service: s,
                settings: settings.get(s).clone(),
                counts,
                failures,
                account: AccountInfo {
                    configured: creds.as_ref().is_some_and(|c| !c.password.is_empty()),
                    username: creds
                        .as_ref()
                        .map(|c| c.username.clone())
                        .filter(|u| !u.is_empty()),
                    has_api_key: creds
                        .as_ref()
                        .is_some_and(|c| c.extra.contains_key("api_key")),
                },
                error: self.service_error(s),
                tqsl: (s == Service::Lotw)
                    .then(|| lotw::tqsl_info(settings.lotw.tqsl_path.as_deref())),
            });
        }
        Ok(out)
    }

    pub fn upload_summary(&self) -> UploadSummary {
        let mut sum = UploadSummary::default();
        let settings = self.upload_settings();
        for s in Service::ALL
            .into_iter()
            .filter(|s| settings.get(*s).enabled)
        {
            sum.enabled.push(s);
            if let Ok(c) = self.store().queue_counts(s.id()) {
                sum.pending += c.pending;
                sum.failed += c.failed;
            }
            if let Some(e) = self.service_error(s) {
                sum.errors.push((s, e));
            }
        }
        sum
    }

    pub fn save_service_settings(
        &self,
        service: Service,
        settings: ServiceSettings,
    ) -> CmdResult<()> {
        let mut all = self.upload_settings();
        *all.get_mut(service) = settings;
        self.save_json_setting(SETTINGS_KEY, &all)?;
        self.set_service_error(service, None);
        self.upload_wake.notify_one();
        Ok(())
    }

    pub fn set_service_credentials(
        &self,
        service: Service,
        form: ServiceCredentialsForm,
    ) -> CmdResult<()> {
        let mut c: Credentials = self
            .credentials
            .get(service.credential_key())
            .unwrap_or_default();
        if let Some(u) = nonempty(&form.username) {
            c.username = u;
        }
        if let Some(p) = nonempty(&form.password) {
            c.password = p;
        }
        if let Some(k) = nonempty(&form.api_key) {
            c.extra.insert("api_key".into(), k);
        }
        if let Some(p) = nonempty(&form.certificate_password) {
            c.extra.insert("certificate_password".into(), p);
        }
        // LoTW uploads only need TQSL; the account is for confirmations.
        if service == Service::Lotw && c.password.is_empty() && c.username.is_empty() {
            return Err(CmdError::msg("nothing to save"));
        }
        self.credentials
            .set(service.credential_key(), &c)
            .map_err(CmdError::msg)?;
        self.set_service_error(service, None);
        self.upload_wake.notify_one();
        Ok(())
    }

    pub fn clear_service_credentials(&self, service: Service) -> CmdResult<()> {
        self.credentials
            .delete(service.credential_key())
            .map_err(CmdError::msg)
    }

    /// Queues every QSO that the service does not have yet.
    pub fn upload_backlog(&self, service: Service) -> CmdResult<usize> {
        let n = self
            .store()
            .enqueue_backlog(service.id(), service.sent_fields().0)?;
        self.upload_wake.notify_one();
        Ok(n)
    }

    pub fn retry_uploads(&self, service: Service) -> CmdResult<usize> {
        self.set_service_error(service, None);
        let n = self.store().retry_now(service.id())?;
        self.upload_wake.notify_one();
        Ok(n)
    }

    /// Upload state per QSO for the status marks in the lists.
    pub fn upload_states(&self, ids: &[Uuid]) -> CmdResult<Vec<QsoUploadState>> {
        Ok(self
            .store()
            .upload_states(ids)?
            .into_iter()
            .map(|(qso_id, service, state, error)| QsoUploadState {
                qso_id,
                service,
                state,
                error,
            })
            .collect())
    }

    /// After an edit: services that have the QSO get the corrected one again. When
    /// callsign, time, band or mode changed, the old entry stays at most services, which
    /// `APP_RAPPORT360_CHANGED` records for the editor's hint.
    pub(crate) fn reupload_changed(&self, old: &Qso, new: &mut Qso) {
        let minute = |q: &Qso| q.start.format("%Y%m%d%H%M").to_string();
        let key_changed = old.call != new.call
            || minute(old) != minute(new)
            || old.band != new.band
            || old.mode != new.mode
            || old.submode != new.submode;
        let any_change = key_changed
            || old.name != new.name
            || old.qth != new.qth
            || old.gridsquare != new.gridsquare
            || old.rst_sent != new.rst_sent
            || old.rst_rcvd != new.rst_rcvd
            || old.comment != new.comment
            || old.freq_hz != new.freq_hz;
        if !any_change {
            return;
        }
        let settings = self.upload_settings();
        let mut affected = Vec::new();
        for s in Service::ALL {
            let (sent_field, _) = s.sent_fields();
            if old.extra.get(sent_field).map(String::as_str) != Some("Y") {
                continue;
            }
            // Only QRZ.com stores name, QTH and comments; the others match on the key.
            if !key_changed && s != Service::Qrz {
                continue;
            }
            new.extra.insert(sent_field.to_string(), "N".into());
            if settings.get(s).enabled {
                let _ = self.store().requeue(s.id(), new.id);
            }
            if key_changed && s != Service::Qrz {
                affected.push(s.id());
            }
        }
        if !affected.is_empty() {
            new.extra
                .insert("APP_RAPPORT360_CHANGED".into(), affected.join(","));
        }
        self.upload_wake.notify_one();
    }

    /// Queues new QSOs for every service that uploads automatically.
    pub(crate) fn enqueue_auto(&self, ids: &[Uuid]) {
        let settings = self.upload_settings();
        let mut any = false;
        for s in Service::ALL {
            let st = settings.get(s);
            if st.enabled && st.auto {
                any |= self.store().enqueue(s.id(), ids).unwrap_or(0) > 0;
            }
        }
        if any {
            self.upload_wake.notify_one();
        }
    }

    /// Uploads what is due for one service now.
    pub async fn upload_now(&self, service: Service) -> CmdResult<Vec<ServiceStatus>> {
        self.set_service_error(service, None);
        self.store().retry_now(service.id())?;
        self.run_service(service).await;
        self.upload_status()
    }

    pub(crate) async fn upload_worker(self: Arc<Self>) {
        loop {
            let settings = self.upload_settings();
            for s in Service::ALL {
                if settings.get(s).enabled && self.service_error(s).is_none() {
                    self.run_service(s).await;
                }
            }
            tokio::select! {
                _ = self.upload_wake.notified() => {
                    // let several quick QSOs collect into one upload
                    tokio::time::sleep(Duration::from_secs(3)).await;
                }
                _ = tokio::time::sleep(Duration::from_secs(60)) => {}
            }
        }
    }

    async fn run_service(&self, service: Service) {
        let settings = self.upload_settings();
        let ss = settings.get(service).clone();
        if !ss.enabled {
            return;
        }
        for _round in 0..20 {
            let (ids, qsos) = {
                let store = self.store();
                let ids = store
                    .due(service.id(), Utc::now(), service.batch_size())
                    .unwrap_or_default();
                let qsos: Vec<_> = ids
                    .iter()
                    .filter_map(|id| store.get_qso(*id).ok().flatten())
                    .collect();
                (ids, qsos)
            };
            if ids.is_empty() || qsos.is_empty() {
                return;
            }
            let ctx = rapport360_upload::Ctx {
                http: &self.http,
                credentials: self.credentials.get(service.credential_key()),
                settings: &ss,
                temp_dir: self.data_dir.join("tmp"),
            };
            let outcome = rapport360_upload::upload(service, &ctx, &qsos).await;
            let today = Utc::now().format("%Y%m%d").to_string();
            let (status_field, date_field) = service.sent_fields();
            let mut retry_later = false;
            match outcome {
                Ok(results) => {
                    let mut store = self.store();
                    for (q, r) in qsos.iter().zip(results) {
                        match r {
                            ItemResult::Sent(note) => {
                                let _ = store.mark_sent(service.id(), q.id, note.as_deref());
                                let _ = store.set_service_fields(
                                    q.id,
                                    &[(status_field, "Y".into()), (date_field, today.clone())],
                                );
                            }
                            ItemResult::Retry(e) => {
                                retry_later = true;
                                let _ = store.mark_retry(service.id(), q.id, &e);
                            }
                            ItemResult::Rejected(e) => {
                                let _ = store.mark_failed(service.id(), q.id, &e);
                            }
                        }
                    }
                }
                Err(BatchError::Account(msg)) => {
                    self.set_service_error(service, Some(msg));
                    return;
                }
                Err(BatchError::Unavailable(msg)) => {
                    let store = self.store();
                    for q in &qsos {
                        let _ = store.mark_retry(service.id(), q.id, &msg);
                    }
                    return;
                }
            }
            self.log_changed();
            if retry_later {
                return;
            }
        }
    }

    pub fn tqsl_info(&self) -> lotw::TqslInfo {
        lotw::tqsl_info(self.upload_settings().lotw.tqsl_path.as_deref())
    }

    /// Fetches new LoTW confirmations and marks the matching QSOs.
    pub async fn lotw_download_confirmations(&self) -> CmdResult<ConfirmationReport> {
        let creds = self
            .credentials
            .get(Service::Lotw.credential_key())
            .filter(|c| !c.username.is_empty() && !c.password.is_empty())
            .ok_or_else(|| CmdError::msg("LoTW website login missing"))?;
        let since: Option<NaiveDate> = self
            .store()
            .setting("lotw.confirmations_since")?
            .and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
        let records =
            lotw::download_confirmations(&self.http, &creds.username, &creds.password, since)
                .await
                .map_err(|e| CmdError::msg(e.to_string()))?;
        let mut report = ConfirmationReport {
            received: records.len(),
            ..Default::default()
        };
        let mut store = self.store();
        for rec in &records {
            let Ok((q, _)) = rapport360_core::Qso::from_adif(rec) else {
                continue;
            };
            let category = rapport360_core::mode::category(&q.mode, q.submode.as_deref());
            let Ok(Some(found)) =
                store.find_confirmation_match(&q.call, q.start, q.band.as_deref(), category)
            else {
                continue;
            };
            report.matched += 1;
            let was = found.extra.get("LOTW_QSL_RCVD").map(String::as_str) == Some("Y");
            let date = rec
                .get_nonempty("QSLRDATE")
                .map(str::to_string)
                .unwrap_or_else(|| Utc::now().format("%Y%m%d").to_string());
            let mut fields = vec![("LOTW_QSL_RCVD", "Y".to_string()), ("LOTW_QSLRDATE", date)];
            for f in ["CQZ", "ITUZ", "DXCC", "GRIDSQUARE", "STATE", "CNTY", "IOTA"] {
                if let Some(v) = rec.get_nonempty(f) {
                    if !found.extra.contains_key(f) {
                        fields.push((f, v.to_string()));
                    }
                }
            }
            if store.set_service_fields(found.id, &fields).unwrap_or(false) && !was {
                report.new_confirmations += 1;
            }
        }
        store.set_setting(
            "lotw.confirmations_since",
            &Utc::now().format("%Y-%m-%d").to_string(),
        )?;
        drop(store);
        self.log_changed();
        Ok(report)
    }

    /// Starts the DCL login in the browser; the token is stored when DCL sends
    /// the browser back. Returns the address to open.
    pub async fn dcl_connect(self: &Arc<Self>) -> CmdResult<String> {
        let (url, task) = dcl::begin_login().await?;
        let me = self.clone();
        tokio::spawn(async move {
            if let Ok(Some(token)) = task.await {
                let creds = Credentials {
                    username: String::new(),
                    password: token,
                    ..Default::default()
                };
                if me
                    .credentials
                    .set(Service::Dcl.credential_key(), &creds)
                    .is_ok()
                {
                    me.set_service_error(Service::Dcl, None);
                    me.upload_wake.notify_one();
                }
            }
        });
        Ok(url)
    }

    /// Callsigns the stored DCL token is valid for.
    pub async fn dcl_check(&self) -> CmdResult<dcl::TokenInfo> {
        let token = self
            .credentials
            .get(Service::Dcl.credential_key())
            .map(|c| c.password)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| CmdError::msg("not connected to DCL"))?;
        dcl::token_info(&self.http, &token)
            .await
            .map_err(|e| CmdError::msg(e.to_string()))
    }

    /// Checks a QRZ.com logbook API key and returns the logbook's callsign.
    pub async fn qrz_check(&self) -> CmdResult<String> {
        let key = self
            .credentials
            .get(Service::Qrz.credential_key())
            .map(|c| c.password)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| CmdError::msg("QRZ.com logbook API key missing"))?;
        qrz::check_key(&self.http, &key)
            .await
            .map_err(|e| CmdError::msg(e.to_string()))
    }
}
