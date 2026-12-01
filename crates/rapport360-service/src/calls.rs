//! Callsign suggestions and the BNetzA call list.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use rapport360_core::Qso;
use rapport360_lookup::bnetza;
use rapport360_lookup::calls::{CallIndex, Sources, Suggestions, Worked};
use serde::{Deserialize, Serialize};

use crate::{CmdError, CmdResult, Core};

#[derive(Debug, Default)]
pub(crate) struct JobState {
    running: bool,
    error: Option<String>,
    /// Modification times of the lists the index was built from.
    index_sig: Option<Vec<Option<SystemTime>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BnetzaStatus {
    pub meta: Option<bnetza::Meta>,
    pub running: bool,
    pub error: Option<String>,
}

impl Core {
    pub(crate) fn lists_dir(&self) -> PathBuf {
        self.data_dir.join("lists")
    }

    fn list_signature(&self) -> Vec<Option<SystemTime>> {
        let dir = self.lists_dir();
        [
            bnetza::tsv_path(&dir),
            dir.join("lotw-user-activity.csv"),
            dir.join("eqsl-ag-members.txt"),
        ]
        .iter()
        .map(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .collect()
    }

    fn worked_for_index(&self) -> Vec<(String, Worked)> {
        self.store()
            .worked_calls()
            .unwrap_or_default()
            .into_iter()
            .map(|w| {
                (
                    w.call,
                    Worked {
                        qso_count: w.qso_count,
                        last: w.last,
                        name: w.name,
                        qth: w.qth,
                    },
                )
            })
            .collect()
    }

    /// Builds the suggestion index from the lists and the log (blocking, ~1 s).
    pub fn rebuild_call_index(&self) {
        let sig = self.list_signature();
        let dir = self.lists_dir();
        let bnetza_list = std::fs::read(bnetza::tsv_path(&dir))
            .ok()
            .map(|b| bnetza::parse_tsv(&b));
        let lotw = rapport360_lookup::load_lotw(&dir);
        let eqsl = rapport360_lookup::load_eqsl_ag(&dir);
        let index = CallIndex::build(Sources {
            bnetza: bnetza_list.as_ref(),
            lotw: lotw.as_ref(),
            eqsl_ag: eqsl.as_ref(),
            worked: self.worked_for_index(),
        });
        *self.calls.write().unwrap_or_else(|e| e.into_inner()) = index;
        self.bnetza_job
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .index_sig = Some(sig);
    }

    /// Rebuilds the index in the background if a list was downloaded meanwhile.
    pub(crate) fn rebuild_index_if_lists_changed(self: &Arc<Self>) {
        let sig = self.list_signature();
        let stale = self
            .bnetza_job
            .lock()
            .map(|j| j.index_sig.as_ref() != Some(&sig))
            .unwrap_or(false);
        if stale {
            let me = self.clone();
            tokio::task::spawn_blocking(move || me.rebuild_call_index());
        }
    }

    pub(crate) fn refresh_worked_calls(&self) {
        let worked = self.worked_for_index();
        self.calls
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .set_worked(worked);
        self.log_changed();
    }

    /// Bookkeeping after a QSO was added: suggestions, automatic uploads, UI refresh.
    pub(crate) fn after_new_qso(&self, qso: &Qso) {
        self.calls
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .note_qso(
                &qso.base_call(),
                qso.start,
                qso.name.as_deref(),
                qso.qth.as_deref(),
            );
        self.enqueue_auto(&[qso.id]);
        self.log_changed();
    }

    /// Callsigns starting with `prefix` (instant, from memory).
    pub fn suggest_calls(&self, prefix: &str, limit: usize) -> Suggestions {
        self.calls
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .suggest(prefix, limit.clamp(1, 20))
    }

    pub fn bnetza_status(&self) -> BnetzaStatus {
        let job = self.bnetza_job.lock().unwrap_or_else(|e| e.into_inner());
        BnetzaStatus {
            meta: bnetza::read_meta(&self.lists_dir())
                .filter(|_| bnetza::tsv_path(&self.lists_dir()).exists()),
            running: job.running,
            error: job.error.clone(),
        }
    }

    /// Downloads the BNetzA list (if it changed) and rebuilds the suggestions.
    pub async fn update_bnetza(self: &Arc<Self>, force: bool) -> CmdResult<BnetzaStatus> {
        {
            let mut job = self.bnetza_job.lock().unwrap_or_else(|e| e.into_inner());
            if job.running {
                return Ok(BnetzaStatus {
                    meta: None,
                    running: true,
                    error: None,
                });
            }
            job.running = true;
            job.error = None;
        }
        let result = bnetza::update(&self.http, &self.lists_dir(), force).await;
        {
            let mut job = self.bnetza_job.lock().unwrap_or_else(|e| e.into_inner());
            job.running = false;
            if let Err(e) = &result {
                job.error = Some(e.to_string());
            }
        }
        match result {
            Ok(Some(_)) => {
                let me = self.clone();
                tokio::task::spawn_blocking(move || me.rebuild_call_index())
                    .await
                    .map_err(|e| CmdError::msg(e.to_string()))?;
            }
            Ok(None) => {}
            Err(e) => return Err(CmdError::msg(e.to_string())),
        }
        Ok(self.bnetza_status())
    }

    /// Checks for a new BNetzA list once a week, if the list is used at all.
    pub(crate) async fn refresh_bnetza_if_old(self: Arc<Self>) {
        let Some(meta) = bnetza::read_meta(&self.lists_dir()) else {
            return;
        };
        let old = meta
            .updated_at
            .is_none_or(|t| chrono::Utc::now() - t > chrono::Duration::days(7));
        if old {
            let _ = self.update_bnetza(false).await;
        }
    }
}
