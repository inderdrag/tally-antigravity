use crate::models::{ModelPrice, PricedUsageEvent, RawUsageEvent};

#[derive(Debug, Clone)]
pub struct PricingEngine {
    pub snapshot_id: String,
    pub models: Vec<ModelPrice>,
}

impl PricingEngine {
    pub fn new(snapshot_id: String, models: Vec<ModelPrice>) -> Self {
        Self { snapshot_id, models }
    }

    pub fn match_model(&self, model_raw: &str) -> Option<&ModelPrice> {
        let norm = normalize_model_name(model_raw);
        let stripped_provider = strip_provider_prefix(&norm);
        let stripped_effort = strip_effort_suffix(&stripped_provider);
        let stripped_date = strip_date_suffix(&stripped_effort);
        let candidates = [
            norm.as_str(),
            stripped_provider.as_str(),
            stripped_effort.as_str(),
            stripped_date.as_str(),
        ];

        for cand in candidates {
            if cand.is_empty() {
                continue;
            }
            let cand_dash = cand.replace('.', "-");
            for m in &self.models {
                let key_norm = normalize_model_name(&m.model_key);
                if cand == key_norm || cand_dash == key_norm.replace('.', "-") {
                    return Some(m);
                }
            }
        }

        let mut best: Option<(&ModelPrice, usize)> = None;
        for m in &self.models {
            for pref in &m.match_prefixes {
                let p = normalize_model_name(pref);
                if p.is_empty() {
                    continue;
                }
                let p_dash = p.replace('.', "-");
                for cand in candidates {
                    if cand.is_empty() {
                        continue;
                    }
                    let cand_dash = cand.replace('.', "-");
                    if cand.starts_with(&p) || cand_dash.starts_with(&p_dash) {
                        let score = p.len();
                        if best.map(|(_, s)| score > s).unwrap_or(true) {
                            best = Some((m, score));
                        }
                    }
                }
            }
        }
        best.map(|(m, _)| m)
    }

    pub fn price_event(&self, raw: RawUsageEvent) -> PricedUsageEvent {
        let matched = self.match_model(&raw.model_raw);

        let (canonical, tier_applied, input_rate, cache_read_rate, cache_write_rate, reasoning_rate, output_rate) =
            if let Some(m) = matched {
                let ctx = raw.context_window_used.unwrap_or_else(|| {
                    raw.input_uncached
                        + raw.cached_read.unwrap_or(0)
                        + raw.cached_write.unwrap_or(0)
                });
                let use_long = m
                    .long_context_threshold
                    .map(|th| ctx > th)
                    .unwrap_or(false)
                    && (m.long_input_per_1m.is_some() || m.long_output_per_1m.is_some());

                if use_long {
                    (
                        m.display_name.clone(),
                        "long_context".to_string(),
                        m.long_input_per_1m.unwrap_or(m.input_per_1m),
                        m.long_cache_read_per_1m.or(m.cache_read_per_1m),
                        m.long_cache_write_per_1m.or(m.cache_write_per_1m),
                        m.long_reasoning_per_1m.or(m.reasoning_per_1m),
                        m.long_output_per_1m.unwrap_or(m.output_per_1m),
                    )
                } else {
                    (
                        m.display_name.clone(),
                        "standard".to_string(),
                        m.input_per_1m,
                        m.cache_read_per_1m,
                        m.cache_write_per_1m,
                        m.reasoning_per_1m,
                        m.output_per_1m,
                    )
                }
            } else {
                (
                    raw.model_raw.clone(),
                    "standard".to_string(),
                    0.0,
                    None,
                    None,
                    None,
                    0.0,
                )
            };

        let cost_input_usd = (raw.input_uncached.max(0) as f64 / 1_000_000.0) * input_rate;
        let cost_cache_read_usd = raw
            .cached_read
            .map(|t| (t.max(0) as f64 / 1_000_000.0) * cache_read_rate.unwrap_or(input_rate))
            .unwrap_or(0.0);
        let cost_cache_write_usd = raw
            .cached_write
            .map(|t| (t.max(0) as f64 / 1_000_000.0) * cache_write_rate.unwrap_or(input_rate))
            .unwrap_or(0.0);

        let cost_reasoning_usd = if raw.reasoning_included_in_output {
            0.0
        } else {
            raw.reasoning_tokens
                .map(|t| (t.max(0) as f64 / 1_000_000.0) * reasoning_rate.unwrap_or(output_rate))
                .unwrap_or(0.0)
        };
        let cost_output_usd = (raw.output_tokens.max(0) as f64 / 1_000_000.0) * output_rate;

        let cost_total_usd = cost_input_usd
            + cost_cache_read_usd
            + cost_cache_write_usd
            + cost_reasoning_usd
            + cost_output_usd;

        let cache_savings_usd = match (raw.cached_read, cache_read_rate) {
            (Some(cr), Some(cr_rate)) if cr > 0 && cr_rate < input_rate => {
                Some((cr as f64 / 1_000_000.0) * (input_rate - cr_rate))
            }
            _ => None,
        };

        PricedUsageEvent {
            raw,
            model_canonical: canonical,
            pricing_snapshot_id: self.snapshot_id.clone(),
            tier_applied,
            cost_input_usd,
            cost_cache_read_usd,
            cost_cache_write_usd,
            cost_reasoning_usd,
            cost_output_usd,
            cost_total_usd,
            cache_savings_usd,
        }
    }
}

pub fn normalize_model_name(name: &str) -> String {
    name.trim().to_lowercase()
}

pub fn strip_provider_prefix(name: &str) -> String {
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
        "vertex_ai/",
    ] {
        if let Some(rest) = name.strip_prefix(pref) {
            return rest.to_string();
        }
    }
    name.to_string()
}

pub fn strip_effort_suffix(name: &str) -> String {
    for suffix in ["-xhigh", "-high", "-medium", "-low", "-thinking"] {
        if let Some(stripped) = name.strip_suffix(suffix) {
            return stripped.to_string();
        }
    }
    name.to_string()
}

pub fn strip_date_suffix(name: &str) -> String {
    if name.len() > 11 {
        let tail = &name[name.len() - 11..];
        let b = tail.as_bytes();
        if b[0] == b'-'
            && b[5] == b'-'
            && b[8] == b'-'
            && b[1..5].iter().all(|c| c.is_ascii_digit())
            && b[6..8].iter().all(|c| c.is_ascii_digit())
            && b[9..11].iter().all(|c| c.is_ascii_digit())
        {
            return name[..name.len() - 11].to_string();
        }
    }
    if name.len() > 9 {
        let tail = &name[name.len() - 9..];
        let b = tail.as_bytes();
        if b[0] == b'-' && b[1..9].iter().all(|c| c.is_ascii_digit()) {
            return name[..name.len() - 9].to_string();
        }
    }
    name.to_string()
}

pub fn extract_effort_from_model_name(name: &str) -> Option<String> {
    let lower = name.trim().to_lowercase();
    for (suffix, effort) in [
        ("-xhigh", "xhigh"),
        ("-high", "high"),
        ("-medium", "medium"),
        ("-low", "low"),
    ] {
        if lower.ends_with(suffix) {
            return Some(effort.to_string());
        }
    }
    None
}
