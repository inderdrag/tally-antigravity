use std::io::Write;
use rusqlite::Connection;
use serde_json::json;

use crate::adapters::{antigravity, chatgpt, claude_code, codex, opencode};
use crate::db;
use crate::export;
use crate::live_detector;
use crate::models::{ModelPrice, NewProjectRequest, RawUsageEvent};
use crate::pricing::sync;

fn sample_raw(adapter: &str, key: &str, path: &str, model: &str) -> RawUsageEvent {
    RawUsageEvent {
        dedupe_key: key.to_string(), timestamp: "2026-12-30T12:00:00Z".to_string(),
        adapter: adapter.to_string(), project_path: Some(path.to_string()),
        session_id: "sess-1".to_string(), session_title: None, git_branch: Some("feat-auth".to_string()),
        model_raw: model.to_string(), reasoning_effort: Some("high".to_string()),
        accuracy: if adapter == "chatgpt" { "estimated" } else { "exact" }.to_string(),
        input_uncached: 100_000, cached_read: Some(50_000), cached_write: None,
        reasoning_tokens: None, output_tokens: 10_000, reasoning_included_in_output: true,
        total_tokens: 160_000, context_window_used: Some(150_000), step_label: None,
    }
}

#[test]
fn test_pricing_engine_cache_and_long_context_and_no_double_bill() {
    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();
    let priced = engine.price_event(sample_raw("claude_code", "k1", "C:\\proj", "claude-opus-5"));
    assert_eq!(priced.tier_applied, "standard");
    assert!((priced.cost_input_usd - 1.50).abs() < 1e-6);
    assert!((priced.cost_cache_read_usd - 0.075).abs() < 1e-6);
    assert!((priced.cost_output_usd - 0.75).abs() < 1e-6);
    assert!((priced.cache_savings_usd.unwrap() - 0.675).abs() < 1e-6);

    let mut ev_rsn = sample_raw("codex", "k2", "C:\\proj", "gpt-5.2-codex");
    ev_rsn.reasoning_tokens = Some(5_000);
    ev_rsn.reasoning_included_in_output = true;
    assert_eq!(engine.price_event(ev_rsn).cost_reasoning_usd, 0.0);

    let mut ev_oc = sample_raw("opencode", "k3", "C:\\proj", "gpt-5.2-codex");
    ev_oc.reasoning_tokens = Some(10_000);
    ev_oc.reasoning_included_in_output = false;
    assert!((engine.price_event(ev_oc).cost_reasoning_usd - 0.10).abs() < 1e-6);

    let mut ev_lc = sample_raw("claude_code", "k4", "C:\\proj", "claude-opus-5");
    ev_lc.context_window_used = Some(250_000);
    assert_eq!(engine.price_event(ev_lc).tier_applied, "long_context");
    assert_eq!(engine.price_event(sample_raw("antigravity", "k5", "C:\\proj", "gemini-4-neon-high")).model_canonical, "Gemini 4 Neon");
}

#[test]
fn test_strict_whitelist_gate_opt_in() {
    let conn = db::open_memory_db().unwrap();
    assert!(db::projects::match_whitelist(&conn, "claude_code", Some("C:\\Users\\artem\\proj"), "s1").unwrap().is_none());
    let p = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Billing".to_string(), root_path: Some("C:\\Users\\artem\\проекты\\billing-api".to_string()),
        track_mode: "folder".to_string(), session_filter: vec![],
        enabled_adapters: vec!["claude_code".to_string(), "codex".to_string()],
        grouping_mode: "session_branch".to_string(), metadata_only: true, scan_existing: false,
    }).unwrap();
    assert!(db::projects::match_whitelist(&conn, "claude_code", Some("c:/users/artem/проекты/billing-api/src"), "s1").unwrap().is_some());
    assert!(db::projects::match_whitelist(&conn, "claude_code", Some("C:\\Users\\artem\\проекты\\billing-api-2"), "s1").unwrap().is_none());
    assert!(db::projects::match_whitelist(&conn, "opencode", Some("C:\\Users\\artem\\проекты\\billing-api"), "s1").unwrap().is_none());
    db::projects::toggle_project_status(&conn, &p.id).unwrap();
    assert!(db::projects::match_whitelist(&conn, "claude_code", Some("C:\\Users\\artem\\проекты\\billing-api"), "s1").unwrap().is_none());
}

#[test]
fn test_all_four_local_parsers() {
    let cc_line = json!({"type":"assistant","timestamp":"2026-12-30T10:00:00Z","cwd":"C:\\Work\\app","gitBranch":"main","sessionId":"cc-123","effort":"high","message":{"id":"msg_abc","model":"claude-opus-5","usage":{"input_tokens":1200,"cache_read_input_tokens":5000,"cache_creation_input_tokens":300,"output_tokens":400}}}).to_string();
    let cc = claude_code::parse_line(&cc_line, "fb").unwrap();
    assert_eq!(cc.total_tokens, 6900);
    assert_eq!(cc.reasoning_tokens, None);

    let cx_path = std::env::temp_dir().join("tally_test_cx2.jsonl");
    {
        let mut f = std::fs::File::create(&cx_path).unwrap();
        writeln!(f, "{}", json!({"type":"session_meta","payload":{"id":"cx-1","cwd":"C:\\Work\\app","git":{"branch":"dev"}}})).unwrap();
        writeln!(f, "{}", json!({"type":"turn_context","payload":{"model":"gpt-5.2-codex","effort":"medium"}})).unwrap();
        let tc = json!({"timestamp":"2026-12-30T11:00:00Z","type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":1000},"last_token_usage":{"input_tokens":900,"cached_input_tokens":700,"output_tokens":100,"reasoning_output_tokens":40,"total_tokens":1000},"last_usage_includes_reasoning":true}}});
        writeln!(f, "{tc}").unwrap(); writeln!(f, "{tc}").unwrap();
    }
    let cx = codex::parse_file(&cx_path); let _ = std::fs::remove_file(&cx_path);
    assert_eq!(cx.len(), 1); assert_eq!(cx[0].input_uncached, 200); assert_eq!(cx[0].cached_read, Some(700));

    let oc_path = std::env::temp_dir().join("tally_test_oc2.db"); let _ = std::fs::remove_file(&oc_path);
    {
        let oc = Connection::open(&oc_path).unwrap();
        oc.execute_batch("CREATE TABLE session_v2 (id TEXT PRIMARY KEY, directory TEXT, time_updated INTEGER); CREATE TABLE session_message (id TEXT PRIMARY KEY, session_id TEXT, time_created INTEGER, time_updated INTEGER, data TEXT);").unwrap();
        oc.execute("INSERT INTO session_v2 VALUES ('s1', 'C:\\Work\\app', 1798639377000)", []).unwrap();
        let data = json!({"model":{"modelID":"claude-sonnet-5-5"},"cost":0,"tokens":{"input":1000,"output":250,"reasoning":150,"cache":{"read":8000,"write":200}}}).to_string();
        oc.execute("INSERT INTO session_message VALUES ('m1','s1',1798639370000,1798639377000,?1)", [data]).unwrap();
    }
    let (oc, cur) = opencode::parse_db_rows(&oc_path, 0); let _ = std::fs::remove_file(&oc_path);
    assert_eq!(oc.len(), 1); assert_eq!(cur, 1798639377000); assert_eq!(oc[0].total_tokens, 9600);

    let ag_path = std::env::temp_dir().join("tally_test_ag2.jsonl");
    {
        let mut f = std::fs::File::create(&ag_path).unwrap();
        writeln!(f, "{}", json!({"step_index":0,"type":"USER_INPUT","text":"working on C:\\Work\\app"})).unwrap();
        writeln!(f, "{}", json!({"step_index":1,"type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-30T12:00:00Z","model":"gemini-helium-xhigh","input_tokens":5000,"cache_read_tokens":2000,"output_tokens":450})).unwrap();
    }
    let ag = antigravity::parse_transcript("conv-1", &ag_path, &[("p1".into(), "C:\\Work\\app".into())]); let _ = std::fs::remove_file(&ag_path);
    assert_eq!(ag.len(), 1); assert_eq!(ag[0].reasoning_effort.as_deref(), Some("xhigh"));
}

#[test]
fn test_chatgpt_ram_estimation_and_report_totals_order() {
    let sample_export = json!([{"id":"chat-1","title":"Arch","create_time":1798630000,"update_time":1798631000,"current_node":"n2","mapping":{"n1":{"id":"n1","parent":null,"message":{"author":{"role":"user"},"create_time":1798630000,"content":{"parts":["SUPER_SECRET_PROMPT_12345"]}}},"n2":{"id":"n2","parent":"n1","message":{"author":{"role":"assistant"},"create_time":1798630010,"metadata":{"model_slug":"gpt-5"},"content":{"parts":["Reply."]}}}}}]);
    let parsed = chatgpt::parse_conversations_in_ram(&sample_export);
    assert_eq!(parsed.len(), 1);
    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();
    let p = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Tally".to_string(), root_path: Some("C:\\Tally".to_string()), track_mode: "folder".to_string(),
        session_filter: vec![], enabled_adapters: vec!["claude_code".to_string(), "chatgpt".to_string()],
        grouping_mode: "session_branch".to_string(), metadata_only: true, scan_existing: false,
    }).unwrap();
    db::events::upsert_usage_event(&conn, &p.id, "session_branch", &engine.price_event(sample_raw("claude_code", "ex-1", "C:\\Tally", "claude-opus-5")), None).unwrap();
    db::events::upsert_usage_event(&conn, &p.id, "session_branch", &engine.price_event(chatgpt::turn_to_raw(parsed[0].1[0].clone())), Some("Q&A")).unwrap();
    let report = db::reports::build_detailed_report(&conn, Some(&p.id), "all", "all").unwrap();
    let md_ru = export::to_markdown(&report, "ru");
    let md_en = export::to_markdown(&report, "en");
    assert!(!md_ru.contains("SUPER_SECRET_PROMPT_12345"));
    assert!(md_ru.find("1. ИТОГО по токенам").unwrap() < md_ru.find("2. ИТОГО по ценам API").unwrap());
    assert!(md_en.find("1. TOTAL TOKENS").unwrap() < md_en.find("2. TOTAL API EQUIVALENT").unwrap());
}

#[test]
fn test_litellm_pricing_sync_parser_and_custom_preservation() {
    let sample = json!({
        "sample_spec": { "input_cost_per_token": 0.0 },
        "claude-sonnet-4-6": { "litellm_provider": "anthropic", "mode": "chat", "input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5, "cache_read_input_token_cost": 3e-7, "cache_creation_input_token_cost": 3.75e-6 },
        "openrouter/anthropic/claude-sonnet-4-6": { "litellm_provider": "openrouter", "mode": "chat", "input_cost_per_token": 9.9e-5, "output_cost_per_token": 9.9e-5 },
        "gemini/gemini-2.5-pro": { "litellm_provider": "gemini", "mode": "chat", "input_cost_per_token": 1.25e-6, "input_cost_per_token_above_200k_tokens": 2.5e-6, "output_cost_per_token": 1e-5, "cache_read_input_token_cost": 1.25e-7 },
        "deepseek/deepseek-chat": { "litellm_provider": "deepseek", "mode": "chat", "input_cost_per_token": 2.8e-7, "input_cost_per_token_cache_hit": 2.8e-8, "output_cost_per_token": 4.2e-7 },
        "dall-e-3": { "litellm_provider": "openai", "mode": "image_generation", "input_cost_per_token": 1e-6 }
    }).to_string();
    let parsed = sync::parse_litellm_json(&sample, "litellm-2026-12-30").unwrap();
    assert_eq!(parsed.len(), 3);
    assert!((parsed.iter().find(|m| m.model_key == "claude-sonnet-4-6").unwrap().input_per_1m - 3.0).abs() < 1e-5);
    assert_eq!(parsed.iter().find(|m| m.model_key == "gemini-2.5-pro").unwrap().long_context_threshold, Some(200_000));
    assert!((parsed.iter().find(|m| m.model_key == "deepseek-chat").unwrap().cache_read_per_1m.unwrap() - 0.028).abs() < 1e-5);

    let conn = db::open_memory_db().unwrap();
    db::pricing::upsert_model_price(&conn, ModelPrice {
        id: String::new(), snapshot_id: "default-2026-12-30".to_string(), model_key: "my-custom".to_string(),
        display_name: "My Custom".to_string(), provider: "Custom".to_string(), match_prefixes: vec!["my-custom".to_string()],
        input_per_1m: 7.77, cache_read_per_1m: None, cache_write_per_1m: None, reasoning_per_1m: None, output_per_1m: 9.99,
        long_context_threshold: None, long_input_per_1m: None, long_cache_read_per_1m: None, long_cache_write_per_1m: None,
        long_reasoning_per_1m: None, long_output_per_1m: None, is_custom: true,
    }).unwrap();
    sync::apply_synced_snapshot(&conn, "litellm-2026-12-30", "2026-12-30", sync::DEFAULT_LITELLM_PRICING_URL, "2026-12-30T17:00:00Z", parsed).unwrap();
    let engine = db::pricing::load_engine(&conn, "litellm-2026-12-30").unwrap();
    assert_eq!(engine.match_model("my-custom").unwrap().input_per_1m, 7.77);
    assert_eq!(engine.match_model("anthropic/claude-sonnet-4.6-20260514").unwrap().model_key, "claude-sonnet-4-6");
}

#[test]
fn test_live_detector_fixture_files() {
    let now = chrono::Utc::now().timestamp();
    let cc_path = std::env::temp_dir().join("tally_live_cc2.jsonl");
    {
        let mut f = std::fs::File::create(&cc_path).unwrap();
        writeln!(f, "{}", json!({"type":"assistant","sessionId":"cc-live","cwd":"C:\\Proj\\demo","effort":"high","message":{"model":"claude-sonnet-5-5","usage":{"input_tokens":100,"output_tokens":50}}})).unwrap();
        writeln!(f, "{}", json!({"type":"user","sessionId":"cc-live","cwd":"C:\\Proj\\demo"})).unwrap();
    }
    let cc = live_detector::detect_claude_code_in_file(&cc_path, now).unwrap(); let _ = std::fs::remove_file(&cc_path);
    assert!(cc.5);

    let cx_path = std::env::temp_dir().join("tally_live_cx2.jsonl");
    {
        let mut f = std::fs::File::create(&cx_path).unwrap();
        writeln!(f, "{}", json!({"type":"session_meta","payload":{"id":"cx-live","cwd":"C:\\Proj\\demo","git":{"branch":"main"}}})).unwrap();
        writeln!(f, "{}", json!({"type":"turn_context","payload":{"model":"gpt-5.2-codex","effort":"high"}})).unwrap();
        writeln!(f, "{}", json!({"type":"event_msg","payload":{"type":"task_started"}})).unwrap();
    }
    let cx = live_detector::detect_codex_in_file(&cx_path, now, &std::collections::HashMap::new()).unwrap(); let _ = std::fs::remove_file(&cx_path);
    assert!(cx.5);

    let ag_path = std::env::temp_dir().join("tally_live_ag2.jsonl");
    {
        let mut f = std::fs::File::create(&ag_path).unwrap();
        writeln!(f, "{}", json!({"step_index":1,"type":"PLANNER_RESPONSE","status":"DONE","model":"gemini-helium-xhigh"})).unwrap();
        writeln!(f, "{}", json!({"step_index":2,"type":"GENERIC","status":"RUNNING"})).unwrap();
    }
    let ag = live_detector::detect_antigravity_in_file("conv-live", &ag_path, now, &[], &std::collections::HashMap::new()).unwrap(); let _ = std::fs::remove_file(&ag_path);
    assert!(ag.5); assert_eq!(ag.4.as_deref(), Some("xhigh"));
}

#[test]
fn test_tasklist_csv_and_aliases_and_ignored_suggestions() {
    let csv = concat!(
        "\"Antigravity.exe\",\"1234\",\"Console\",\"1\",\"210 000 K\"\n",
        "\"claude.exe\",\"2345\",\"Console\",\"1\",\"150 000 K\"\n",
        "\"opencode-cli.exe\",\"3456\",\"Console\",\"1\",\"90 000 K\"\n",
        "\"codex.exe\",\"4567\",\"Console\",\"1\",\"80 000 K\"\n",
        "\"ChatGPT.exe\",\"5678\",\"Console\",\"1\",\"320 000 K\"\n",
        "\"explorer.exe\",\"999\",\"Console\",\"1\",\"50 000 K\"\n"
    );
    let exes = live_detector::parse_tasklist_csv(csv);
    let apps = live_detector::build_running_apps_from_exes(&exes, &[]);
    assert_eq!(apps.len(), 5);
    assert!(apps.iter().all(|a| a.is_running));

    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();
    assert_eq!(engine.match_model("gemini-helium-xhigh").expect("gemini-helium-xhigh should match").display_name, "Gemini 4 Helium");

    let mut settings = db::load_settings(&conn).unwrap();
    settings.ignored_suggestions = vec!["folder:c:/temp/skip-me".to_string()];
    db::save_settings(&conn, &settings).unwrap();
    assert_eq!(db::load_settings(&conn).unwrap().ignored_suggestions, vec!["folder:c:/temp/skip-me".to_string()]);
}

#[test]
fn test_chat_title_parsers_and_uri_decode() {
    let pb_cyrillic = "title:\"Игра О Выращивании Чая\"  pinned:true";
    assert_eq!(antigravity::parse_pbtxt_title(pb_cyrillic).as_deref(), Some("Игра О Выращивании Чая"));
    let pb_escaped = "last_view:1 title:\"Fix \\\"quotes\\\" & \\320\\242\\320\\265\\321\\201\\321\\202\"";
    assert_eq!(antigravity::parse_pbtxt_title(pb_escaped).as_deref(), Some("Fix \"quotes\" & Тест"));
    assert_eq!(antigravity::decode_file_uri("file:///c%3A/Users/artem/OneDrive/Desktop/My%20App").as_deref(), Some("C:/Users/artem/OneDrive/Desktop/My App"));

    let cc_path = std::env::temp_dir().join("tally_title_cc.jsonl");
    {
        let mut f = std::fs::File::create(&cc_path).unwrap();
        writeln!(f, "{}", json!({"type":"summary","summary":"Fallback summary","sessionId":"cc-t1"})).unwrap();
        writeln!(f, "{}", json!({"type":"custom-title","customTitle":"Renamed Chat Title","sessionId":"cc-t1"})).unwrap();
        writeln!(f, "{}", json!({"type":"assistant","timestamp":"2026-12-30T10:00:00Z","cwd":"C:\\Work\\app","sessionId":"cc-t1","message":{"id":"msg_t1","model":"claude-opus-5","usage":{"input_tokens":100,"output_tokens":50}}})).unwrap();
    }
    let cc_events = claude_code::parse_file(&cc_path);
    let _ = std::fs::remove_file(&cc_path);
    assert_eq!(cc_events.len(), 1);
    assert_eq!(cc_events[0].session_title.as_deref(), Some("Renamed Chat Title"));

    let oc_path = std::env::temp_dir().join("tally_title_oc.db");
    let _ = std::fs::remove_file(&oc_path);
    {
        let oc = Connection::open(&oc_path).unwrap();
        oc.execute_batch("CREATE TABLE session_v2 (id TEXT PRIMARY KEY, directory TEXT, title TEXT, time_updated INTEGER); CREATE TABLE session_message (id TEXT PRIMARY KEY, session_id TEXT, time_created INTEGER, time_updated INTEGER, data TEXT);").unwrap();
        oc.execute("INSERT INTO session_v2 VALUES ('s-t1', 'C:\\Work\\app', 'OpenCode Chat Title', 1798639377000)", []).unwrap();
        let data = json!({"model":{"modelID":"claude-sonnet-5-5"},"tokens":{"input":100,"output":50}}).to_string();
        oc.execute("INSERT INTO session_message VALUES ('m-t1','s-t1',1798639370000,1798639377000,?1)", [data]).unwrap();
    }
    let (oc_events, _) = opencode::parse_db_rows(&oc_path, 0);
    let _ = std::fs::remove_file(&oc_path);
    assert_eq!(oc_events.len(), 1);
    assert_eq!(oc_events[0].session_title.as_deref(), Some("OpenCode Chat Title"));
}

#[test]
fn test_sync_session_titles_and_single_session_dedup() {
    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();
    let sid = "36d1e6b7-f6f9-4a64-b07c-c042a4d4f107";

    let p1 = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Antigravity #36d1e6".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec![sid.to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();

    // Dedup check: adding the same single_session again returns existing id & upgrades placeholder name
    let p1_dup = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Custom Override".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec![sid.to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();
    assert_eq!(p1.id, p1_dup.id);
    assert_eq!(p1_dup.name, "Custom Override");

    // Reset p1 name back to placeholder and create another project with custom name to test sync_session_titles
    conn.execute("UPDATE projects SET name = 'Antigravity #36d1e6' WHERE id = ?1", [&p1.id]).unwrap();
    let p_custom = db::projects::add_project(&conn, &NewProjectRequest {
        name: "My Kept Name".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec!["other-sess-123".to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();

    let mut ev1 = sample_raw("antigravity", "t-k1", "", "gemini-4-neon-high");
    ev1.session_id = sid.to_string();
    ev1.git_branch = None;
    db::events::upsert_usage_event(&conn, &p1.id, "session_branch", &engine.price_event(ev1), None).unwrap();

    let mut ev2 = sample_raw("antigravity", "t-k2", "", "gemini-4-neon-high");
    ev2.session_id = "other-sess-123".to_string();
    ev2.git_branch = None;
    db::events::upsert_usage_event(&conn, &p_custom.id, "session_branch", &engine.price_event(ev2), Some("User Renamed Task")).unwrap();

    let mut titles = std::collections::HashMap::new();
    titles.insert(sid.to_string(), "Игра О Выращивании Чая".to_string());
    titles.insert("other-sess-123".to_string(), "Should Not Override".to_string());
    let updated = db::events::sync_session_titles(&conn, &titles).unwrap();
    assert_eq!(updated, 2);

    let p1_name: String = conn.query_row("SELECT name FROM projects WHERE id = ?1", [&p1.id], |r| r.get(0)).unwrap();
    let p2_name: String = conn.query_row("SELECT name FROM projects WHERE id = ?1", [&p_custom.id], |r| r.get(0)).unwrap();
    let t1_title: String = conn.query_row("SELECT title FROM tasks WHERE project_id = ?1 LIMIT 1", [&p1.id], |r| r.get(0)).unwrap();
    let t2_title: String = conn.query_row("SELECT title FROM tasks WHERE project_id = ?1 LIMIT 1", [&p_custom.id], |r| r.get(0)).unwrap();
    assert_eq!(p1_name, "Игра О Выращивании Чая");
    assert_eq!(t1_title, "Игра О Выращивании Чая");
    assert_eq!(p2_name, "My Kept Name");
    assert_eq!(t2_title, "User Renamed Task");
}

#[test]
fn test_match_any_project_paused_and_project_sorting() {
    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();

    // Create empty project first (newer created_at simulated below)
    let p_with_events = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Has Events".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec!["sess-active-1".to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();
    let mut ev = sample_raw("antigravity", "sort-k1", "", "gemini-4-neon-high");
    ev.session_id = "sess-active-1".to_string();
    ev.git_branch = None;
    db::events::upsert_usage_event(&conn, &p_with_events.id, "session_branch", &engine.price_event(ev), None).unwrap();

    // Create a newer empty project
    let p_empty = db::projects::add_project(&conn, &NewProjectRequest {
        name: "Empty Newer".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec!["sess-empty-1".to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();

    // list_projects must put non-empty projects ahead of empty ones
    let listed = db::projects::list_projects(&conn).unwrap();
    assert_eq!(listed[0].id, p_with_events.id);
    assert_eq!(listed[1].id, p_empty.id);

    // Pause p_with_events: match_whitelist MUST reject it, match_any_project MUST still find it with status="paused"
    db::projects::toggle_project_status(&conn, &p_with_events.id).unwrap();
    assert!(db::projects::match_whitelist(&conn, "antigravity", None, "sess-active-1").unwrap().is_none());
    let matched = db::projects::match_any_project(&conn, "antigravity", None, "sess-active-1").unwrap().unwrap();
    assert_eq!(matched.0, p_with_events.id);
    assert_eq!(matched.1, "Has Events");
    assert_eq!(matched.2, "paused");
}

#[test]
fn test_delete_project_cascades_tasks_and_events() {
    let conn = db::open_memory_db().unwrap();
    let engine = db::pricing::load_engine(&conn, "default-2026-12-30").unwrap();
    let p = db::projects::add_project(&conn, &NewProjectRequest {
        name: "To Delete".to_string(), root_path: None,
        track_mode: "single_session".to_string(), session_filter: vec!["sess-del-1".to_string()],
        enabled_adapters: vec!["antigravity".to_string()], grouping_mode: "session_branch".to_string(),
        metadata_only: true, scan_existing: false,
    }).unwrap();
    let mut ev = sample_raw("antigravity", "del-k1", "", "gemini-4-neon-high");
    ev.session_id = "sess-del-1".to_string();
    ev.git_branch = None;
    db::events::upsert_usage_event(&conn, &p.id, "session_branch", &engine.price_event(ev), None).unwrap();

    let count = |table: &str| -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap()
    };
    assert_eq!(count("projects"), 1);
    assert_eq!(count("tasks"), 1);
    assert_eq!(count("usage_events"), 1);

    db::projects::delete_project(&conn, &p.id).unwrap();
    assert_eq!(count("projects"), 0);
    assert_eq!(count("tasks"), 0);
    assert_eq!(count("usage_events"), 0);
}

#[test]
#[ignore]
fn smoke_test_live_litellm_and_local_detector() {
    let conn = db::open_memory_db().unwrap();
    let res = sync::sync_online_pricing(&conn, sync::DEFAULT_LITELLM_PRICING_URL).unwrap();
    println!("LIVE LITELLM SYNC OK: snapshot={} models_loaded={} effective={}", res.snapshot_id, res.models_loaded, res.effective_from);
    assert!(res.models_loaded > 100);

    let detected = live_detector::detect_active_processes(&conn);
    let running = live_detector::detect_running_tool_apps(&detected);
    println!("LIVE RUNNING APPS:");
    for app in &running {
        println!("  - {} | running={} | exes={:?} | active_sessions={}", app.label, app.is_running, app.process_names, app.active_session_count);
    }
    println!("LIVE DETECTOR FOUND {} active processes:", detected.len());
    for p in &detected {
        println!("  - {} | model={} (raw={}) | effort={:?} | gen={} | age={}s | title={:?} | label={} | key={}", p.adapter, p.model_canonical, p.model_raw, p.reasoning_effort, p.is_generating, p.seconds_ago, p.session_title, p.project_label, p.suggestion_key);
    }
    assert_eq!(db::projects::list_projects(&conn).unwrap().len(), 0);
}
