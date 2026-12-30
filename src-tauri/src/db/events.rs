use std::collections::HashMap;

use chrono::DateTime;
use rusqlite::{params, Connection, Result};
use uuid::Uuid;

use crate::models::PricedUsageEvent;

pub fn is_placeholder_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.contains(" · #") {
        return true;
    }
    for prefix in ["Antigravity #", "Claude #", "Codex #", "OpenCode #", "Claude Code #"] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
                return true;
            }
        }
    }
    false
}

pub fn sync_session_titles(
    conn: &Connection,
    titles_by_session: &HashMap<String, String>,
) -> Result<usize> {
    if titles_by_session.is_empty() {
        return Ok(0);
    }
    let mut updated = 0usize;

    let mut t_stmt = conn.prepare(
        "SELECT id, session_external_id, title FROM tasks
         WHERE is_renamed = 0 AND session_external_id IS NOT NULL AND grouping_source != 'gap'",
    )?;
    let task_rows: Vec<(String, String, String)> = t_stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>>>()?;
    drop(t_stmt);

    for (task_id, session_id, cur_title) in task_rows {
        if let Some(new_title) = titles_by_session.get(&session_id) {
            if !new_title.trim().is_empty() && cur_title != *new_title {
                conn.execute(
                    "UPDATE tasks SET title = ?1 WHERE id = ?2",
                    params![new_title, task_id],
                )?;
                updated += 1;
            }
        }
    }

    let mut p_stmt = conn.prepare(
        "SELECT id, name, session_filter FROM projects WHERE track_mode = 'single_session'",
    )?;
    let proj_rows: Vec<(String, String, String)> = p_stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<Vec<_>>>()?;
    drop(p_stmt);

    for (proj_id, cur_name, sf_json) in proj_rows {
        if !is_placeholder_name(&cur_name) {
            continue;
        }
        let sf: Vec<String> = serde_json::from_str(&sf_json).unwrap_or_default();
        if sf.len() != 1 {
            continue;
        }
        if let Some(new_title) = titles_by_session.get(&sf[0]) {
            if !new_title.trim().is_empty() && cur_name != *new_title {
                conn.execute(
                    "UPDATE projects SET name = ?1 WHERE id = ?2",
                    params![new_title, proj_id],
                )?;
                updated += 1;
            }
        }
    }

    Ok(updated)
}

pub fn upsert_usage_event(
    conn: &Connection,
    project_id: &str,
    grouping_mode: &str,
    ev: &PricedUsageEvent,
    custom_task_title: Option<&str>,
) -> Result<bool> {
    let existing: Option<(String, i64)> = conn
        .query_row(
            "SELECT id, total_tokens FROM usage_events WHERE dedupe_key = ?1",
            params![ev.raw.dedupe_key],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();

    if let Some((existing_id, existing_total)) = existing {
        if ev.raw.total_tokens <= existing_total {
            return Ok(false);
        }
        conn.execute(
            "UPDATE usage_events SET
                timestamp = ?2, model_raw = ?3, model_canonical = ?4, reasoning_effort = ?5,
                input_uncached = ?6, cached_read = ?7, cached_write = ?8, reasoning_tokens = ?9,
                output_tokens = ?10, reasoning_included_in_output = ?11, total_tokens = ?12,
                context_window_used = ?13, pricing_snapshot_id = ?14, tier_applied = ?15,
                cost_input_usd = ?16, cost_cache_read_usd = ?17, cost_cache_write_usd = ?18,
                cost_reasoning_usd = ?19, cost_output_usd = ?20, cost_total_usd = ?21,
                cache_savings_usd = ?22
             WHERE id = ?1",
            params![
                existing_id, ev.raw.timestamp, ev.raw.model_raw, ev.model_canonical,
                ev.raw.reasoning_effort, ev.raw.input_uncached, ev.raw.cached_read,
                ev.raw.cached_write, ev.raw.reasoning_tokens, ev.raw.output_tokens,
                if ev.raw.reasoning_included_in_output { 1 } else { 0 }, ev.raw.total_tokens,
                ev.raw.context_window_used, ev.pricing_snapshot_id, ev.tier_applied,
                ev.cost_input_usd, ev.cost_cache_read_usd, ev.cost_cache_write_usd,
                ev.cost_reasoning_usd, ev.cost_output_usd, ev.cost_total_usd, ev.cache_savings_usd
            ],
        )?;
        return Ok(true);
    }

    let task_id = find_or_create_task(
        conn,
        project_id,
        grouping_mode,
        &ev.raw.adapter,
        &ev.raw.session_id,
        ev.raw.session_title.as_deref(),
        ev.raw.git_branch.as_deref(),
        &ev.raw.timestamp,
        custom_task_title,
    )?;

    conn.execute(
        "INSERT INTO usage_events (
            id, dedupe_key, project_id, task_id, adapter, session_external_id, git_branch,
            timestamp, model_raw, model_canonical, reasoning_effort, accuracy,
            input_uncached, cached_read, cached_write, reasoning_tokens, output_tokens,
            reasoning_included_in_output, total_tokens, context_window_used,
            pricing_snapshot_id, tier_applied,
            cost_input_usd, cost_cache_read_usd, cost_cache_write_usd,
            cost_reasoning_usd, cost_output_usd, cost_total_usd, cache_savings_usd, step_label
         ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30)",
        params![
            Uuid::new_v4().to_string(), ev.raw.dedupe_key, project_id, task_id,
            ev.raw.adapter, ev.raw.session_id, ev.raw.git_branch, ev.raw.timestamp,
            ev.raw.model_raw, ev.model_canonical, ev.raw.reasoning_effort, ev.raw.accuracy,
            ev.raw.input_uncached, ev.raw.cached_read, ev.raw.cached_write,
            ev.raw.reasoning_tokens, ev.raw.output_tokens,
            if ev.raw.reasoning_included_in_output { 1 } else { 0 }, ev.raw.total_tokens,
            ev.raw.context_window_used, ev.pricing_snapshot_id, ev.tier_applied,
            ev.cost_input_usd, ev.cost_cache_read_usd, ev.cost_cache_write_usd,
            ev.cost_reasoning_usd, ev.cost_output_usd, ev.cost_total_usd,
            ev.cache_savings_usd, ev.raw.step_label
        ],
    )?;

    conn.execute(
        "UPDATE tasks
         SET started_at = CASE WHEN ?2 < started_at THEN ?2 ELSE started_at END,
             ended_at = CASE WHEN ?2 > ended_at THEN ?2 ELSE ended_at END
         WHERE id = ?1",
        params![task_id, ev.raw.timestamp],
    )?;
    Ok(true)
}

#[allow(clippy::too_many_arguments)]
fn find_or_create_task(
    conn: &Connection,
    project_id: &str,
    grouping_mode: &str,
    adapter: &str,
    session_id: &str,
    session_title: Option<&str>,
    git_branch: Option<&str>,
    timestamp: &str,
    custom_task_title: Option<&str>,
) -> Result<String> {
    let maybe_upgrade_title = |tid: &str| {
        if let Some(st) = session_title.map(|s| s.trim()).filter(|s| !s.is_empty()) {
            let row: Option<(String, i64, String)> = conn
                .query_row(
                    "SELECT title, is_renamed, grouping_source FROM tasks WHERE id = ?1",
                    params![tid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .ok();
            if let Some((cur, is_renamed, src)) = row {
                if is_renamed == 0 && src != "gap" && cur != st {
                    let _ = conn.execute("UPDATE tasks SET title = ?1 WHERE id = ?2", params![st, tid]);
                }
            }
        }
    };

    if custom_task_title.is_some() {
        if let Ok(id) = conn.query_row(
            "SELECT id FROM tasks WHERE project_id = ?1 AND session_external_id = ?2 LIMIT 1",
            params![project_id, session_id],
            |r| r.get::<_, String>(0),
        ) {
            return Ok(id);
        }
    } else if grouping_mode == "pause_30m" {
        if let Ok((tid, ended_at)) = conn.query_row(
            "SELECT id, ended_at FROM tasks WHERE project_id = ?1 ORDER BY ended_at DESC LIMIT 1",
            params![project_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        ) {
            if let (Ok(t_new), Ok(t_prev)) = (
                DateTime::parse_from_rfc3339(timestamp),
                DateTime::parse_from_rfc3339(&ended_at),
            ) {
                if (t_new - t_prev).num_minutes().abs() <= 30 {
                    return Ok(tid);
                }
            }
        }
    } else if let Ok(id) = conn.query_row(
        "SELECT id FROM tasks
         WHERE project_id = ?1 AND session_external_id = ?2 AND COALESCE(git_branch, '') = COALESCE(?3, '')
         ORDER BY ended_at DESC LIMIT 1",
        params![project_id, session_id, git_branch],
        |r| r.get::<_, String>(0),
    ) {
        maybe_upgrade_title(&id);
        return Ok(id);
    }

    let id = Uuid::new_v4().to_string();
    let short_sess: String = session_id.chars().take(8).collect();
    let adapter_name = match adapter {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        "opencode" => "OpenCode",
        "antigravity" => "Antigravity",
        "chatgpt" => "ChatGPT",
        other => other,
    };
    let clean_session_title = session_title.map(|s| s.trim()).filter(|s| !s.is_empty());
    let default_title = if let Some(ct) = custom_task_title {
        ct.to_string()
    } else if let Some(st) = clean_session_title {
        st.to_string()
    } else if let Some(br) = git_branch.filter(|b| !b.is_empty() && *b != "HEAD") {
        format!("{adapter_name} · {br}")
    } else {
        format!("{adapter_name} · #{short_sess}")
    };
    let grouping_source = if custom_task_title.is_some() {
        "manual"
    } else if grouping_mode == "pause_30m" {
        "gap"
    } else if git_branch.is_some() {
        "git_branch"
    } else {
        "session"
    };
    conn.execute(
        "INSERT INTO tasks (id, project_id, title, grouping_source, session_external_id, git_branch, is_renamed, started_at, ended_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
        params![id, project_id, default_title, grouping_source, session_id, git_branch, if custom_task_title.is_some() { 1 } else { 0 }, timestamp],
    )?;
    Ok(id)
}

pub fn rename_task(conn: &Connection, task_id: &str, new_title: &str) -> Result<()> {
    let trimmed = new_title.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    conn.execute(
        "UPDATE tasks SET title = ?1, is_renamed = 1 WHERE id = ?2",
        params![trimmed, task_id],
    )?;
    Ok(())
}

pub fn split_task(conn: &Connection, task_id: &str, split_event_id: &str, new_title: &str) -> Result<String> {
    let (project_id, git_branch, session_id): (String, Option<String>, Option<String>) =
        conn.query_row(
            "SELECT project_id, git_branch, session_external_id FROM tasks WHERE id = ?1",
            params![task_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
    let split_ts: String = conn.query_row(
        "SELECT timestamp FROM usage_events WHERE id = ?1 AND task_id = ?2",
        params![split_event_id, task_id],
        |r| r.get(0),
    )?;
    let new_id = Uuid::new_v4().to_string();
    let title = if new_title.trim().is_empty() {
        "Split Task".to_string()
    } else {
        new_title.trim().to_string()
    };
    conn.execute(
        "INSERT INTO tasks (id, project_id, title, grouping_source, session_external_id, git_branch, is_renamed, started_at, ended_at)
         VALUES (?1, ?2, ?3, 'manual', ?4, ?5, 1, ?6, ?6)",
        params![new_id, project_id, title, session_id, git_branch, split_ts],
    )?;
    conn.execute(
        "UPDATE usage_events SET task_id = ?1 WHERE task_id = ?2 AND timestamp >= ?3",
        params![new_id, task_id, split_ts],
    )?;
    recalc_task_bounds(conn, task_id)?;
    recalc_task_bounds(conn, &new_id)?;
    Ok(new_id)
}

pub fn merge_tasks(conn: &Connection, target_task_id: &str, source_task_id: &str) -> Result<()> {
    if target_task_id == source_task_id {
        return Ok(());
    }
    conn.execute(
        "UPDATE usage_events SET task_id = ?1 WHERE task_id = ?2",
        params![target_task_id, source_task_id],
    )?;
    conn.execute("DELETE FROM tasks WHERE id = ?1", params![source_task_id])?;
    recalc_task_bounds(conn, target_task_id)?;
    Ok(())
}

fn recalc_task_bounds(conn: &Connection, task_id: &str) -> Result<()> {
    let bounds: Option<(String, String)> = conn
        .query_row(
            "SELECT MIN(timestamp), MAX(timestamp) FROM usage_events WHERE task_id = ?1",
            params![task_id],
            |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .ok()
        .and_then(|(a, b)| Some((a?, b?)));
    if let Some((min_ts, max_ts)) = bounds {
        conn.execute(
            "UPDATE tasks SET started_at = ?2, ended_at = ?3 WHERE id = ?1",
            params![task_id, min_ts, max_ts],
        )?;
    } else {
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![task_id])?;
    }
    Ok(())
}
