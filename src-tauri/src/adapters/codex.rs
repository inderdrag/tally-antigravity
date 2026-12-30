use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::adapters::{file_mtime_secs, sanitize_title, walk_files};
use crate::models::{ActiveSessionInfo, RawUsageEvent};

fn codex_home_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(custom) = std::env::var("CODEX_HOME") {
        if !custom.trim().is_empty() {
            dirs.push(PathBuf::from(custom));
        }
    }
    if let Some(home) = dirs::home_dir() {
        let p = home.join(".codex");
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    dirs
}

pub fn log_roots() -> Vec<PathBuf> {
    codex_home_dirs().into_iter().map(|d| d.join("sessions")).collect()
}

pub fn load_session_titles() -> HashMap<String, String> {
    let mut titles = HashMap::new();
    for dir in codex_home_dirs() {
        let index_path = dir.join("session_index.jsonl");
        let Ok(file) = File::open(&index_path) else { continue; };
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if line.trim().is_empty() { continue; }
            let Ok(v) = serde_json::from_str::<Value>(&line) else { continue; };
            let Some(id) = v.get("id").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) else { continue; };
            if let Some(name) = v.get("thread_name").and_then(|x| x.as_str()).and_then(sanitize_title) {
                titles.insert(id.to_string(), name);
            }
        }
    }
    titles
}

pub fn discover_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in log_roots() {
        walk_files(&root, "jsonl", &mut out);
    }
    out
}

pub fn parse_file(path: &Path) -> Vec<RawUsageEvent> {
    let titles = load_session_titles();
    parse_file_with_titles(path, &titles)
}

pub fn parse_file_with_titles(path: &Path, titles: &HashMap<String, String>) -> Vec<RawUsageEvent> {
    let fallback_sid = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "codex-session".to_string());
    let Ok(file) = File::open(path) else { return Vec::new(); };
    let mut session_id = fallback_sid;
    let mut cwd: Option<String> = None;
    let mut git_branch: Option<String> = None;
    let mut model = "gpt-5.2-codex".to_string();
    let mut effort: Option<String> = None;
    let mut prev_total_seen: i64 = -1;
    let mut events = Vec::new();

    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if line.is_empty() { continue; }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue; };
        let ev_type = v.get("type").and_then(|x| x.as_str()).unwrap_or("");
        let payload = v.get("payload");
        match ev_type {
            "session_meta" => if let Some(p) = payload {
                if let Some(id) = p.get("id").or_else(|| p.get("session_id")).and_then(|x| x.as_str()) { session_id = id.to_string(); }
                if let Some(c) = p.get("cwd").and_then(|x| x.as_str()) { cwd = Some(c.to_string()); }
                if let Some(br) = p.get("git").and_then(|g| g.get("branch")).and_then(|x| x.as_str()) { git_branch = Some(br.to_string()); }
            },
            "turn_context" => if let Some(p) = payload {
                if let Some(m) = p.get("model").and_then(|x| x.as_str()) { model = m.to_string(); }
                if let Some(ef) = p.get("effort").or_else(|| p.get("reasoning_effort")).and_then(|x| x.as_str()) { effort = Some(ef.to_string()); }
                if let Some(c) = p.get("cwd").and_then(|x| x.as_str()) { cwd = Some(c.to_string()); }
            },
            "event_msg" => {
                let Some(p) = payload else { continue };
                if p.get("type").and_then(|x| x.as_str()) != Some("token_count") { continue; }
                let Some(info) = p.get("info").filter(|i| i.is_object()) else { continue };
                let total_running = info.get("total_token_usage").and_then(|u| u.get("total_tokens")).and_then(|x| x.as_i64()).unwrap_or(0);
                if total_running <= prev_total_seen || total_running == 0 { continue; }
                prev_total_seen = total_running;
                let Some(last) = info.get("last_token_usage") else { continue };
                let raw_in = last.get("input_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
                let cached_read = last.get("cached_input_tokens").and_then(|x| x.as_i64());
                let cached_write = last.get("cache_write_input_tokens").and_then(|x| x.as_i64());
                let output_tokens = last.get("output_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
                let reasoning_tokens = last.get("reasoning_output_tokens").and_then(|x| x.as_i64());
                let includes_reasoning = info.get("last_usage_includes_reasoning").and_then(|x| x.as_bool()).unwrap_or(true);
                let input_uncached = raw_in.saturating_sub(cached_read.unwrap_or(0));
                let computed = if includes_reasoning {
                    input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0) + output_tokens
                } else {
                    input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0) + reasoning_tokens.unwrap_or(0) + output_tokens
                };
                let total_tokens = last.get("total_tokens").and_then(|x| x.as_i64()).filter(|t| *t > 0).unwrap_or(computed);
                let timestamp = v.get("timestamp").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| Utc::now().to_rfc3339());
                let session_title = titles.get(&session_id).cloned();
                events.push(RawUsageEvent {
                    dedupe_key: format!("codex:{session_id}:{total_running}"),
                    timestamp, adapter: "codex".to_string(), project_path: cwd.clone(),
                    session_id: session_id.clone(), session_title, git_branch: git_branch.clone(),
                    model_raw: model.clone(), reasoning_effort: effort.clone(), accuracy: "exact".to_string(),
                    input_uncached, cached_read, cached_write, reasoning_tokens, output_tokens,
                    reasoning_included_in_output: includes_reasoning, total_tokens,
                    context_window_used: Some(raw_in), step_label: None,
                });
            }
            _ => {}
        }
    }
    events
}

pub fn list_recent_sessions(limit: usize) -> Vec<ActiveSessionInfo> {
    let titles = load_session_titles();
    let mut files = discover_files();
    files.sort_by_key(|p| std::cmp::Reverse(file_mtime_secs(p)));
    let mut out = Vec::new();
    for path in files.into_iter().take(limit) {
        let mtime = file_mtime_secs(&path);
        let events = parse_file_with_titles(&path, &titles);
        let (sid, cwd, model) = if let Some(last) = events.last() {
            (last.session_id.clone(), last.project_path.clone(), Some(last.model_raw.clone()))
        } else {
            (path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(), None, None)
        };
        let dt = DateTime::<Utc>::from_timestamp(mtime, 0).unwrap_or_else(Utc::now).to_rfc3339();
        let short_id: String = sid.chars().take(8).collect();
        let folder_opt = cwd.as_deref().and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty());
        let title_clean = titles.get(&sid).cloned();
        let label = match (title_clean, folder_opt.as_deref()) {
            (Some(t), Some(f)) if !t.eq_ignore_ascii_case(f) => format!("{t} · {f}"),
            (Some(t), _) => t,
            (None, Some(f)) => format!("{f} · #{short_id}"),
            (None, None) => format!("Codex · #{short_id}"),
        };
        out.push(ActiveSessionInfo {
            adapter: "codex".to_string(), session_id: sid, project_path: cwd,
            label, model_raw: model, last_activity: dt, event_count_hint: events.len(),
        });
    }
    out
}
