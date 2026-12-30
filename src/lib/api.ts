import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open, save } from '@tauri-apps/plugin-dialog';

import type {
  ActiveSessionInfo,
  AdapterStatus,
  AppBootstrapState,
  AppSettings,
  ChatGptChatPreview,
  ChatGptPastePreview,
  DetailedReport,
  DetectedProcess,
  ExportResult,
  LiveDashboardPayload,
  ModelPrice,
  NewProjectRequest,
  PricingSnapshot,
  PricingSyncResult,
  ProjectSummary,
  RunningToolApp,
  UpdateProjectRequest,
} from '../types/tally';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function getAppState(projectId: string | null, range: string): Promise<AppBootstrapState> {
  if (!isTauriRuntime()) return browserMockBootstrap();
  return invoke<AppBootstrapState>('get_app_state', { projectId, range });
}
export async function updateSettings(settings: AppSettings): Promise<AppSettings> {
  if (!isTauriRuntime()) return settings;
  return invoke<AppSettings>('update_settings', { settings });
}
export async function listProjects(): Promise<ProjectSummary[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ProjectSummary[]>('list_projects');
}
export async function addProject(req: NewProjectRequest): Promise<ProjectSummary> {
  if (!isTauriRuntime()) throw new Error('Desktop runtime required');
  return invoke<ProjectSummary>('add_project', { req });
}
export async function toggleProjectStatus(projectId: string): Promise<string> {
  if (!isTauriRuntime()) return 'active';
  return invoke<string>('toggle_project_status', { projectId });
}
export async function updateProject(req: UpdateProjectRequest): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('update_project', { req });
}
export async function deleteProject(projectId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('delete_project', { projectId });
}
export async function listRecentSessions(): Promise<ActiveSessionInfo[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ActiveSessionInfo[]>('list_recent_sessions');
}
export async function getAdapterStatuses(): Promise<AdapterStatus[]> {
  if (!isTauriRuntime()) return browserMockAdapters();
  return invoke<AdapterStatus[]>('get_adapter_statuses');
}
export async function getLiveDashboard(projectId: string | null, range: string): Promise<LiveDashboardPayload> {
  if (!isTauriRuntime()) return browserMockBootstrap().dashboard;
  return invoke<LiveDashboardPayload>('get_live_dashboard', { projectId, range });
}
export async function getDetectedProcesses(): Promise<DetectedProcess[]> {
  if (!isTauriRuntime()) return [];
  return invoke<DetectedProcess[]>('get_detected_processes');
}
export async function dismissSuggestion(suggestionKey: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('dismiss_suggestion', { suggestionKey });
}
export async function clearIgnoredSuggestions(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('clear_ignored_suggestions');
}
export async function syncPricingOnline(url?: string): Promise<PricingSyncResult> {
  if (!isTauriRuntime()) throw new Error('Desktop runtime required');
  return invoke<PricingSyncResult>('sync_pricing_online', { url: url ?? null });
}
export async function triggerRescan(): Promise<number> {
  if (!isTauriRuntime()) return 0;
  return invoke<number>('trigger_rescan');
}
export async function renameTask(taskId: string, newTitle: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('rename_task', { taskId, newTitle });
}
export async function splitTask(taskId: string, splitEventId: string, newTitle: string): Promise<string> {
  if (!isTauriRuntime()) return '';
  return invoke<string>('split_task', { taskId, splitEventId, newTitle });
}
export async function mergeTasks(targetTaskId: string, sourceTaskId: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('merge_tasks', { targetTaskId, sourceTaskId });
}
export async function getDetailedReport(projectId: string | null, range: string, accuracyFilter: string): Promise<DetailedReport> {
  if (!isTauriRuntime()) return browserMockReport();
  return invoke<DetailedReport>('get_detailed_report', { projectId, range, accuracyFilter });
}
export async function exportReport(params: {
  projectId: string | null;
  range: string;
  accuracyFilter: string;
  format: 'markdown' | 'html' | 'json';
  lang: string;
  savePath: string | null;
}): Promise<ExportResult> {
  if (!isTauriRuntime()) return { format: params.format, content: '{}', savedPath: null };
  return invoke<ExportResult>('export_report', params);
}
export async function listPricingSnapshots(): Promise<PricingSnapshot[]> {
  if (!isTauriRuntime()) return browserMockBootstrap().snapshots;
  return invoke<PricingSnapshot[]>('list_pricing_snapshots');
}
export async function getModelPrices(snapshotId: string): Promise<ModelPrice[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ModelPrice[]>('get_model_prices', { snapshotId });
}
export async function upsertModelPrice(model: ModelPrice): Promise<ModelPrice> {
  if (!isTauriRuntime()) return model;
  return invoke<ModelPrice>('upsert_model_price', { model });
}
export async function deleteModelPrice(id: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('delete_model_price', { id });
}
export async function createPricingSnapshot(name: string, effectiveFrom: string, sourceNote: string | null, cloneFromSnapshotId: string): Promise<PricingSnapshot> {
  if (!isTauriRuntime()) throw new Error('Desktop runtime required');
  return invoke<PricingSnapshot>('create_pricing_snapshot', { name, effectiveFrom, sourceNote, cloneFromSnapshotId });
}
export async function importPricingJson(jsonStr: string): Promise<PricingSnapshot> {
  if (!isTauriRuntime()) throw new Error('Desktop runtime required');
  return invoke<PricingSnapshot>('import_pricing_json', { jsonStr });
}
export async function previewChatGptExport(filePath: string): Promise<ChatGptChatPreview[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ChatGptChatPreview[]>('preview_chatgpt_export', { filePath });
}
export async function importChatGptChats(filePath: string, projectId: string, selectedChatIds: string[]): Promise<number> {
  if (!isTauriRuntime()) return 0;
  return invoke<number>('import_chatgpt_chats', { filePath, projectId, selectedChatIds });
}
export async function estimateChatGptPaste(inputText: string, outputText: string, modelRaw: string): Promise<ChatGptPastePreview> {
  if (!isTauriRuntime()) {
    const estIn = Math.ceil(inputText.length / 4);
    const estOut = Math.ceil(outputText.length / 4);
    return { encodingName: 'o200k_base', modelRaw, estimatedInput: estIn, estimatedOutput: estOut, totalTokens: estIn + estOut, estimatedCostUsd: (estIn / 1e6) * 1.25 + (estOut / 1e6) * 10 };
  }
  return invoke<ChatGptPastePreview>('estimate_chatgpt_paste', { inputText, outputText, modelRaw });
}
export async function saveChatGptEstimate(projectId: string, taskTitle: string, modelRaw: string, inputText: string, outputText: string): Promise<ChatGptPastePreview> {
  if (!isTauriRuntime()) throw new Error('Desktop runtime required');
  return invoke<ChatGptPastePreview>('save_chatgpt_estimate', { projectId, taskTitle, modelRaw, inputText, outputText });
}
export async function toggleMiniWidget(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>('toggle_mini_widget');
}
export async function setMiniWidgetMode(mode: 'expanded' | 'slim'): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('set_mini_widget_mode', { mode });
}
export async function focusMainWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke('focus_main_window');
}
export async function pickFolderDialog(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await open({ directory: true, multiple: false });
  return typeof res === 'string' ? res : null;
}
export async function pickChatGptExportFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await open({ multiple: false, filters: [{ name: 'ChatGPT Export', extensions: ['json', 'zip'] }] });
  return typeof res === 'string' ? res : null;
}
export async function pickExportSavePath(defaultName: string, ext: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await save({ defaultPath: defaultName, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
  return typeof res === 'string' ? res : null;
}
export async function listenStateChanges(cb: () => void): Promise<UnlistenFn> {
  if (!isTauriRuntime()) return () => {};
  return listen('tally://state-changed', () => cb());
}

function browserMockAdapters(): AdapterStatus[] {
  return [
    { id: 'antigravity', label: 'Antigravity', shortCode: 'AG', mode: 'live', detected: true, sourceHint: '~/.gemini/antigravity/brain' },
    { id: 'claude_code', label: 'Claude Code', shortCode: 'CC', mode: 'live', detected: true, sourceHint: '~/.claude/projects' },
    { id: 'opencode', label: 'OpenCode', shortCode: 'OC', mode: 'sqlite_ro', detected: true, sourceHint: '~/.local/share/opencode/opencode.db' },
    { id: 'codex', label: 'Codex', shortCode: 'CX', mode: 'live', detected: true, sourceHint: '~/.codex/sessions' },
    { id: 'chatgpt', label: 'ChatGPT', shortCode: 'CG', mode: 'import', detected: true, sourceHint: 'conversations.json / paste' },
  ];
}

function browserMockRunningApps(): RunningToolApp[] {
  return [
    { adapter: 'antigravity', label: 'Antigravity', isRunning: false, processNames: [], activeSessionCount: 0 },
    { adapter: 'claude_code', label: 'Claude Code', isRunning: false, processNames: [], activeSessionCount: 0 },
    { adapter: 'opencode', label: 'OpenCode', isRunning: false, processNames: [], activeSessionCount: 0 },
    { adapter: 'codex', label: 'Codex', isRunning: false, processNames: [], activeSessionCount: 0 },
    { adapter: 'chatgpt', label: 'ChatGPT', isRunning: false, processNames: [], activeSessionCount: 0 },
  ];
}

function browserMockBootstrap(): AppBootstrapState {
  const apps = browserMockRunningApps();
  return {
    settings: {
      theme: 'dark', language: 'ru', globalPaused: false, widgetMode: 'expanded',
      activePricingSnapshotId: 'default-2026-12-30', autoSyncPricing: true,
      lastPricingSyncAt: null,
      pricingSourceUrl: 'https://raw.githubusercontent.com/BerriAI/litellm/main/model_prices_and_context_window.json',
      ignoredSuggestions: [],
    },
    projects: [],
    adapters: browserMockAdapters(),
    dashboard: {
      hero: {
        hasActivity: false, projectId: null, projectName: null, gitBranch: null,
        taskTitle: null, adapter: null, model: null, reasoningEffort: null,
        accuracy: 'exact', totalTokens: 0, inputUncached: 0, cachedRead: null,
        cachedWrite: null, reasoningTokens: null, outputTokens: 0, costTotalUsd: 0,
        cacheSavingsUsd: 0, cacheHitRatio: null, lastEventAt: null,
        isTrackingActive: false, isGeneratingNow: false, globalPaused: false,
      },
      rhythm: Array.from({ length: 12 }, () => ({ label: '', tokens: 0, costUsd: 0, isLive: false })),
      tasks: [], totalTasks: 0, totalSteps: 0, detectedProcesses: [], runningApps: apps, ignoredSuggestions: [],
    },
    snapshots: [{ id: 'default-2026-12-30', name: 'Official API Snapshot (2026-12-30)', effectiveFrom: '2026-12-30', sourceNote: null, isDefault: true, createdAt: '2026-12-30T00:00:00Z' }],
    detectedProcesses: [], runningApps: apps, dbPath: '%LOCALAPPDATA%\\Tally\\ledger.db',
  };
}

function browserMockReport(): DetailedReport {
  return {
    generatedAt: new Date().toISOString(), projectFilter: null, range: '7d', accuracyFilter: 'all', projects: [],
    totalTokens: { grandTotal: 0, inputUncached: 0, cachedRead: 0, cachedReadAvailable: false, cachedWrite: 0, cachedWriteAvailable: false, reasoningTokens: 0, reasoningAvailable: false, outputTokens: 0, byAdapter: [], byModel: [], byEffort: [] },
    totalCost: { grandTotalUsd: 0, exactUsd: 0, estimatedUsd: 0, cacheSavingsUsd: 0 },
  };
}
