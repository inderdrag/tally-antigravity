pub mod events;
pub mod pricing;
pub mod projects;
pub mod reports;

use rusqlite::{params, Connection, Result};
use std::path::PathBuf;

use crate::models::AppSettings;

pub fn default_db_path() -> PathBuf {
    if let Some(local) = dirs::data_local_dir() {
        return local.join("Tally").join("ledger.db");
    }
    if let Some(home) = dirs::home_dir() {
        return home.join(".tally").join("ledger.db");
    }
    PathBuf::from("tally-ledger.db")
}

pub fn open_db(path: &PathBuf) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA foreign_keys = ON;
        PRAGMA busy_timeout = 5000;
        ",
    )?;
    run_migrations(&conn)?;
    pricing::seed_default_pricing(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_memory_db() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    run_migrations(&conn)?;
    pricing::seed_default_pricing(&conn)?;
    Ok(conn)
}

fn run_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS app_settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            root_path TEXT,
            track_mode TEXT NOT NULL,
            session_filter TEXT NOT NULL DEFAULT '[]',
            status TEXT NOT NULL DEFAULT 'active',
            enabled_adapters TEXT NOT NULL DEFAULT '[]',
            grouping_mode TEXT NOT NULL DEFAULT 'session_branch',
            metadata_only INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS tasks (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            title TEXT NOT NULL,
            grouping_source TEXT NOT NULL,
            session_external_id TEXT,
            git_branch TEXT,
            is_renamed INTEGER NOT NULL DEFAULT 0,
            started_at TEXT NOT NULL,
            ended_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS usage_events (
            id TEXT PRIMARY KEY,
            dedupe_key TEXT NOT NULL UNIQUE,
            project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
            adapter TEXT NOT NULL,
            session_external_id TEXT NOT NULL,
            git_branch TEXT,
            timestamp TEXT NOT NULL,
            model_raw TEXT NOT NULL,
            model_canonical TEXT NOT NULL,
            reasoning_effort TEXT,
            accuracy TEXT NOT NULL,
            input_uncached INTEGER NOT NULL,
            cached_read INTEGER,
            cached_write INTEGER,
            reasoning_tokens INTEGER,
            output_tokens INTEGER NOT NULL,
            reasoning_included_in_output INTEGER NOT NULL DEFAULT 0,
            total_tokens INTEGER NOT NULL,
            context_window_used INTEGER,
            pricing_snapshot_id TEXT NOT NULL,
            tier_applied TEXT NOT NULL DEFAULT 'standard',
            cost_input_usd REAL NOT NULL,
            cost_cache_read_usd REAL NOT NULL,
            cost_cache_write_usd REAL NOT NULL,
            cost_reasoning_usd REAL NOT NULL,
            cost_output_usd REAL NOT NULL,
            cost_total_usd REAL NOT NULL,
            cache_savings_usd REAL,
            step_label TEXT
        );

        CREATE INDEX IF NOT EXISTS idx_usage_project_ts ON usage_events(project_id, timestamp DESC);
        CREATE INDEX IF NOT EXISTS idx_usage_task_ts ON usage_events(task_id, timestamp DESC);
        CREATE INDEX IF NOT EXISTS idx_usage_adapter ON usage_events(adapter);
        CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id, ended_at DESC);

        CREATE TABLE IF NOT EXISTS pricing_snapshots (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            effective_from TEXT NOT NULL,
            source_note TEXT,
            is_default INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS model_prices (
            id TEXT PRIMARY KEY,
            snapshot_id TEXT NOT NULL REFERENCES pricing_snapshots(id) ON DELETE CASCADE,
            model_key TEXT NOT NULL,
            display_name TEXT NOT NULL,
            provider TEXT NOT NULL,
            match_prefixes TEXT NOT NULL,
            input_per_1m REAL NOT NULL,
            cache_read_per_1m REAL,
            cache_write_per_1m REAL,
            reasoning_per_1m REAL,
            output_per_1m REAL NOT NULL,
            long_context_threshold INTEGER,
            long_input_per_1m REAL,
            long_cache_read_per_1m REAL,
            long_cache_write_per_1m REAL,
            long_reasoning_per_1m REAL,
            long_output_per_1m REAL,
            is_custom INTEGER NOT NULL DEFAULT 0,
            UNIQUE(snapshot_id, model_key)
        );

        CREATE TABLE IF NOT EXISTS watcher_checkpoints (
            source_key TEXT PRIMARY KEY,
            byte_offset INTEGER NOT NULL DEFAULT 0,
            last_mtime INTEGER NOT NULL DEFAULT 0,
            last_cursor TEXT
        );
        ",
    )?;
    Ok(())
}

pub fn load_settings(conn: &Connection) -> Result<AppSettings> {
    let mut s = AppSettings::default();
    let mut stmt = conn.prepare("SELECT key, value FROM app_settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (k, v) = row?;
        match k.as_str() {
            "theme" if v == "dark" || v == "light" => s.theme = v,
            "language" if v == "ru" || v == "en" => s.language = v,
            "global_paused" => s.global_paused = v == "1" || v == "true",
            "widget_mode" if v == "expanded" || v == "slim" => s.widget_mode = v,
            "active_pricing_snapshot_id" if !v.is_empty() => s.active_pricing_snapshot_id = v,
            "auto_sync_pricing" => s.auto_sync_pricing = v == "1" || v == "true",
            "last_pricing_sync_at" if !v.is_empty() => s.last_pricing_sync_at = Some(v),
            "pricing_source_url" if !v.is_empty() => s.pricing_source_url = v,
            "ignored_suggestions" => {
                if let Ok(parsed) = serde_json::from_str::<Vec<String>>(&v) {
                    s.ignored_suggestions = parsed;
                }
            }
            _ => {}
        }
    }
    Ok(s)
}

pub fn save_settings(conn: &Connection, s: &AppSettings) -> Result<()> {
    let pairs = [
        ("theme", s.theme.clone()),
        ("language", s.language.clone()),
        (
            "global_paused",
            if s.global_paused { "1" } else { "0" }.to_string(),
        ),
        ("widget_mode", s.widget_mode.clone()),
        (
            "active_pricing_snapshot_id",
            s.active_pricing_snapshot_id.clone(),
        ),
        (
            "auto_sync_pricing",
            if s.auto_sync_pricing { "1" } else { "0" }.to_string(),
        ),
        (
            "last_pricing_sync_at",
            s.last_pricing_sync_at.clone().unwrap_or_default(),
        ),
        ("pricing_source_url", s.pricing_source_url.clone()),
        (
            "ignored_suggestions",
            serde_json::to_string(&s.ignored_suggestions).unwrap_or_else(|_| "[]".to_string()),
        ),
    ];
    for (k, v) in pairs {
        conn.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![k, v],
        )?;
    }
    Ok(())
}

pub fn get_checkpoint(conn: &Connection, source_key: &str) -> Result<(u64, i64, Option<String>)> {
    let mut stmt = conn.prepare(
        "SELECT byte_offset, last_mtime, last_cursor FROM watcher_checkpoints WHERE source_key = ?1",
    )?;
    let mut rows = stmt.query(params![source_key])?;
    if let Some(r) = rows.next()? {
        Ok((
            r.get::<_, i64>(0)?.max(0) as u64,
            r.get::<_, i64>(1)?,
            r.get::<_, Option<String>>(2)?,
        ))
    } else {
        Ok((0, 0, None))
    }
}

pub fn set_checkpoint(
    conn: &Connection,
    source_key: &str,
    byte_offset: u64,
    last_mtime: i64,
    last_cursor: Option<&str>,
) -> Result<()> {
    conn.execute(
        "INSERT INTO watcher_checkpoints (source_key, byte_offset, last_mtime, last_cursor)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(source_key) DO UPDATE SET
            byte_offset = excluded.byte_offset,
            last_mtime = excluded.last_mtime,
            last_cursor = excluded.last_cursor",
        params![source_key, byte_offset as i64, last_mtime, last_cursor],
    )?;
    Ok(())
}

pub fn clear_checkpoints(conn: &Connection) -> Result<()> {
    conn.execute("DELETE FROM watcher_checkpoints", [])?;
    Ok(())
}
