use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use crate::adapters::{file_mtime_secs, sanitize_title};
use crate::db::projects::normalize_path;
use crate::models::{ActiveSessionInfo, RawUsageEvent};
use crate::pricing::engine::extract_effort_from_model_name;

#[derive(Debug, Clone, Default)]
pub struct AntigravityMeta {
    pub title: Option<String>,
    pub workspace_path: Option<String>,
}

pub fn base_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".gemini").join("antigravity"));
        dirs.push(home.join(".gemini").join("antigravity-cli"));
    }
    dirs
}

pub fn log_roots() -> Vec<PathBuf> {
    base_dirs().into_iter().map(|d| d.join("brain")).collect()
}

pub fn parse_pbtxt_title(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let needle = b"title:\"";
    let mut pos = 0usize;
    while pos + needle.len() <= bytes.len() {
        if let Some(rel) = text[pos..].find("title:\"") {
            let start = pos + rel;
            let boundary_ok = start == 0 || bytes[start - 1].is_ascii_whitespace();
            if boundary_ok {
                let mut i = start + needle.len();
                let mut out: Vec<u8> = Vec::new();
                while i < bytes.len() {
                    let b = bytes[i];
                    if b == b'"' {
                        let decoded = String::from_utf8_lossy(&out);
                        return sanitize_title(&decoded);
                    }
                    if b == b'\\' && i + 1 < bytes.len() {
                        i += 1;
                        let esc = bytes[i];
                        match esc {
                            b'"' => out.push(b'"'),
                            b'\\' => out.push(b'\\'),
                            b'n' | b'r' | b't' => out.push(b' '),
                            b'0'..=b'7' if i + 2 < bytes.len() && (b'0'..=b'7').contains(&bytes[i + 1]) && (b'0'..=b'7').contains(&bytes[i + 2]) => {
                                let val = (esc - b'0') as u16 * 64 + (bytes[i + 1] - b'0') as u16 * 8 + (bytes[i + 2] - b'0') as u16;
                                if val <= 255 {
                                    out.push(val as u8);
                                }
                                i += 2;
                            }
                            other => out.push(other),
                        }
                        i += 1;
                    } else {
                        out.push(b);
                        i += 1;
                    }
                }
                return None;
            }
            pos = start + 1;
        } else {
            break;
        }
    }
    None
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn decode_file_uri(uri: &str) -> Option<String> {
    let trimmed = uri.trim();
    let rest = if trimmed.len() >= 8 && trimmed[..8].eq_ignore_ascii_case("file:///") {
        &trimmed[8..]
    } else if trimmed.len() >= 7 && trimmed[..7].eq_ignore_ascii_case("file://") {
        &trimmed[7..]
    } else {
        return None;
    };
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut decoded = String::from_utf8_lossy(&out).to_string();
    // Normalize Windows drive letter e.g. "/c:/..." or "c:/..." -> "C:/..."
    if decoded.starts_with('/') && decoded.as_bytes().get(2) == Some(&b':') {
        decoded.remove(0);
    }
    let db = decoded.as_bytes();
    if db.len() >= 2 && db[0].is_ascii_alphabetic() && db[1] == b':' {
        let drive = (db[0] as char).to_ascii_uppercase();
        decoded = format!("{drive}{}", &decoded[1..]);
    }
    if decoded.trim().is_empty() { None } else { Some(decoded) }
}

pub fn load_conversation_metadata() -> HashMap<String, AntigravityMeta> {
    let mut map: HashMap<String, AntigravityMeta> = HashMap::new();
    let mut parent_links: Vec<(String, String, String)> = Vec::new();

    for base in base_dirs() {
        // 1. Read conversation_summaries.db read-only (metadata columns only; never preview/FTS)
        let db_path = base.join("conversation_summaries.db");
        if db_path.exists() {
            if let Ok(conn) = Connection::open_with_flags(
                &db_path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            ) {
                let _ = conn.execute_batch("PRAGMA busy_timeout = 800;");
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT conversation_id, title, workspace_uris, parent_conversation_id, agent_name FROM conversation_summaries",
                ) {
                    if let Ok(rows) = stmt.query_map([], |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                            r.get::<_, Option<String>>(4)?,
                        ))
                    }) {
                        for row in rows.flatten() {
                            let (conv_id, title_opt, uris_opt, parent_opt, agent_opt) = row;
                            let title = title_opt.as_deref().and_then(sanitize_title);
                            let workspace_path = uris_opt
                                .as_deref()
                                .and_then(|s| serde_json::from_str::<Vec<String>>(s).ok())
                                .and_then(|arr| arr.into_iter().find_map(|u| decode_file_uri(&u)));
                            let entry = map.entry(conv_id.clone()).or_default();
                            if title.is_some() && entry.title.is_none() {
                                entry.title = title.clone();
                            }
                            if workspace_path.is_some() && entry.workspace_path.is_none() {
                                entry.workspace_path = workspace_path;
                            }
                            if let Some(parent_id) = parent_opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
                                let agent = agent_opt.map(|s| s.trim().to_string()).unwrap_or_default();
                                parent_links.push((conv_id, parent_id, agent));
                            }
                        }
                    }
                }
            }
        }

        // 2. Overlay annotations/*.pbtxt (reflects latest live title edits immediately)
        let ann_dir = base.join("annotations");
        if ann_dir.exists() {
            if let Ok(entries) = fs::read_dir(&ann_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("pbtxt")).unwrap_or(false) {
                        let Some(conv_id) = p.file_stem().map(|s| s.to_string_lossy().to_string()) else { continue; };
                        let Ok(text) = fs::read_to_string(&p) else { continue; };
                        if let Some(t) = parse_pbtxt_title(&text) {
                            map.entry(conv_id).or_default().title = Some(t);
                        }
                    }
                }
            }
        }
    }

    // 3. Inherit parent title for subagent conversations that lack their own title
    for (conv_id, parent_id, agent_name) in parent_links {
        let needs_title = map.get(&conv_id).and_then(|m| m.title.as_ref()).is_none();
        if !needs_title { continue; }
        let cursor = parent_id.as_str();
        let mut inherited: Option<String> = None;
        for _ in 0..4 {
            if let Some(pm) = map.get(cursor) {
                if let Some(ref pt) = pm.title {
                    inherited = Some(pt.clone());
                    break;
                }
            }
            break;
        }
        if let Some(pt) = inherited {
            let label = if !agent_name.is_empty() {
                sanitize_title(&format!("{pt} ({agent_name})"))
            } else {
                Some(pt)
            };
            if let Some(l) = label {
                map.entry(conv_id).or_default().title = Some(l);
            }
        }
    }

    map
}

pub fn discover_transcripts() -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for root in log_roots() {
        if !root.exists() { continue; }
        let Ok(entries) = fs::read_dir(&root) else { continue; };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() { continue; }
            let conv_id = entry.file_name().to_string_lossy().to_string();
            let transcript = p.join(".system_generated").join("logs").join("transcript.jsonl");
            if transcript.exists() {
                out.push((conv_id, transcript));
            }
        }
    }
    out
}

pub fn parse_transcript(conv_id: &str, path: &Path, known_roots: &[(String, String)]) -> Vec<RawUsageEvent> {
    parse_transcript_with_meta(conv_id, path, known_roots, None)
}

pub fn parse_transcript_with_meta(
    conv_id: &str,
    path: &Path,
    known_roots: &[(String, String)],
    meta: Option<&AntigravityMeta>,
) -> Vec<RawUsageEvent> {
    let Ok(file) = File::open(path) else { return Vec::new(); };
    let normalized_roots: Vec<(String, String)> = known_roots.iter().map(|(_, r)| (r.clone(), normalize_path(r))).collect();
    let mut matched_root: Option<String> = None;
    let session_title = meta.and_then(|m| m.title.clone());
    let fallback_workspace = meta.and_then(|m| m.workspace_path.clone());
    let mut events = Vec::new();

    for line in BufReader::new(file).lines().map_while(Result::ok) {
        if matched_root.is_none() && !normalized_roots.is_empty() {
            let norm_line = line.replace("\\\\", "/").replace('\\', "/").to_lowercase();
            for (orig, nr) in &normalized_roots {
                if !nr.is_empty() && norm_line.contains(nr) {
                    matched_root = Some(orig.clone());
                    break;
                }
            }
        }
        if !line.contains("\"PLANNER_RESPONSE\"") { continue; }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue; };
        if v.get("type").and_then(|x| x.as_str()) != Some("PLANNER_RESPONSE") { continue; }
        if v.get("status").and_then(|x| x.as_str()) != Some("DONE") { continue; }
        let input_uncached = v.get("input_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
        let cached_read = v.get("cache_read_tokens").and_then(|x| x.as_i64());
        let output_tokens = v.get("output_tokens").and_then(|x| x.as_i64()).unwrap_or(0);
        if input_uncached == 0 && output_tokens == 0 && cached_read.unwrap_or(0) == 0 { continue; }
        let reasoning_tokens = v.get("reasoning_tokens").or_else(|| v.get("thinking_tokens")).and_then(|x| x.as_i64());
        let step_index = v.get("step_index").and_then(|x| x.as_i64()).unwrap_or(0);
        let model_raw = v.get("model").and_then(|x| x.as_str()).unwrap_or("gemini-unknown").to_string();
        let reasoning_effort = v.get("effort").and_then(|x| x.as_str()).map(|s| s.to_string()).or_else(|| extract_effort_from_model_name(&model_raw));
        let timestamp = v.get("created_at").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| Utc::now().to_rfc3339());
        let total_tokens = input_uncached + cached_read.unwrap_or(0) + output_tokens;

        events.push(RawUsageEvent {
            dedupe_key: format!("antigravity:{conv_id}:{step_index}"),
            timestamp, adapter: "antigravity".to_string(), project_path: None,
            session_id: conv_id.to_string(), session_title: session_title.clone(), git_branch: None, model_raw, reasoning_effort,
            accuracy: "exact".to_string(), input_uncached, cached_read, cached_write: None,
            reasoning_tokens, output_tokens, reasoning_included_in_output: true, total_tokens,
            context_window_used: Some(input_uncached + cached_read.unwrap_or(0)),
            step_label: Some(format!("Step #{step_index}")),
        });
    }
    let resolved_path = matched_root.or(fallback_workspace);
    if resolved_path.is_some() {
        for ev in &mut events { ev.project_path = resolved_path.clone(); }
    }
    events
}

pub fn list_recent_sessions(limit: usize) -> Vec<ActiveSessionInfo> {
    let meta_map = load_conversation_metadata();
    let mut items = discover_transcripts();
    items.sort_by_key(|(_, p)| std::cmp::Reverse(file_mtime_secs(p)));
    let mut out = Vec::new();
    for (conv_id, path) in items.into_iter().take(limit) {
        let mtime = file_mtime_secs(&path);
        let (mut model, mut steps) = (None, 0usize);
        if let Ok(file) = File::open(&path) {
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                if line.contains("\"PLANNER_RESPONSE\"") {
                    if let Ok(v) = serde_json::from_str::<Value>(&line) {
                        if v.get("type").and_then(|x| x.as_str()) == Some("PLANNER_RESPONSE") {
                            steps += 1;
                            if let Some(m) = v.get("model").and_then(|x| x.as_str()) { model = Some(m.to_string()); }
                        }
                    }
                }
            }
        }
        let dt = DateTime::<Utc>::from_timestamp(mtime, 0).unwrap_or_else(Utc::now).to_rfc3339();
        let short: String = conv_id.chars().take(8).collect();
        let meta = meta_map.get(&conv_id);
        let label = meta
            .and_then(|m| m.title.clone())
            .unwrap_or_else(|| format!("Antigravity · #{short}"));
        let project_path = meta.and_then(|m| m.workspace_path.clone());
        out.push(ActiveSessionInfo {
            adapter: "antigravity".to_string(), session_id: conv_id, project_path,
            label, model_raw: model, last_activity: dt, event_count_hint: steps,
        });
    }
    out
}
