use chrono::{Local, Utc};
use rusqlite::{params, Connection, Result};
use uuid::Uuid;

use crate::models::{NewProjectRequest, ProjectSummary, UpdateProjectRequest};

pub fn normalize_path(raw: &str) -> String {
    let mut s = raw.trim().replace('\\', "/");
    if let Some(stripped) = s.strip_prefix("//?/") {
        s = stripped.to_string();
    }
    while s.len() > 3 && s.ends_with('/') {
        s.pop();
    }
    s.to_lowercase()
}

pub fn path_matches_root(event_path: &str, project_root: &str) -> bool {
    let ev = normalize_path(event_path);
    let root = normalize_path(project_root);
    if ev.is_empty() || root.is_empty() {
        return false;
    }
    if ev == root {
        return true;
    }
    if ev.starts_with(&root) {
        let next = ev.as_bytes().get(root.len()).copied();
        return next == Some(b'/');
    }
    false
}

pub fn list_projects(conn: &Connection) -> Result<Vec<ProjectSummary>> {
    let today_prefix = Local::now().format("%Y-%m-%d").to_string();
    let mut stmt = conn.prepare(
        "SELECT id, name, root_path, track_mode, session_filter, status, enabled_adapters,
                grouping_mode, metadata_only, created_at
         FROM projects
         ORDER BY created_at DESC",
    )?;
    let raw_rows = stmt
        .query_map([], |r| {
            let sf: String = r.get(4)?;
            let ea: String = r.get(6)?;
            Ok(ProjectSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                root_path: r.get(2)?,
                track_mode: r.get(3)?,
                session_filter: serde_json::from_str(&sf).unwrap_or_default(),
                status: r.get(5)?,
                enabled_adapters: serde_json::from_str(&ea).unwrap_or_default(),
                grouping_mode: r.get(7)?,
                metadata_only: r.get::<_, i64>(8)? != 0,
                created_at: r.get(9)?,
                today_cost_usd: 0.0,
                total_cost_usd: 0.0,
                total_tokens: 0,
                event_count: 0,
                last_event_at: None,
            })
        })?
        .collect::<Result<Vec<_>>>()?;

    let mut out = Vec::with_capacity(raw_rows.len());
    for mut p in raw_rows {
        let (total_cost, total_tok, ev_cnt, last_ts): (f64, i64, i64, Option<String>) = conn
            .query_row(
                "SELECT COALESCE(SUM(cost_total_usd), 0.0),
                        COALESCE(SUM(total_tokens), 0),
                        COUNT(*),
                        MAX(timestamp)
                 FROM usage_events WHERE project_id = ?1",
                params![p.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;
        let today_cost: f64 = conn.query_row(
            "SELECT COALESCE(SUM(cost_total_usd), 0.0)
             FROM usage_events
             WHERE project_id = ?1 AND substr(timestamp, 1, 10) = ?2",
            params![p.id, today_prefix],
            |r| r.get(0),
        )?;
        p.total_cost_usd = total_cost;
        p.today_cost_usd = today_cost;
        p.total_tokens = total_tok;
        p.event_count = ev_cnt;
        p.last_event_at = last_ts;
        out.push(p);
    }
    out.sort_by(|a, b| {
        (b.event_count > 0)
            .cmp(&(a.event_count > 0))
            .then_with(|| b.last_event_at.as_deref().unwrap_or("").cmp(a.last_event_at.as_deref().unwrap_or("")))
            .then_with(|| b.created_at.cmp(&a.created_at))
    });
    Ok(out)
}

pub fn add_project(conn: &Connection, req: &NewProjectRequest) -> Result<ProjectSummary> {
    if req.track_mode == "single_session" && req.session_filter.len() == 1 {
        let mut req_adapters = req.enabled_adapters.clone();
        req_adapters.sort();
        let mut existing_stmt = conn.prepare(
            "SELECT id, name, session_filter, enabled_adapters, status FROM projects WHERE track_mode = 'single_session'",
        )?;
        let matches: Vec<(String, String, String, String, String)> = existing_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
            .collect::<Result<Vec<_>>>()?;
        drop(existing_stmt);
        for (eid, ename, esf_json, eea_json, estatus) in matches {
            let esf: Vec<String> = serde_json::from_str(&esf_json).unwrap_or_default();
            let mut eea: Vec<String> = serde_json::from_str(&eea_json).unwrap_or_default();
            eea.sort();
            if esf == req.session_filter && eea == req_adapters {
                if estatus != "active" {
                    conn.execute("UPDATE projects SET status = 'active' WHERE id = ?1", params![eid])?;
                }
                let trimmed = req.name.trim();
                if crate::db::events::is_placeholder_name(&ename)
                    && !trimmed.is_empty()
                    && !crate::db::events::is_placeholder_name(trimmed)
                {
                    conn.execute("UPDATE projects SET name = ?1 WHERE id = ?2", params![trimmed, eid])?;
                }
                if let Some(summary) = list_projects(conn)?.into_iter().find(|p| p.id == eid) {
                    return Ok(summary);
                }
            }
        }
    }

    let id = Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();
    let normalized_root = req
        .root_path
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    let name = if req.name.trim().is_empty() {
        normalized_root
            .as_deref()
            .and_then(|p| std::path::Path::new(p).file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Untitled Project".to_string())
    } else {
        req.name.trim().to_string()
    };

    let sf_json = serde_json::to_string(&req.session_filter).unwrap_or_else(|_| "[]".to_string());
    let ea_json = serde_json::to_string(&req.enabled_adapters).unwrap_or_else(|_| "[]".to_string());

    conn.execute(
        "INSERT INTO projects (
            id, name, root_path, track_mode, session_filter, status, enabled_adapters,
            grouping_mode, metadata_only, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7, ?8, ?9)",
        params![
            id,
            name,
            normalized_root,
            req.track_mode,
            sf_json,
            ea_json,
            req.grouping_mode,
            if req.metadata_only { 1 } else { 0 },
            created_at
        ],
    )?;

    Ok(ProjectSummary {
        id,
        name,
        root_path: normalized_root,
        track_mode: req.track_mode.clone(),
        session_filter: req.session_filter.clone(),
        status: "active".to_string(),
        enabled_adapters: req.enabled_adapters.clone(),
        grouping_mode: req.grouping_mode.clone(),
        metadata_only: req.metadata_only,
        created_at,
        today_cost_usd: 0.0,
        total_cost_usd: 0.0,
        total_tokens: 0,
        event_count: 0,
        last_event_at: None,
    })
}

pub fn toggle_project_status(conn: &Connection, id: &str) -> Result<String> {
    let current: String = conn.query_row(
        "SELECT status FROM projects WHERE id = ?1",
        params![id],
        |r| r.get(0),
    )?;
    let next = if current == "active" {
        "paused"
    } else {
        "active"
    };
    conn.execute(
        "UPDATE projects SET status = ?1 WHERE id = ?2",
        params![next, id],
    )?;
    Ok(next.to_string())
}

pub fn update_project(conn: &Connection, req: &UpdateProjectRequest) -> Result<()> {
    if let Some(ref name) = req.name {
        conn.execute(
            "UPDATE projects SET name = ?1 WHERE id = ?2",
            params![name.trim(), req.id],
        )?;
    }
    if let Some(ref adapters) = req.enabled_adapters {
        let json = serde_json::to_string(adapters).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "UPDATE projects SET enabled_adapters = ?1 WHERE id = ?2",
            params![json, req.id],
        )?;
    }
    if let Some(ref gm) = req.grouping_mode {
        conn.execute(
            "UPDATE projects SET grouping_mode = ?1 WHERE id = ?2",
            params![gm, req.id],
        )?;
    }
    if let Some(ref st) = req.status {
        if st == "active" || st == "paused" {
            conn.execute(
                "UPDATE projects SET status = ?1 WHERE id = ?2",
                params![st, req.id],
            )?;
        }
    }
    Ok(())
}

pub fn delete_project(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM projects WHERE id = ?1", params![id])?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct WhitelistMatch {
    pub project_id: String,
    pub grouping_mode: String,
}

pub fn match_whitelist(
    conn: &Connection,
    adapter: &str,
    event_path: Option<&str>,
    session_id: &str,
) -> Result<Option<WhitelistMatch>> {
    let mut stmt = conn.prepare(
        "SELECT id, root_path, track_mode, session_filter, enabled_adapters, grouping_mode
         FROM projects
         WHERE status = 'active'",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
        ))
    })?;

    let mut folder_best: Option<(WhitelistMatch, usize)> = None;
    for row in rows {
        let (id, root_path, track_mode, sf_json, ea_json, grouping_mode) = row?;
        let enabled: Vec<String> = serde_json::from_str(&ea_json).unwrap_or_default();
        if !enabled.iter().any(|a| a == adapter) {
            continue;
        }
        if track_mode == "single_session" {
            let allowed_sessions: Vec<String> = serde_json::from_str(&sf_json).unwrap_or_default();
            if allowed_sessions.iter().any(|s| s == session_id) {
                return Ok(Some(WhitelistMatch {
                    project_id: id,
                    grouping_mode,
                }));
            }
        } else if track_mode == "folder" {
            if let (Some(ev_p), Some(root_p)) = (event_path, root_path.as_deref()) {
                if path_matches_root(ev_p, root_p) {
                    let root_len = normalize_path(root_p).len();
                    if folder_best.as_ref().map(|(_, l)| root_len > *l).unwrap_or(true) {
                        folder_best = Some((
                            WhitelistMatch {
                                project_id: id,
                                grouping_mode,
                            },
                            root_len,
                        ));
                    }
                }
            }
        }
    }
    Ok(folder_best.map(|(m, _)| m))
}

pub fn match_any_project(
    conn: &Connection,
    adapter: &str,
    event_path: Option<&str>,
    session_id: &str,
) -> Result<Option<(String, String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, status, root_path, track_mode, session_filter, enabled_adapters
         FROM projects",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, String>(5)?,
            r.get::<_, String>(6)?,
        ))
    })?;

    // Sort rank: (is_active, is_single_session, folder_len)
    let mut best: Option<((bool, bool, usize), String, String, String)> = None;
    for row in rows {
        let (id, name, status, root_path, track_mode, sf_json, ea_json) = row?;
        let enabled: Vec<String> = serde_json::from_str(&ea_json).unwrap_or_default();
        if !enabled.iter().any(|a| a == adapter) {
            continue;
        }
        let is_active = status == "active";
        if track_mode == "single_session" {
            let allowed_sessions: Vec<String> = serde_json::from_str(&sf_json).unwrap_or_default();
            if allowed_sessions.iter().any(|s| s == session_id) {
                let rank = (is_active, true, 0);
                if best.as_ref().map(|(br, ..)| rank > *br).unwrap_or(true) {
                    best = Some((rank, id, name, status));
                }
            }
        } else if track_mode == "folder" {
            if let (Some(ev_p), Some(root_p)) = (event_path, root_path.as_deref()) {
                if path_matches_root(ev_p, root_p) {
                    let rank = (is_active, false, normalize_path(root_p).len());
                    if best.as_ref().map(|(br, ..)| rank > *br).unwrap_or(true) {
                        best = Some((rank, id, name, status));
                    }
                }
            }
        }
    }
    Ok(best.map(|(_, id, name, status)| (id, name, status)))
}

pub fn active_folder_roots(conn: &Connection) -> Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, root_path FROM projects WHERE status = 'active' AND track_mode = 'folder' AND root_path IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}
