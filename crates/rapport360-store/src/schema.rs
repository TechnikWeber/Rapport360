//! Versioned schema migrations (tracked with `PRAGMA user_version`).

use rusqlite::Connection;

use crate::{Result, StoreError};

/// Each entry upgrades the schema by one version. Never edit a released entry;
/// append a new one instead.
const MIGRATIONS: &[&str] = &[
    // 1: initial schema
    "
    CREATE TABLE setting (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE station_profile (
        id         TEXT PRIMARY KEY,
        data       TEXT NOT NULL,
        is_default INTEGER NOT NULL DEFAULT 0,
        updated_at TEXT NOT NULL
    );
    CREATE TABLE qso (
        id                 TEXT PRIMARY KEY,
        call               TEXT NOT NULL,
        base_call          TEXT NOT NULL,
        start_utc          TEXT NOT NULL,
        band               TEXT,
        freq_hz            INTEGER,
        mode               TEXT NOT NULL,
        submode            TEXT,
        gridsquare         TEXT,
        dok                TEXT,
        dxcc               INTEGER,
        lat                REAL,
        lon                REAL,
        station_profile_id TEXT,
        data               TEXT NOT NULL,
        created_at         TEXT NOT NULL,
        updated_at         TEXT NOT NULL,
        deleted_at         TEXT
    );
    CREATE INDEX idx_qso_base_call ON qso(base_call);
    CREATE INDEX idx_qso_start ON qso(start_utc);
    CREATE INDEX idx_qso_dok ON qso(dok) WHERE dok IS NOT NULL;
    CREATE INDEX idx_qso_position ON qso(lat, lon) WHERE lat IS NOT NULL;
    CREATE TABLE journal (
        seq       INTEGER PRIMARY KEY AUTOINCREMENT,
        ts        TEXT NOT NULL,
        device    TEXT NOT NULL,
        entity    TEXT NOT NULL,
        entity_id TEXT NOT NULL,
        op        TEXT NOT NULL,
        before    TEXT,
        after     TEXT,
        undone    INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX idx_journal_entity ON journal(entity, entity_id);
    CREATE TABLE lookup_cache (
        provider   TEXT NOT NULL,
        key        TEXT NOT NULL,
        fetched_at TEXT NOT NULL,
        expires_at TEXT NOT NULL,
        payload    TEXT NOT NULL,
        PRIMARY KEY (provider, key)
    );
    CREATE TABLE upload_queue (
        service         TEXT NOT NULL,
        qso_id          TEXT NOT NULL,
        state           TEXT NOT NULL,
        attempts        INTEGER NOT NULL DEFAULT 0,
        last_error      TEXT,
        next_attempt_at TEXT,
        updated_at      TEXT NOT NULL,
        PRIMARY KEY (service, qso_id)
    );
    ",
];

pub(crate) fn migrate(conn: &mut Connection) -> Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let supported = MIGRATIONS.len() as i64;
    if version > supported {
        return Err(StoreError::TooNew {
            found: version,
            supported,
        });
    }
    for (idx, sql) in MIGRATIONS.iter().enumerate().skip(version as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (idx + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}
