use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::adapters::{file_mtime_secs, sanitize_title, walk_files};
use crate::models::{ActiveSessionInfo, RawUsageEvent};

pub fn log_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(custom) = std::env::var("CLAUDE_CONFIG_DIR") {
        if !custom.trim().is_empty() {
            roots.push(PathBuf::from(custom).join("projects"));
        }
    }
    if let Some(home) = dirs::home_dir() {
        roots.push(home.join(".claude").join("projects"));
    }
    if let Some(cfg) = dirs::config_dir() {
        roots.push(cfg.join("Claude").join("projects"));
    }
    roots
}

pub fn discover_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in log_roots() {
        walk_files(&root, "jsonl", &mut out);
    }
    out
}

pub fn extract_title_from_value(v: &Value) -> Option<(u8, String)> {
    match v.get("type").and_then(|x| x.as_str())? {
        "custom-title" => v.get("customTitle").and_then(|x| x.as_str()).and_then(sanitize_title).map(|t| (3, t)),
        "ai-title" => v.get("aiTitle").or_else(|| v.get("title")).and_then(|x| x.as_str()).and_then(sanitize_title).map(|t| (2, t)),
        "summary" => v.get("summary").and_then(|x| x.as_str()).and_then(sanitize_title).map(|t| (1, t)),
        _ => None,
    }
}

pub fn parse_line(line: &str, fallback_session_id: &str) -> Option<RawUsageEvent> {
    let v: Value = serde_json::from_str(line).ok()?;
    if v.get("type")?.as_str()? != "assistant" {
        return None;
    }
    let msg = v.get("message")?;
    let usage = msg.get("usage")?;
    if !usage.is_object() {
        return None;
    }
    let input_uncached = usage.get("input_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
    let cached_read = usage.get("cache_read_input_tokens").and_then(|x| x.as_i64());
    let cached_write = usage.get("cache_creation_input_tokens").and_then(|x| x.as_i64());
    let output_tokens = usage.get("output_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
    if input_uncached == 0 && output_tokens == 0 && cached_read.unwrap_or(0) == 0 && cached_write.unwrap_or(0) == 0 {
        return None;
    }
    let reasoning_tokens = usage.get("output_tokens_details").and_then(|d| d.get("thinking_tokens")).and_then(|x| x.as_i64());
    let total_tokens = input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0) + output_tokens;
    let msg_id = msg.get("id").and_then(|x| x.as_str()).or_else(|| v.get("uuid").and_then(|x| x.as_str())).unwrap_or("unknown");
    let session_id = v.get("sessionId").and_then(|x| x.as_str()).unwrap_or(fallback_session_id).to_string();
    let model_raw = msg.get("model").and_then(|x| x.as_str()).or_else(|| v.get("requestedModel").and_then(|x| x.as_str())).unwrap_or("claude-unknown").to_string();
    let reasoning_effort = v.get("perTurnEffort").and_then(|x| x.as_str()).or_else(|| v.get("effort").and_then(|x| x.as_str())).filter(|s| !s.is_empty()).map(|s| s.to_string());
    let git_branch = v.get("gitBranch").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
    let project_path = v.get("cwd").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(|s| s.to_string());
    let timestamp = v.get("timestamp").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| Utc::now().to_rfc3339());
    let context_window_used = input_uncached + cached_read.unwrap_or(0) + cached_write.unwrap_or(0);

    Some(RawUsageEvent {
        dedupe_key: format!("claude_code:{msg_id}"),
        timestamp, adapter: "claude_code".to_string(), project_path, session_id, session_title: None, git_branch,
        model_raw, reasoning_effort, accuracy: "exact".to_string(),
        input_uncached, cached_read, cached_write, reasoning_tokens, output_tokens,
        reasoning_included_in_output: true, total_tokens,
        context_window_used: Some(context_window_used), step_label: None,
    })
}

pub fn parse_file(path: &Path) -> Vec<RawUsageEvent> {
    let fallback_sid = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "cc-session".to_string());
    let Ok(file) = File::open(path) else { return Vec::new(); };
    let mut events = Vec::new();
    let mut best_title: Option<(u8, String)> = None;
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if line.is_empty() { continue; }
        if line.contains("\"custom-title\"") || line.contains("\"ai-title\"") || line.contains("\"summary\"") {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if let Some((prio, t)) = extract_title_from_value(&v) {
                    if best_title.as_ref().map(|(bp, _)| prio >= *bp).unwrap_or(true) {
                        best_title = Some((prio, t));
                    }
                }
            }
        }
        if !line.contains("\"usage\"") { continue; }
        if let Some(ev) = parse_line(&line, &fallback_sid) { events.push(ev); }
    }
    if let Some((_, title)) = best_title {
        for ev in &mut events {
            ev.session_title = Some(title.clone());
        }
    }
    events
}

pub fn load_session_titles(max_files: usize) -> HashMap<String, String> {
    let mut files = discover_files();
    files.sort_by_key(|p| std::cmp::Reverse(file_mtime_secs(p)));
    let mut titles = HashMap::new();
    for path in files.into_iter().take(max_files) {
        let fallback_sid = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(file) = File::open(&path) else { continue; };
        let mut sid = fallback_sid;
        let mut best: Option<(u8, String)> = None;
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if !(line.contains("\"custom-title\"") || line.contains("\"ai-title\"") || line.contains("\"summary\"")) { continue; }
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if let Some(s) = v.get("sessionId").and_then(|x| x.as_str()) { sid = s.to_string(); }
                if let Some((prio, t)) = extract_title_from_value(&v) {
                    if best.as_ref().map(|(bp, _)| prio >= *bp).unwrap_or(true) {
                        best = Some((prio, t));
                    }
                }
            }
        }
        if let Some((_, t)) = best {
            if !sid.is_empty() { titles.insert(sid, t); }
        }
    }
    titles
}

pub fn list_recent_sessions(limit: usize) -> Vec<ActiveSessionInfo> {
    let mut files = discover_files();
    files.sort_by_key(|p| std::cmp::Reverse(file_mtime_secs(p)));
    let mut out = Vec::new();
    for path in files.into_iter().take(limit) {
        let mtime = file_mtime_secs(&path);
        let fallback_sid = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let Ok(file) = File::open(&path) else { continue; };
        let (mut cwd, mut model, mut sid, mut count) = (None, None, fallback_sid, 0usize);
        let mut best_title: Option<(u8, String)> = None;
        for line in BufReader::new(file).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if cwd.is_none() { cwd = v.get("cwd").and_then(|x| x.as_str()).map(|s| s.to_string()); }
                if let Some(s) = v.get("sessionId").and_then(|x| x.as_str()) { sid = s.to_string(); }
                if let Some((prio, t)) = extract_title_from_value(&v) {
                    if best_title.as_ref().map(|(bp, _)| prio >= *bp).unwrap_or(true) {
                        best_title = Some((prio, t));
                    }
                }
                if v.get("type").and_then(|x| x.as_str()) == Some("assistant") {
                    count += 1;
                    if let Some(m) = v.get("message").and_then(|m| m.get("model")).and_then(|x| x.as_str()) {
                        model = Some(m.to_string());
                    }
                }
            }
        }
        let dt = DateTime::<Utc>::from_timestamp(mtime, 0).unwrap_or_else(Utc::now).to_rfc3339();
        let short_id: String = sid.chars().take(8).collect();
        let folder_opt = cwd.as_deref().and_then(|p| Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty());
        let label = match (best_title.map(|(_, t)| t), folder_opt.as_deref()) {
            (Some(t), Some(f)) if !t.eq_ignore_ascii_case(f) => format!("{t} · {f}"),
            (Some(t), _) => t,
            (None, Some(f)) => format!("{f} · #{short_id}"),
            (None, None) => format!("Claude Code · #{short_id}"),
        };
        out.push(ActiveSessionInfo {
            adapter: "claude_code".to_string(), session_id: sid, project_path: cwd,
            label, model_raw: model, last_activity: dt, event_count_hint: count,
        });
    }
    out
}
