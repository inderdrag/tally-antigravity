use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::{Local, Utc};
use rusqlite::{params, Connection};
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::db;
use crate::models::{ModelPrice, PricingSyncResult};

pub const DEFAULT_LITELLM_PRICING_URL: &str =
    "https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json";

const ALLOWED_MODES: &[&str] = &["chat", "responses", "completion"];

fn provider_priority(provider: &str) -> Option<(u8, &'static str)> {
    match provider {
        "anthropic" => Some((100, "Anthropic")),
        "openai" => Some((100, "OpenAI")),
        "gemini" => Some((100, "Google")),
        "deepseek" => Some((100, "DeepSeek")),
        "xai" => Some((100, "xAI")),
        "mistral" => Some((100, "Mistral")),
        "cohere" => Some((90, "Cohere")),
        "perplexity" => Some((90, "Perplexity")),
        "groq" => Some((85, "Groq")),
        "moonshot" => Some((85, "Moonshot")),
        "dashscope" | "qwen" => Some((85, "Qwen")),
        "zai" => Some((85, "Z.ai")),
        "meta_llama" => Some((80, "Meta")),
        "vertex_ai-language-models" => Some((60, "Google")),
        "openrouter" => Some((40, "Other")),
        _ => None,
    }
}

fn strip_known_provider_prefix(key: &str) -> String {
    let mut s = key.trim().to_lowercase();
    for pref in [
        "openrouter/anthropic/",
        "openrouter/openai/",
        "openrouter/google/",
        "openrouter/deepseek/",
        "openrouter/x-ai/",
        "openrouter/mistralai/",
        "openrouter/",
        "anthropic/",
        "openai/",
        "google/",
        "gemini/",
        "deepseek/",
        "xai/",
        "x-ai/",
        "mistral/",
        "mistralai/",
        "vertex_ai/",
        "cohere/",
        "perplexity/",
        "groq/",
        "dashscope/",
        "moonshot/",
        "zai/",
        "qwen/",
    ] {
        if let Some(rest) = s.strip_prefix(pref) {
            s = rest.to_string();
            break;
        }
    }
    s
}

fn round6(v: f64) -> f64 {
    (v * 1_000_000.0).round() / 1_000_000.0
}

fn finite_non_neg(v: Option<&Value>) -> Option<f64> {
    let n = v?.as_f64()?;
    if n.is_finite() && n >= 0.0 {
        Some(n)
    } else {
        None
    }
}

fn per_token_to_per_1m(v: Option<&Value>) -> Option<f64> {
    finite_non_neg(v).map(|x| round6(x * 1_000_000.0))
}

fn pretty_display_name(key: &str) -> String {
    key.split(['-', '/'])
        .filter(|p| !p.is_empty())
        .map(|part| match part {
            "gpt" => "GPT".to_string(),
            "ai" => "AI".to_string(),
            "vl" => "VL".to_string(),
            "r1" => "R1".to_string(),
            "v3" => "V3".to_string(),
            other => {
                let mut chars = other.chars();
                match chars.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse_litellm_json(json_str: &str, snapshot_id: &str) -> Result<Vec<ModelPrice>, String> {
    let root: Map<String, Value> =
        serde_json::from_str(json_str).map_err(|e| format!("Invalid LiteLLM JSON: {e}"))?;

    let mut deduped: HashMap<String, (u8, ModelPrice)> = HashMap::new();

    for (raw_key, val) in root {
        if raw_key == "sample_spec" {
            continue;
        }
        let Some(obj) = val.as_object() else {
            continue;
        };
        if let Some(mode) = obj.get("mode").and_then(|m| m.as_str()) {
            if !ALLOWED_MODES.contains(&mode) {
                continue;
            }
        }
        let provider_raw = obj
            .get("litellm_provider")
            .and_then(|p| p.as_str())
            .unwrap_or("");
        let Some((prio, provider_label)) = provider_priority(provider_raw) else {
            continue;
        };
        let input_1m = per_token_to_per_1m(obj.get("input_cost_per_token"));
        let output_1m = per_token_to_per_1m(obj.get("output_cost_per_token"));
        if input_1m.is_none() && output_1m.is_none() {
            continue;
        }
        let bare_key = strip_known_provider_prefix(&raw_key);
        if bare_key.is_empty() || bare_key.contains(':') {
            continue;
        }
        if bare_key.contains("realtime") || bare_key.contains("audio-preview") || bare_key.contains("tts") {
            continue;
        }

        let cache_read_1m = per_token_to_per_1m(
            obj.get("cache_read_input_token_cost")
                .or_else(|| obj.get("input_cost_per_token_cache_hit")),
        );
        let cache_write_1m = per_token_to_per_1m(obj.get("cache_creation_input_token_cost"));
        let reasoning_1m = per_token_to_per_1m(obj.get("output_cost_per_reasoning_token"));

        let long_in = per_token_to_per_1m(obj.get("input_cost_per_token_above_200k_tokens"));
        let long_out = per_token_to_per_1m(obj.get("output_cost_per_token_above_200k_tokens"));
        let long_cr = per_token_to_per_1m(obj.get("cache_read_input_token_cost_above_200k_tokens"));
        let long_cw =
            per_token_to_per_1m(obj.get("cache_creation_input_token_cost_above_200k_tokens"));
        let long_rsn =
            per_token_to_per_1m(obj.get("output_cost_per_reasoning_token_above_200k_tokens"));
        let has_long = long_in.is_some() || long_out.is_some() || long_cr.is_some() || long_cw.is_some();

        let mut prefixes = vec![bare_key.clone()];
        let raw_lower = raw_key.trim().to_lowercase();
        if raw_lower != bare_key {
            prefixes.push(raw_lower);
        }
        if bare_key.contains('.') {
            prefixes.push(bare_key.replace('.', "-"));
        }

        let entry = ModelPrice {
            id: Uuid::new_v4().to_string(),
            snapshot_id: snapshot_id.to_string(),
            model_key: bare_key.clone(),
            display_name: pretty_display_name(&bare_key),
            provider: provider_label.to_string(),
            match_prefixes: prefixes,
            input_per_1m: input_1m.unwrap_or(0.0),
            cache_read_per_1m: cache_read_1m,
            cache_write_per_1m: cache_write_1m,
            reasoning_per_1m: reasoning_1m,
            output_per_1m: output_1m.unwrap_or(0.0),
            long_context_threshold: if has_long { Some(200_000) } else { None },
            long_input_per_1m: long_in,
            long_cache_read_per_1m: long_cr,
            long_cache_write_per_1m: long_cw,
            long_reasoning_per_1m: long_rsn,
            long_output_per_1m: long_out,
            is_custom: false,
        };

        let replace = match deduped.get(&bare_key) {
            None => true,
            Some((existing_prio, existing)) => {
                prio > *existing_prio
                    || (prio == *existing_prio && entry.cache_read_per_1m.is_some() && existing.cache_read_per_1m.is_none())
            }
        };
        if replace {
            deduped.insert(bare_key, (prio, entry));
        }
    }

    if deduped.is_empty() {
        return Err("No compatible LLM pricing entries found in catalog".to_string());
    }

    let mut models: Vec<ModelPrice> = deduped.into_values().map(|(_, m)| m).collect();
    models.sort_by(|a, b| a.provider.cmp(&b.provider).then(a.display_name.cmp(&b.display_name)));
    Ok(models)
}

pub fn fetch_and_parse_litellm(url: &str, snapshot_id: &str) -> Result<Vec<ModelPrice>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(25))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "Tally/0.1 (local token meter)")
        .call()
        .map_err(|e| format!("Failed to fetch pricing catalog: {e}"))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Failed to read pricing catalog body: {e}"))?;
    parse_litellm_json(&body, snapshot_id)
}

pub fn sync_online_pricing(conn: &Connection, url: &str) -> Result<PricingSyncResult, String> {
    let today = Local::now().format("%Y-%m-%d").to_string();
    let snapshot_id = format!("litellm-{today}");
    let target_url = if url.trim().is_empty() {
        DEFAULT_LITELLM_PRICING_URL
    } else {
        url.trim()
    };

    let online_models = fetch_and_parse_litellm(target_url, &snapshot_id)?;
    let now = Utc::now().to_rfc3339();
    apply_synced_snapshot(conn, &snapshot_id, &today, target_url, &now, online_models)
}

pub fn apply_synced_snapshot(
    conn: &Connection,
    snapshot_id: &str,
    effective_from: &str,
    source_url: &str,
    synced_at: &str,
    mut models: Vec<ModelPrice>,
) -> Result<PricingSyncResult, String> {
    let prev_settings = db::load_settings(conn).map_err(|e| e.to_string())?;
    let prev_custom: Vec<ModelPrice> =
        db::pricing::get_model_prices(conn, &prev_settings.active_pricing_snapshot_id)
            .unwrap_or_default()
            .into_iter()
            .filter(|m| m.is_custom)
            .collect();

    let mut seen_keys: HashSet<String> = models.iter().map(|m| m.model_key.to_lowercase()).collect();
    for mut def_m in db::pricing::embedded_default_models(snapshot_id) {
        if seen_keys.insert(def_m.model_key.to_lowercase()) {
            def_m.snapshot_id = snapshot_id.to_string();
            models.push(def_m);
        }
    }

    let custom_keys: HashSet<String> = prev_custom.iter().map(|m| m.model_key.to_lowercase()).collect();
    if !custom_keys.is_empty() {
        models.retain(|m| !custom_keys.contains(&m.model_key.to_lowercase()));
        for mut c in prev_custom {
            c.id = Uuid::new_v4().to_string();
            c.snapshot_id = snapshot_id.to_string();
            c.is_custom = true;
            models.push(c);
        }
    }

    let snap_name = format!("LiteLLM Online ({effective_from})");
    let source_note = format!("Auto-synced from {source_url} at {synced_at}");

    conn.execute_batch("BEGIN IMMEDIATE;").map_err(|e| e.to_string())?;
    let res: Result<(), String> = (|| {
        conn.execute(
            "INSERT INTO pricing_snapshots (id, name, effective_from, source_note, is_default, created_at)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                source_note = excluded.source_note",
            params![snapshot_id, snap_name, effective_from, source_note, synced_at],
        )
        .map_err(|e| e.to_string())?;

        conn.execute("DELETE FROM model_prices WHERE snapshot_id = ?1", params![snapshot_id])
            .map_err(|e| e.to_string())?;

        {
            let mut stmt = conn
                .prepare(
                    "INSERT INTO model_prices (
                        id, snapshot_id, model_key, display_name, provider, match_prefixes,
                        input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
                        long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
                        long_reasoning_per_1m, long_output_per_1m, is_custom
                     ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
                )
                .map_err(|e| e.to_string())?;

            for m in &models {
                let prefixes_json =
                    serde_json::to_string(&m.match_prefixes).unwrap_or_else(|_| "[]".to_string());
                stmt.execute(params![
                    m.id,
                    snapshot_id,
                    m.model_key,
                    m.display_name,
                    m.provider,
                    prefixes_json,
                    m.input_per_1m,
                    m.cache_read_per_1m,
                    m.cache_write_per_1m,
                    m.reasoning_per_1m,
                    m.output_per_1m,
                    m.long_context_threshold,
                    m.long_input_per_1m,
                    m.long_cache_read_per_1m,
                    m.long_cache_write_per_1m,
                    m.long_reasoning_per_1m,
                    m.long_output_per_1m,
                    if m.is_custom { 1 } else { 0 }
                ])
                .map_err(|e| e.to_string())?;
            }
        }

        let mut next_settings = prev_settings;
        next_settings.active_pricing_snapshot_id = snapshot_id.to_string();
        next_settings.last_pricing_sync_at = Some(synced_at.to_string());
        next_settings.pricing_source_url = source_url.to_string();
        db::save_settings(conn, &next_settings).map_err(|e| e.to_string())?;
        Ok(())
    })();

    if let Err(err) = res {
        let _ = conn.execute_batch("ROLLBACK;");
        return Err(err);
    }
    conn.execute_batch("COMMIT;").map_err(|e| e.to_string())?;

    Ok(PricingSyncResult {
        snapshot_id: snapshot_id.to_string(),
        effective_from: effective_from.to_string(),
        models_loaded: models.len(),
        source_url: source_url.to_string(),
        synced_at: synced_at.to_string(),
    })
}
