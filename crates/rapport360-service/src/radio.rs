//! Rig control and WSJT-X/JTDX in the background, and the live state the UI polls.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use rapport360_core::Qso;
use rapport360_rig::poller::{self, RigHandle};
use rapport360_rig::wsjtx::{self, Message, Status, WsjtxSettings};
use rapport360_rig::{RigSettings, RigState};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use crate::{CmdResult, Core, UploadSummary};

const RIG_KEY: &str = "rig";
const WSJTX_KEY: &str = "wsjtx";

#[derive(Default)]
pub(crate) struct RadioRuntime {
    rig: Option<RigHandle>,
    wsjtx_task: Option<JoinHandle<()>>,
    wsjtx: WsjtxLive,
}

/// What the digital-mode program reports.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WsjtxLive {
    pub enabled: bool,
    pub listening: bool,
    pub error: Option<String>,
    /// "WSJT-X", "JTDX", … (the program's id)
    pub program: Option<String>,
    pub last_seen: Option<DateTime<Utc>>,
    pub status: Option<Status>,
    /// Call and time of the last QSO logged from WSJT-X.
    pub last_logged: Option<(String, DateTime<Utc>)>,
}

/// Polled by the UI about once a second.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveState {
    pub rig: Option<RigState>,
    pub wsjtx: Option<WsjtxLive>,
    pub uploads: UploadSummary,
    /// Increases whenever the log changes (reload lists then).
    pub log_version: u64,
}

impl Core {
    fn radio(&self) -> std::sync::MutexGuard<'_, RadioRuntime> {
        self.radio.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn rig_settings(&self) -> RigSettings {
        self.json_setting(RIG_KEY)
    }

    /// Saves rig settings and reconnects (call from an async context).
    pub fn save_rig_settings(&self, settings: RigSettings) -> CmdResult<()> {
        self.save_json_setting(RIG_KEY, &settings)?;
        self.restart_rig();
        Ok(())
    }

    pub(crate) fn restart_rig(&self) {
        let settings = self.rig_settings();
        let mut rt = self.radio();
        if let Some(old) = rt.rig.take() {
            old.stop();
        }
        if settings.backend != rapport360_rig::Backend::None {
            rt.rig = Some(poller::start(settings));
        }
    }

    pub fn rig_state(&self) -> Option<RigState> {
        self.radio().rig.as_ref().map(RigHandle::current)
    }

    /// Radios known to the installed Hamlib (empty if Hamlib is missing).
    pub fn rig_models(&self) -> Vec<(u32, String, String)> {
        rapport360_rig::rigctld::list_models()
    }

    pub fn wsjtx_settings(&self) -> WsjtxSettings {
        self.json_setting(WSJTX_KEY)
    }

    /// Saves the WSJT-X settings and restarts the listener (call from an async context).
    pub fn save_wsjtx_settings(self: &Arc<Self>, settings: WsjtxSettings) -> CmdResult<()> {
        self.save_json_setting(WSJTX_KEY, &settings)?;
        self.restart_wsjtx();
        Ok(())
    }

    pub(crate) fn restart_wsjtx(self: &Arc<Self>) {
        let settings = self.wsjtx_settings();
        {
            let mut rt = self.radio();
            if let Some(t) = rt.wsjtx_task.take() {
                t.abort();
            }
            rt.wsjtx = WsjtxLive {
                enabled: settings.enabled,
                listening: settings.enabled,
                ..Default::default()
            };
        }
        if !settings.enabled {
            return;
        }
        let me = self.clone();
        let task = tokio::spawn(async move {
            let (tx, mut rx) = mpsc::channel::<Message>(64);
            let listen = wsjtx::listen(settings.clone(), tx);
            tokio::pin!(listen);
            loop {
                tokio::select! {
                    result = &mut listen => {
                        let mut rt = me.radio();
                        rt.wsjtx.listening = false;
                        rt.wsjtx.error = Some(match result {
                            Ok(()) => "listener stopped".into(),
                            Err(e) => format!("UDP port {}: {e}", settings.port),
                        });
                        return;
                    }
                    Some(msg) = rx.recv() => me.handle_wsjtx(msg, &settings),
                }
            }
        });
        self.radio().wsjtx_task = Some(task);
    }

    fn handle_wsjtx(&self, msg: Message, settings: &WsjtxSettings) {
        match msg {
            Message::Heartbeat { id, .. } => {
                let mut rt = self.radio();
                rt.wsjtx.program = Some(id);
                rt.wsjtx.last_seen = Some(Utc::now());
            }
            Message::Status(s) => {
                let mut rt = self.radio();
                rt.wsjtx.program = Some(s.id.clone());
                rt.wsjtx.last_seen = Some(Utc::now());
                rt.wsjtx.status = Some(s);
            }
            Message::Close { .. } => {
                let mut rt = self.radio();
                rt.wsjtx.status = None;
            }
            Message::LoggedAdif { adif, .. } => {
                if settings.auto_log {
                    if let Some(call) = self.log_from_wsjtx(&adif) {
                        self.radio().wsjtx.last_logged = Some((call, Utc::now()));
                    }
                }
            }
            Message::Other { .. } => {}
        }
    }

    /// Stores QSOs reported by WSJT-X (duplicates within two minutes are skipped).
    pub(crate) fn log_from_wsjtx(&self, adif: &str) -> Option<String> {
        let file = rapport360_adif::read_adi(adif.as_bytes());
        let mut last = None;
        for rec in &file.records {
            let Ok((mut qso, _)) = Qso::from_adif(rec) else {
                continue;
            };
            let station = self.store().default_station().ok().flatten();
            if let Some(st) = &station {
                st.apply_to(&mut qso);
            }
            self.enrich_dxcc(&mut qso);
            let mut store = self.store();
            if store
                .find_duplicate(&qso, chrono::Duration::minutes(2))
                .ok()
                .flatten()
                .is_some()
            {
                continue;
            }
            if store.insert_qso(&qso).is_ok() {
                drop(store);
                last = Some(qso.call.clone());
                self.after_new_qso(&qso);
            }
        }
        last
    }

    pub fn live_state(&self) -> LiveState {
        let (rig, wsjtx) = {
            let rt = self.radio();
            (
                rt.rig.as_ref().map(RigHandle::current),
                rt.wsjtx.enabled.then(|| rt.wsjtx.clone()),
            )
        };
        LiveState {
            rig,
            wsjtx,
            uploads: self.upload_summary(),
            log_version: self.log_version.load(std::sync::atomic::Ordering::Relaxed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemoryCredentials;

    #[test]
    fn wsjtx_qsos_are_logged_once() {
        let dir = std::env::temp_dir().join(format!("r360-wsjtx-{}", uuid::Uuid::now_v7()));
        let core = Core::open(dir.clone(), Arc::new(MemoryCredentials::default())).unwrap();
        let adif = "<adif_ver:5>3.1.0<programid:6>WSJT-X<EOH><call:6>DL1ABC<gridsquare:4>JN48<mode:3>FT8<qso_date:8>20261201<time_on:6>120000<qso_date_off:8>20261201<time_off:6>120115<band:3>20m<freq:9>14.075123<rst_sent:3>-12<rst_rcvd:3>-08<EOR>";
        assert_eq!(core.log_from_wsjtx(adif).as_deref(), Some("DL1ABC"));
        assert_eq!(core.log_from_wsjtx(adif), None); // WSJT-X sent it twice
        let recent = core.recent(10).unwrap();
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].rst_rcvd.as_deref(), Some("-08"));
        assert_eq!(core.suggest_calls("DL1A", 5).items[0].call, "DL1ABC");
        assert!(core.live_state().log_version > 0);
        std::fs::remove_dir_all(dir).ok();
    }
}
