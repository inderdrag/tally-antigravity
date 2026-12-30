use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::adapters::antigravity::AntigravityMeta;
use crate::adapters::{antigravity, claude_code, codex, file_mtime_secs, opencode, sanitize_title};
use crate::db;
use crate::db::projects::normalize_path;
use crate::models::{DetectedProcess, RunningToolApp};
use crate::pricing::engine::{extract_effort_from_model_name, PricingEngine};

const MAX_ACTIVE_AGE_SECS: i64 = 86_400; // 24 hours for proactive discovery
const RECENT_WINDOW_SECS: i64 = 600; // 10 minutes prioritized at top
const TAIL_BYTES: u64 = 65_536;

fn build_suggestion_key(adapter: &str, project_path: Option<&str>, session_id: &str) -> String {
    if let Some(p) = project_path.map(|s| s.trim()).filter(|s| !s.is_empty()) {
        format!("folder:{}", normalize_path(p))
    } else {
        format!("session:{adapter}:{session_id}")
    }
}

/// Parses `tasklist /FO CSV /NH` output into lowercased executable names.
/// Safe against localized Windows output in trailing columns (only reads column 0).
pub fn parse_tasklist_csv(output: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() { continue; }
        let exe = if let Some(rest) = trimmed.strip_prefix('"') {
            rest.split('"').next().unwrap_or("")
        } else {
            trimmed.split(',').next().unwrap_or("")
        };
        let lower = exe.trim().to_lowercase();
        if !lower.is_empty() {
            set.insert(lower);
        }
    }
    set
}

#[cfg(target_os = "windows")]
fn running_executable_names() -> HashSet<String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(out) = Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return HashSet::new();
    };
    if !out.status.success() {
        return HashSet::new();
    }
    parse_tasklist_csv(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(not(target_os = "windows"))]
fn running_executable_names() -> HashSet<String> {
    HashSet::new()
}

pub fn build_running_apps_from_exes(
    running_exes: &HashSet<String>,
    detected_sessions: &[DetectedProcess],
) -> Vec<RunningToolApp> {
    let specs: &[(&str, &str, &[&str])] = &[
        ("antigravity", "Antigravity", &["antigravity.exe", "antigravity-cli.exe"]),
        ("claude_code", "Claude Code", &["claude.exe", "claude-code.exe"]),
        ("opencode", "OpenCode", &["opencode.exe", "opencode-cli.exe", "opencode-pty.exe", "ai.opencode.desktop.exe", "opencode desktop.exe"]),
        ("codex", "Codex", &["codex.exe", "codex-cli.exe", "codex-code-mode-host.exe"]),
        ("chatgpt", "ChatGPT", &["chatgpt.exe"]),
    ];
    specs
        .iter()
        .map(|(adapter, label, candidates)| {
            let mut matched: Vec<String> = candidates
                .iter()
                .filter(|c| running_exes.contains(**c))
                .map(|c| c.to_string())
                .collect();
            matched.sort();
            matched.dedup();
            let active_session_count = detected_sessions
                .iter()
                .filter(|s| s.adapter == *adapter && s.seconds_ago <= RECENT_WINDOW_SECS)
                .count();
            RunningToolApp {
                adapter: (*adapter).to_string(),
                label: (*label).to_string(),
                is_running: !matched.is_empty(),
                process_names: matched,
                active_session_count,
            }
        })
        .collect()
}

pub fn detect_running_tool_apps(detected_sessions: &[DetectedProcess]) -> Vec<RunningToolApp> {
    build_running_apps_from_exes(&running_executable_names(), detected_sessions)
}

fn read_tail_lines(path: &Path, max_bytes: u64) -> Vec<String> {
    let Ok(mut file) = File::open(path) else { return Vec::new(); };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let start = len.saturating_sub(max_bytes);
    if start > 0 { let _ = file.seek(SeekFrom::Start(start)); }
    let mut buf = Vec::new();
    if file.read_to_end(&mut buf).is_err() { return Vec::new(); }
    let text = String::from_utf8_lossy(&buf);
    let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
    if start > 0 && !lines.is_empty() { lines.remove(0); }
    lines
}

fn read_head_lines(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(file) = File::open(path) else { return Vec::new(); };
    BufReader::new(file).lines().take(max_lines).map_while(Result::ok).collect()
}

fn folder_label(path: Option<&str>, fallback: &str) -> String {
    path.and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| fallback.to_string())
}

fn resolve_canonical(engine: &PricingEngine, model_raw: &str) -> String {
    engine.match_model(model_raw).map(|m| m.display_name.clone()).unwrap_or_else(|| model_raw.to_string())
}

fn match_project_info(conn: &Connection, adapter: &str, project_path: Option<&str>, session_id: &str) -> (Option<String>, Option<String>, Option<String>) {
    if let Ok(Some((id, name, status))) = db::projects::match_any_project(conn, adapter, project_path, session_id) {
        return (Some(id), Some(name), Some(status));
    }
    (None, None, None)
}

#[allow(clippy::type_complexity)]
pub fn detect_claude_code_in_file(path: &Path, now_secs: i64) -> Option<(String, Option<String>, Option<String>, String, Option<String>, bool, i64, Option<String>)> {
    let mtime = file_mtime_secs(path);
    let age = (now_secs - mtime).max(0);
    if age > MAX_ACTIVE_AGE_SECS { return None; }
    let tail = read_tail_lines(path, TAIL_BYTES);
    if tail.is_empty() { return None; }
    let mut session_id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (mut cwd, mut branch, mut model, mut effort, mut last_type, mut last_streaming_zero) = (None, None, String::new(), None, String::new(), false);
    let mut best_title: Option<(u8, String)> = None;

    for line in &tail {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue; };
        if let Some((prio, t)) = claude_code::extract_title_from_value(&v) {
            if best_title.as_ref().map(|(bp, _)| prio >= *bp).unwrap_or(true) {
                best_title = Some((prio, t));
            }
        }
        if let Some(t) = v.get("type").and_then(|x| x.as_str()) { last_type = t.to_string(); }
        if let Some(s) = v.get("sessionId").and_then(|x| x.as_str()) { session_id = s.to_string(); }
        if let Some(c) = v.get("cwd").and_then(|x| x.as_str()) { cwd = Some(c.to_string()); }
        if let Some(b) = v.get("gitBranch").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) { branch = Some(b.to_string()); }
        if let Some(ef) = v.get("perTurnEffort").or_else(|| v.get("effort")).and_then(|x| x.as_str()).filter(|s| !s.is_empty()) { effort = Some(ef.to_string()); }
        if let Some(m) = v.get("message").and_then(|m| m.get("model")).or_else(|| v.get("requestedModel")).and_then(|x| x.as_str()).filter(|s| !s.is_empty()) { model = m.to_string(); }
        if let Some(out_tok) = v.get("message").and_then(|m| m.get("usage")).and_then(|u| u.get("output_tokens")).and_then(|x| x.as_i64()) { last_streaming_zero = out_tok == 0; }
    }
    if best_title.is_none() {
        for line in read_head_lines(path, 25) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue; };
            if let Some((prio, t)) = claude_code::extract_title_from_value(&v) {
                if best_title.as_ref().map(|(bp, _)| prio >= *bp).unwrap_or(true) {
                    best_title = Some((prio, t));
                }
            }
        }
    }
    if model.is_empty() { model = "claude-unknown".to_string(); }
    Some((session_id, cwd, branch, model, effort, age <= 20 && (last_type == "user" || last_streaming_zero), mtime, best_title.map(|(_, t)| t)))
}

#[allow(clippy::type_complexity)]
pub fn detect_codex_in_file(
    path: &Path,
    now_secs: i64,
    titles: &HashMap<String, String>,
) -> Option<(String, Option<String>, Option<String>, String, Option<String>, bool, i64, Option<String>)> {
    let mtime = file_mtime_secs(path);
    let age = (now_secs - mtime).max(0);
    if age > MAX_ACTIVE_AGE_SECS { return None; }
    let mut session_id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let (mut cwd, mut branch, mut model, mut effort, mut last_event) = (None, None, String::new(), None, String::new());
    for line in read_head_lines(path, 8) {
        if let Ok(v) = serde_json::from_str::<Value>(&line) {
            if v.get("type").and_then(|x| x.as_str()) == Some("session_meta") {
                if let Some(p) = v.get("payload") {
                    if let Some(id) = p.get("id").or_else(|| p.get("session_id")).and_then(|x| x.as_str()) { session_id = id.to_string(); }
                    if let Some(c) = p.get("cwd").and_then(|x| x.as_str()) { cwd = Some(c.to_string()); }
                    if let Some(b) = p.get("git").and_then(|g| g.get("branch")).and_then(|x| x.as_str()) { branch = Some(b.to_string()); }
                }
            }
        }
    }
    for line in read_tail_lines(path, TAIL_BYTES) {
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue; };
        let t = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let p = v.get("payload");
        if t == "turn_context" {
            if let Some(payload) = p {
                if let Some(m) = payload.get("model").and_then(|x| x.as_str()) { model = m.to_string(); }
                if let Some(ef) = payload.get("effort").or_else(|| payload.get("reasoning_effort")).and_then(|x| x.as_str()) { effort = Some(ef.to_string()); }
                if let Some(c) = payload.get("cwd").and_then(|x| x.as_str()) { cwd = Some(c.to_string()); }
            }
        } else if t == "event_msg" {
            if let Some(pt) = p.and_then(|x| x.get("type")).and_then(|x| x.as_str()) { last_event = pt.to_string(); }
        }
    }
    if model.is_empty() { model = "gpt-5.2-codex".to_string(); }
    let session_title = titles.get(&session_id).cloned();
    Some((session_id, cwd, branch, model, effort, age <= 20 && last_event != "task_complete", mtime, session_title))
}

#[allow(clippy::type_complexity)]
pub fn detect_antigravity_in_file(
    conv_id: &str,
    path: &Path,
    now_secs: i64,
    known_roots: &[(String, String)],
    meta_map: &HashMap<String, AntigravityMeta>,
) -> Option<(String, Option<String>, Option<String>, String, Option<String>, bool, i64, Option<String>)> {
    let mtime = file_mtime_secs(path);
    let age = (now_secs - mtime).max(0);
    if age > MAX_ACTIVE_AGE_SECS { return None; }
    let tail = read_tail_lines(path, TAIL_BYTES);
    if tail.is_empty() { return None; }
    let normalized_roots: Vec<(String, String)> = known_roots.iter().map(|(_, r)| (r.clone(), normalize_path(r))).collect();
    let (mut matched_root, mut model, mut effort, mut last_type, mut last_status) = (None, String::new(), None, String::new(), String::new());
    for line in &tail {
        if matched_root.is_none() && !normalized_roots.is_empty() {
            let norm_line = line.replace("\\\\", "/").replace('\\', "/").to_lowercase();
            for (orig, nr) in &normalized_roots {
                if !nr.is_empty() && norm_line.contains(nr) { matched_root = Some(orig.clone()); break; }
            }
        }
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue; };
        if let Some(t) = v.get("type").and_then(|x| x.as_str()) { last_type = t.to_string(); }
        if let Some(st) = v.get("status").and_then(|x| x.as_str()) { last_status = st.to_string(); }
        if v.get("type").and_then(|x| x.as_str()) == Some("PLANNER_RESPONSE") {
            if let Some(m) = v.get("model").and_then(|x| x.as_str()) {
                model = m.to_string();
                effort = v.get("effort").and_then(|x| x.as_str()).map(|s| s.to_string()).or_else(|| extract_effort_from_model_name(m));
            }
        }
    }
    let meta = meta_map.get(conv_id);
    if matched_root.is_none() {
        matched_root = meta.and_then(|m| m.workspace_path.clone());
    }
    let session_title = meta.and_then(|m| m.title.clone());
    if model.is_empty() { model = "gemini-unknown".to_string(); }
    let is_gen = age <= 25 && (last_type == "USER_INPUT" || last_type == "GENERIC" || last_status != "DONE");
    Some((conv_id.to_string(), matched_root, None, model, effort, is_gen, mtime, session_title))
}

#[allow(clippy::type_complexity)]
pub fn detect_opencode_processes(db_path: &Path, now_secs: i64) -> Vec<(String, Option<String>, Option<String>, String, Option<String>, bool, i64, Option<String>)> {
    let Ok(conn) = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX) else { return Vec::new(); };
    let _ = conn.execute_batch("PRAGMA busy_timeout = 1200;");
    let has = |name: &str| opencode::has_table(&conn, name);
    let (msg_t, sess_t) = if has("session_message") && has("session_v2") { ("session_message", "session_v2") } else if has("message") && has("session") { ("message", "session") } else { return Vec::new(); };
    let title_expr = if opencode::has_column(&conn, sess_t, "title") { "s.title" } else { "NULL" };
    let sql = format!("SELECT m.session_id, s.directory, m.time_updated, m.data, {title_expr} FROM `{msg_t}` m LEFT JOIN `{sess_t}` s ON s.id = m.session_id ORDER BY m.time_updated DESC LIMIT 6");
    let Ok(mut stmt) = conn.prepare(&sql) else { return Vec::new(); };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Ok(rows) = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    }) {
        for row in rows.flatten() {
            let (sess_id, dir, time_updated, data_str, title_opt) = row;
            if !seen.insert(sess_id.clone()) { continue; }
            let updated_secs = if time_updated > 1_000_000_000_000 { time_updated / 1000 } else { time_updated };
            let age = (now_secs - updated_secs).max(0);
            if age > MAX_ACTIVE_AGE_SECS { continue; }
            let Ok(d) = serde_json::from_str::<Value>(&data_str) else { continue; };
            let model = d.get("model").and_then(|m| m.as_str().or_else(|| m.get("modelID").and_then(|x| x.as_str())).or_else(|| m.get("id").and_then(|x| x.as_str()))).or_else(|| d.get("modelID").and_then(|x| x.as_str())).unwrap_or("opencode-unknown").to_string();
            let effort = d.get("variant").or_else(|| d.get("reasoningEffort")).or_else(|| d.get("effort")).and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
            let completed = d.get("time").and_then(|t| t.get("completed")).map(|v| !v.is_null()).unwrap_or(false);
            let session_title = title_opt.as_deref().and_then(sanitize_title);
            out.push((sess_id, dir, None, model, effort, age <= 25 && !completed, updated_secs, session_title));
        }
    }
    out
}

pub fn detect_active_processes(conn: &Connection) -> Vec<DetectedProcess> {
    let Ok(settings) = db::load_settings(conn) else { return Vec::new(); };
    let Ok(engine) = db::pricing::load_engine(conn, &settings.active_pricing_snapshot_id) else { return Vec::new(); };
    let active_roots = db::projects::active_folder_roots(conn).unwrap_or_default();
    let ignored_set: HashSet<String> = settings.ignored_suggestions.into_iter().collect();
    let codex_titles = codex::load_session_titles();
    let ag_meta = antigravity::load_conversation_metadata();
    let now_secs = Utc::now().timestamp();
    let mut list = Vec::new();

    let mut push_item = |adapter: &str, sid: String, cwd: Option<String>, branch: Option<String>, model_raw: String, effort: Option<String>, is_gen: bool, mtime: i64, session_title: Option<String>, prefix: &str| {
        let (matched_id, matched_name, matched_status) = match_project_info(conn, adapter, cwd.as_deref(), &sid);
        let age = (now_secs - mtime).max(0);
        let short: String = sid.chars().take(6).collect();
        let fallback = session_title.clone().unwrap_or_else(|| format!("{prefix} #{short}"));
        let label = folder_label(cwd.as_deref(), &fallback);
        let last_seen = DateTime::<Utc>::from_timestamp(mtime, 0).unwrap_or_else(Utc::now).to_rfc3339();
        let suggestion_key = build_suggestion_key(adapter, cwd.as_deref(), &sid);
        let is_ignored = ignored_set.contains(&suggestion_key);
        list.push(DetectedProcess {
            adapter: adapter.to_string(), session_id: sid, session_title, project_path: cwd, project_label: label,
            git_branch: branch, model_canonical: resolve_canonical(&engine, &model_raw), model_raw,
            reasoning_effort: effort, is_generating: is_gen, last_seen_at: last_seen, seconds_ago: age,
            matched_project_id: matched_id, matched_project_name: matched_name, matched_project_status: matched_status,
            suggestion_key, is_ignored,
        });
    };

    let mut cc_files = claude_code::discover_files();
    cc_files.sort_by_key(|p| std::cmp::Reverse(file_mtime_secs(p)));
    for path in cc_files.into_iter().take(6) {
        if let Some((sid, cwd, branch, m, ef, g, mt, title)) = detect_claude_code_in_file(&path, now_secs) {
            push_item("claude_code", sid, cwd, branch, m, ef, g, mt, title, "Claude");
        }
    }

    let mut cx_files = codex::discover_files();
    cx_files.sort_by_key(|p| std::cmp::Reverse(file_mtime_secs(p)));
    for path in cx_files.into_iter().take(6) {
        if let Some((sid, cwd, branch, m, ef, g, mt, title)) = detect_codex_in_file(&path, now_secs, &codex_titles) {
            push_item("codex", sid, cwd, branch, m, ef, g, mt, title, "Codex");
        }
    }

    for db_path in opencode::candidate_db_paths() {
        if !db_path.exists() { continue; }
        for (sid, cwd, branch, m, ef, g, mt, title) in detect_opencode_processes(&db_path, now_secs) {
            push_item("opencode", sid, cwd, branch, m, ef, g, mt, title, "OpenCode");
        }
    }

    let mut ag_files = antigravity::discover_transcripts();
    ag_files.sort_by_key(|(_, p)| std::cmp::Reverse(file_mtime_secs(p)));
    for (conv_id, path) in ag_files.into_iter().take(6) {
        if let Some((sid, cwd, branch, m, ef, g, mt, title)) = detect_antigravity_in_file(&conv_id, &path, now_secs, &active_roots, &ag_meta) {
            push_item("antigravity", sid, cwd, branch, m, ef, g, mt, title, "Antigravity");
        }
    }

    list.sort_by(|a, b| {
        b.is_generating
            .cmp(&a.is_generating)
            .then((b.seconds_ago <= RECENT_WINDOW_SECS).cmp(&(a.seconds_ago <= RECENT_WINDOW_SECS)))
            .then(a.seconds_ago.cmp(&b.seconds_ago))
    });
    list.truncate(15);
    list
}
