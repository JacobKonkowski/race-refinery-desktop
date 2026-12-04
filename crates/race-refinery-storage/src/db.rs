//! SQLite storage. Persists [`AnalyzedSession`] products and serves read models.
//!
//! Schema is versioned via `PRAGMA user_version`. Current schema is **v12**.
//! Versions older than 2 are wiped once (pre-v2 had incompatible lap taxonomy);
//! upgrades from v2 onward use incremental migrations (v3 GPS … v12 track layouts).
//! Full wipe remains available via the explicit `clear_database` debug command only.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::PathBuf;

use race_refinery_analysis::{
    clear_sticky_times_in_place, is_phantom_lap, pace_eligible_from, AnalyzedSession, TracePoint,
    TrafficEvent,
};

use super::models::*;

const SCHEMA_VERSION: i64 = 12;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sessions (
    id INTEGER PRIMARY KEY,
    ibt_path TEXT UNIQUE NOT NULL,
    file_hash TEXT NOT NULL,
    track TEXT NOT NULL DEFAULT '',
    car TEXT NOT NULL DEFAULT '',
    session_date TEXT NOT NULL DEFAULT '',
    lap_count INTEGER NOT NULL DEFAULT 0,
    best_lap_ms REAL,
    imported_at TEXT NOT NULL,
    track_layout_known INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS laps (
    id INTEGER PRIMARY KEY,
    session_id INTEGER NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    session_num INTEGER NOT NULL DEFAULT 0,
    session_type TEXT NOT NULL DEFAULT '',
    iracing_lap INTEGER NOT NULL DEFAULT 0,
    lap_number INTEGER NOT NULL,
    lap_time_ms REAL,
    delta_best_ok INTEGER,
    delta_session_best_ok INTEGER,
    on_pit_road_start INTEGER NOT NULL DEFAULT 0,
    on_pit_road_end INTEGER NOT NULL DEFAULT 0,
    lap_dist_pct_min REAL,
    lap_dist_pct_max REAL,
    pace_eligible INTEGER NOT NULL DEFAULT 0,
    fuel_start REAL,
    fuel_used REAL,
    avg_speed REAL,
    lf_temp REAL,
    rf_temp REAL,
    lr_temp REAL,
    rr_temp REAL,
    lf_pressure REAL,
    rf_pressure REAL,
    lr_pressure REAL,
    rr_pressure REAL,
    UNIQUE(session_id, session_num, lap_number)
);

CREATE TABLE IF NOT EXISTS sectors (
    id INTEGER PRIMARY KEY,
    lap_id INTEGER NOT NULL REFERENCES laps(id) ON DELETE CASCADE,
    sector_num INTEGER NOT NULL,
    time_ms REAL NOT NULL,
    UNIQUE(lap_id, sector_num)
);

CREATE TABLE IF NOT EXISTS lap_traces (
    id INTEGER PRIMARY KEY,
    lap_id INTEGER NOT NULL REFERENCES laps(id) ON DELETE CASCADE,
    dist_pct REAL NOT NULL,
    speed REAL NOT NULL,
    throttle REAL NOT NULL,
    brake REAL NOT NULL,
    gear INTEGER NOT NULL,
    steering REAL NOT NULL,
    lat REAL,
    lon REAL,
    elapsed_ms REAL,
    throttle_raw REAL,
    brake_raw REAL,
    clutch REAL,
    clutch_raw REAL,
    handbrake_raw REAL,
    abs_active INTEGER,
    rpm REAL,
    lat_accel REAL,
    long_accel REAL,
    yaw_rate REAL
);

CREATE TABLE IF NOT EXISTS lap_traffic_events (
    id INTEGER PRIMARY KEY,
    lap_id INTEGER NOT NULL REFERENCES laps(id) ON DELETE CASCADE,
    dist_pct REAL NOT NULL,
    kind TEXT NOT NULL DEFAULT 'nearby'
);

CREATE TABLE IF NOT EXISTS lap_sets (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    track TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS lap_set_members (
    set_id INTEGER NOT NULL REFERENCES lap_sets(id) ON DELETE CASCADE,
    lap_id INTEGER NOT NULL REFERENCES laps(id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    PRIMARY KEY (set_id, lap_id)
);

CREATE TABLE IF NOT EXISTS lap_categories (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    rule_json TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_laps_session ON laps(session_id);
CREATE INDEX IF NOT EXISTS idx_sectors_lap ON sectors(lap_id);
CREATE INDEX IF NOT EXISTS idx_traces_lap ON lap_traces(lap_id);
CREATE INDEX IF NOT EXISTS idx_traffic_lap ON lap_traffic_events(lap_id);
CREATE INDEX IF NOT EXISTS idx_set_members_lap ON lap_set_members(lap_id);
";

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open() -> Result<Self> {
        let path = db_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::open_at(&path)
    }

    /// Open (and migrate) a database file outside the default location.
    pub fn open_at(path: &std::path::Path) -> Result<Self> {
        let conn = Connection::open(path).context("open sqlite database")?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;",
        )?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    #[cfg(test)]
    fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys=ON;")?;
        Self::migrate(&conn)?;
        Ok(Self { conn })
    }

    /// Apply schema migrations.
    ///
    /// - `version < 2`: one-time drop/recreate (incompatible pre-v2 layout).
    /// - `version >= 2`: create-if-not-exists + future incremental steps only.
    ///
    /// Explicit wipe: [`Database::clear_all`] / `clear_database_cmd` (debug builds).
    fn migrate(conn: &Connection) -> Result<()> {
        let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version < 2 {
            conn.execute_batch(
                "DROP TABLE IF EXISTS session_standings;
                 DROP TABLE IF EXISTS lap_set_members;
                 DROP TABLE IF EXISTS lap_sets;
                 DROP TABLE IF EXISTS lap_categories;
                 DROP TABLE IF EXISTS lap_traffic_events;
                 DROP TABLE IF EXISTS lap_traces;
                 DROP TABLE IF EXISTS sectors;
                 DROP TABLE IF EXISTS laps;
                 DROP TABLE IF EXISTS sessions;",
            )?;
            conn.execute_batch(SCHEMA)?;
            // A fresh schema already matches the current version.
            conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
        } else {
            conn.execute_batch(SCHEMA)?;
            // v3 keeps GPS on trace samples for racing lines. Existing rows stay
            // NULL until their session is re-imported.
            if version < 3 {
                add_column_if_missing(conn, "lap_traces", "lat", "REAL")?;
                add_column_if_missing(conn, "lap_traces", "lon", "REAL")?;
            }
            // v4 keeps elapsed lap time on trace samples for corner timing.
            if version < 4 {
                add_column_if_missing(conn, "lap_traces", "elapsed_ms", "REAL")?;
            }
            // v5 keeps the driver's raw pedals (before auto-blip / TC / ABS)
            // alongside the applied values, plus clutch and handbrake.
            if version < 5 {
                for col in [
                    "throttle_raw",
                    "brake_raw",
                    "clutch",
                    "clutch_raw",
                    "handbrake_raw",
                ] {
                    add_column_if_missing(conn, "lap_traces", col, "REAL")?;
                }
            }
            // v6 keeps `BrakeABSactive` for assist analysis.
            if version < 6 {
                add_column_if_missing(conn, "lap_traces", "abs_active", "INTEGER")?;
            }
            // v7 RPM.
            if version < 7 {
                add_column_if_missing(conn, "lap_traces", "rpm", "REAL")?;
            }
            // v8 dynamics.
            if version < 8 {
                for col in ["lat_accel", "long_accel", "yaw_rate"] {
                    add_column_if_missing(conn, "lap_traces", col, "REAL")?;
                }
            }
            // v9 tire pressures on lap aggregates.
            if version < 9 {
                for col in ["lf_pressure", "rf_pressure", "lr_pressure", "rr_pressure"] {
                    add_column_if_missing(conn, "laps", col, "REAL")?;
                }
            }
            // v10 sparse traffic and v11 lap sets / categories (tables created by SCHEMA above).
            // v12 marks sessions whose `track` includes the layout. Older rows stay 0
            // until the layout is backfilled from their IBT.
            if version < 12 {
                add_column_if_missing(
                    conn,
                    "sessions",
                    "track_layout_known",
                    "INTEGER NOT NULL DEFAULT 0",
                )?;
            }
            if version < SCHEMA_VERSION {
                conn.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
            }
        }
        Ok(())
    }

    pub fn hash_exists(&self, hash: &str) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE file_hash = ?1",
            params![hash],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    pub fn path_exists(&self, path: &str) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM sessions WHERE ibt_path = ?1",
            params![path],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    /// Look up an existing session by file identity hash (path+size+mtime key).
    pub fn find_session_id_by_hash(&self, hash: &str) -> Result<Option<i64>> {
        self.conn
            .query_row(
                "SELECT id FROM sessions WHERE file_hash = ?1 LIMIT 1",
                params![hash],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    /// Look up an existing session by absolute IBT path.
    pub fn find_session_id_by_path(&self, path: &str) -> Result<Option<i64>> {
        self.conn
            .query_row(
                "SELECT id FROM sessions WHERE ibt_path = ?1 LIMIT 1",
                params![path],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    /// Persist an analyzed session and all of its laps/sectors/traces.
    pub fn insert_session(
        &self,
        ibt_path: &str,
        file_hash: &str,
        session: &AnalyzedSession,
    ) -> Result<i64> {
        let tx = self.conn.unchecked_transaction()?;
        let session_id = Self::insert_session_rows(&tx, ibt_path, file_hash, session)?;
        tx.commit()?;
        Ok(session_id)
    }

    /// Replace a session with a fresh analysis of its IBT, in one transaction.
    ///
    /// Any failure leaves the old session untouched. Saved-set memberships move to
    /// the re-analyzed laps that match by sub-session and iRacing lap number.
    pub fn replace_session(
        &self,
        session_id: i64,
        ibt_path: &str,
        file_hash: &str,
        session: &AnalyzedSession,
    ) -> Result<i64> {
        let tx = self.conn.unchecked_transaction()?;
        let members = {
            let mut stmt = tx.prepare(
                "SELECT m.set_id, m.position, l.session_num, l.iracing_lap, l.lap_number
                 FROM lap_set_members m JOIN laps l ON l.id = m.lap_id
                 WHERE l.session_id = ?1",
            )?;
            let rows = stmt.query_map(params![session_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i32>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, i32>(3)?,
                    row.get::<_, i32>(4)?,
                ))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        tx.execute("DELETE FROM sessions WHERE id = ?1", params![session_id])?;
        let new_id = Self::insert_session_rows(&tx, ibt_path, file_hash, session)?;
        for (set_id, position, session_num, iracing_lap, lap_number) in members {
            // An active reset can repeat an iRacing lap number; prefer the same ordinal.
            let lap_id: Option<i64> = tx
                .query_row(
                    "SELECT id FROM laps
                     WHERE session_id = ?1 AND session_num = ?2 AND iracing_lap = ?3
                     ORDER BY (lap_number = ?4) DESC, id LIMIT 1",
                    params![new_id, session_num, iracing_lap, lap_number],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(lap_id) = lap_id {
                tx.execute(
                    "INSERT OR IGNORE INTO lap_set_members (set_id, lap_id, position)
                     VALUES (?1, ?2, ?3)",
                    params![set_id, lap_id, position],
                )?;
            }
        }
        Self::sync_set_tracks(&tx, new_id, &session.track)?;
        tx.commit()?;
        Ok(new_id)
    }

    /// Sessions imported before layouts were part of `track`: `(id, ibt_path)`.
    pub fn sessions_missing_layout(&self) -> Result<Vec<(i64, String)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, ibt_path FROM sessions WHERE track_layout_known = 0")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(Into::into)
    }

    /// Store a session's layout-qualified track name.
    pub fn set_session_track(&self, session_id: i64, track: &str) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE sessions SET track = ?1, track_layout_known = 1 WHERE id = ?2",
            params![track, session_id],
        )?;
        Self::sync_set_tracks(&tx, session_id, track)?;
        tx.commit()?;
        Ok(())
    }

    /// Rename sets holding this session's laps once all their laps agree on `track`.
    fn sync_set_tracks(conn: &Connection, session_id: i64, track: &str) -> Result<()> {
        conn.execute(
            "UPDATE lap_sets SET track = ?1
             WHERE id IN (
                 SELECT m.set_id FROM lap_set_members m
                 JOIN laps l ON l.id = m.lap_id WHERE l.session_id = ?2
             )
             AND NOT EXISTS (
                 SELECT 1 FROM lap_set_members m
                 JOIN laps l ON l.id = m.lap_id
                 JOIN sessions s ON s.id = l.session_id
                 WHERE m.set_id = lap_sets.id AND s.track <> ?1
             )",
            params![track, session_id],
        )?;
        Ok(())
    }

    /// A session's fastest pace-eligible lap.
    pub fn best_lap_id(&self, session_id: i64) -> Result<Option<i64>> {
        self.conn
            .query_row(
                "SELECT id FROM laps
                 WHERE session_id = ?1 AND pace_eligible = 1 AND lap_time_ms IS NOT NULL
                 ORDER BY lap_time_ms LIMIT 1",
                params![session_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    fn insert_session_rows(
        tx: &Connection,
        ibt_path: &str,
        file_hash: &str,
        session: &AnalyzedSession,
    ) -> Result<i64> {
        let imported_at = chrono::Utc::now().to_rfc3339();
        let best_lap_ms = session.best_lap_ms();
        let lap_count = session.laps.len() as i32;

        tx.execute(
            "INSERT INTO sessions (ibt_path, file_hash, track, car, session_date, lap_count, best_lap_ms, imported_at, track_layout_known)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1)",
            params![
                ibt_path,
                file_hash,
                session.track,
                session.car,
                session.session_date,
                lap_count,
                best_lap_ms,
                imported_at
            ],
        )?;
        let session_id = tx.last_insert_rowid();

        let mut lap_stmt = tx.prepare(
            "INSERT INTO laps (
                session_id, session_num, session_type, iracing_lap, lap_number, lap_time_ms,
                delta_best_ok, delta_session_best_ok, on_pit_road_start, on_pit_road_end,
                lap_dist_pct_min, lap_dist_pct_max, pace_eligible,
                fuel_start, fuel_used, avg_speed, lf_temp, rf_temp, lr_temp, rr_temp,
                lf_pressure, rf_pressure, lr_pressure, rr_pressure
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
        )?;
        let mut sector_stmt =
            tx.prepare("INSERT INTO sectors (lap_id, sector_num, time_ms) VALUES (?1, ?2, ?3)")?;
        let mut trace_stmt = tx.prepare(
            "INSERT INTO lap_traces (lap_id, dist_pct, speed, throttle, brake, gear, steering, lat, lon, elapsed_ms,
                 throttle_raw, brake_raw, clutch, clutch_raw, handbrake_raw, abs_active,
                 rpm, lat_accel, long_accel, yaw_rate)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        )?;
        let mut traffic_stmt = tx.prepare(
            "INSERT INTO lap_traffic_events (lap_id, dist_pct, kind) VALUES (?1, ?2, ?3)",
        )?;

        for lap in &session.laps {
            lap_stmt.execute(params![
                session_id,
                lap.session_num,
                lap.session_type,
                lap.iracing_lap,
                lap.lap_number,
                lap.lap_time_ms,
                lap.delta_best_ok.map(|b| b as i32),
                lap.delta_session_best_ok.map(|b| b as i32),
                lap.on_pit_road_start as i32,
                lap.on_pit_road_end as i32,
                lap.lap_dist_pct_min as f64,
                lap.lap_dist_pct_max as f64,
                lap.pace_eligible() as i32,
                lap.fuel_start,
                lap.fuel_used,
                lap.avg_speed,
                lap.lf_temp,
                lap.rf_temp,
                lap.lr_temp,
                lap.rr_temp,
                lap.lf_pressure,
                lap.rf_pressure,
                lap.lr_pressure,
                lap.rr_pressure,
            ])?;
            let lap_id = tx.last_insert_rowid();

            for (sector_num, time_ms) in &lap.sectors {
                sector_stmt.execute(params![lap_id, sector_num, time_ms])?;
            }
            for point in &lap.traces {
                trace_stmt.execute(params![
                    lap_id,
                    point.dist_pct,
                    point.speed,
                    point.throttle,
                    point.brake,
                    point.gear,
                    point.steering,
                    point.lat,
                    point.lon,
                    point.elapsed_ms,
                    point.throttle_raw,
                    point.brake_raw,
                    point.clutch,
                    point.clutch_raw,
                    point.handbrake_raw,
                    point.abs_active,
                    point.rpm,
                    point.lat_accel,
                    point.long_accel,
                    point.yaw_rate,
                ])?;
            }
            for ev in &lap.traffic_events {
                traffic_stmt.execute(params![lap_id, ev.dist_pct, ev.kind])?;
            }
        }

        Ok(session_id)
    }

    pub fn clear_all(&self) -> Result<usize> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
        self.conn.execute_batch(
            "DELETE FROM lap_set_members;
             DELETE FROM lap_sets;
             DELETE FROM lap_categories;
             DELETE FROM lap_traffic_events;
             DELETE FROM lap_traces;
             DELETE FROM sectors;
             DELETE FROM laps;
             DELETE FROM sessions;",
        )?;
        Ok(count as usize)
    }

    pub fn delete_session(&self, session_id: i64) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM sessions WHERE id = ?1", params![session_id])?;
        Ok(affected > 0)
    }

    pub fn list_sessions(&self) -> Result<Vec<SessionSummary>> {
        Ok(self
            .list_library()?
            .into_iter()
            .map(|row| row.session)
            .collect())
    }

    /// Sessions with the laps the explorer shows, after the same display cleanup as the list.
    pub fn list_library(&self) -> Result<Vec<LibrarySession>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ibt_path, track, car, session_date, lap_count, best_lap_ms, imported_at
             FROM sessions ORDER BY imported_at DESC",
        )?;
        let rows = stmt.query_map([], row_to_session_summary)?;
        let mut sessions = rows.collect::<Result<Vec<_>, _>>()?;
        let mut library = Vec::with_capacity(sessions.len());
        for session in &mut sessions {
            let mut laps = self.load_lap_summaries(session.id)?;
            apply_lap_display_cleanup(&mut laps);
            apply_subsession_deltas(&mut laps);
            session.lap_count = laps.len() as i32;
            session.best_lap_ms = best_pace_eligible_ms(&laps);
            session.session_type = latest_session_type(&laps);
            let library_laps = laps
                .iter()
                .map(|lap| LibraryLap {
                    id: lap.id,
                    lap_number: lap.lap_number,
                    lap_time_ms: lap.lap_time_ms,
                    pace_eligible: lap.pace_eligible,
                    session_type: lap.session_type.clone(),
                    on_pit_road_start: lap.on_pit_road_start,
                    on_pit_road_end: lap.on_pit_road_end,
                    delta_to_best_ms: lap.delta_to_best_ms,
                })
                .collect();
            library.push(LibrarySession {
                session: session.clone(),
                laps: library_laps,
            });
        }
        Ok(library)
    }

    /// Personal bests per track and car, most recently driven first. Only
    /// pace-eligible laps count.
    pub fn list_personal_bests(&self) -> Result<Vec<PersonalBest>> {
        use std::collections::BTreeMap;

        let mut stmt = self.conn.prepare(
            "SELECT id, ibt_path, track, car, session_date, lap_count, best_lap_ms, imported_at
             FROM sessions WHERE track <> '' ORDER BY session_date, id",
        )?;
        let sessions = stmt
            .query_map([], row_to_session_summary)?
            .collect::<Result<Vec<_>, _>>()?;

        let mut groups: BTreeMap<(String, String), PersonalBest> = BTreeMap::new();
        let mut sector_laps: BTreeMap<(String, String), Vec<Vec<SectorTime>>> = BTreeMap::new();
        for session in sessions {
            let mut laps = self.load_lap_summaries(session.id)?;
            apply_lap_display_cleanup(&mut laps);
            laps.retain(|l| l.pace_eligible);
            let Some((best_id, best_ms)) = laps
                .iter()
                .filter_map(|l| Some((l.id, l.lap_time_ms?)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
            else {
                continue;
            };
            let key = (session.track.clone(), session.car.clone());
            for lap in &laps {
                let sectors = self.get_sectors(lap.id)?;
                if lap.lap_time_ms.is_some_and(|t| covers_lap(&sectors, t)) {
                    sector_laps.entry(key.clone()).or_default().push(sectors);
                }
            }
            let entry = groups.entry(key).or_insert_with(|| PersonalBest {
                track: session.track.clone(),
                car: session.car.clone(),
                best_lap_ms: best_ms,
                lap_id: best_id,
                session_id: session.id,
                session_date: session.session_date.clone(),
                theoretical_ms: None,
                best_sectors: Vec::new(),
                sessions: Vec::new(),
            });
            if best_ms < entry.best_lap_ms {
                entry.best_lap_ms = best_ms;
                entry.lap_id = best_id;
                entry.session_id = session.id;
                entry.session_date = session.session_date.clone();
            }
            entry.sessions.push(SessionBest {
                session_id: session.id,
                session_date: session.session_date,
                best_lap_ms: best_ms,
            });
        }

        let mut out: Vec<PersonalBest> = groups
            .into_iter()
            .map(|(key, mut pb)| {
                pb.best_sectors = best_sectors(sector_laps.get(&key).map_or(&[][..], |v| v));
                if !pb.best_sectors.is_empty() {
                    let sum: f64 = pb.best_sectors.iter().map(|s| s.time_ms).sum();
                    pb.theoretical_ms = Some(sum.min(pb.best_lap_ms));
                }
                pb
            })
            .collect();
        let last = |pb: &PersonalBest| pb.sessions.last().map(|s| s.session_date.clone());
        out.sort_by_key(|pb| std::cmp::Reverse(last(pb)));
        Ok(out)
    }

    pub fn get_session(&self, session_id: i64) -> Result<Option<SessionDetail>> {
        let mut session = match self.get_session_summary(session_id)? {
            Some(s) => s,
            None => return Ok(None),
        };
        let laps = self.get_laps_for_session(session_id)?;
        // Refresh summary fields from cleaned display rows (covers pre-cleanup imports).
        session.lap_count = laps.len() as i32;
        session.best_lap_ms = best_pace_eligible_ms(&laps);
        session.session_type = latest_session_type(&laps);
        Ok(Some(SessionDetail { session, laps }))
    }

    pub fn list_lap_sets(&self) -> Result<Vec<LapSetSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.id, s.name, s.track, s.created_at, COUNT(m.lap_id)
             FROM lap_sets s
             LEFT JOIN lap_set_members m ON m.set_id = s.id
             GROUP BY s.id
             ORDER BY s.created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(LapSetSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                track: row.get(2)?,
                created_at: row.get(3)?,
                lap_count: row.get(4)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_lap_set(&self, set_id: i64) -> Result<Option<LapSetDetail>> {
        let set = match self.lap_set_summary(set_id)? {
            Some(set) => set,
            None => return Ok(None),
        };
        let mut stmt = self.conn.prepare(
            "SELECT l.id, s.id, s.car, s.session_date
             FROM lap_set_members m
             JOIN laps l ON l.id = m.lap_id
             JOIN sessions s ON s.id = l.session_id
             WHERE m.set_id = ?1
             ORDER BY m.position",
        )?;
        let members = stmt.query_map(params![set_id], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        let members = members.collect::<Result<Vec<_>, _>>()?;
        let laps = self.assemble_set_laps(members)?;
        Ok(Some(LapSetDetail { set, laps }))
    }

    /// Load these laps for the compare workspace. Every lap must share one track.
    pub fn load_laps(&self, lap_ids: &[i64]) -> Result<Vec<SetLap>> {
        let mut seen = std::collections::HashSet::new();
        let mut ids = Vec::new();
        for lap_id in lap_ids {
            if seen.insert(*lap_id) {
                ids.push(*lap_id);
            }
        }
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let mut members = Vec::new();
        let mut track: Option<String> = None;
        for lap_id in ids {
            let found: Option<(i64, String, String, String)> = self
                .conn
                .query_row(
                    "SELECT s.id, s.track, s.car, s.session_date
                     FROM laps l
                     JOIN sessions s ON s.id = l.session_id
                     WHERE l.id = ?1",
                    params![lap_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .optional()?;
            let Some((session_id, lap_track, car, session_date)) = found else {
                anyhow::bail!("Lap {lap_id} was not found");
            };
            match &track {
                None => track = Some(lap_track),
                Some(current) if current == &lap_track => {}
                Some(_) => anyhow::bail!("That lap is from a different track"),
            }
            members.push((lap_id, session_id, car, session_date));
        }
        self.assemble_set_laps(members)
    }

    fn assemble_set_laps(&self, members: Vec<(i64, i64, String, String)>) -> Result<Vec<SetLap>> {
        let mut session_order: Vec<i64> = Vec::new();
        for (_, session_id, _, _) in &members {
            if !session_order.contains(session_id) {
                session_order.push(*session_id);
            }
        }
        let mut laps_by_session = std::collections::HashMap::new();
        for session_id in session_order {
            laps_by_session.insert(session_id, self.get_laps_for_session(session_id)?);
        }

        let mut laps = Vec::new();
        for (lap_id, session_id, car, session_date) in members {
            let Some(session_laps) = laps_by_session.get(&session_id) else {
                continue;
            };
            let Some(lap) = session_laps.iter().find(|lap| lap.id == lap_id) else {
                continue;
            };
            laps.push(SetLap {
                session_id,
                car,
                session_date,
                lap: lap.clone(),
            });
        }
        let mut owned: Vec<LapSummary> = laps.iter().map(|row| row.lap.clone()).collect();
        apply_set_deltas(&mut owned);
        for (row, lap) in laps.iter_mut().zip(owned) {
            row.lap = lap;
        }
        Ok(laps)
    }

    /// Create or replace a set. Every lap must belong to `track`.
    pub fn save_lap_set(
        &self,
        id: Option<i64>,
        name: &str,
        track: &str,
        lap_ids: &[i64],
    ) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            anyhow::bail!("Set name is required");
        }
        let track = track.trim();
        if track.is_empty() {
            anyhow::bail!("A set needs a track");
        }
        let mut seen = std::collections::HashSet::new();
        let mut ids = Vec::new();
        for lap_id in lap_ids {
            if seen.insert(*lap_id) {
                ids.push(*lap_id);
            }
        }
        if ids.is_empty() {
            anyhow::bail!("A set needs at least one lap");
        }
        for lap_id in &ids {
            let lap_track: Option<String> = self
                .conn
                .query_row(
                    "SELECT s.track FROM laps l
                     JOIN sessions s ON s.id = l.session_id
                     WHERE l.id = ?1",
                    params![lap_id],
                    |row| row.get(0),
                )
                .optional()?;
            match lap_track {
                Some(found) if found == track => {}
                Some(_) => anyhow::bail!("That lap is from a different track"),
                None => anyhow::bail!("Lap {lap_id} was not found"),
            }
        }

        let tx = self.conn.unchecked_transaction()?;
        let set_id = if let Some(id) = id {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT track FROM lap_sets WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(existing_track) = existing else {
                anyhow::bail!("Set was not found");
            };
            if existing_track != track {
                anyhow::bail!("A set stays on its track");
            }
            tx.execute(
                "UPDATE lap_sets SET name = ?1 WHERE id = ?2",
                params![name, id],
            )?;
            tx.execute("DELETE FROM lap_set_members WHERE set_id = ?1", params![id])?;
            id
        } else {
            tx.execute(
                "INSERT INTO lap_sets (name, track, created_at) VALUES (?1, ?2, ?3)",
                params![name, track, chrono::Utc::now().to_rfc3339()],
            )?;
            tx.last_insert_rowid()
        };
        for (position, lap_id) in ids.iter().enumerate() {
            tx.execute(
                "INSERT INTO lap_set_members (set_id, lap_id, position) VALUES (?1, ?2, ?3)",
                params![set_id, lap_id, position as i32],
            )?;
        }
        tx.commit()?;
        Ok(set_id)
    }

    pub fn delete_lap_set(&self, set_id: i64) -> Result<bool> {
        let affected = self
            .conn
            .execute("DELETE FROM lap_sets WHERE id = ?1", params![set_id])?;
        Ok(affected > 0)
    }

    pub fn list_lap_categories(&self) -> Result<Vec<LapCategory>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, rule_json, created_at FROM lap_categories ORDER BY created_at DESC",
        )?;
        let rows = stmt.query_map([], |row| {
            let json: String = row.get(2)?;
            let rule = serde_json::from_str(&json).unwrap_or_default();
            Ok(LapCategory {
                id: row.get(0)?,
                name: row.get(1)?,
                rule,
                created_at: row.get(3)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn save_lap_category(
        &self,
        id: Option<i64>,
        name: &str,
        rule: &CategoryRule,
    ) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            anyhow::bail!("Category name is required");
        }
        let json = serde_json::to_string(rule)?;
        if let Some(id) = id {
            let affected = self.conn.execute(
                "UPDATE lap_categories SET name = ?1, rule_json = ?2 WHERE id = ?3",
                params![name, json, id],
            )?;
            if affected == 0 {
                anyhow::bail!("Category was not found");
            }
            Ok(id)
        } else {
            self.conn.execute(
                "INSERT INTO lap_categories (name, rule_json, created_at) VALUES (?1, ?2, ?3)",
                params![name, json, chrono::Utc::now().to_rfc3339()],
            )?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_lap_category(&self, category_id: i64) -> Result<bool> {
        let affected = self.conn.execute(
            "DELETE FROM lap_categories WHERE id = ?1",
            params![category_id],
        )?;
        Ok(affected > 0)
    }

    /// Laps that match the rule right now. A category stores the rule, not these ids.
    pub fn match_laps(&self, rule: &CategoryRule) -> Result<Vec<CategoryMatch>> {
        let mut matches = Vec::new();
        for entry in self.list_library()? {
            if !session_passes_rule(rule, &entry.session) {
                continue;
            }
            for lap in self.get_laps_for_session(entry.session.id)? {
                if lap_matches_rule(rule, &entry.session, &lap) {
                    matches.push(CategoryMatch {
                        session_id: entry.session.id,
                        track: entry.session.track.clone(),
                        car: entry.session.car.clone(),
                        session_date: entry.session.session_date.clone(),
                        lap,
                    });
                }
            }
        }
        Ok(matches)
    }

    fn lap_set_summary(&self, set_id: i64) -> Result<Option<LapSetSummary>> {
        self.conn
            .query_row(
                "SELECT s.id, s.name, s.track, s.created_at, COUNT(m.lap_id)
                 FROM lap_sets s
                 LEFT JOIN lap_set_members m ON m.set_id = s.id
                 WHERE s.id = ?1
                 GROUP BY s.id",
                params![set_id],
                |row| {
                    Ok(LapSetSummary {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        track: row.get(2)?,
                        created_at: row.get(3)?,
                        lap_count: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    fn get_session_summary(&self, session_id: i64) -> Result<Option<SessionSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ibt_path, track, car, session_date, lap_count, best_lap_ms, imported_at
             FROM sessions WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![session_id])?;
        match rows.next()? {
            Some(row) => Ok(Some(row_to_session_summary(row)?)),
            None => Ok(None),
        }
    }

    fn load_lap_summaries(&self, session_id: i64) -> Result<Vec<LapSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_num, session_type, iracing_lap, lap_number, lap_time_ms,
                    delta_best_ok, delta_session_best_ok, on_pit_road_start, on_pit_road_end,
                    lap_dist_pct_min, lap_dist_pct_max, pace_eligible,
                    fuel_start, fuel_used, avg_speed, lf_temp, rf_temp, lr_temp, rr_temp,
                    lf_pressure, rf_pressure, lr_pressure, rr_pressure
             FROM laps WHERE session_id = ?1 ORDER BY session_num, lap_number",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(LapSummary {
                id: row.get(0)?,
                session_num: row.get(1)?,
                session_type: row.get(2)?,
                iracing_lap: row.get(3)?,
                lap_number: row.get(4)?,
                lap_time_ms: row.get(5)?,
                delta_best_ok: row.get::<_, Option<i64>>(6)?.map(|v| v != 0),
                delta_session_best_ok: row.get::<_, Option<i64>>(7)?.map(|v| v != 0),
                on_pit_road_start: row.get::<_, i64>(8)? != 0,
                on_pit_road_end: row.get::<_, i64>(9)? != 0,
                lap_dist_pct_min: row.get(10)?,
                lap_dist_pct_max: row.get(11)?,
                pace_eligible: row.get::<_, i64>(12)? != 0,
                fuel_start: row.get(13)?,
                fuel_used: row.get(14)?,
                avg_speed: row.get(15)?,
                lf_temp: row.get(16)?,
                rf_temp: row.get(17)?,
                lr_temp: row.get(18)?,
                rr_temp: row.get(19)?,
                lf_pressure: row.get(20)?,
                rf_pressure: row.get(21)?,
                lr_pressure: row.get(22)?,
                rr_pressure: row.get(23)?,
                has_traffic: false,
                sectors: Vec::new(),
                delta_to_best_ms: None,
            })
        })?;
        let mut laps = rows.collect::<Result<Vec<_>, _>>()?;
        for lap in &mut laps {
            lap.has_traffic = self.lap_has_traffic(lap.id)?;
        }
        Ok(laps)
    }

    fn lap_has_traffic(&self, lap_id: i64) -> Result<bool> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM lap_traffic_events WHERE lap_id = ?1",
            params![lap_id],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }

    fn get_laps_for_session(&self, session_id: i64) -> Result<Vec<LapSummary>> {
        let mut laps = self.load_lap_summaries(session_id)?;
        apply_lap_display_cleanup(&mut laps);
        apply_subsession_deltas(&mut laps);
        for lap in &mut laps {
            lap.sectors = self.get_sectors(lap.id)?;
        }
        Ok(laps)
    }

    fn get_sectors(&self, lap_id: i64) -> Result<Vec<SectorTime>> {
        let mut stmt = self.conn.prepare(
            "SELECT sector_num, time_ms FROM sectors WHERE lap_id = ?1 ORDER BY sector_num",
        )?;
        let rows = stmt.query_map(params![lap_id], |row| {
            Ok(SectorTime {
                sector_num: row.get(0)?,
                time_ms: row.get(1)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    pub fn get_lap_traces(&self, lap_ids: &[i64]) -> Result<Vec<LapTrace>> {
        let mut traces = Vec::new();
        for lap_id in lap_ids {
            let lap_number: i32 = self.conn.query_row(
                "SELECT lap_number FROM laps WHERE id = ?1",
                params![lap_id],
                |row| row.get(0),
            )?;
            traces.push(LapTrace {
                lap_id: *lap_id,
                lap_number,
                points: self.get_trace_points(*lap_id)?,
            });
        }
        Ok(traces)
    }

    fn get_trace_points(&self, lap_id: i64) -> Result<Vec<TracePoint>> {
        let mut stmt = self.conn.prepare(
            "SELECT dist_pct, speed, throttle, brake, gear, steering, lat, lon, elapsed_ms,
                    throttle_raw, brake_raw, clutch, clutch_raw, handbrake_raw, abs_active,
                    rpm, lat_accel, long_accel, yaw_rate
             FROM lap_traces WHERE lap_id = ?1 ORDER BY dist_pct",
        )?;
        let points = stmt
            .query_map(params![lap_id], |row| {
                Ok(TracePoint {
                    dist_pct: row.get(0)?,
                    speed: row.get(1)?,
                    throttle: row.get(2)?,
                    brake: row.get(3)?,
                    gear: row.get(4)?,
                    steering: row.get(5)?,
                    lat: row.get(6)?,
                    lon: row.get(7)?,
                    elapsed_ms: row.get(8)?,
                    throttle_raw: row.get(9)?,
                    brake_raw: row.get(10)?,
                    clutch: row.get(11)?,
                    clutch_raw: row.get(12)?,
                    handbrake_raw: row.get(13)?,
                    abs_active: row.get(14)?,
                    rpm: row.get(15)?,
                    lat_accel: row.get(16)?,
                    long_accel: row.get(17)?,
                    yaw_rate: row.get(18)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(points)
    }

    fn get_traffic_events(&self, lap_id: i64) -> Result<Vec<TrafficEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT dist_pct, kind FROM lap_traffic_events WHERE lap_id = ?1 ORDER BY dist_pct",
        )?;
        let rows = stmt.query_map(params![lap_id], |row| {
            Ok(TrafficEvent {
                dist_pct: row.get(0)?,
                kind: row.get(1)?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// Data needed to compare a single lap: time, sectors, traces, traffic.
    pub fn get_lap_compare_data(&self, lap_id: i64) -> Result<LapCompareData> {
        let lap_time_ms: Option<f64> = self.conn.query_row(
            "SELECT lap_time_ms FROM laps WHERE id = ?1",
            params![lap_id],
            |row| row.get(0),
        )?;
        let sectors = self
            .get_sectors(lap_id)?
            .into_iter()
            .map(|s| (s.sector_num, s.time_ms))
            .collect();
        let traces = self.get_trace_points(lap_id)?;
        let traffic = self.get_traffic_events(lap_id)?;
        Ok((lap_time_ms, sectors, traces, traffic))
    }
}

/// `(lap_time_ms, sectors, traces, traffic)` for [`Database::get_lap_compare_data`].
pub type LapCompareData = (
    Option<f64>,
    Vec<(i32, f64)>,
    Vec<TracePoint>,
    Vec<TrafficEvent>,
);

fn apply_lap_display_cleanup(laps: &mut Vec<LapSummary>) {
    laps.retain(|l| {
        let max = l.lap_dist_pct_max.unwrap_or(0.0) as f32;
        !is_phantom_lap(l.iracing_lap, max)
    });

    {
        use std::collections::HashMap;
        let mut counters: HashMap<i32, i32> = HashMap::new();
        for lap in laps.iter_mut() {
            let n = counters.entry(lap.session_num).or_insert(0);
            *n += 1;
            lap.lap_number = *n;
        }
    }

    clear_sticky_times_in_place(
        laps,
        |l| l.session_num,
        |l| l.lap_time_ms,
        |l, t| l.lap_time_ms = t,
        |l| l.lap_dist_pct_max.unwrap_or(0.0) as f32,
        |l| l.delta_best_ok,
        |l| l.delta_session_best_ok,
    );

    for lap in laps.iter_mut() {
        let max = lap.lap_dist_pct_max.unwrap_or(0.0) as f32;
        lap.pace_eligible = pace_eligible_from(
            lap.lap_time_ms,
            lap.delta_best_ok,
            lap.delta_session_best_ok,
            max,
        );
    }
}

/// Delta versus the fastest pace-eligible lap in each lap's own sub-session.
fn apply_subsession_deltas(laps: &mut [LapSummary]) {
    let mut best_by_subsession: std::collections::HashMap<i32, f64> =
        std::collections::HashMap::new();
    for lap in laps.iter() {
        if lap.pace_eligible {
            if let Some(time) = lap.lap_time_ms {
                best_by_subsession
                    .entry(lap.session_num)
                    .and_modify(|best| {
                        if time < *best {
                            *best = time;
                        }
                    })
                    .or_insert(time);
            }
        }
    }
    for lap in laps.iter_mut() {
        lap.delta_to_best_ms = match (lap.lap_time_ms, best_by_subsession.get(&lap.session_num)) {
            (Some(time), Some(best)) if time > 0.0 && *best > 0.0 => Some(time - best),
            _ => None,
        };
    }
}

/// Delta versus the fastest pace-eligible lap in this list (a saved set, not a sub-session).
fn apply_set_deltas(laps: &mut [LapSummary]) {
    let best = best_pace_eligible_ms(laps);
    for lap in laps.iter_mut() {
        lap.delta_to_best_ms = match (lap.lap_time_ms, best) {
            (Some(time), Some(best)) if time > 0.0 && best > 0.0 => Some(time - best),
            _ => None,
        };
    }
}

/// Whether a lap's sectors add up to its lap time (none missing).
fn covers_lap(sectors: &[SectorTime], lap_time_ms: f64) -> bool {
    let sum: f64 = sectors.iter().map(|s| s.time_ms).sum();
    !sectors.is_empty() && (sum - lap_time_ms).abs() <= lap_time_ms * 0.01
}

/// Fastest time per sector over laps that share the most common sector layout.
fn best_sectors(laps: &[Vec<SectorTime>]) -> Vec<SectorTime> {
    let mut counts = std::collections::BTreeMap::<usize, usize>::new();
    for lap in laps {
        *counts.entry(lap.len()).or_default() += 1;
    }
    let Some((&len, _)) = counts.iter().max_by_key(|(_, n)| **n) else {
        return Vec::new();
    };
    let mut best: Vec<SectorTime> = Vec::new();
    for lap in laps.iter().filter(|l| l.len() == len) {
        for s in lap {
            match best.iter_mut().find(|b| b.sector_num == s.sector_num) {
                Some(b) => b.time_ms = b.time_ms.min(s.time_ms),
                None => best.push(s.clone()),
            }
        }
    }
    best
}

fn best_pace_eligible_ms(laps: &[LapSummary]) -> Option<f64> {
    laps.iter()
        .filter(|l| l.pace_eligible)
        .filter_map(|l| l.lap_time_ms)
        .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
}

fn row_to_session_summary(row: &rusqlite::Row) -> rusqlite::Result<SessionSummary> {
    Ok(SessionSummary {
        id: row.get(0)?,
        ibt_path: row.get(1)?,
        track: row.get(2)?,
        car: row.get(3)?,
        session_date: row.get(4)?,
        lap_count: row.get(5)?,
        best_lap_ms: row.get(6)?,
        imported_at: row.get(7)?,
        session_type: String::new(),
    })
}

/// Session type of the latest stint (highest `session_num`), e.g. "Race".
fn latest_session_type(laps: &[LapSummary]) -> String {
    laps.iter()
        .max_by_key(|l| l.session_num)
        .map(|l| l.session_type.clone())
        .unwrap_or_default()
}

/// `ALTER TABLE ... ADD COLUMN` that tolerates the column already existing, so a
/// database created from the current `SCHEMA` can still run older migration steps.
fn add_column_if_missing(conn: &Connection, table: &str, column: &str, ty: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |row| row.get::<_, String>(1))?
        .any(|name| name.map(|n| n == column).unwrap_or(false));
    if !exists {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {ty};"))?;
    }
    Ok(())
}

pub fn db_path() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("race-refinery")
        .join("race-refinery.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert_outing(db: &Database, path: &str, track: &str, car: &str, date: &str) -> i64 {
        db.conn
            .execute(
                "INSERT INTO sessions (ibt_path, file_hash, track, car, session_date, imported_at)
                 VALUES (?1, ?1, ?2, ?3, ?4, ?4)",
                params![path, track, car, date],
            )
            .unwrap();
        db.conn.last_insert_rowid()
    }

    fn insert_lap(db: &Database, session_id: i64, number: i32, time_ms: f64, pace: bool) -> i64 {
        db.conn
            .execute(
                "INSERT INTO laps (
                    session_id, session_type, iracing_lap, lap_number, lap_time_ms,
                    delta_best_ok, delta_session_best_ok, lap_dist_pct_min, lap_dist_pct_max,
                    pace_eligible
                 ) VALUES (?1, 'Race', ?2, ?2, ?3, ?4, ?4, 0, 1, ?4)",
                params![session_id, number, time_ms, if pace { 1 } else { 0 }],
            )
            .unwrap();
        db.conn.last_insert_rowid()
    }

    #[test]
    fn set_refuses_another_track_and_deltas_use_the_set_best() {
        let db = Database::open_in_memory().unwrap();
        let spa = insert_outing(&db, "a.ibt", "Spa", "Ferrari", "2026-04-01T00:00:00+00:00");
        let monza = insert_outing(
            &db,
            "b.ibt",
            "Monza",
            "Ferrari",
            "2026-04-02T00:00:00+00:00",
        );
        let fast = insert_lap(&db, spa, 1, 90_000.0, true);
        let slow = insert_lap(&db, spa, 2, 91_000.0, true);
        let elsewhere = insert_lap(&db, monza, 1, 80_000.0, true);

        let refused = db.save_lap_set(None, "Mix", "Spa", &[fast, elsewhere]);
        assert!(refused.is_err());
        assert!(db.load_laps(&[fast, elsewhere]).is_err());
        let loaded = db.load_laps(&[slow, fast]).unwrap();
        assert_eq!(loaded[0].lap.delta_to_best_ms, Some(1_000.0));
        let library = db.list_library().unwrap();
        let spa_row = library
            .iter()
            .find(|row| row.session.track == "Spa")
            .unwrap();
        let slow_row = spa_row.laps.iter().find(|lap| lap.id == slow).unwrap();
        assert_eq!(slow_row.delta_to_best_ms, Some(1_000.0));
        assert!(!slow_row.on_pit_road_start);

        let id = db
            .save_lap_set(None, "Race pace", "Spa", &[slow, fast])
            .unwrap();
        let detail = db.get_lap_set(id).unwrap().unwrap();
        assert_eq!(detail.laps.len(), 2);
        assert_eq!(detail.laps[0].lap.id, slow);
        assert_eq!(detail.laps[0].lap.delta_to_best_ms, Some(1_000.0));
        assert_eq!(detail.laps[1].lap.delta_to_best_ms, Some(0.0));
        assert_eq!(detail.laps[0].car, "Ferrari");

        db.delete_session(spa).unwrap();
        let after = db.get_lap_set(id).unwrap().unwrap();
        assert!(after.laps.is_empty());
    }

    #[test]
    fn personal_bests_span_sessions_and_ignore_partial_sectors() {
        let db = Database::open_in_memory().unwrap();
        let first = insert_outing(&db, "a.ibt", "Spa", "Ferrari", "2026-04-01T00:00:00+00:00");
        let second = insert_outing(&db, "b.ibt", "Spa", "Ferrari", "2026-04-02T00:00:00+00:00");
        let other = insert_outing(&db, "c.ibt", "Spa", "Porsche", "2026-04-03T00:00:00+00:00");
        let sectors = |lap: i64, times: &[f64]| {
            for (i, t) in times.iter().enumerate() {
                db.conn
                    .execute(
                        "INSERT INTO sectors (lap_id, sector_num, time_ms) VALUES (?1, ?2, ?3)",
                        params![lap, i as i64 + 1, t],
                    )
                    .unwrap();
            }
        };
        let old = insert_lap(&db, first, 1, 90_000.0, true);
        sectors(old, &[29_000.0, 61_000.0]);
        let best = insert_lap(&db, second, 1, 89_500.0, true);
        sectors(best, &[29_500.0, 60_000.0]);
        // A lap missing its second sector must not produce a short total.
        let partial = insert_lap(&db, second, 2, 91_000.0, true);
        sectors(partial, &[20_000.0]);
        insert_lap(&db, second, 3, 80_000.0, false);
        insert_lap(&db, other, 1, 95_000.0, true);

        let bests = db.list_personal_bests().unwrap();
        assert_eq!(bests.len(), 2);
        assert_eq!(bests[0].car, "Porsche");
        assert_eq!(bests[0].theoretical_ms, None);
        let ferrari = &bests[1];
        assert_eq!(ferrari.best_lap_ms, 89_500.0);
        assert_eq!((ferrari.lap_id, ferrari.session_id), (best, second));
        assert_eq!(ferrari.theoretical_ms, Some(89_000.0));
        let trend: Vec<f64> = ferrari.sessions.iter().map(|s| s.best_lap_ms).collect();
        assert_eq!(trend, [90_000.0, 89_500.0]);
    }

    fn set_track(db: &Database) -> String {
        db.conn
            .query_row("SELECT track FROM lap_sets", [], |r| r.get(0))
            .unwrap()
    }

    fn analyzed(track: &str, lap_numbers: &[i32]) -> AnalyzedSession {
        use race_refinery_analysis::{analyze_session, RawFrame, SessionMeta};
        let mut frames = Vec::new();
        for &lap in lap_numbers {
            for i in 0..100 {
                frames.push(RawFrame {
                    lap,
                    lap_dist_pct: i as f32 / 100.0,
                    speed: 50.0,
                    session_time: f64::from(lap) * 100.0 + f64::from(i),
                    ..RawFrame::default()
                });
            }
        }
        let meta = SessionMeta {
            track: track.into(),
            car: "Ferrari".into(),
            session_date: "2026-04-01T00:00:00+00:00".into(),
            sector_boundaries: Vec::new(),
            session_labels: Default::default(),
        };
        analyze_session(frames, &meta)
    }

    #[test]
    fn replacing_a_session_keeps_set_members_and_renames_the_set() {
        let db = Database::open_in_memory().unwrap();
        let old = insert_outing(&db, "a.ibt", "Daytona", "Ferrari", "2026-04-01");
        let first = insert_lap(&db, old, 1, 90_000.0, true);
        let second = insert_lap(&db, old, 2, 91_000.0, true);
        let set = db
            .save_lap_set(None, "Pace", "Daytona", &[second, first])
            .unwrap();

        let fresh = analyzed("Daytona - Oval", &[1, 2]);
        assert_eq!(fresh.laps.len(), 2);
        let new_id = db.replace_session(old, "a.ibt", "hash2", &fresh).unwrap();

        let members: Vec<(i64, i32)> = db
            .conn
            .prepare(
                "SELECT l.session_id, l.iracing_lap FROM lap_set_members m
                 JOIN laps l ON l.id = m.lap_id WHERE m.set_id = ?1 ORDER BY m.position",
            )
            .unwrap()
            .query_map(params![set], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(members, vec![(new_id, 2), (new_id, 1)]);
        assert_eq!(set_track(&db), "Daytona - Oval");
    }

    #[test]
    fn failed_replace_leaves_the_old_session() {
        let db = Database::open_in_memory().unwrap();
        let old = insert_outing(&db, "a.ibt", "Spa", "Ferrari", "2026-04-01");
        insert_outing(&db, "b.ibt", "Spa", "Ferrari", "2026-04-01");
        let lap = insert_lap(&db, old, 1, 90_000.0, true);
        let set = db.save_lap_set(None, "Pace", "Spa", &[lap]).unwrap();

        // `b.ibt` already exists, so the insert half fails on the unique path.
        assert!(db
            .replace_session(old, "b.ibt", "hash2", &analyzed("Spa", &[1]))
            .is_err());
        assert!(db.get_session(old).unwrap().is_some());
        assert_eq!(db.get_lap_set(set).unwrap().unwrap().laps.len(), 1);
    }

    #[test]
    fn layout_backfill_renames_sets_once_every_lap_agrees() {
        let db = Database::open_in_memory().unwrap();
        let a = insert_outing(&db, "a.ibt", "Daytona", "Ferrari", "2026-04-01");
        let b = insert_outing(&db, "b.ibt", "Daytona", "Ferrari", "2026-04-02");
        let la = insert_lap(&db, a, 1, 90_000.0, true);
        let lb = insert_lap(&db, b, 1, 91_000.0, true);
        db.save_lap_set(None, "Pace", "Daytona", &[la, lb]).unwrap();

        assert_eq!(db.sessions_missing_layout().unwrap().len(), 2);
        db.set_session_track(a, "Daytona - Oval").unwrap();
        assert_eq!(set_track(&db), "Daytona");
        db.set_session_track(b, "Daytona - Oval").unwrap();
        assert_eq!(set_track(&db), "Daytona - Oval");
        assert!(db.sessions_missing_layout().unwrap().is_empty());
    }

    #[test]
    fn v11_databases_gain_the_layout_column() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE sessions (
                 id INTEGER PRIMARY KEY, ibt_path TEXT UNIQUE NOT NULL, file_hash TEXT NOT NULL,
                 track TEXT NOT NULL DEFAULT '', imported_at TEXT NOT NULL
             );
             INSERT INTO sessions (ibt_path, file_hash, track, imported_at)
             VALUES ('a.ibt', 'h', 'Spa', 'now');
             PRAGMA user_version = 11;",
        )
        .unwrap();
        Database::migrate(&conn).unwrap();
        let db = Database { conn };
        assert_eq!(
            db.sessions_missing_layout().unwrap(),
            vec![(1, "a.ibt".to_string())]
        );
    }

    #[test]
    fn category_requeries_instead_of_storing_ids() {
        let db = Database::open_in_memory().unwrap();
        let spa = insert_outing(&db, "a.ibt", "Spa", "Ferrari", "2026-04-01T00:00:00+00:00");
        insert_lap(&db, spa, 1, 90_000.0, true);
        insert_lap(&db, spa, 2, 91_000.0, false);
        let rule = CategoryRule {
            track: Some("Spa".into()),
            pace_eligible_only: Some(true),
            ..CategoryRule::default()
        };
        let id = db.save_lap_category(None, "Clean Spa", &rule).unwrap();
        let stored = db.list_lap_categories().unwrap();
        assert_eq!(stored[0].id, id);
        assert_eq!(stored[0].rule.track.as_deref(), Some("Spa"));
        let matches = db.match_laps(&stored[0].rule).unwrap();
        assert_eq!(matches.len(), 1);
        assert!(matches[0].lap.pace_eligible);
    }
}
