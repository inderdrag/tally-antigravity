pub mod adapters;
pub mod db;
pub mod export;
pub mod live_detector;
pub mod models;
pub mod pricing;
pub mod watcher;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, State};

use crate::adapters::chatgpt;
use crate::models::{
    ActiveSessionInfo, AdapterStatus, AppBootstrapState, AppSettings, ChatGptChatPreview,
    ChatGptPastePreview, DetailedReport, DetectedProcess, ExportResult, LiveDashboardPayload,
    ModelPrice, NewProjectRequest, PricingSnapshot, PricingSyncResult, ProjectSummary,
    RunningToolApp, UpdateProjectRequest,
};

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub live_processes: Arc<Mutex<Vec<DetectedProcess>>>,
    pub running_apps: Arc<Mutex<Vec<RunningToolApp>>>,
    pub db_path: String,
}

fn emit_change(app: &AppHandle) {
    let _ = app.emit("tally://state-changed", 1);
}

#[tauri::command]
fn get_app_state(
    state: State<'_, AppState>,
    project_id: Option<String>,
    range: Option<String>,
) -> Result<AppBootstrapState, String> {
    let detected = state.live_processes.lock().map(|v| v.clone()).unwrap_or_default();
    let apps = state.running_apps.lock().map(|v| v.clone()).unwrap_or_default();
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let settings = db::load_settings(&conn).map_err(|e| e.to_string())?;
    let projects = db::projects::list_projects(&conn).map_err(|e| e.to_string())?;
    let adapters = adapters::detect_adapters();
    let dashboard = db::reports::build_live_dashboard(
        &conn,
        project_id.as_deref(),
        range.as_deref().unwrap_or("today"),
        settings.global_paused,
        &detected,
        &apps,
        &settings.ignored_suggestions,
    )
    .map_err(|e| e.to_string())?;
    let snapshots = db::pricing::list_snapshots(&conn).map_err(|e| e.to_string())?;
    Ok(AppBootstrapState {
        settings, projects, adapters, dashboard, snapshots,
        detected_processes: detected, running_apps: apps, db_path: state.db_path.clone(),
    })
}

#[tauri::command]
fn update_settings(app: AppHandle, state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        db::save_settings(&conn, &settings).map_err(|e| e.to_string())?;
    }
    emit_change(&app);
    Ok(settings)
}

#[tauri::command]
fn list_projects(state: State<'_, AppState>) -> Result<Vec<ProjectSummary>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::projects::list_projects(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn add_project(app: AppHandle, state: State<'_, AppState>, req: NewProjectRequest) -> Result<ProjectSummary, String> {
    let created = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let p = db::projects::add_project(&conn, &req).map_err(|e| e.to_string())?;
        if req.scan_existing {
            let _ = db::clear_checkpoints(&conn);
            let _ = watcher::scan_once(&conn);
        }
        p
    };
    emit_change(&app);
    Ok(created)
}

#[tauri::command]
fn toggle_project_status(app: AppHandle, state: State<'_, AppState>, project_id: String) -> Result<String, String> {
    let next = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::projects::toggle_project_status(&conn, &project_id).map_err(|e| e.to_string())?;
        if s == "active" { let _ = watcher::scan_once(&conn); }
        s
    };
    emit_change(&app);
    Ok(next)
}

#[tauri::command]
fn update_project(app: AppHandle, state: State<'_, AppState>, req: UpdateProjectRequest) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::projects::update_project(&conn, &req).map_err(|e| e.to_string())?;
    drop(conn);
    emit_change(&app);
    Ok(())
}

#[tauri::command]
fn delete_project(app: AppHandle, state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::projects::delete_project(&conn, &project_id).map_err(|e| e.to_string())?;
    let fresh = live_detector::detect_active_processes(&conn);
    drop(conn);
    if let Ok(mut lp) = state.live_processes.lock() { *lp = fresh; }
    emit_change(&app);
    Ok(())
}

#[tauri::command]
fn get_adapter_statuses() -> Vec<AdapterStatus> { adapters::detect_adapters() }

#[tauri::command]
fn list_recent_sessions() -> Vec<ActiveSessionInfo> { adapters::list_recent_sessions() }

#[tauri::command]
fn get_live_dashboard(state: State<'_, AppState>, project_id: Option<String>, range: Option<String>) -> Result<LiveDashboardPayload, String> {
    let detected = state.live_processes.lock().map(|v| v.clone()).unwrap_or_default();
    let apps = state.running_apps.lock().map(|v| v.clone()).unwrap_or_default();
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let settings = db::load_settings(&conn).map_err(|e| e.to_string())?;
    db::reports::build_live_dashboard(
        &conn, project_id.as_deref(), range.as_deref().unwrap_or("today"),
        settings.global_paused, &detected, &apps, &settings.ignored_suggestions,
    ).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_detected_processes(state: State<'_, AppState>) -> Vec<DetectedProcess> {
    if let Ok(conn) = state.db.lock() {
        let fresh = live_detector::detect_active_processes(&conn);
        if let Ok(mut lp) = state.live_processes.lock() { *lp = fresh.clone(); }
        return fresh;
    }
    state.live_processes.lock().map(|v| v.clone()).unwrap_or_default()
}

#[tauri::command]
fn dismiss_suggestion(app: AppHandle, state: State<'_, AppState>, suggestion_key: String) -> Result<(), String> {
    let fresh = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let mut s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        if !s.ignored_suggestions.iter().any(|k| k == &suggestion_key) {
            s.ignored_suggestions.push(suggestion_key);
            db::save_settings(&conn, &s).map_err(|e| e.to_string())?;
        }
        live_detector::detect_active_processes(&conn)
    };
    if let Ok(mut lp) = state.live_processes.lock() { *lp = fresh; }
    emit_change(&app);
    Ok(())
}

#[tauri::command]
fn clear_ignored_suggestions(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let fresh = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let mut s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        s.ignored_suggestions.clear();
        db::save_settings(&conn, &s).map_err(|e| e.to_string())?;
        live_detector::detect_active_processes(&conn)
    };
    if let Ok(mut lp) = state.live_processes.lock() { *lp = fresh; }
    emit_change(&app);
    Ok(())
}

#[tauri::command]
fn sync_pricing_online(app: AppHandle, state: State<'_, AppState>, url: Option<String>) -> Result<PricingSyncResult, String> {
    let target_url = if let Some(u) = url.filter(|s| !s.trim().is_empty()) {
        u
    } else {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        db::load_settings(&conn).map(|s| s.pricing_source_url).unwrap_or_else(|_| pricing::sync::DEFAULT_LITELLM_PRICING_URL.to_string())
    };
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let snapshot_id = format!("litellm-{today}");
    let online_models = pricing::sync::fetch_and_parse_litellm(&target_url, &snapshot_id)?;
    let now = chrono::Utc::now().to_rfc3339();
    let result = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        pricing::sync::apply_synced_snapshot(&conn, &snapshot_id, &today, &target_url, &now, online_models)?
    };
    emit_change(&app);
    Ok(result)
}

#[tauri::command]
fn trigger_rescan(app: AppHandle, state: State<'_, AppState>) -> Result<usize, String> {
    let (changed, fresh, apps) = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let _ = db::clear_checkpoints(&conn);
        let ch = watcher::scan_once(&conn);
        let det = live_detector::detect_active_processes(&conn);
        let ra = live_detector::detect_running_tool_apps(&det);
        (ch, det, ra)
    };
    if let Ok(mut lp) = state.live_processes.lock() { *lp = fresh; }
    if let Ok(mut ra_lock) = state.running_apps.lock() { *ra_lock = apps; }
    emit_change(&app);
    Ok(changed)
}

#[tauri::command]
fn rename_task(app: AppHandle, state: State<'_, AppState>, task_id: String, new_title: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::events::rename_task(&conn, &task_id, &new_title).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(())
}

#[tauri::command]
fn split_task(app: AppHandle, state: State<'_, AppState>, task_id: String, split_event_id: String, new_title: String) -> Result<String, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let id = db::events::split_task(&conn, &task_id, &split_event_id, &new_title).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(id)
}

#[tauri::command]
fn merge_tasks(app: AppHandle, state: State<'_, AppState>, target_task_id: String, source_task_id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::events::merge_tasks(&conn, &target_task_id, &source_task_id).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(())
}

#[tauri::command]
fn get_detailed_report(state: State<'_, AppState>, project_id: Option<String>, range: Option<String>, accuracy_filter: Option<String>) -> Result<DetailedReport, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::reports::build_detailed_report(&conn, project_id.as_deref(), range.as_deref().unwrap_or("7d"), accuracy_filter.as_deref().unwrap_or("all")).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_report(state: State<'_, AppState>, project_id: Option<String>, range: String, accuracy_filter: String, format: String, lang: String, save_path: Option<String>) -> Result<ExportResult, String> {
    let report = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        db::reports::build_detailed_report(&conn, project_id.as_deref(), &range, &accuracy_filter).map_err(|e| e.to_string())?
    };
    let content = match format.as_str() {
        "markdown" | "md" => export::to_markdown(&report, &lang),
        "html" => export::to_html(&report, &lang),
        "json" => export::to_json(&report),
        other => return Err(format!("Unsupported format: {other}")),
    };
    let saved_path = if let Some(path) = save_path { std::fs::write(&path, &content).map_err(|e| e.to_string())?; Some(path) } else { None };
    Ok(ExportResult { format, content, saved_path })
}

#[tauri::command]
fn list_pricing_snapshots(state: State<'_, AppState>) -> Result<Vec<PricingSnapshot>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::pricing::list_snapshots(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_model_prices(state: State<'_, AppState>, snapshot_id: String) -> Result<Vec<ModelPrice>, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::pricing::get_model_prices(&conn, &snapshot_id).map_err(|e| e.to_string())
}

#[tauri::command]
fn upsert_model_price(app: AppHandle, state: State<'_, AppState>, model: ModelPrice) -> Result<ModelPrice, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let out = db::pricing::upsert_model_price(&conn, model).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(out)
}

#[tauri::command]
fn delete_model_price(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    db::pricing::delete_model_price(&conn, &id).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(())
}

#[tauri::command]
fn create_pricing_snapshot(app: AppHandle, state: State<'_, AppState>, name: String, effective_from: String, source_note: Option<String>, clone_from_snapshot_id: String) -> Result<PricingSnapshot, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let snap = db::pricing::create_snapshot_from(&conn, &name, &effective_from, source_note.as_deref(), &clone_from_snapshot_id).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(snap)
}

#[tauri::command]
fn import_pricing_json(app: AppHandle, state: State<'_, AppState>, json_str: String) -> Result<PricingSnapshot, String> {
    let conn = state.db.lock().map_err(|e| e.to_string())?;
    let snap = db::pricing::import_pricing_json(&conn, &json_str).map_err(|e| e.to_string())?;
    drop(conn); emit_change(&app); Ok(snap)
}

#[tauri::command]
fn preview_chatgpt_export(state: State<'_, AppState>, file_path: String) -> Result<Vec<ChatGptChatPreview>, String> {
    let engine = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        db::pricing::load_engine(&conn, &s.active_pricing_snapshot_id).map_err(|e| e.to_string())?
    };
    chatgpt::preview_export(&PathBuf::from(file_path), &engine)
}

#[tauri::command]
fn import_chatgpt_chats(app: AppHandle, state: State<'_, AppState>, file_path: String, project_id: String, selected_chat_ids: Vec<String>) -> Result<usize, String> {
    let root = chatgpt::load_conversations_json(&PathBuf::from(file_path))?;
    let parsed = chatgpt::parse_conversations_in_ram(&root);
    let inserted = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        let engine = db::pricing::load_engine(&conn, &s.active_pricing_snapshot_id).map_err(|e| e.to_string())?;
        let mut count = 0usize;
        for (preview, turns) in parsed {
            if !selected_chat_ids.iter().any(|id| id == &preview.id) { continue; }
            for t in turns {
                let title = t.chat_title.clone();
                let priced = engine.price_event(chatgpt::turn_to_raw(t));
                if db::events::upsert_usage_event(&conn, &project_id, "session_branch", &priced, Some(&title)).unwrap_or(false) { count += 1; }
            }
        }
        count
    };
    emit_change(&app);
    Ok(inserted)
}

#[tauri::command]
fn estimate_chatgpt_paste(state: State<'_, AppState>, input_text: String, output_text: String, model_raw: String) -> Result<ChatGptPastePreview, String> {
    let engine = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        db::pricing::load_engine(&conn, &s.active_pricing_snapshot_id).map_err(|e| e.to_string())?
    };
    Ok(chatgpt::estimate_paste(&input_text, &output_text, &model_raw, &engine))
}

#[tauri::command]
fn save_chatgpt_estimate(app: AppHandle, state: State<'_, AppState>, project_id: String, task_title: String, model_raw: String, input_text: String, output_text: String) -> Result<ChatGptPastePreview, String> {
    let preview = {
        let conn = state.db.lock().map_err(|e| e.to_string())?;
        let s = db::load_settings(&conn).map_err(|e| e.to_string())?;
        let engine = db::pricing::load_engine(&conn, &s.active_pricing_snapshot_id).map_err(|e| e.to_string())?;
        let p = chatgpt::estimate_paste(&input_text, &output_text, &model_raw, &engine);
        let dedupe_id = uuid::Uuid::new_v4().to_string();
        let raw = models::RawUsageEvent {
            dedupe_key: format!("chatgpt:paste:{dedupe_id}"), timestamp: chrono::Utc::now().to_rfc3339(),
            adapter: "chatgpt".to_string(), project_path: None, session_id: format!("paste-{dedupe_id}"), session_title: None,
            git_branch: None, model_raw, reasoning_effort: None, accuracy: "estimated".to_string(),
            input_uncached: p.estimated_input, cached_read: None, cached_write: None, reasoning_tokens: None,
            output_tokens: p.estimated_output, reasoning_included_in_output: false, total_tokens: p.total_tokens,
            context_window_used: Some(p.estimated_input), step_label: Some("Paste estimate".to_string()),
        };
        let priced = engine.price_event(raw);
        let title = if task_title.trim().is_empty() { "ChatGPT Estimate".to_string() } else { task_title };
        db::events::upsert_usage_event(&conn, &project_id, "session_branch", &priced, Some(&title)).map_err(|e| e.to_string())?;
        p
    };
    emit_change(&app);
    Ok(preview)
}

#[tauri::command]
fn toggle_mini_widget(app: AppHandle) -> Result<bool, String> {
    let Some(win) = app.get_webview_window("widget") else { return Err("Widget window not found".to_string()); };
    let visible = win.is_visible().unwrap_or(false);
    if visible { win.hide().map_err(|e| e.to_string())?; Ok(false) } else { win.show().map_err(|e| e.to_string())?; let _ = win.set_focus(); Ok(true) }
}

#[tauri::command]
fn set_mini_widget_mode(app: AppHandle, state: State<'_, AppState>, mode: String) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("widget") {
        let size = if mode == "slim" { LogicalSize::new(430.0, 50.0) } else { LogicalSize::new(364.0, 152.0) };
        let _ = win.set_size(size);
    }
    if let Ok(conn) = state.db.lock() {
        if let Ok(mut s) = db::load_settings(&conn) { s.widget_mode = mode; let _ = db::save_settings(&conn, &s); }
    }
    emit_change(&app);
    Ok(())
}

#[tauri::command]
fn focus_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") { let _ = win.show(); let _ = win.unminimize(); let _ = win.set_focus(); }
    Ok(())
}

const APP_ICON_PNG: &[u8] = include_bytes!("../icons/128x128.png");
const TRAY_ICON_PNG: &[u8] = include_bytes!("../icons/32x32.png");

#[cfg(target_os = "windows")]
fn apply_windows_big_and_small_icons(win: &tauri::WebviewWindow) {
    use std::ffi::c_void;
    const WM_GETICON: u32 = 0x007F;
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;

    #[link(name = "user32")]
    extern "system" {
        fn SendMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
        fn CopyIcon(hicon: *mut c_void) -> *mut c_void;
    }

    if let Ok(big_img) = tauri::image::Image::from_bytes(APP_ICON_PNG) {
        let _ = win.set_icon(big_img);
    }
    if let Ok(hwnd) = win.hwnd() {
        unsafe {
            let h = hwnd.0 as *mut c_void;
            let hicon = SendMessageW(h, WM_GETICON, ICON_SMALL, 0) as *mut c_void;
            if !hicon.is_null() {
                let copied = CopyIcon(hicon);
                let target = if !copied.is_null() { copied } else { hicon };
                SendMessageW(h, WM_SETICON, ICON_BIG, target as isize);
            }
        }
    }
    if let Ok(small_img) = tauri::image::Image::from_bytes(TRAY_ICON_PNG) {
        let _ = win.set_icon(small_img);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_windows_big_and_small_icons(win: &tauri::WebviewWindow) {
    if let Ok(icon) = tauri::image::Image::from_bytes(APP_ICON_PNG) {
        let _ = win.set_icon(icon);
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let menu = Menu::with_items(app, &[
        &MenuItem::with_id(app, "open", "Open Tally", true, None::<&str>)?,
        &MenuItem::with_id(app, "widget", "Toggle Live Widget", true, None::<&str>)?,
        &MenuItem::with_id(app, "pause", "Pause / Resume Tracking", true, None::<&str>)?,
        &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
    ])?;
    let mut builder = TrayIconBuilder::new().menu(&menu).tooltip("Tally — Local AI Token Meter");
    if let Some(icon) = tauri::image::Image::from_bytes(TRAY_ICON_PNG).ok().or_else(|| app.default_window_icon().cloned()) {
        builder = builder.icon(icon);
    }
    builder
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => { let _ = focus_main_window(app.clone()); }
            "widget" => { let _ = toggle_mini_widget(app.clone()); }
            "pause" => {
                if let Some(state) = app.try_state::<AppState>() {
                    if let Ok(conn) = state.db.lock() {
                        if let Ok(mut s) = db::load_settings(&conn) { s.global_paused = !s.global_paused; let _ = db::save_settings(&conn, &s); }
                    }
                    emit_change(app);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let _ = focus_main_window(tray.app_handle().clone());
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db_path = db::default_db_path();
    let conn = db::open_db(&db_path).expect("failed to initialize Tally SQLite DB");
    let initial_detected = live_detector::detect_active_processes(&conn);
    let initial_titles = watcher::collect_known_titles(&initial_detected);
    let _ = db::events::sync_session_titles(&conn, &initial_titles);
    let initial_apps = live_detector::detect_running_tool_apps(&initial_detected);
    let db_arc = Arc::new(Mutex::new(conn));
    let live_arc = Arc::new(Mutex::new(initial_detected));
    let apps_arc = Arc::new(Mutex::new(initial_apps));
    let db_path_str = db_path.to_string_lossy().to_string();

    let live_arc_setup = live_arc.clone();
    let apps_arc_setup = apps_arc.clone();
    let db_arc_sync = db_arc.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState { db: db_arc.clone(), live_processes: live_arc, running_apps: apps_arc, db_path: db_path_str })
        .setup(move |app| {
            if let Some(win) = app.get_webview_window("main") {
                apply_windows_big_and_small_icons(&win);
            }
            let _ = setup_tray(app);
            watcher::spawn_background_watcher(app.handle().clone(), db_arc.clone(), live_arc_setup.clone(), apps_arc_setup.clone());

            let app_sync = app.handle().clone();
            std::thread::spawn(move || {
                let should_sync = {
                    let Ok(conn) = db_arc_sync.lock() else { return; };
                    let Ok(s) = db::load_settings(&conn) else { return; };
                    if !s.auto_sync_pricing { return; }
                    let stale = match s.last_pricing_sync_at.as_deref() {
                        None => true,
                        Some(ts) => chrono::DateTime::parse_from_rfc3339(ts).map(|dt| (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_hours() >= 24).unwrap_or(true),
                    };
                    if stale { Some(s.pricing_source_url) } else { None }
                };
                if let Some(url) = should_sync {
                    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
                    let snapshot_id = format!("litellm-{today}");
                    if let Ok(models) = pricing::sync::fetch_and_parse_litellm(&url, &snapshot_id) {
                        let now = chrono::Utc::now().to_rfc3339();
                        let ok = db_arc_sync.lock().map(|conn| pricing::sync::apply_synced_snapshot(&conn, &snapshot_id, &today, &url, &now, models).is_ok()).unwrap_or(false);
                        if ok { let _ = app_sync.emit("tally://state-changed", 1); }
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state, update_settings, list_projects, add_project, toggle_project_status,
            update_project, delete_project, get_adapter_statuses, list_recent_sessions,
            get_live_dashboard, get_detected_processes, dismiss_suggestion, clear_ignored_suggestions,
            sync_pricing_online, trigger_rescan, rename_task, split_task, merge_tasks,
            get_detailed_report, export_report, list_pricing_snapshots, get_model_prices,
            upsert_model_price, delete_model_price, create_pricing_snapshot, import_pricing_json,
            preview_chatgpt_export, import_chatgpt_chats, estimate_chatgpt_paste,
            save_chatgpt_estimate, toggle_mini_widget, set_mini_widget_mode, focus_main_window,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Tally");
}
