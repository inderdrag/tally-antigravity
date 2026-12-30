use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,            // "dark" | "light"
    pub language: String,         // "ru" | "en"
    pub global_paused: bool,
    pub widget_mode: String,      // "expanded" | "slim"
    pub active_pricing_snapshot_id: String,
    pub auto_sync_pricing: bool,
    pub last_pricing_sync_at: Option<String>,
    pub pricing_source_url: String,
    pub ignored_suggestions: Vec<String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            language: "ru".to_string(),
            global_paused: false,
            widget_mode: "expanded".to_string(),
            active_pricing_snapshot_id: "default-2026-12-30".to_string(),
            auto_sync_pricing: true,
            last_pricing_sync_at: None,
            pricing_source_url: crate::pricing::sync::DEFAULT_LITELLM_PRICING_URL.to_string(),
            ignored_suggestions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RunningToolApp {
    pub adapter: String,
    pub label: String,
    pub is_running: bool,
    pub process_names: Vec<String>,
    pub active_session_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingSyncResult {
    pub snapshot_id: String,
    pub effective_from: String,
    pub models_loaded: usize,
    pub source_url: String,
    pub synced_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProcess {
    pub adapter: String,
    pub session_id: String,
    pub session_title: Option<String>,
    pub project_path: Option<String>,
    pub project_label: String,
    pub git_branch: Option<String>,
    pub model_raw: String,
    pub model_canonical: String,
    pub reasoning_effort: Option<String>,
    pub is_generating: bool,
    pub last_seen_at: String,
    pub seconds_ago: i64,
    pub matched_project_id: Option<String>,
    pub matched_project_name: Option<String>,
    pub matched_project_status: Option<String>,
    pub suggestion_key: String,
    pub is_ignored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub root_path: Option<String>,
    pub track_mode: String,
    pub session_filter: Vec<String>,
    pub status: String,
    pub enabled_adapters: Vec<String>,
    pub grouping_mode: String,
    pub metadata_only: bool,
    pub created_at: String,
    pub today_cost_usd: f64,
    pub total_cost_usd: f64,
    pub total_tokens: i64,
    pub event_count: i64,
    pub last_event_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectRequest {
    pub name: String,
    pub root_path: Option<String>,
    pub track_mode: String,
    pub session_filter: Vec<String>,
    pub enabled_adapters: Vec<String>,
    pub grouping_mode: String,
    pub metadata_only: bool,
    pub scan_existing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProjectRequest {
    pub id: String,
    pub name: Option<String>,
    pub enabled_adapters: Option<Vec<String>>,
    pub grouping_mode: Option<String>,
    pub status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdapterStatus {
    pub id: String,
    pub label: String,
    pub short_code: String,
    pub mode: String,
    pub detected: bool,
    pub source_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSessionInfo {
    pub adapter: String,
    pub session_id: String,
    pub project_path: Option<String>,
    pub label: String,
    pub model_raw: Option<String>,
    pub last_activity: String,
    pub event_count_hint: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawUsageEvent {
    pub dedupe_key: String,
    pub timestamp: String,
    pub adapter: String,
    pub project_path: Option<String>,
    pub session_id: String,
    #[serde(default)]
    pub session_title: Option<String>,
    pub git_branch: Option<String>,
    pub model_raw: String,
    pub reasoning_effort: Option<String>,
    pub accuracy: String,
    pub input_uncached: i64,
    pub cached_read: Option<i64>,
    pub cached_write: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub output_tokens: i64,
    pub reasoning_included_in_output: bool,
    pub total_tokens: i64,
    pub context_window_used: Option<i64>,
    pub step_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PricedUsageEvent {
    pub raw: RawUsageEvent,
    pub model_canonical: String,
    pub pricing_snapshot_id: String,
    pub tier_applied: String,
    pub cost_input_usd: f64,
    pub cost_cache_read_usd: f64,
    pub cost_cache_write_usd: f64,
    pub cost_reasoning_usd: f64,
    pub cost_output_usd: f64,
    pub cost_total_usd: f64,
    pub cache_savings_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepItem {
    pub id: String,
    pub task_id: String,
    pub project_id: String,
    pub timestamp: String,
    pub adapter: String,
    pub model_raw: String,
    pub model_canonical: String,
    pub reasoning_effort: Option<String>,
    pub accuracy: String,
    pub input_uncached: i64,
    pub cached_read: Option<i64>,
    pub cached_write: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub output_tokens: i64,
    pub reasoning_included_in_output: bool,
    pub total_tokens: i64,
    pub tier_applied: String,
    pub cost_total_usd: f64,
    pub cache_savings_usd: Option<f64>,
    pub step_label: Option<String>,
    pub git_branch: Option<String>,
    pub session_external_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroup {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub title: String,
    pub grouping_source: String,
    pub git_branch: Option<String>,
    pub is_renamed: bool,
    pub started_at: String,
    pub ended_at: String,
    pub adapters: Vec<String>,
    pub primary_adapter: String,
    pub primary_model: String,
    pub primary_effort: Option<String>,
    pub accuracy: String,
    pub input_uncached: i64,
    pub cached_read: Option<i64>,
    pub cached_write: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub output_tokens: i64,
    pub total_tokens: i64,
    pub cost_total_usd: f64,
    pub cache_savings_usd: f64,
    pub cache_hit_ratio: Option<f64>,
    pub steps: Vec<StepItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RhythmBucket {
    pub label: String,
    pub tokens: i64,
    pub cost_usd: f64,
    pub is_live: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveHeroState {
    pub has_activity: bool,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub git_branch: Option<String>,
    pub task_title: Option<String>,
    pub adapter: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub accuracy: String,
    pub total_tokens: i64,
    pub input_uncached: i64,
    pub cached_read: Option<i64>,
    pub cached_write: Option<i64>,
    pub reasoning_tokens: Option<i64>,
    pub output_tokens: i64,
    pub cost_total_usd: f64,
    pub cache_savings_usd: f64,
    pub cache_hit_ratio: Option<f64>,
    pub last_event_at: Option<String>,
    pub is_tracking_active: bool,
    pub is_generating_now: bool,
    pub global_paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveDashboardPayload {
    pub hero: LiveHeroState,
    pub rhythm: Vec<RhythmBucket>,
    pub tasks: Vec<TaskGroup>,
    pub total_tasks: usize,
    pub total_steps: usize,
    pub detected_processes: Vec<DetectedProcess>,
    pub running_apps: Vec<RunningToolApp>,
    pub ignored_suggestions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenBreakdownItem {
    pub key: String,
    pub label: String,
    pub tokens: i64,
    pub exact_tokens: i64,
    pub estimated_tokens: i64,
    pub share_pct: f64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportTokenTotals {
    pub grand_total: i64,
    pub input_uncached: i64,
    pub cached_read: i64,
    pub cached_read_available: bool,
    pub cached_write: i64,
    pub cached_write_available: bool,
    pub reasoning_tokens: i64,
    pub reasoning_available: bool,
    pub output_tokens: i64,
    pub by_adapter: Vec<TokenBreakdownItem>,
    pub by_model: Vec<TokenBreakdownItem>,
    pub by_effort: Vec<TokenBreakdownItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportCostTotals {
    pub grand_total_usd: f64,
    pub exact_usd: f64,
    pub estimated_usd: f64,
    pub cache_savings_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportProjectSection {
    pub project_id: String,
    pub project_name: String,
    pub adapter_count: usize,
    pub task_count: usize,
    pub tasks: Vec<TaskGroup>,
    pub total_tokens: i64,
    pub cost_total_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetailedReport {
    pub generated_at: String,
    pub project_filter: Option<String>,
    pub range: String,
    pub accuracy_filter: String,
    pub projects: Vec<ReportProjectSection>,
    pub total_tokens: ReportTokenTotals,
    pub total_cost: ReportCostTotals,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PricingSnapshot {
    pub id: String,
    pub name: String,
    pub effective_from: String,
    pub source_note: Option<String>,
    pub is_default: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelPrice {
    pub id: String,
    pub snapshot_id: String,
    pub model_key: String,
    pub display_name: String,
    pub provider: String,
    pub match_prefixes: Vec<String>,
    pub input_per_1m: f64,
    pub cache_read_per_1m: Option<f64>,
    pub cache_write_per_1m: Option<f64>,
    pub reasoning_per_1m: Option<f64>,
    pub output_per_1m: f64,
    pub long_context_threshold: Option<i64>,
    pub long_input_per_1m: Option<f64>,
    pub long_cache_read_per_1m: Option<f64>,
    pub long_cache_write_per_1m: Option<f64>,
    pub long_reasoning_per_1m: Option<f64>,
    pub long_output_per_1m: Option<f64>,
    pub is_custom: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptChatPreview {
    pub id: String,
    pub title: String,
    pub turn_count: usize,
    pub model_raw: String,
    pub estimated_input: i64,
    pub estimated_output: i64,
    pub estimated_cost_usd: f64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatGptPastePreview {
    pub encoding_name: String,
    pub model_raw: String,
    pub estimated_input: i64,
    pub estimated_output: i64,
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrapState {
    pub settings: AppSettings,
    pub projects: Vec<ProjectSummary>,
    pub adapters: Vec<AdapterStatus>,
    pub dashboard: LiveDashboardPayload,
    pub snapshots: Vec<PricingSnapshot>,
    pub detected_processes: Vec<DetectedProcess>,
    pub running_apps: Vec<RunningToolApp>,
    pub db_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub format: String,
    pub content: String,
    pub saved_path: Option<String>,
}
