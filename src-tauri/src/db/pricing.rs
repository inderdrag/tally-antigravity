use chrono::Utc;
use rusqlite::{params, Connection, Result};
use serde::Deserialize;
use uuid::Uuid;

use crate::models::{ModelPrice, PricingSnapshot};
use crate::pricing::engine::PricingEngine;

const DEFAULT_PRICING_JSON: &str = include_str!("../../../config/pricing.default.json");

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedPricingFile {
    snapshot_id: String,
    name: String,
    effective_from: String,
    source_note: Option<String>,
    models: Vec<SeedModel>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedModel {
    model_key: String,
    display_name: String,
    provider: String,
    match_prefixes: Vec<String>,
    input_per_1m: f64,
    cache_read_per_1m: Option<f64>,
    cache_write_per_1m: Option<f64>,
    reasoning_per_1m: Option<f64>,
    output_per_1m: f64,
    long_context_threshold: Option<i64>,
    long_input_per_1m: Option<f64>,
    long_cache_read_per_1m: Option<f64>,
    long_cache_write_per_1m: Option<f64>,
    long_reasoning_per_1m: Option<f64>,
    long_output_per_1m: Option<f64>,
}

pub fn embedded_default_models(snapshot_id: &str) -> Vec<ModelPrice> {
    let Ok(seed) = serde_json::from_str::<SeedPricingFile>(DEFAULT_PRICING_JSON) else {
        return Vec::new();
    };
    seed.models
        .into_iter()
        .map(|m| ModelPrice {
            id: Uuid::new_v4().to_string(),
            snapshot_id: snapshot_id.to_string(),
            model_key: m.model_key,
            display_name: m.display_name,
            provider: m.provider,
            match_prefixes: m.match_prefixes,
            input_per_1m: m.input_per_1m,
            cache_read_per_1m: m.cache_read_per_1m,
            cache_write_per_1m: m.cache_write_per_1m,
            reasoning_per_1m: m.reasoning_per_1m,
            output_per_1m: m.output_per_1m,
            long_context_threshold: m.long_context_threshold,
            long_input_per_1m: m.long_input_per_1m,
            long_cache_read_per_1m: m.long_cache_read_per_1m,
            long_cache_write_per_1m: m.long_cache_write_per_1m,
            long_reasoning_per_1m: m.long_reasoning_per_1m,
            long_output_per_1m: m.long_output_per_1m,
            is_custom: false,
        })
        .collect()
}

pub fn seed_default_pricing(conn: &Connection) -> Result<()> {
    let count: i64 =
        conn.query_row("SELECT COUNT(*) FROM pricing_snapshots", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    let seed: SeedPricingFile =
        serde_json::from_str(DEFAULT_PRICING_JSON).expect("valid embedded pricing.default.json");
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO pricing_snapshots (id, name, effective_from, source_note, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, 1, ?5)",
        params![
            seed.snapshot_id,
            seed.name,
            seed.effective_from,
            seed.source_note,
            now
        ],
    )?;
    for m in seed.models {
        let prefixes_json =
            serde_json::to_string(&m.match_prefixes).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO model_prices (
                id, snapshot_id, model_key, display_name, provider, match_prefixes,
                input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
                long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
                long_reasoning_per_1m, long_output_per_1m, is_custom
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,0)",
            params![
                Uuid::new_v4().to_string(),
                seed.snapshot_id,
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
                m.long_output_per_1m
            ],
        )?;
    }
    Ok(())
}

pub fn list_snapshots(conn: &Connection) -> Result<Vec<PricingSnapshot>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, effective_from, source_note, is_default, created_at
         FROM pricing_snapshots
         ORDER BY effective_from DESC, created_at DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PricingSnapshot {
            id: r.get(0)?,
            name: r.get(1)?,
            effective_from: r.get(2)?,
            source_note: r.get(3)?,
            is_default: r.get::<_, i64>(4)? != 0,
            created_at: r.get(5)?,
        })
    })?;
    rows.collect()
}

pub fn get_model_prices(conn: &Connection, snapshot_id: &str) -> Result<Vec<ModelPrice>> {
    let mut stmt = conn.prepare(
        "SELECT id, snapshot_id, model_key, display_name, provider, match_prefixes,
                input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
                long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
                long_reasoning_per_1m, long_output_per_1m, is_custom
         FROM model_prices
         WHERE snapshot_id = ?1
         ORDER BY provider ASC, display_name ASC",
    )?;
    let rows = stmt.query_map(params![snapshot_id], |r| {
        let pj: String = r.get(5)?;
        Ok(ModelPrice {
            id: r.get(0)?,
            snapshot_id: r.get(1)?,
            model_key: r.get(2)?,
            display_name: r.get(3)?,
            provider: r.get(4)?,
            match_prefixes: serde_json::from_str(&pj).unwrap_or_default(),
            input_per_1m: r.get(6)?,
            cache_read_per_1m: r.get(7)?,
            cache_write_per_1m: r.get(8)?,
            reasoning_per_1m: r.get(9)?,
            output_per_1m: r.get(10)?,
            long_context_threshold: r.get(11)?,
            long_input_per_1m: r.get(12)?,
            long_cache_read_per_1m: r.get(13)?,
            long_cache_write_per_1m: r.get(14)?,
            long_reasoning_per_1m: r.get(15)?,
            long_output_per_1m: r.get(16)?,
            is_custom: r.get::<_, i64>(17)? != 0,
        })
    })?;
    rows.collect()
}

pub fn load_engine(conn: &Connection, snapshot_id: &str) -> Result<PricingEngine> {
    let prices = get_model_prices(conn, snapshot_id)?;
    if prices.is_empty() {
        let fallback_id: Option<String> = conn
            .query_row(
                "SELECT id FROM pricing_snapshots ORDER BY is_default DESC, effective_from DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok();
        if let Some(fid) = fallback_id {
            let fp = get_model_prices(conn, &fid)?;
            return Ok(PricingEngine::new(fid, fp));
        }
    }
    Ok(PricingEngine::new(snapshot_id.to_string(), prices))
}

pub fn upsert_model_price(conn: &Connection, mut m: ModelPrice) -> Result<ModelPrice> {
    if m.id.trim().is_empty() {
        m.id = Uuid::new_v4().to_string();
    }
    m.is_custom = true;
    if m.match_prefixes.is_empty() {
        m.match_prefixes = vec![m.model_key.to_lowercase()];
    }
    let prefixes_json =
        serde_json::to_string(&m.match_prefixes).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT INTO model_prices (
            id, snapshot_id, model_key, display_name, provider, match_prefixes,
            input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
            long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
            long_reasoning_per_1m, long_output_per_1m, is_custom
         ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,1)
         ON CONFLICT(snapshot_id, model_key) DO UPDATE SET
            display_name = excluded.display_name,
            provider = excluded.provider,
            match_prefixes = excluded.match_prefixes,
            input_per_1m = excluded.input_per_1m,
            cache_read_per_1m = excluded.cache_read_per_1m,
            cache_write_per_1m = excluded.cache_write_per_1m,
            reasoning_per_1m = excluded.reasoning_per_1m,
            output_per_1m = excluded.output_per_1m,
            long_context_threshold = excluded.long_context_threshold,
            long_input_per_1m = excluded.long_input_per_1m,
            long_cache_read_per_1m = excluded.long_cache_read_per_1m,
            long_cache_write_per_1m = excluded.long_cache_write_per_1m,
            long_reasoning_per_1m = excluded.long_reasoning_per_1m,
            long_output_per_1m = excluded.long_output_per_1m,
            is_custom = 1",
        params![
            m.id,
            m.snapshot_id,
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
            m.long_output_per_1m
        ],
    )?;
    Ok(m)
}

pub fn delete_model_price(conn: &Connection, id: &str) -> Result<()> {
    conn.execute("DELETE FROM model_prices WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn create_snapshot_from(
    conn: &Connection,
    name: &str,
    effective_from: &str,
    source_note: Option<&str>,
    clone_from_snapshot_id: &str,
) -> Result<PricingSnapshot> {
    let id = format!("snap-{}", &Uuid::new_v4().to_string()[..8]);
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO pricing_snapshots (id, name, effective_from, source_note, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, name, effective_from, source_note, now],
    )?;
    let existing = get_model_prices(conn, clone_from_snapshot_id)?;
    for mut m in existing {
        m.id = Uuid::new_v4().to_string();
        m.snapshot_id = id.clone();
        let prefixes_json =
            serde_json::to_string(&m.match_prefixes).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO model_prices (
                id, snapshot_id, model_key, display_name, provider, match_prefixes,
                input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
                long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
                long_reasoning_per_1m, long_output_per_1m, is_custom
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)",
            params![
                m.id, m.snapshot_id, m.model_key, m.display_name, m.provider, prefixes_json,
                m.input_per_1m, m.cache_read_per_1m, m.cache_write_per_1m, m.reasoning_per_1m, m.output_per_1m,
                m.long_context_threshold, m.long_input_per_1m, m.long_cache_read_per_1m, m.long_cache_write_per_1m,
                m.long_reasoning_per_1m, m.long_output_per_1m, if m.is_custom { 1 } else { 0 }
            ],
        )?;
    }
    Ok(PricingSnapshot {
        id,
        name: name.to_string(),
        effective_from: effective_from.to_string(),
        source_note: source_note.map(|s| s.to_string()),
        is_default: false,
        created_at: now,
    })
}

pub fn import_pricing_json(conn: &Connection, json_str: &str) -> Result<PricingSnapshot> {
    let parsed: SeedPricingFile = serde_json::from_str(json_str).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let id = if parsed.snapshot_id.trim().is_empty() {
        format!("import-{}", &Uuid::new_v4().to_string()[..8])
    } else {
        format!("{}-{}", parsed.snapshot_id.trim(), &Uuid::new_v4().to_string()[..4])
    };
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO pricing_snapshots (id, name, effective_from, source_note, is_default, created_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![id, parsed.name, parsed.effective_from, parsed.source_note, now],
    )?;
    for m in parsed.models {
        let prefixes_json =
            serde_json::to_string(&m.match_prefixes).unwrap_or_else(|_| "[]".to_string());
        conn.execute(
            "INSERT INTO model_prices (
                id, snapshot_id, model_key, display_name, provider, match_prefixes,
                input_per_1m, cache_read_per_1m, cache_write_per_1m, reasoning_per_1m, output_per_1m,
                long_context_threshold, long_input_per_1m, long_cache_read_per_1m, long_cache_write_per_1m,
                long_reasoning_per_1m, long_output_per_1m, is_custom
             ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,1)",
            params![
                Uuid::new_v4().to_string(),
                id,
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
                m.long_output_per_1m
            ],
        )?;
    }
    Ok(PricingSnapshot {
        id,
        name: parsed.name,
        effective_from: parsed.effective_from,
        source_note: parsed.source_note,
        is_default: false,
        created_at: now,
    })
}
