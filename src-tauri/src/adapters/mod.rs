pub mod antigravity;
pub mod chatgpt;
pub mod claude_code;
pub mod codex;
pub mod opencode;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::models::{ActiveSessionInfo, AdapterStatus};

pub fn sanitize_title(raw: &str) -> Option<String> {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    const MAX_CHARS: usize = 96;
    if trimmed.chars().count() > MAX_CHARS {
        let mut s: String = trimmed.chars().take(MAX_CHARS - 1).collect();
        s = s.trim_end().to_string();
        s.push('…');
        Some(s)
    } else {
        Some(trimmed.to_string())
    }
}

pub fn file_mtime_secs(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn walk_files(root: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    if !root.exists() {
        return;
    }
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_files(&path, ext, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case(ext))
            .unwrap_or(false)
        {
            out.push(path);
        }
    }
}

pub fn detect_adapters() -> Vec<AdapterStatus> {
    let cc_roots = claude_code::log_roots();
    let cx_roots = codex::log_roots();
    let oc_dbs = opencode::candidate_db_paths();
    let ag_roots = antigravity::log_roots();

    vec![
        AdapterStatus {
            id: "antigravity".to_string(),
            label: "Antigravity".to_string(),
            short_code: "AG".to_string(),
            mode: "live".to_string(),
            detected: ag_roots.iter().any(|r| r.exists()),
            source_hint: ag_roots.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        },
        AdapterStatus {
            id: "claude_code".to_string(),
            label: "Claude Code".to_string(),
            short_code: "CC".to_string(),
            mode: "live".to_string(),
            detected: cc_roots.iter().any(|r| r.exists()),
            source_hint: cc_roots.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        },
        AdapterStatus {
            id: "opencode".to_string(),
            label: "OpenCode".to_string(),
            short_code: "OC".to_string(),
            mode: "sqlite_ro".to_string(),
            detected: oc_dbs.iter().any(|p| p.exists()),
            source_hint: oc_dbs.iter().find(|p| p.exists()).or_else(|| oc_dbs.first()).map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        },
        AdapterStatus {
            id: "codex".to_string(),
            label: "Codex".to_string(),
            short_code: "CX".to_string(),
            mode: "live".to_string(),
            detected: cx_roots.iter().any(|r| r.exists()),
            source_hint: cx_roots.first().map(|p| p.to_string_lossy().to_string()).unwrap_or_default(),
        },
        AdapterStatus {
            id: "chatgpt".to_string(),
            label: "ChatGPT".to_string(),
            short_code: "CG".to_string(),
            mode: "import".to_string(),
            detected: true,
            source_hint: "conversations.json / paste (EST ~)".to_string(),
        },
    ]
}

pub fn list_recent_sessions() -> Vec<ActiveSessionInfo> {
    let mut sessions = Vec::new();
    sessions.extend(claude_code::list_recent_sessions(8));
    sessions.extend(codex::list_recent_sessions(8));
    sessions.extend(opencode::list_recent_sessions(8));
    sessions.extend(antigravity::list_recent_sessions(12));
    sessions.sort_by(|a, b| b.last_activity.cmp(&a.last_activity));
    sessions.truncate(30);
    sessions
}
