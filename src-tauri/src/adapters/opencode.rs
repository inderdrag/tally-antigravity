use std::collections::HashMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::adapters::sanitize_title;
use crate::models::{ActiveSessionInfo, RawUsageEvent};

pub fn candidate_db_paths() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(home) = dirs::home_dir() {
        out.push(home.join(".local").join("share").join("opencode").join("opencode.db"));
    }
    if let Some(cfg) = dirs::config_dir() {
        out.push(cfg.join("opencode").join("opencode.db"));
    }
    if let Some(local) = dirs::data_local_dir() {
        out.push(local.join("opencode").join("opencode.db"));
    }
    out
}

fn open_readonly(path: &Path) -> Option<Connection> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX).ok()?;
    let _ = conn.execute_batch("PRAGMA busy_timeout = 1500;");
    Some(conn)
}

pub fn has_table(conn: &Connection, table_name: &str) -> bool {
    conn.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1 LIMIT 1", [table_name], |_| Ok(())).is_ok()
}

pub fn has_column(conn: &Connection, table_name: &str, col_name: &str) -> bool {
    let sql = format!("PRAGMA table_info(`{table_name}`)");
    let Ok(mut stmt) = conn.prepare(&sql) else { return false; };
    let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(1)) else { return false; };
    let found = rows.flatten().any(|c| c.eq_ignore_ascii_case(col_name));
    found
}

pub fn load_session_titles() -> HashMap<String, String> {
    let mut titles = HashMap::new();
    for db_path in candidate_db_paths() {
        if !db_path.exists() { continue; }
        let Some(conn) = open_readonly(&db_path) else { continue; };
        let sess_table = if has_table(&conn, "session_v2") { "session_v2" } else if has_table(&conn, "session") { "session" } else { continue; };
        if !has_column(&conn, sess_table, "title") { continue; }
        let sql = format!("SELECT id, title FROM `{sess_table}` WHERE title IS NOT NULL AND trim(title) != ''");
        let Ok(mut stmt) = conn.prepare(&sql) else { continue; };
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))) {
            for (id, title_opt) in rows.flatten() {
                if let Some(t) = title_opt.as_deref().and_then(sanitize_title) {
                    titles.insert(id, t);
                }
            }
        };
    }
    titles
}

pub fn parse_db_rows(db_path: &Path, min_time_updated: i64) -> (Vec<RawUsageEvent>, i64) {
    let Some(conn) = open_readonly(db_path) else { return (Vec::new(), min_time_updated); };
    let (msg_table, sess_table) = if has_table(&conn, "session_message") && has_table(&conn, "session_v2") {
        ("session_message", "session_v2")
    } else if has_table(&conn, "message") && has_table(&conn, "session") {
        ("message", "session")
    } else {
        return (Vec::new(), min_time_updated);
    };
    let title_expr = if has_column(&conn, sess_table, "title") { "s.title" } else { "NULL" };
    let sql = format!(
        "SELECT m.id, m.session_id, m.time_created, m.time_updated, m.data, s.directory, {title_expr}
         FROM `{msg_table}` m LEFT JOIN `{sess_table}` s ON s.id = m.session_id
         WHERE m.time_updated > ?1 ORDER BY m.time_updated ASC LIMIT 5000"
    );
    let Ok(mut stmt) = conn.prepare(&sql) else { return (Vec::new(), min_time_updated); };
    let mut max_cursor = min_time_updated;
    let mut events = Vec::new();
    let Ok(mapped) = stmt.query_map([min_time_updated], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, Option<String>>(6)?,
        ))
    }) else { return (Vec::new(), min_time_updated); };

    for row in mapped.flatten() {
        let (msg_id, session_id, time_created, time_updated, data_str, directory, title_opt) = row;
        if time_updated > max_cursor { max_cursor = time_updated; }
        if !data_str.contains("tokens") { continue; }
        let Ok(d) = serde_json::from_str::<Value>(&data_str) else { continue; };
        let Some(tok) = d.get("tokens") else { continue; };
        let input_uncached = tok.get("input").and_then(|x| x.as_i64()).unwrap_or(0);
        let output_tokens = tok.get("output").and_then(|x| x.as_i64()).unwrap_or(0);
        let reasoning_tokens = tok.get("reasoning").and_then(|x| x.as_i64());
        let cached_read = tok.get("cache").and_then(|c| c.get("read")).and_then(|x| x.as_i64());
        let cached_write = tok.get("cache").and_then(|c| c.get("write")).and_then(|x| x.as_i64());
        let total_tokens = input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0) + reasoning_tokens.unwrap_or(0) + output_tokens;
        if total_tokens == 0 { continue; }
        let model_raw = d.get("model").and_then(|m| {
            m.as_str().or_else(|| m.get("modelID").and_then(|x| x.as_str())).or_else(|| m.get("id").and_then(|x| x.as_str()))
        }).or_else(|| d.get("modelID").and_then(|x| x.as_str())).unwrap_or("opencode-unknown").to_string();
        let reasoning_effort = d.get("variant").or_else(|| d.get("reasoningEffort")).or_else(|| d.get("effort")).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
        let ts_ms = d.get("time").and_then(|t| t.get("completed").or_else(|| t.get("created"))).and_then(|x| x.as_i64()).unwrap_or(time_created);
        let timestamp = ms_to_rfc3339(ts_ms);
        let context_window_used = input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0);
        let session_title = title_opt.as_deref().and_then(sanitize_title);

        events.push(RawUsageEvent {
            dedupe_key: format!("opencode:{msg_id}"), timestamp, adapter: "opencode".to_string(),
            project_path: directory, session_id, session_title, git_branch: None, model_raw, reasoning_effort,
            accuracy: "exact".to_string(), input_uncached, cached_read, cached_write, reasoning_tokens,
            output_tokens, reasoning_included_in_output: false, total_tokens,
            context_window_used: Some(context_window_used), step_label: None,
        });
    }
    (events, max_cursor)
}

pub fn list_recent_sessions(limit: usize) -> Vec<ActiveSessionInfo> {
    let mut out = Vec::new();
    for db_path in candidate_db_paths() {
        if !db_path.exists() { continue; }
        let Some(conn) = open_readonly(&db_path) else { continue; };
        let sess_table = if has_table(&conn, "session_v2") { "session_v2" } else if has_table(&conn, "session") { "session" } else { continue; };
        let title_expr = if has_column(&conn, sess_table, "title") { "title" } else { "NULL" };
        let sql = format!("SELECT id, directory, time_updated, {title_expr} FROM `{sess_table}` ORDER BY time_updated DESC LIMIT ?1");
        let Ok(mut stmt) = conn.prepare(&sql) else { continue; };
        let Ok(rows) = stmt.query_map([limit as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<String>>(3)?))
        }) else { continue; };
        for row in rows.flatten() {
            let (id, dir, updated, title_opt) = row;
            let short_id: String = id.chars().take(8).collect();
            let folder_opt = dir.as_deref().and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty());
            let title_clean = title_opt.as_deref().and_then(sanitize_title);
            let label = match (title_clean, folder_opt.as_deref()) {
                (Some(t), Some(f)) if !t.eq_ignore_ascii_case(f) => format!("{t} · {f}"),
                (Some(t), _) => t,
                (None, Some(f)) => format!("{f} · #{short_id}"),
                (None, None) => format!("OpenCode · #{short_id}"),
            };
            out.push(ActiveSessionInfo {
                adapter: "opencode".to_string(), session_id: id, project_path: dir,
                label, model_raw: None, last_activity: ms_to_rfc3339(updated), event_count_hint: 0,
            });
        }
    }
    out
}

fn ms_to_rfc3339(ts: i64) -> String {
    if ts > 1_000_000_000_000 {
        DateTime::<Utc>::from_timestamp_millis(ts).unwrap_or_else(Utc::now).to_rfc3339()
    } else {
        DateTime::<Utc>::from_timestamp(ts, 0).unwrap_or_else(Utc::now).to_rfc3339()
    }
}
