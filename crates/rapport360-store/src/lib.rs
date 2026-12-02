//! Local-first log storage on SQLite.
//!
//! * Works fully offline; a single file, no database server.
//! * Every change is written to a journal (basis for undo and later device sync).
//! * QSOs are never physically deleted by the UI: deletes are soft and undoable.
//! * WAL mode and `VACUUM INTO` backups keep the log safe even if the app crashes.

mod queue;
mod schema;

pub use queue::{QueueCounts, QueueFailure, QueueState, UploadStateRow, WorkedCall, backoff};

use std::path::Path;

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rapport360_adif::{Charset, WriteOptions};
use rapport360_core::{Issue, Qso, StationProfile, callsign};
use rapport360_geo::{LatLon, distance_km, parse_locator};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("stored data is corrupt: {0}")]
    Json(#[from] serde_json::Error),
    #[error("QSO {0} not found")]
    NotFound(Uuid),
    #[error(
        "the database was created by a newer Rapport360 (schema {found}, supported {supported})"
    )]
    TooNew { found: i64, supported: i64 },
}

pub type Result<T> = std::result::Result<T, StoreError>;

fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn parse_ts(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|t| t.with_timezone(&Utc))
}

/// Another station you worked that is located close to someone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Neighbor {
    pub call: String,
    pub gridsquare: Option<String>,
    pub dok: Option<String>,
    pub distance_km: f64,
    pub qso_count: u32,
    pub last_qso: DateTime<Utc>,
}

/// Your history with one station.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedHistory {
    pub base_call: String,
    pub qso_count: u32,
    pub first: Option<DateTime<Utc>>,
    pub last: Option<DateTime<Utc>>,
    /// Distinct band/mode combinations worked, e.g. "40m SSB".
    pub slots: Vec<String>,
    /// Most recent QSOs first.
    pub qsos: Vec<Qso>,
}

#[derive(Debug, Clone, Default)]
pub struct ImportOptions {
    /// Station profile whose fields fill gaps in imported QSOs.
    pub station: Option<StationProfile>,
    /// Skip records that are already in the log (same id, or same call, band
    /// and mode within ±5 minutes).
    pub skip_duplicates: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub records: usize,
    pub imported: usize,
    pub duplicates: usize,
    /// Records that could not be imported, with the reasons (0-based index).
    pub rejected: Vec<(usize, Vec<Issue>)>,
    /// Imported records with adjustments or warnings.
    pub adjusted: Vec<(usize, Vec<Issue>)>,
    /// Problems the ADIF reader repaired (encoding, lengths, …), as text.
    pub file_warnings: Vec<String>,
    /// Duplicates that brought new upload or QSL states, merged into the QSO in the log.
    #[serde(default)]
    pub merged: usize,
    /// Imported QSOs already at a service, per upload field (e.g. `LOTW_QSL_SENT`).
    #[serde(default)]
    pub already_uploaded: std::collections::BTreeMap<String, usize>,
}

/// What to count for the "new one" hints.
#[derive(Debug, Clone, Default)]
pub struct NoveltyQuery {
    pub dxcc: Option<u16>,
    pub band: Option<String>,
    pub mode: Option<String>,
    pub submode: Option<String>,
    pub dok: Option<String>,
    pub grid4: Option<String>,
}

/// QSOs in the log per condition of [`NoveltyQuery`].
#[derive(Debug, Clone, Default)]
pub struct NoveltyCounts {
    pub total: u64,
    pub dxcc: u64,
    pub dxcc_band: u64,
    pub dxcc_modes: Vec<String>,
    pub dok: u64,
    pub grid_band: u64,
    pub mode: u64,
}

/// Upload and confirmation fields: (sent, received) per service, plus paper QSL.
const SERVICE_FLAGS: &[(&str, Option<&str>)] = &[
    ("LOTW_QSL_SENT", Some("LOTW_QSL_RCVD")),
    ("EQSL_QSL_SENT", Some("EQSL_QSL_RCVD")),
    ("QRZCOM_QSO_UPLOAD_STATUS", None),
    ("CLUBLOG_QSO_UPLOAD_STATUS", None),
    ("DCL_QSL_SENT", Some("DCL_QSL_RCVD")),
    ("QSL_SENT", Some("QSL_RCVD")),
];
/// Dates that go with the flags, merged together with them.
const SERVICE_DATES: &[&str] = &[
    "LOTW_QSLSDATE",
    "LOTW_QSLRDATE",
    "EQSL_QSLSDATE",
    "EQSL_QSLRDATE",
    "QRZCOM_QSO_UPLOAD_DATE",
    "CLUBLOG_QSO_UPLOAD_DATE",
    "DCL_QSLSDATE",
    "DCL_QSLRDATE",
    "QSLSDATE",
    "QSLRDATE",
];

/// Upper-case flags; a confirmation means the QSO was uploaded there as well.
fn normalize_service_flags(qso: &mut Qso) {
    for (sent, rcvd) in SERVICE_FLAGS {
        for f in [Some(*sent), *rcvd].into_iter().flatten() {
            if let Some(v) = qso.extra.get_mut(f) {
                *v = v.trim().to_ascii_uppercase();
            }
        }
        if let Some(r) = rcvd {
            if qso.extra.get(*r).map(String::as_str) == Some("Y")
                && qso.extra.get(*sent).map(String::as_str) != Some("Y")
                && *sent != "QSL_SENT"
            {
                qso.extra.insert((*sent).to_string(), "Y".into());
            }
        }
    }
}

/// Takes "Y" flags (and their dates) from an imported duplicate; true when something changed.
fn merge_service_flags(into: &mut Qso, from: &Qso) -> bool {
    let mut changed = false;
    for (sent, rcvd) in SERVICE_FLAGS {
        for f in [Some(*sent), *rcvd].into_iter().flatten() {
            if from.extra.get(f).map(String::as_str) == Some("Y")
                && into.extra.get(f).map(String::as_str) != Some("Y")
            {
                into.extra.insert(f.to_string(), "Y".into());
                changed = true;
            }
        }
    }
    if changed {
        for d in SERVICE_DATES {
            if let (Some(v), None) = (from.extra.get(*d), into.extra.get(*d)) {
                into.extra.insert((*d).to_string(), v.clone());
            }
        }
    }
    changed
}

/// What an undo step reverted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Undone {
    pub op: String,
    pub qso_id: Uuid,
    pub call: String,
}

pub struct Store {
    conn: Connection,
    device: String,
}

impl Store {
    /// Opens (or creates) the log database at `path`.
    pub fn open(path: &Path) -> Result<Self> {
        Self::init(Connection::open(path)?)
    }

    /// In-memory database, for tests and previews.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        schema::migrate(&mut conn)?;
        let device = match conn
            .query_row(
                "SELECT value FROM setting WHERE key = 'device_id'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
        {
            Some(d) => d,
            None => {
                let d = Uuid::now_v7().to_string();
                conn.execute(
                    "INSERT INTO setting (key, value) VALUES ('device_id', ?1)",
                    [&d],
                )?;
                d
            }
        };
        Ok(Self { conn, device })
    }

    /// Stable id of this database/device (used by sync later).
    pub fn device_id(&self) -> &str {
        &self.device
    }

    // ---------------------------------------------------------------- QSOs

    pub fn insert_qso(&mut self, qso: &Qso) -> Result<()> {
        let tx = self.conn.transaction()?;
        write_qso(&tx, qso, None)?;
        journal(
            &tx,
            &self.device,
            "qso",
            qso.id,
            "insert",
            None,
            Some(qso),
            false,
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn update_qso(&mut self, qso: &Qso) -> Result<()> {
        let tx = self.conn.transaction()?;
        let before = load_qso(&tx, qso.id, true)?.ok_or(StoreError::NotFound(qso.id))?;
        write_qso(&tx, qso, None)?;
        journal(
            &tx,
            &self.device,
            "qso",
            qso.id,
            "update",
            Some(&before),
            Some(qso),
            false,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Soft delete; undoable.
    pub fn delete_qso(&mut self, id: Uuid) -> Result<()> {
        let tx = self.conn.transaction()?;
        let before = load_qso(&tx, id, false)?.ok_or(StoreError::NotFound(id))?;
        tx.execute(
            "UPDATE qso SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
            params![id.to_string(), ts(Utc::now())],
        )?;
        journal(
            &tx,
            &self.device,
            "qso",
            id,
            "delete",
            Some(&before),
            None,
            false,
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Reverts the most recent change that has not been undone yet.
    pub fn undo(&mut self) -> Result<Option<Undone>> {
        let tx = self.conn.transaction()?;
        let last: Option<(i64, String, String, Option<String>)> = tx
            .query_row(
                "SELECT seq, entity_id, op, before FROM journal
                 WHERE entity = 'qso' AND undone = 0 ORDER BY seq DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()?;
        let Some((seq, id, op, before)) = last else {
            return Ok(None);
        };
        let id = Uuid::parse_str(&id).map_err(|_| StoreError::NotFound(Uuid::nil()))?;
        let current = load_qso(&tx, id, true)?;
        let call;
        match op.as_str() {
            "insert" => {
                let q = current.ok_or(StoreError::NotFound(id))?;
                call = q.call.clone();
                tx.execute(
                    "UPDATE qso SET deleted_at = ?2, updated_at = ?2 WHERE id = ?1",
                    params![id.to_string(), ts(Utc::now())],
                )?;
                journal(
                    &tx,
                    &self.device,
                    "qso",
                    id,
                    "undo_insert",
                    Some(&q),
                    None,
                    true,
                )?;
            }
            "update" | "delete" => {
                let before: Qso = serde_json::from_str(before.as_deref().unwrap_or("null"))?;
                call = before.call.clone();
                write_qso(&tx, &before, Some(None))?;
                journal(
                    &tx,
                    &self.device,
                    "qso",
                    id,
                    &format!("undo_{op}"),
                    current.as_ref(),
                    Some(&before),
                    true,
                )?;
            }
            _ => return Ok(None),
        }
        tx.execute("UPDATE journal SET undone = 1 WHERE seq = ?1", [seq])?;
        tx.commit()?;
        Ok(Some(Undone {
            op,
            qso_id: id,
            call,
        }))
    }

    pub fn get_qso(&self, id: Uuid) -> Result<Option<Qso>> {
        load_qso(&self.conn, id, false)
    }

    /// Most recent QSOs first.
    pub fn recent(&self, limit: usize) -> Result<Vec<Qso>> {
        self.query_qsos(
            "SELECT data FROM qso WHERE deleted_at IS NULL ORDER BY start_utc DESC LIMIT ?1",
            params![limit as i64],
        )
    }

    /// All QSOs in chronological order (for export and maps).
    pub fn all(&self) -> Result<Vec<Qso>> {
        self.query_qsos(
            "SELECT data FROM qso WHERE deleted_at IS NULL ORDER BY start_utc ASC",
            [],
        )
    }

    pub fn count(&self) -> Result<u64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM qso WHERE deleted_at IS NULL",
            [],
            |r| r.get::<_, i64>(0),
        )? as u64)
    }

    /// How many QSOs (not deleted) match a condition on the indexed columns.
    fn count_where(&self, condition: &str, params: &[&dyn rusqlite::ToSql]) -> Result<u64> {
        let sql = format!("SELECT COUNT(*) FROM qso WHERE deleted_at IS NULL AND {condition}");
        Ok(self.conn.query_row(&sql, params, |r| r.get::<_, i64>(0))? as u64)
    }

    /// What the log already has, for the "new one" hints while typing.
    pub fn novelty_counts(&self, q: &NoveltyQuery) -> Result<NoveltyCounts> {
        let mut c = NoveltyCounts::default();
        if let Some(dxcc) = q.dxcc {
            c.dxcc = self.count_where("dxcc = ?1", &[&dxcc])?;
            if let Some(band) = &q.band {
                c.dxcc_band = self.count_where("dxcc = ?1 AND band = ?2", &[&dxcc, band])?;
            }
            let mut stmt = self
                .conn
                .prepare("SELECT DISTINCT mode FROM qso WHERE deleted_at IS NULL AND dxcc = ?1")?;
            c.dxcc_modes = stmt
                .query_map(params![dxcc], |r| r.get::<_, String>(0))?
                .collect::<std::result::Result<_, _>>()?;
        }
        if let Some(dok) = &q.dok {
            c.dok = self.count_where("upper(dok) = upper(?1)", &[dok])?;
        }
        if let (Some(grid), Some(band)) = (&q.grid4, &q.band) {
            c.grid_band = self.count_where(
                "upper(substr(gridsquare, 1, 4)) = upper(?1) AND band = ?2",
                &[grid, band],
            )?;
        }
        if let Some(mode) = &q.mode {
            c.mode = match &q.submode {
                Some(sub) => self.count_where("mode = ?1 AND submode = ?2", &[mode, sub])?,
                None => self.count_where("mode = ?1", &[mode])?,
            };
        }
        c.total = self.count_where("1 = 1", &[])?;
        Ok(c)
    }

    /// Everything you share with a station ("gemeinsame Geschichte").
    pub fn history(&self, call: &str, limit: usize) -> Result<SharedHistory> {
        let base = callsign::base_call(call);
        let qsos = self.query_qsos(
            "SELECT data FROM qso WHERE base_call = ?1 AND deleted_at IS NULL ORDER BY start_utc DESC",
            params![base],
        )?;
        let mut slots: Vec<String> = qsos
            .iter()
            .map(|q| {
                format!(
                    "{} {}",
                    q.band.as_deref().unwrap_or("?"),
                    q.submode.as_deref().unwrap_or(&q.mode)
                )
            })
            .collect();
        slots.sort();
        slots.dedup();
        Ok(SharedHistory {
            qso_count: qsos.len() as u32,
            first: qsos.last().map(|q| q.start),
            last: qsos.first().map(|q| q.start),
            slots,
            qsos: qsos.into_iter().take(limit).collect(),
            base_call: base,
        })
    }

    /// A QSO already in the log that looks like the same contact.
    pub fn find_duplicate(&self, qso: &Qso, window: Duration) -> Result<Option<Qso>> {
        if let Some(same) = self.get_qso(qso.id)? {
            return Ok(Some(same));
        }
        let from = ts(qso.start - window);
        let to = ts(qso.start + window);
        let found = self.query_qsos(
            "SELECT data FROM qso WHERE base_call = ?1 AND deleted_at IS NULL
             AND start_utc BETWEEN ?2 AND ?3 AND IFNULL(band, '') = ?4 AND mode = ?5 LIMIT 1",
            params![
                qso.base_call(),
                from,
                to,
                qso.band.clone().unwrap_or_default(),
                qso.mode
            ],
        )?;
        Ok(found.into_iter().next())
    }

    /// Stations you worked near a position (e.g. the station you are looking up).
    pub fn neighbors(
        &self,
        center: LatLon,
        radius_km: f64,
        exclude_call: &str,
        limit: usize,
    ) -> Result<Vec<Neighbor>> {
        let dlat = radius_km / 111.0;
        let dlon = radius_km / (111.0 * center.lat.to_radians().cos().abs().max(0.01));
        let exclude = callsign::base_call(exclude_call);
        let mut stmt = self.conn.prepare(
            "SELECT base_call, gridsquare, dok, lat, lon, COUNT(*), MAX(start_utc)
             FROM qso WHERE deleted_at IS NULL AND lat BETWEEN ?1 AND ?2 AND lon BETWEEN ?3 AND ?4
               AND base_call <> ?5
             GROUP BY base_call",
        )?;
        let rows = stmt.query_map(
            params![
                center.lat - dlat,
                center.lat + dlat,
                center.lon - dlon,
                center.lon + dlon,
                exclude
            ],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, f64>(3)?,
                    r.get::<_, f64>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )?;
        let mut out = Vec::new();
        for row in rows {
            let (call, grid, dok, lat, lon, count, last) = row?;
            let d = distance_km(center, LatLon::new(lat, lon));
            if d <= radius_km {
                out.push(Neighbor {
                    call,
                    gridsquare: grid,
                    dok,
                    distance_km: d,
                    qso_count: count as u32,
                    last_qso: parse_ts(&last).unwrap_or_default(),
                });
            }
        }
        out.sort_by(|a, b| a.distance_km.total_cmp(&b.distance_km));
        out.truncate(limit);
        Ok(out)
    }

    /// Other stations you worked with the same DOK (same local club).
    pub fn same_dok(&self, dok: &str, exclude_call: &str, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT base_call FROM qso WHERE deleted_at IS NULL AND dok = ?1 AND base_call <> ?2
             GROUP BY base_call ORDER BY MAX(start_utc) DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(
            params![
                dok.trim().to_ascii_uppercase(),
                callsign::base_call(exclude_call),
                limit as i64
            ],
            |r| r.get::<_, String>(0),
        )?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Which of the given calls (base calls) appear in the log.
    pub fn known_calls(&self, calls: &[String]) -> Result<Vec<String>> {
        let mut known = Vec::new();
        let mut stmt = self
            .conn
            .prepare("SELECT 1 FROM qso WHERE base_call = ?1 AND deleted_at IS NULL LIMIT 1")?;
        for c in calls {
            let base = callsign::base_call(c);
            if !known.contains(&base) && stmt.exists([&base])? {
                known.push(base);
            }
        }
        Ok(known)
    }

    // ------------------------------------------------------- import / export

    pub fn import_adif(&mut self, bytes: &[u8], opts: &ImportOptions) -> Result<ImportReport> {
        let file = rapport360_adif::read_adi(bytes);
        let mut report = ImportReport {
            records: file.records.len(),
            file_warnings: file
                .warnings
                .iter()
                .map(|w| match w.record {
                    Some(r) => format!("#{}: {}", r + 1, w.detail),
                    None => w.detail.clone(),
                })
                .collect(),
            ..Default::default()
        };
        let mut accepted: Vec<Qso> = Vec::new();
        let mut merges: Vec<Qso> = Vec::new();
        for (idx, rec) in file.records.iter().enumerate() {
            match Qso::from_adif(rec) {
                Ok((mut qso, issues)) => {
                    if let Some(st) = &opts.station {
                        st.apply_to(&mut qso);
                    }
                    normalize_service_flags(&mut qso);
                    if opts.skip_duplicates {
                        let window = Duration::minutes(5);
                        let in_file = accepted.iter().any(|a| same_contact(a, &qso, window));
                        if in_file {
                            report.duplicates += 1;
                            continue;
                        }
                        if let Some(mut existing) = self.find_duplicate(&qso, window)? {
                            // e.g. a LoTW report after the log: keep the QSO, take the states
                            if merge_service_flags(&mut existing, &qso) {
                                merges.push(existing);
                            }
                            report.duplicates += 1;
                            continue;
                        }
                    }
                    for (sent, _) in SERVICE_FLAGS {
                        if *sent != "QSL_SENT"
                            && qso.extra.get(*sent).map(String::as_str) == Some("Y")
                        {
                            *report
                                .already_uploaded
                                .entry((*sent).to_string())
                                .or_default() += 1;
                        }
                    }
                    if !issues.is_empty() {
                        report.adjusted.push((idx, issues));
                    }
                    accepted.push(qso);
                }
                Err(issues) => report.rejected.push((idx, issues)),
            }
        }
        let tx = self.conn.transaction()?;
        for qso in &accepted {
            write_qso(&tx, qso, None)?;
            journal(
                &tx,
                &self.device,
                "qso",
                qso.id,
                "insert",
                None,
                Some(qso),
                false,
            )?;
        }
        tx.commit()?;
        report.imported = accepted.len();
        for qso in &merges {
            self.update_qso(qso)?;
        }
        report.merged = merges.len();
        Ok(report)
    }

    pub fn export_adif(&self, charset: Charset) -> Result<String> {
        let records: Vec<_> = self.all()?.iter().map(Qso::to_adif).collect();
        Ok(rapport360_adif::write_adi(
            &records,
            &WriteOptions {
                charset,
                created_timestamp: Some(Utc::now().format("%Y%m%d %H%M%S").to_string()),
                ..Default::default()
            },
        ))
    }

    /// Consistent online backup into a new file (the app keeps several generations).
    pub fn backup_to(&self, path: &Path) -> Result<()> {
        self.conn
            .execute("VACUUM INTO ?1", [path.to_string_lossy().as_ref()])?;
        Ok(())
    }

    // ------------------------------------------------------ station profiles

    pub fn save_station(&mut self, profile: &StationProfile, make_default: bool) -> Result<()> {
        let tx = self.conn.transaction()?;
        if make_default {
            tx.execute("UPDATE station_profile SET is_default = 0", [])?;
        }
        tx.execute(
            "INSERT INTO station_profile (id, data, is_default, updated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(id) DO UPDATE SET data = excluded.data,
               is_default = MAX(excluded.is_default, station_profile.is_default), updated_at = excluded.updated_at",
            params![
                profile.id.to_string(),
                serde_json::to_string(profile)?,
                make_default as i64,
                ts(Utc::now())
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn stations(&self) -> Result<Vec<StationProfile>> {
        let mut stmt = self.conn.prepare(
            "SELECT data FROM station_profile ORDER BY is_default DESC, updated_at DESC",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(serde_json::from_str(&r?)?);
        }
        Ok(out)
    }

    /// Makes a profile the one new QSOs use.
    pub fn set_default_station(&mut self, id: Uuid) -> Result<bool> {
        let tx = self.conn.transaction()?;
        tx.execute("UPDATE station_profile SET is_default = 0", [])?;
        let n = tx.execute(
            "UPDATE station_profile SET is_default = 1 WHERE id = ?1",
            params![id.to_string()],
        )?;
        tx.commit()?;
        Ok(n > 0)
    }

    /// Removes a profile (its QSOs keep their station data).
    pub fn delete_station(&mut self, id: Uuid) -> Result<()> {
        self.conn.execute(
            "DELETE FROM station_profile WHERE id = ?1",
            params![id.to_string()],
        )?;
        if self.default_station()?.is_some() {
            let has_default: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM station_profile WHERE is_default = 1",
                [],
                |r| r.get(0),
            )?;
            if has_default == 0 {
                self.conn.execute(
                    "UPDATE station_profile SET is_default = 1 WHERE id =
                       (SELECT id FROM station_profile ORDER BY updated_at DESC LIMIT 1)",
                    [],
                )?;
            }
        }
        Ok(())
    }

    pub fn default_station(&self) -> Result<Option<StationProfile>> {
        Ok(self.stations()?.into_iter().next())
    }

    // ------------------------------------------------- settings and caching

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn delete_setting(&self, key: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM setting WHERE key = ?1", params![key])?;
        Ok(())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Cached payload if present and not expired (or regardless of age when `allow_stale`).
    pub fn cache_get(
        &self,
        provider: &str,
        key: &str,
        allow_stale: bool,
    ) -> Result<Option<(String, DateTime<Utc>)>> {
        let row: Option<(String, String, String)> = self
            .conn
            .query_row(
                "SELECT payload, fetched_at, expires_at FROM lookup_cache WHERE provider = ?1 AND key = ?2",
                params![provider, key],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        Ok(row.and_then(|(payload, fetched, expires)| {
            let fetched = parse_ts(&fetched)?;
            let fresh = parse_ts(&expires).is_some_and(|e| e > Utc::now());
            (fresh || allow_stale).then_some((payload, fetched))
        }))
    }

    pub fn cache_put(&self, provider: &str, key: &str, payload: &str, ttl: Duration) -> Result<()> {
        let now = Utc::now();
        self.conn.execute(
            "INSERT INTO lookup_cache (provider, key, fetched_at, expires_at, payload) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(provider, key) DO UPDATE SET fetched_at = excluded.fetched_at,
               expires_at = excluded.expires_at, payload = excluded.payload",
            params![provider, key, ts(now), ts(now + ttl), payload],
        )?;
        Ok(())
    }

    fn query_qsos<P: rusqlite::Params>(&self, sql: &str, params: P) -> Result<Vec<Qso>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(serde_json::from_str(&r?)?);
        }
        Ok(out)
    }
}

/// Same id, or same station, band and mode within `window`.
fn same_contact(a: &Qso, b: &Qso, window: Duration) -> bool {
    a.id == b.id
        || (a.base_call() == b.base_call()
            && a.band == b.band
            && a.mode == b.mode
            && (a.start - b.start).abs() <= window)
}

/// Inserts or replaces a QSO row. `deleted` = `Some(None)` clears a soft delete.
fn write_qso(conn: &Connection, qso: &Qso, deleted: Option<Option<String>>) -> Result<()> {
    let pos = qso
        .gridsquare
        .as_deref()
        .and_then(|g| parse_locator(g).ok())
        .map(|s| s.center());
    let now = ts(Utc::now());
    conn.execute(
        "INSERT INTO qso (id, call, base_call, start_utc, band, freq_hz, mode, submode, gridsquare, dok,
                          dxcc, lat, lon, station_profile_id, data, created_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?16, NULL)
         ON CONFLICT(id) DO UPDATE SET call = excluded.call, base_call = excluded.base_call,
           start_utc = excluded.start_utc, band = excluded.band, freq_hz = excluded.freq_hz,
           mode = excluded.mode, submode = excluded.submode, gridsquare = excluded.gridsquare,
           dok = excluded.dok, dxcc = excluded.dxcc, lat = excluded.lat, lon = excluded.lon,
           station_profile_id = excluded.station_profile_id, data = excluded.data,
           updated_at = excluded.updated_at",
        params![
            qso.id.to_string(),
            qso.call,
            qso.base_call(),
            ts(qso.start),
            qso.band,
            qso.freq_hz.map(|f| f as i64),
            qso.mode,
            qso.submode,
            qso.gridsquare,
            qso.dok,
            qso.dxcc,
            pos.map(|p| p.lat),
            pos.map(|p| p.lon),
            qso.station_profile_id.map(|u| u.to_string()),
            serde_json::to_string(qso)?,
            now,
        ],
    )?;
    if let Some(deleted) = deleted {
        conn.execute(
            "UPDATE qso SET deleted_at = ?2 WHERE id = ?1",
            params![qso.id.to_string(), deleted],
        )?;
    }
    Ok(())
}

fn load_qso(conn: &Connection, id: Uuid, include_deleted: bool) -> Result<Option<Qso>> {
    let sql = if include_deleted {
        "SELECT data FROM qso WHERE id = ?1"
    } else {
        "SELECT data FROM qso WHERE id = ?1 AND deleted_at IS NULL"
    };
    let data: Option<String> = conn
        .query_row(sql, [id.to_string()], |r: &Row| r.get(0))
        .optional()?;
    Ok(data.map(|d| serde_json::from_str(&d)).transpose()?)
}

#[allow(clippy::too_many_arguments)]
fn journal(
    conn: &Connection,
    device: &str,
    entity: &str,
    id: Uuid,
    op: &str,
    before: Option<&Qso>,
    after: Option<&Qso>,
    undone: bool,
) -> Result<()> {
    conn.execute(
        "INSERT INTO journal (ts, device, entity, entity_id, op, before, after, undone)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            ts(Utc::now()),
            device,
            entity,
            id.to_string(),
            op,
            before.map(serde_json::to_string).transpose()?,
            after.map(serde_json::to_string).transpose()?,
            undone as i64,
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
