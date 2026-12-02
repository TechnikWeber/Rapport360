//! Upload queue: one row per (service, QSO). A QSO counts as sent only after
//! the service confirmed it; transient failures wait with an increasing delay,
//! permanent ones stay visible until the user fixes the cause.

use chrono::{DateTime, Duration, Utc};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Result, Store, journal, load_qso, parse_ts, ts, write_qso};

/// (QSO id, service, state, last error) of one queue entry.
pub type UploadStateRow = (Uuid, String, String, Option<String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueState {
    /// Waiting (first try or retry after a transient failure).
    Pending,
    /// Accepted by the service (or reported as a duplicate there).
    Sent,
    /// Rejected permanently; needs the user (wrong data, wrong account).
    Failed,
}

impl QueueState {
    fn as_str(self) -> &'static str {
        match self {
            QueueState::Pending => "pending",
            QueueState::Sent => "sent",
            QueueState::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueCounts {
    pub pending: u32,
    /// Pending items that already failed at least once (service unreachable?).
    pub retrying: u32,
    pub sent: u32,
    pub failed: u32,
    pub last_error: Option<String>,
    pub last_sent: Option<DateTime<Utc>>,
    pub next_attempt: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueFailure {
    pub qso_id: Uuid,
    pub call: String,
    pub start: Option<DateTime<Utc>>,
    pub error: String,
}

/// Delay before retry number `attempt` (1-based): 1 min, 5 min, 15 min, 1 h, 3 h, then 12 h.
pub fn backoff(attempt: u32) -> Duration {
    match attempt {
        0 | 1 => Duration::minutes(1),
        2 => Duration::minutes(5),
        3 => Duration::minutes(15),
        4 => Duration::hours(1),
        5 => Duration::hours(3),
        _ => Duration::hours(12),
    }
}

impl Store {
    /// Queues QSOs for a service. QSOs already queued (in any state) are left alone.
    pub fn enqueue(&self, service: &str, ids: &[Uuid]) -> Result<usize> {
        let mut stmt = self.conn.prepare(
            "INSERT INTO upload_queue (service, qso_id, state, attempts, updated_at)
             VALUES (?1, ?2, 'pending', 0, ?3) ON CONFLICT(service, qso_id) DO NOTHING",
        )?;
        let now = ts(Utc::now());
        let mut added = 0;
        for id in ids {
            added += stmt.execute(params![service, id.to_string(), now])?;
        }
        Ok(added)
    }

    /// Queues a QSO again, also when it was sent or rejected before (it changed).
    pub fn requeue(&self, service: &str, id: Uuid) -> Result<()> {
        self.conn.execute(
            "INSERT INTO upload_queue (service, qso_id, state, attempts, updated_at)
             VALUES (?1, ?2, 'pending', 0, ?3)
             ON CONFLICT(service, qso_id) DO UPDATE SET state = 'pending', attempts = 0,
                 last_error = NULL, next_attempt_at = NULL, updated_at = excluded.updated_at",
            params![service, id.to_string(), ts(Utc::now())],
        )?;
        Ok(())
    }

    /// The queue entries of some QSOs: (qso id, service, state, last error).
    pub fn upload_states(&self, ids: &[Uuid]) -> Result<Vec<UploadStateRow>> {
        let mut stmt = self
            .conn
            .prepare("SELECT service, state, last_error FROM upload_queue WHERE qso_id = ?1")?;
        let mut out = Vec::new();
        for id in ids {
            let rows = stmt.query_map(params![id.to_string()], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            })?;
            for row in rows {
                let (service, state, err) = row?;
                out.push((*id, service, state, err));
            }
        }
        Ok(out)
    }

    /// Queues every QSO that is neither queued for the service nor marked as sent
    /// in the given ADIF field (e.g. `LOTW_QSL_SENT`), e.g. to upload an old log.
    pub fn enqueue_backlog(&self, service: &str, sent_field: &str) -> Result<usize> {
        let path = format!("$.extra.{sent_field}");
        Ok(self.conn.execute(
            "INSERT INTO upload_queue (service, qso_id, state, attempts, updated_at)
             SELECT ?1, id, 'pending', 0, ?3 FROM qso
             WHERE deleted_at IS NULL AND IFNULL(json_extract(data, ?2), '') <> 'Y'
             ON CONFLICT(service, qso_id) DO NOTHING",
            params![service, path, ts(Utc::now())],
        )?)
    }

    /// QSO ids that are due for upload now.
    pub fn due(&self, service: &str, now: DateTime<Utc>, limit: usize) -> Result<Vec<Uuid>> {
        let mut stmt = self.conn.prepare(
            "SELECT u.qso_id FROM upload_queue u JOIN qso q ON q.id = u.qso_id
             WHERE u.service = ?1 AND u.state = 'pending' AND q.deleted_at IS NULL
               AND (u.next_attempt_at IS NULL OR u.next_attempt_at <= ?2)
             ORDER BY q.start_utc LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![service, ts(now), limit as i64], |r| {
            r.get::<_, String>(0)
        })?;
        let mut out = Vec::new();
        for r in rows {
            if let Ok(id) = Uuid::parse_str(&r?) {
                out.push(id);
            }
        }
        Ok(out)
    }

    fn set_state(
        &self,
        service: &str,
        id: Uuid,
        state: QueueState,
        error: Option<&str>,
        next: Option<DateTime<Utc>>,
        bump_attempts: bool,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE upload_queue SET state = ?3, last_error = ?4, next_attempt_at = ?5,
               attempts = attempts + ?6, updated_at = ?7
             WHERE service = ?1 AND qso_id = ?2",
            params![
                service,
                id.to_string(),
                state.as_str(),
                error,
                next.map(ts),
                bump_attempts as i64,
                ts(Utc::now())
            ],
        )?;
        Ok(())
    }

    /// The service accepted the QSO. `note` keeps e.g. "duplicate at service".
    pub fn mark_sent(&self, service: &str, id: Uuid, note: Option<&str>) -> Result<()> {
        self.set_state(service, id, QueueState::Sent, note, None, false)
    }

    /// Transient failure: try again later (with increasing delay).
    pub fn mark_retry(&self, service: &str, id: Uuid, error: &str) -> Result<()> {
        let attempts: u32 = self
            .conn
            .query_row(
                "SELECT attempts FROM upload_queue WHERE service = ?1 AND qso_id = ?2",
                params![service, id.to_string()],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(0);
        let next = Utc::now() + backoff(attempts + 1);
        self.set_state(
            service,
            id,
            QueueState::Pending,
            Some(error),
            Some(next),
            true,
        )
    }

    /// Permanent failure: stays until the user retries.
    pub fn mark_failed(&self, service: &str, id: Uuid, error: &str) -> Result<()> {
        self.set_state(service, id, QueueState::Failed, Some(error), None, true)
    }

    /// Puts failed items (and items waiting for a retry) back to "now".
    pub fn retry_now(&self, service: &str) -> Result<usize> {
        Ok(self.conn.execute(
            "UPDATE upload_queue SET state = 'pending', next_attempt_at = NULL, updated_at = ?2
             WHERE service = ?1 AND state IN ('pending', 'failed')",
            params![service, ts(Utc::now())],
        )?)
    }

    pub fn queue_counts(&self, service: &str) -> Result<QueueCounts> {
        let mut c = QueueCounts::default();
        let mut stmt = self.conn.prepare(
            "SELECT u.state, COUNT(*), SUM(u.attempts > 0), MIN(u.next_attempt_at)
             FROM upload_queue u JOIN qso q ON q.id = u.qso_id
             WHERE u.service = ?1 AND q.deleted_at IS NULL GROUP BY u.state",
        )?;
        let rows = stmt.query_map([service], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, Option<i64>>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        for row in rows {
            let (state, n, retrying, next) = row?;
            match state.as_str() {
                "pending" => {
                    c.pending = n as u32;
                    c.retrying = retrying.unwrap_or(0) as u32;
                    c.next_attempt = next.as_deref().and_then(parse_ts);
                }
                "sent" => c.sent = n as u32,
                "failed" => c.failed = n as u32,
                _ => {}
            }
        }
        c.last_error = self
            .conn
            .query_row(
                "SELECT last_error FROM upload_queue WHERE service = ?1 AND state <> 'sent'
                   AND last_error IS NOT NULL ORDER BY updated_at DESC LIMIT 1",
                [service],
                |r| r.get(0),
            )
            .optional()?;
        c.last_sent = self
            .conn
            .query_row(
                "SELECT MAX(updated_at) FROM upload_queue WHERE service = ?1 AND state = 'sent'",
                [service],
                |r| r.get::<_, Option<String>>(0),
            )?
            .as_deref()
            .and_then(parse_ts);
        Ok(c)
    }

    pub fn queue_failures(&self, service: &str, limit: usize) -> Result<Vec<QueueFailure>> {
        let mut stmt = self.conn.prepare(
            "SELECT u.qso_id, q.call, q.start_utc, IFNULL(u.last_error, '') FROM upload_queue u
             JOIN qso q ON q.id = u.qso_id
             WHERE u.service = ?1 AND u.state = 'failed' AND q.deleted_at IS NULL
             ORDER BY u.updated_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![service, limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, call, start, error) = row?;
            if let Ok(qso_id) = Uuid::parse_str(&id) {
                out.push(QueueFailure {
                    qso_id,
                    call,
                    start: parse_ts(&start),
                    error,
                });
            }
        }
        Ok(out)
    }

    /// Sets ADIF fields on a QSO that a service reported (e.g. `LOTW_QSL_SENT=Y`).
    /// Journaled, but not part of the user's undo history.
    pub fn set_service_fields(&mut self, id: Uuid, fields: &[(&str, String)]) -> Result<bool> {
        let tx = self.conn.transaction()?;
        let Some(before) = load_qso(&tx, id, true)? else {
            return Ok(false);
        };
        let mut after = before.clone();
        for (name, value) in fields {
            after.extra.insert((*name).to_string(), value.clone());
        }
        if after == before {
            return Ok(false);
        }
        write_qso(&tx, &after, None)?;
        journal(
            &tx,
            &self.device,
            "qso",
            id,
            "service_update",
            Some(&before),
            Some(&after),
            true,
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Base calls in the log with QSO count, last QSO and the name/QTH of the last QSO.
    pub fn worked_calls(&self) -> Result<Vec<WorkedCall>> {
        let mut stmt = self.conn.prepare(
            "SELECT base_call, COUNT(*), MAX(start_utc), json_extract(data, '$.name'),
                    json_extract(data, '$.qth')
             FROM qso WHERE deleted_at IS NULL GROUP BY base_call",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(WorkedCall {
                call: r.get(0)?,
                qso_count: r.get::<_, i64>(1)? as u32,
                last: r.get::<_, String>(2).ok().as_deref().and_then(parse_ts),
                name: r.get(3)?,
                qth: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The QSO in the log that best matches a confirmation (same base call and
    /// band, start within ±30 min, same mode family), if any.
    pub fn find_confirmation_match(
        &self,
        call: &str,
        start: DateTime<Utc>,
        band: Option<&str>,
        mode_category: rapport360_core::mode::ModeCategory,
    ) -> Result<Option<rapport360_core::Qso>> {
        let base = rapport360_core::callsign::base_call(call);
        let candidates = self.query_qsos(
            "SELECT data FROM qso WHERE base_call = ?1 AND deleted_at IS NULL
               AND start_utc BETWEEN ?2 AND ?3",
            params![
                base,
                ts(start - Duration::minutes(30)),
                ts(start + Duration::minutes(30))
            ],
        )?;
        Ok(candidates
            .into_iter()
            .filter(|q| band.is_none() || q.band.as_deref() == band)
            .filter(|q| {
                rapport360_core::mode::category(&q.mode, q.submode.as_deref()) == mode_category
            })
            .min_by_key(|q| (q.start - start).num_seconds().abs()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkedCall {
    pub call: String,
    pub qso_count: u32,
    pub last: Option<DateTime<Utc>>,
    pub name: Option<String>,
    pub qth: Option<String>,
}
