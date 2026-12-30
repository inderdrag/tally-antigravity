use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use chrono::{DateTime, Utc};
use serde_json::Value;
use tiktoken_rs::{cl100k_base, o200k_base};

use crate::models::{ChatGptChatPreview, ChatGptPastePreview, RawUsageEvent};
use crate::pricing::engine::PricingEngine;

fn count_tokens_ram(text: &str, model_raw: &str) -> (i64, String) {
    let lower = model_raw.to_lowercase();
    let use_o200k = lower.contains("gpt-5") || lower.contains("gpt-4o") || lower.starts_with("o1") || lower.starts_with("o3") || lower.starts_with("o4");
    if use_o200k {
        if let Ok(bpe) = o200k_base() {
            return (bpe.encode_with_special_tokens(text).len() as i64, "o200k_base".to_string());
        }
    }
    if let Ok(bpe) = cl100k_base() {
        return (bpe.encode_with_special_tokens(text).len() as i64, "cl100k_base".to_string());
    }
    (((text.chars().count() as f64) / 3.8).ceil() as i64, "char_approx".to_string())
}

pub fn load_conversations_json(path: &Path) -> Result<Value, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if ext == "zip" {
        let file = File::open(path).map_err(|e| format!("Cannot open ZIP: {e}"))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid ZIP: {e}"))?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| format!("ZIP entry error: {e}"))?;
            if entry.name().ends_with("conversations.json") {
                let mut buf = String::new();
                entry.read_to_string(&mut buf).map_err(|e| format!("Read error: {e}"))?;
                return serde_json::from_str(&buf).map_err(|e| format!("Invalid conversations.json: {e}"));
            }
        }
        Err("No conversations.json found inside ZIP".to_string())
    } else {
        let buf = fs::read_to_string(path).map_err(|e| format!("Read error: {e}"))?;
        serde_json::from_str(&buf).map_err(|e| format!("Invalid JSON: {e}"))
    }
}

#[derive(Debug, Clone)]
pub struct ParsedChatGptTurn {
    pub chat_id: String,
    pub chat_title: String,
    pub node_id: String,
    pub timestamp: String,
    pub model_raw: String,
    pub estimated_input: i64,
    pub estimated_output: i64,
}

pub fn parse_conversations_in_ram(root: &Value) -> Vec<(ChatGptChatPreview, Vec<ParsedChatGptTurn>)> {
    let Some(arr) = root.as_array() else { return Vec::new(); };
    let mut results = Vec::new();
    for conv in arr {
        let chat_id = conv.get("id").or_else(|| conv.get("conversation_id")).and_then(|x| x.as_str()).unwrap_or("unknown").to_string();
        let title = conv.get("title").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).unwrap_or("ChatGPT Conversation").to_string();
        let updated_ts = conv.get("update_time").or_else(|| conv.get("create_time")).and_then(|x| x.as_f64()).map(|sec| DateTime::<Utc>::from_timestamp(sec as i64, 0).unwrap_or_else(Utc::now).to_rfc3339()).unwrap_or_else(|| Utc::now().to_rfc3339());
        let Some(mapping) = conv.get("mapping").and_then(|m| m.as_object()) else { continue; };

        let mut chain: Vec<&Value> = Vec::new();
        let mut cursor = conv.get("current_node").and_then(|x| x.as_str());
        let mut guard = 0usize;
        let mut visited: HashMap<&str, bool> = HashMap::new();
        while let Some(cid) = cursor {
            if visited.contains_key(cid) || guard > 5000 { break; }
            visited.insert(cid, true);
            guard += 1;
            let Some(node) = mapping.get(cid) else { break; };
            chain.push(node);
            cursor = node.get("parent").and_then(|x| x.as_str());
        }
        chain.reverse();

        let (mut cum_ctx, mut total_in, mut total_out) = (0i64, 0i64, 0i64);
        let mut turns: Vec<ParsedChatGptTurn> = Vec::new();
        let mut last_model = "gpt-5".to_string();
        for node in chain {
            let Some(msg) = node.get("message").filter(|m| !m.is_null()) else { continue; };
            let role = msg.get("author").and_then(|a| a.get("role")).and_then(|x| x.as_str()).unwrap_or("");
            if role != "user" && role != "assistant" && role != "system" { continue; }
            let mut text_buf = String::new();
            if let Some(parts) = msg.get("content").and_then(|c| c.get("parts")).and_then(|p| p.as_array()) {
                for part in parts {
                    if let Some(s) = part.as_str() { text_buf.push_str(s); text_buf.push('\n'); }
                }
            }
            if text_buf.trim().is_empty() { continue; }
            if let Some(slug) = msg.get("metadata").and_then(|m| m.get("model_slug")).and_then(|x| x.as_str()) {
                if !slug.is_empty() { last_model = slug.to_string(); }
            }
            let (tok_count, _) = count_tokens_ram(&text_buf, &last_model);
            drop(text_buf);

            if role == "assistant" {
                let node_id = node.get("id").and_then(|x| x.as_str()).unwrap_or("node").to_string();
                let ts = msg.get("create_time").and_then(|x| x.as_f64()).map(|sec| DateTime::<Utc>::from_timestamp(sec as i64, 0).unwrap_or_else(Utc::now).to_rfc3339()).unwrap_or_else(|| updated_ts.clone());
                let est_in = cum_ctx.max(0);
                total_in += est_in;
                total_out += tok_count;
                turns.push(ParsedChatGptTurn {
                    chat_id: chat_id.clone(), chat_title: title.clone(), node_id, timestamp: ts,
                    model_raw: last_model.clone(), estimated_input: est_in, estimated_output: tok_count,
                });
            }
            cum_ctx += tok_count + 4;
        }
        if !turns.is_empty() {
            results.push((ChatGptChatPreview {
                id: chat_id, title, turn_count: turns.len(), model_raw: last_model,
                estimated_input: total_in, estimated_output: total_out, estimated_cost_usd: 0.0, updated_at: updated_ts,
            }, turns));
        }
    }
    results
}

pub fn preview_export(path: &Path, engine: &PricingEngine) -> Result<Vec<ChatGptChatPreview>, String> {
    let root = load_conversations_json(path)?;
    let parsed = parse_conversations_in_ram(&root);
    let mut previews = Vec::new();
    for (mut preview, turns) in parsed {
        let mut cost = 0.0;
        for t in turns { cost += engine.price_event(turn_to_raw(t)).cost_total_usd; }
        preview.estimated_cost_usd = cost;
        previews.push(preview);
    }
    previews.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(previews)
}

pub fn turn_to_raw(t: ParsedChatGptTurn) -> RawUsageEvent {
    RawUsageEvent {
        dedupe_key: format!("chatgpt:{}:{}", t.chat_id, t.node_id),
        timestamp: t.timestamp, adapter: "chatgpt".to_string(), project_path: None,
        session_id: t.chat_id, session_title: Some(t.chat_title), git_branch: None, model_raw: t.model_raw, reasoning_effort: None,
        accuracy: "estimated".to_string(), input_uncached: t.estimated_input,
        cached_read: None, cached_write: None, reasoning_tokens: None,
        output_tokens: t.estimated_output, reasoning_included_in_output: false,
        total_tokens: t.estimated_input + t.estimated_output,
        context_window_used: Some(t.estimated_input), step_label: None,
    }
}

pub fn estimate_paste(input_text: &str, output_text: &str, model_raw: &str, engine: &PricingEngine) -> ChatGptPastePreview {
    let (est_in, enc) = if input_text.trim().is_empty() { (0, "o200k_base".to_string()) } else { count_tokens_ram(input_text, model_raw) };
    let (est_out, enc_out) = if output_text.trim().is_empty() { (0, enc.clone()) } else { count_tokens_ram(output_text, model_raw) };
    let encoding_name = if enc == "o200k_base" || enc_out == "o200k_base" { "o200k_base".to_string() } else { enc_out };
    let raw = RawUsageEvent {
        dedupe_key: "preview".to_string(), timestamp: Utc::now().to_rfc3339(), adapter: "chatgpt".to_string(),
        project_path: None, session_id: "paste".to_string(), session_title: None, git_branch: None, model_raw: model_raw.to_string(),
        reasoning_effort: None, accuracy: "estimated".to_string(), input_uncached: est_in,
        cached_read: None, cached_write: None, reasoning_tokens: None, output_tokens: est_out,
        reasoning_included_in_output: false, total_tokens: est_in + est_out, context_window_used: Some(est_in), step_label: None,
    };
    let priced = engine.price_event(raw);
    ChatGptPastePreview {
        encoding_name, model_raw: model_raw.to_string(), estimated_input: est_in, estimated_output: est_out,
        total_tokens: est_in + est_out, estimated_cost_usd: priced.cost_total_usd,
    }
}
