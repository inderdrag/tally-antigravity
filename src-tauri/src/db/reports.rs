use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, Local, Utc};
use rusqlite::{params, Connection, Result};

use crate::models::{
    DetailedReport, DetectedProcess, LiveDashboardPayload, LiveHeroState, ReportCostTotals,
    ReportProjectSection, ReportTokenTotals, RhythmBucket, RunningToolApp, StepItem, TaskGroup,
    TokenBreakdownItem,
};

fn cutoff_iso(range: &str) -> Option<String> {
    let now = Utc::now();
    match range {
        "today" => {
            let today = Local::now().format("%Y-%m-%d").to_string();
            Some(format!("{today}T00:00:00Z"))
        }
        "7d" => Some((now - Duration::days(7)).to_rfc3339()),
        "30d" => Some((now - Duration::days(30)).to_rfc3339()),
        _ => None,
    }
}

pub fn build_live_dashboard(
    conn: &Connection,
    project_filter: Option<&str>,
    range: &str,
    global_paused: bool,
    detected_processes: &[DetectedProcess],
    running_apps: &[RunningToolApp],
    ignored_suggestions: &[String],
) -> Result<LiveDashboardPayload> {
    let tasks = load_task_groups(conn, project_filter, range, "all")?;
    let total_tasks = tasks.len();
    let total_steps: usize = tasks.iter().map(|t| t.steps.len()).sum();

    let active_projects: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE status = 'active'",
        [],
        |r| r.get(0),
    )?;

    let mut hero = if let Some(top_task) = tasks.first() {
        let latest_step = top_task.steps.first();
        LiveHeroState {
            has_activity: true,
            project_id: Some(top_task.project_id.clone()),
            project_name: Some(top_task.project_name.clone()),
            git_branch: top_task.git_branch.clone(),
            task_title: Some(top_task.title.clone()),
            adapter: latest_step.map(|s| s.adapter.clone()),
            model: latest_step.map(|s| s.model_canonical.clone()),
            reasoning_effort: latest_step.and_then(|s| s.reasoning_effort.clone()),
            accuracy: top_task.accuracy.clone(),
            total_tokens: tasks.iter().map(|t| t.total_tokens).sum(),
            input_uncached: tasks.iter().map(|t| t.input_uncached).sum(),
            cached_read: sum_opt_i64(tasks.iter().map(|t| t.cached_read)),
            cached_write: sum_opt_i64(tasks.iter().map(|t| t.cached_write)),
            reasoning_tokens: sum_opt_i64(tasks.iter().map(|t| t.reasoning_tokens)),
            output_tokens: tasks.iter().map(|t| t.output_tokens).sum(),
            cost_total_usd: tasks.iter().map(|t| t.cost_total_usd).sum(),
            cache_savings_usd: tasks.iter().map(|t| t.cache_savings_usd).sum(),
            cache_hit_ratio: compute_cache_ratio(
                tasks.iter().map(|t| t.input_uncached).sum(),
                sum_opt_i64(tasks.iter().map(|t| t.cached_read)),
            ),
            last_event_at: latest_step.map(|s| s.timestamp.clone()),
            is_tracking_active: !global_paused && active_projects > 0,
            is_generating_now: false,
            global_paused,
        }
    } else {
        LiveHeroState {
            has_activity: false,
            project_id: project_filter.map(|s| s.to_string()),
            project_name: None,
            git_branch: None,
            task_title: None,
            adapter: None,
            model: None,
            reasoning_effort: None,
            accuracy: "exact".to_string(),
            total_tokens: 0,
            input_uncached: 0,
            cached_read: None,
            cached_write: None,
            reasoning_tokens: None,
            output_tokens: 0,
            cost_total_usd: 0.0,
            cache_savings_usd: 0.0,
            cache_hit_ratio: None,
            last_event_at: None,
            is_tracking_active: !global_paused && active_projects > 0,
            is_generating_now: false,
            global_paused,
        }
    };

    if !global_paused {
        let matched_live = detected_processes.iter().find(|p| {
            p.matched_project_id.is_some()
                && p.matched_project_status.as_deref() == Some("active")
                && match project_filter {
                    Some(pid) => p.matched_project_id.as_deref() == Some(pid),
                    None => true,
                }
        });
        if let Some(lp) = matched_live {
            hero.adapter = Some(lp.adapter.clone());
            hero.model = Some(lp.model_canonical.clone());
            hero.reasoning_effort = lp.reasoning_effort.clone();
            if lp.git_branch.is_some() {
                hero.git_branch = lp.git_branch.clone();
            }
            if lp.matched_project_name.is_some() {
                hero.project_name = lp.matched_project_name.clone();
                hero.project_id = lp.matched_project_id.clone();
            }
            hero.is_generating_now = lp.is_generating;
        }
    }

    let mut all_steps: Vec<&StepItem> = tasks.iter().flat_map(|t| t.steps.iter()).collect();
    all_steps.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));

    let bucket_count = 12usize;
    let mut rhythm = vec![
        RhythmBucket {
            label: String::new(),
            tokens: 0,
            cost_usd: 0.0,
            is_live: false,
        };
        bucket_count
    ];
    if !all_steps.is_empty() {
        let take_start = all_steps.len().saturating_sub(bucket_count * 2);
        let slice = &all_steps[take_start..];
        for (idx, step) in slice.iter().enumerate() {
            let b = (idx * bucket_count) / slice.len().max(1);
            let bi = b.min(bucket_count - 1);
            rhythm[bi].tokens += step.total_tokens;
            rhythm[bi].cost_usd += step.cost_total_usd;
            if let Ok(dt) = DateTime::parse_from_rfc3339(&step.timestamp) {
                rhythm[bi].label = dt.with_timezone(&Local).format("%H:%M").to_string();
            }
        }
        if let Some(last_idx) = rhythm.iter().rposition(|b| b.tokens > 0) {
            rhythm[last_idx].is_live = true;
        }
    }

    Ok(LiveDashboardPayload {
        hero,
        rhythm,
        tasks,
        total_tasks,
        total_steps,
        detected_processes: detected_processes.to_vec(),
        running_apps: running_apps.to_vec(),
        ignored_suggestions: ignored_suggestions.to_vec(),
    })
}

pub fn build_detailed_report(
    conn: &Connection,
    project_filter: Option<&str>,
    range: &str,
    accuracy_filter: &str,
) -> Result<DetailedReport> {
    let tasks = load_task_groups(conn, project_filter, range, accuracy_filter)?;
    let mut project_map: BTreeMap<String, Vec<TaskGroup>> = BTreeMap::new();
    let mut project_names: HashMap<String, String> = HashMap::new();

    let mut input_uncached: i64 = 0;
    let mut cached_read_sum: i64 = 0;
    let mut cached_read_avail = false;
    let mut cached_write_sum: i64 = 0;
    let mut cached_write_avail = false;
    let mut reasoning_sum: i64 = 0;
    let mut reasoning_avail = false;
    let mut output_sum: i64 = 0;
    let mut grand_tokens: i64 = 0;

    let mut grand_usd = 0.0;
    let mut exact_usd = 0.0;
    let mut est_usd = 0.0;
    let mut cache_savings_usd = 0.0;

    let mut by_adapter: BTreeMap<String, (String, i64, i64, i64, f64)> = BTreeMap::new();
    let mut by_model: BTreeMap<String, (String, i64, i64, i64, f64)> = BTreeMap::new();
    let mut by_effort: BTreeMap<String, (String, i64, i64, i64, f64)> = BTreeMap::new();

    for t in tasks {
        for s in &t.steps {
            input_uncached += s.input_uncached;
            if let Some(cr) = s.cached_read {
                cached_read_sum += cr;
                cached_read_avail = true;
            }
            if let Some(cw) = s.cached_write {
                cached_write_sum += cw;
                cached_write_avail = true;
            }
            if let Some(rsn) = s.reasoning_tokens {
                reasoning_sum += rsn;
                reasoning_avail = true;
            }
            output_sum += s.output_tokens;
            grand_tokens += s.total_tokens;

            grand_usd += s.cost_total_usd;
            if s.accuracy == "exact" {
                exact_usd += s.cost_total_usd;
            } else {
                est_usd += s.cost_total_usd;
            }
            if let Some(cs) = s.cache_savings_usd {
                cache_savings_usd += cs;
            }

            let is_exact = s.accuracy == "exact";
            let ad_entry = by_adapter
                .entry(s.adapter.clone())
                .or_insert_with(|| (adapter_label(&s.adapter), 0, 0, 0, 0.0));
            ad_entry.1 += s.total_tokens;
            if is_exact { ad_entry.2 += s.total_tokens; } else { ad_entry.3 += s.total_tokens; }
            ad_entry.4 += s.cost_total_usd;

            let m_key = format!("{}::{}", s.model_canonical, s.reasoning_effort.as_deref().unwrap_or("n/a"));
            let m_label = match s.reasoning_effort.as_deref() {
                Some(ef) if !ef.is_empty() => format!("{} · {}", s.model_canonical, ef),
                _ => s.model_canonical.clone(),
            };
            let m_entry = by_model.entry(m_key).or_insert_with(|| (m_label, 0, 0, 0, 0.0));
            m_entry.1 += s.total_tokens;
            if is_exact { m_entry.2 += s.total_tokens; } else { m_entry.3 += s.total_tokens; }
            m_entry.4 += s.cost_total_usd;

            let ef_key = s.reasoning_effort.clone().unwrap_or_else(|| "n/a".to_string());
            let ef_entry = by_effort.entry(ef_key.clone()).or_insert_with(|| (ef_key, 0, 0, 0, 0.0));
            ef_entry.1 += s.total_tokens;
            if is_exact { ef_entry.2 += s.total_tokens; } else { ef_entry.3 += s.total_tokens; }
            ef_entry.4 += s.cost_total_usd;
        }
        project_names.insert(t.project_id.clone(), t.project_name.clone());
        project_map.entry(t.project_id.clone()).or_default().push(t);
    }

    let mut projects: Vec<ReportProjectSection> = Vec::new();
    for (pid, ptasks) in project_map {
        let mut ad_set = std::collections::BTreeSet::new();
        for t in &ptasks {
            for a in &t.adapters {
                ad_set.insert(a.clone());
            }
        }
        let p_tokens: i64 = ptasks.iter().map(|t| t.total_tokens).sum();
        let p_cost: f64 = ptasks.iter().map(|t| t.cost_total_usd).sum();
        projects.push(ReportProjectSection {
            project_name: project_names.get(&pid).cloned().unwrap_or_default(),
            project_id: pid,
            adapter_count: ad_set.len(),
            task_count: ptasks.len(),
            tasks: ptasks,
            total_tokens: p_tokens,
            cost_total_usd: p_cost,
        });
    }
    projects.sort_by(|a, b| b.cost_total_usd.partial_cmp(&a.cost_total_usd).unwrap_or(std::cmp::Ordering::Equal));

    let map_to_vec = |map: BTreeMap<String, (String, i64, i64, i64, f64)>| -> Vec<TokenBreakdownItem> {
        let mut v: Vec<TokenBreakdownItem> = map
            .into_iter()
            .map(|(key, (label, tokens, exact_tokens, estimated_tokens, cost_usd))| {
                TokenBreakdownItem {
                    key,
                    label,
                    tokens,
                    exact_tokens,
                    estimated_tokens,
                    share_pct: if grand_tokens > 0 { (tokens as f64 / grand_tokens as f64) * 100.0 } else { 0.0 },
                    cost_usd,
                }
            })
            .collect();
        v.sort_by(|a, b| b.tokens.cmp(&a.tokens));
        v
    };

    Ok(DetailedReport {
        generated_at: Utc::now().to_rfc3339(),
        project_filter: project_filter.map(|s| s.to_string()),
        range: range.to_string(),
        accuracy_filter: accuracy_filter.to_string(),
        projects,
        total_tokens: ReportTokenTotals {
            grand_total: grand_tokens,
            input_uncached,
            cached_read: cached_read_sum,
            cached_read_available: cached_read_avail,
            cached_write: cached_write_sum,
            cached_write_available: cached_write_avail,
            reasoning_tokens: reasoning_sum,
            reasoning_available: reasoning_avail,
            output_tokens: output_sum,
            by_adapter: map_to_vec(by_adapter),
            by_model: map_to_vec(by_model),
            by_effort: map_to_vec(by_effort),
        },
        total_cost: ReportCostTotals {
            grand_total_usd: grand_usd,
            exact_usd,
            estimated_usd: est_usd,
            cache_savings_usd,
        },
    })
}

fn load_task_groups(
    conn: &Connection,
    project_filter: Option<&str>,
    range: &str,
    accuracy_filter: &str,
) -> Result<Vec<TaskGroup>> {
    let cutoff = cutoff_iso(range);
    let mut task_sql = String::from(
        "SELECT t.id, t.project_id, p.name, t.title, t.grouping_source, t.git_branch,
                t.is_renamed, t.started_at, t.ended_at
         FROM tasks t
         JOIN projects p ON p.id = t.project_id
         WHERE 1=1",
    );
    if project_filter.is_some() {
        task_sql.push_str(" AND t.project_id = ?1");
    }
    task_sql.push_str(" ORDER BY t.ended_at DESC");

    let mut stmt = conn.prepare(&task_sql)?;
    let raw_tasks: Vec<(String, String, String, String, String, Option<String>, bool, String, String)> =
        if let Some(pid) = project_filter {
            stmt.query_map(params![pid], map_task_row)?.collect::<Result<Vec<_>>>()?
        } else {
            stmt.query_map([], map_task_row)?.collect::<Result<Vec<_>>>()?
        };

    let mut groups = Vec::new();
    for (id, project_id, project_name, title, grouping_source, git_branch, is_renamed, started_at, ended_at) in raw_tasks {
        let mut s_stmt = conn.prepare(
            "SELECT id, task_id, project_id, timestamp, adapter, model_raw, model_canonical,
                    reasoning_effort, accuracy, input_uncached, cached_read, cached_write,
                    reasoning_tokens, output_tokens, reasoning_included_in_output, total_tokens,
                    tier_applied, cost_total_usd, cache_savings_usd, step_label, git_branch,
                    session_external_id
             FROM usage_events WHERE task_id = ?1 ORDER BY timestamp DESC",
        )?;
        let steps: Vec<StepItem> = s_stmt
            .query_map(params![id], |r| {
                Ok(StepItem {
                    id: r.get(0)?, task_id: r.get(1)?, project_id: r.get(2)?,
                    timestamp: r.get(3)?, adapter: r.get(4)?, model_raw: r.get(5)?,
                    model_canonical: r.get(6)?, reasoning_effort: r.get(7)?, accuracy: r.get(8)?,
                    input_uncached: r.get(9)?, cached_read: r.get(10)?, cached_write: r.get(11)?,
                    reasoning_tokens: r.get(12)?, output_tokens: r.get(13)?,
                    reasoning_included_in_output: r.get::<_, i64>(14)? != 0,
                    total_tokens: r.get(15)?, tier_applied: r.get(16)?,
                    cost_total_usd: r.get(17)?, cache_savings_usd: r.get(18)?,
                    step_label: r.get(19)?, git_branch: r.get(20)?, session_external_id: r.get(21)?,
                })
            })?
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .filter(|s| {
                if let Some(ref co) = cutoff {
                    if s.timestamp.as_str() < co.as_str() {
                        return false;
                    }
                }
                match accuracy_filter {
                    "exact" => s.accuracy == "exact",
                    "estimated" => s.accuracy == "estimated",
                    _ => true,
                }
            })
            .collect();

        if steps.is_empty() {
            continue;
        }
        let mut ad_set = std::collections::BTreeSet::new();
        let (mut has_exact, mut has_est) = (false, false);
        for s in &steps {
            ad_set.insert(s.adapter.clone());
            if s.accuracy == "exact" { has_exact = true; } else { has_est = true; }
        }
        let accuracy = match (has_exact, has_est) {
            (true, false) => "exact",
            (false, true) => "estimated",
            _ => "mixed",
        }.to_string();

        let primary = &steps[0];
        let input_uncached: i64 = steps.iter().map(|s| s.input_uncached).sum();
        let cached_read = sum_opt_i64(steps.iter().map(|s| s.cached_read));
        let cached_write = sum_opt_i64(steps.iter().map(|s| s.cached_write));
        let reasoning_tokens = sum_opt_i64(steps.iter().map(|s| s.reasoning_tokens));
        let output_tokens: i64 = steps.iter().map(|s| s.output_tokens).sum();
        let total_tokens: i64 = steps.iter().map(|s| s.total_tokens).sum();
        let cost_total_usd: f64 = steps.iter().map(|s| s.cost_total_usd).sum();
        let cache_savings_usd: f64 = steps.iter().filter_map(|s| s.cache_savings_usd).sum();

        groups.push(TaskGroup {
            id, project_id, project_name, title, grouping_source, git_branch, is_renamed,
            started_at, ended_at, adapters: ad_set.into_iter().collect(),
            primary_adapter: primary.adapter.clone(), primary_model: primary.model_canonical.clone(),
            primary_effort: primary.reasoning_effort.clone(), accuracy,
            input_uncached, cached_read, cached_write, reasoning_tokens, output_tokens,
            total_tokens, cost_total_usd, cache_savings_usd,
            cache_hit_ratio: compute_cache_ratio(input_uncached, cached_read),
            steps,
        });
    }
    Ok(groups)
}

#[allow(clippy::type_complexity)]
fn map_task_row(r: &rusqlite::Row<'_>) -> Result<(String, String, String, String, String, Option<String>, bool, String, String)> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get::<_, i64>(6)? != 0, r.get(7)?, r.get(8)?))
}

fn sum_opt_i64(iter: impl Iterator<Item = Option<i64>>) -> Option<i64> {
    let mut found = false;
    let mut sum = 0i64;
    for v in iter.flatten() { found = true; sum += v; }
    if found { Some(sum) } else { None }
}

fn compute_cache_ratio(input_uncached: i64, cached_read: Option<i64>) -> Option<f64> {
    let cr = cached_read?;
    let denom = input_uncached + cr;
    if denom <= 0 { None } else { Some((cr as f64 / denom as f64) * 100.0) }
}

pub fn adapter_label(id: &str) -> String {
    match id {
        "claude_code" => "Claude Code",
        "codex" => "Codex",
        "opencode" => "OpenCode",
        "antigravity" => "Antigravity",
        "chatgpt" => "ChatGPT",
        other => other,
    }.to_string()
}
