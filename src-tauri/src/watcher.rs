use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use rusqlite::Connection;
use tauri::{AppHandle, Emitter};

use crate::adapters::{antigravity, claude_code, codex, file_mtime_secs, opencode};
use crate::db;
use crate::live_detector;
use crate::models::{DetectedProcess, RunningToolApp};

pub fn collect_known_titles(detected: &[DetectedProcess]) -> HashMap<String, String> {
    let mut titles = HashMap::new();
    for (conv_id, meta) in antigravity::load_conversation_metadata() {
        if let Some(t) = meta.title {
            titles.insert(conv_id, t);
        }
    }
    for (sid, t) in codex::load_session_titles() {
        titles.insert(sid, t);
    }
    for (sid, t) in opencode::load_session_titles() {
        titles.insert(sid, t);
    }
    for p in detected {
        if let Some(ref t) = p.session_title {
            if !t.trim().is_empty() {
                titles.insert(p.session_id.clone(), t.clone());
            }
        }
    }
    titles
}

pub fn scan_once(conn: &Connection) -> usize {
    let Ok(settings) = db::load_settings(conn) else { return 0; };
    if settings.global_paused { return 0; }
    let Ok(projects) = db::projects::list_projects(conn) else { return 0; };
    if !projects.iter().any(|p| p.status == "active") { return 0; }
    let Ok(engine) = db::pricing::load_engine(conn, &settings.active_pricing_snapshot_id) else { return 0; };
    let active_roots = db::projects::active_folder_roots(conn).unwrap_or_default();
    let ag_meta = antigravity::load_conversation_metadata();
    let cx_titles = codex::load_session_titles();
    let mut discovered_titles: HashMap<String, String> = HashMap::new();
    for (cid, m) in &ag_meta {
        if let Some(ref t) = m.title { discovered_titles.insert(cid.clone(), t.clone()); }
    }
    for (sid, t) in &cx_titles {
        discovered_titles.insert(sid.clone(), t.clone());
    }
    for (sid, t) in opencode::load_session_titles() {
        discovered_titles.insert(sid, t);
    }

    let mut changed = 0usize;

    for path in claude_code::discover_files() {
        let key = format!("cc:{}", path.to_string_lossy());
        let mtime = file_mtime_secs(&path);
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let (prev_len, prev_mtime, _) = db::get_checkpoint(conn, &key).unwrap_or((0, 0, None));
        if mtime == prev_mtime && len == prev_len { continue; }
        for raw in claude_code::parse_file(&path) {
            if let Some(ref t) = raw.session_title {
                discovered_titles.insert(raw.session_id.clone(), t.clone());
            }
            if let Ok(Some(matched)) = db::projects::match_whitelist(conn, &raw.adapter, raw.project_path.as_deref(), &raw.session_id) {
                let priced = engine.price_event(raw);
                if db::events::upsert_usage_event(conn, &matched.project_id, &matched.grouping_mode, &priced, None).unwrap_or(false) { changed += 1; }
            }
        }
        let _ = db::set_checkpoint(conn, &key, len, mtime, None);
    }

    for path in codex::discover_files() {
        let key = format!("cx:{}", path.to_string_lossy());
        let mtime = file_mtime_secs(&path);
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let (prev_len, prev_mtime, _) = db::get_checkpoint(conn, &key).unwrap_or((0, 0, None));
        if mtime == prev_mtime && len == prev_len { continue; }
        for raw in codex::parse_file_with_titles(&path, &cx_titles) {
            if let Ok(Some(matched)) = db::projects::match_whitelist(conn, &raw.adapter, raw.project_path.as_deref(), &raw.session_id) {
                let priced = engine.price_event(raw);
                if db::events::upsert_usage_event(conn, &matched.project_id, &matched.grouping_mode, &priced, None).unwrap_or(false) { changed += 1; }
            }
        }
        let _ = db::set_checkpoint(conn, &key, len, mtime, None);
    }

    for db_path in opencode::candidate_db_paths() {
        if !db_path.exists() { continue; }
        let key = format!("oc:{}", db_path.to_string_lossy());
        let (_, _, prev_cursor_str) = db::get_checkpoint(conn, &key).unwrap_or((0, 0, None));
        let prev_cursor = prev_cursor_str.as_deref().and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
        let (events, new_cursor) = opencode::parse_db_rows(&db_path, prev_cursor);
        for raw in events {
            if let Some(ref t) = raw.session_title {
                discovered_titles.insert(raw.session_id.clone(), t.clone());
            }
            if let Ok(Some(matched)) = db::projects::match_whitelist(conn, &raw.adapter, raw.project_path.as_deref(), &raw.session_id) {
                let priced = engine.price_event(raw);
                if db::events::upsert_usage_event(conn, &matched.project_id, &matched.grouping_mode, &priced, None).unwrap_or(false) { changed += 1; }
            }
        }
        if new_cursor > prev_cursor {
            let _ = db::set_checkpoint(conn, &key, 0, file_mtime_secs(&db_path), Some(&new_cursor.to_string()));
        }
    }

    for (conv_id, path) in antigravity::discover_transcripts() {
        let key = format!("ag:{}", path.to_string_lossy());
        let mtime = file_mtime_secs(&path);
        let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let (prev_len, prev_mtime, _) = db::get_checkpoint(conn, &key).unwrap_or((0, 0, None));
        if mtime == prev_mtime && len == prev_len { continue; }
        for raw in antigravity::parse_transcript_with_meta(&conv_id, &path, &active_roots, ag_meta.get(&conv_id)) {
            if let Ok(Some(matched)) = db::projects::match_whitelist(conn, &raw.adapter, raw.project_path.as_deref(), &raw.session_id) {
                let priced = engine.price_event(raw);
                if db::events::upsert_usage_event(conn, &matched.project_id, &matched.grouping_mode, &priced, None).unwrap_or(false) { changed += 1; }
            }
        }
        let _ = db::set_checkpoint(conn, &key, len, mtime, None);
    }

    changed += db::events::sync_session_titles(conn, &discovered_titles).unwrap_or(0);
    changed
}

pub fn spawn_background_watcher(
    app: AppHandle,
    db_conn: Arc<Mutex<Connection>>,
    live_processes: Arc<Mutex<Vec<DetectedProcess>>>,
    running_apps: Arc<Mutex<Vec<RunningToolApp>>>,
) {
    let (tx, rx) = std::sync::mpsc::channel::<()>();
    let watcher_tx = tx.clone();
    let _watcher_handle = thread::spawn(move || {
        let mut watcher: Result<RecommendedWatcher, _> =
            notify::recommended_watcher(move |res: Result<notify::Event, _>| {
                if res.is_ok() { let _ = watcher_tx.send(()); }
            });
        if let Ok(ref mut w) = watcher {
            for r in claude_code::log_roots() { if r.exists() { let _ = w.watch(&r, RecursiveMode::Recursive); } }
            for r in codex::log_roots() { if r.exists() { let _ = w.watch(&r, RecursiveMode::Recursive); } }
            for r in antigravity::log_roots() { if r.exists() { let _ = w.watch(&r, RecursiveMode::Recursive); } }
            for b in antigravity::base_dirs() {
                let ann = b.join("annotations");
                if ann.exists() { let _ = w.watch(&ann, RecursiveMode::NonRecursive); }
            }
            for p in opencode::candidate_db_paths() {
                if let Some(parent) = p.parent() { if parent.exists() { let _ = w.watch(parent, RecursiveMode::NonRecursive); } }
            }
        }
        loop { thread::sleep(Duration::from_secs(60)); }
    });

    thread::spawn(move || {
        let mut prev_sig: Vec<(String, String, String, Option<String>, Option<String>, String, bool, Option<String>, Option<String>, bool)> = Vec::new();
        let mut prev_apps_sig: Vec<(String, bool, usize)> = Vec::new();
        let mut tick: u64 = 0;
        loop {
            let _ = rx.recv_timeout(Duration::from_secs(1));
            while rx.try_recv().is_ok() {}
            let (changed, detected) = {
                let Ok(conn) = db_conn.lock() else { continue; };
                (scan_once(&conn), live_detector::detect_active_processes(&conn))
            };
            let new_sig: Vec<_> = detected
                .iter()
                .map(|p| (
                    p.adapter.clone(),
                    p.session_id.clone(),
                    p.project_label.clone(),
                    p.session_title.clone(),
                    p.reasoning_effort.clone(),
                    p.model_raw.clone(),
                    p.is_generating,
                    p.matched_project_id.clone(),
                    p.matched_project_status.clone(),
                    p.is_ignored,
                ))
                .collect();
            let sig_changed = new_sig != prev_sig;
            let mut titles_updated = 0usize;
            if tick == 0 || sig_changed || tick % 10 == 0 {
                let titles = collect_known_titles(&detected);
                if let Ok(conn) = db_conn.lock() {
                    titles_updated = db::events::sync_session_titles(&conn, &titles).unwrap_or(0);
                }
            }
            let mut apps_changed = false;
            if tick % 3 == 0 {
                let apps = live_detector::detect_running_tool_apps(&detected);
                let new_apps_sig: Vec<_> = apps.iter().map(|a| (a.adapter.clone(), a.is_running, a.active_session_count)).collect();
                apps_changed = new_apps_sig != prev_apps_sig;
                if apps_changed { prev_apps_sig = new_apps_sig; }
                if let Ok(mut ra) = running_apps.lock() { *ra = apps; }
            }
            tick = tick.wrapping_add(1);
            if let Ok(mut lp) = live_processes.lock() { *lp = detected; }
            if changed > 0 || titles_updated > 0 || sig_changed || apps_changed {
                prev_sig = new_sig;
                let _ = app.emit("tally://state-changed", changed + titles_updated);
            }
        }
    });
}
