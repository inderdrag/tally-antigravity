export type AdapterId = 'antigravity' | 'claude_code' | 'opencode' | 'codex' | 'chatgpt';
export type ThemeMode = 'dark' | 'light';
export type Language = 'ru' | 'en';
export type TabId = 'live' | 'whitelist' | 'pricing' | 'chatgpt';
export type DateRange = 'today' | '7d' | '30d' | 'all';
export type AccuracyFilter = 'all' | 'exact' | 'estimated';

export interface AppSettings {
  theme: ThemeMode;
  language: Language;
  globalPaused: boolean;
  widgetMode: 'expanded' | 'slim';
  activePricingSnapshotId: string;
  autoSyncPricing: boolean;
  lastPricingSyncAt: string | null;
  pricingSourceUrl: string;
  ignoredSuggestions: string[];
}

export interface RunningToolApp {
  adapter: AdapterId;
  label: string;
  isRunning: boolean;
  processNames: string[];
  activeSessionCount: number;
}

export interface PricingSyncResult {
  snapshotId: string;
  effectiveFrom: string;
  modelsLoaded: number;
  sourceUrl: string;
  syncedAt: string;
}

export interface DetectedProcess {
  adapter: AdapterId;
  sessionId: string;
  sessionTitle: string | null;
  projectPath: string | null;
  projectLabel: string;
  gitBranch: string | null;
  modelRaw: string;
  modelCanonical: string;
  reasoningEffort: string | null;
  isGenerating: boolean;
  lastSeenAt: string;
  secondsAgo: number;
  matchedProjectId: string | null;
  matchedProjectName: string | null;
  matchedProjectStatus: 'active' | 'paused' | null;
  suggestionKey: string;
  isIgnored: boolean;
}

export interface ProjectSummary {
  id: string;
  name: string;
  rootPath: string | null;
  trackMode: 'folder' | 'single_session' | 'manual';
  sessionFilter: string[];
  status: 'active' | 'paused';
  enabledAdapters: AdapterId[];
  groupingMode: 'session_branch' | 'pause_30m';
  metadataOnly: boolean;
  createdAt: string;
  todayCostUsd: number;
  totalCostUsd: number;
  totalTokens: number;
  eventCount: number;
  lastEventAt: string | null;
}

export interface NewProjectRequest {
  name: string;
  rootPath: string | null;
  trackMode: 'folder' | 'single_session' | 'manual';
  sessionFilter: string[];
  enabledAdapters: AdapterId[];
  groupingMode: 'session_branch' | 'pause_30m';
  metadataOnly: boolean;
  scanExisting: boolean;
}

export interface UpdateProjectRequest {
  id: string;
  name?: string | null;
  enabledAdapters?: AdapterId[] | null;
  groupingMode?: 'session_branch' | 'pause_30m' | null;
  status?: 'active' | 'paused' | null;
}

export interface AdapterStatus {
  id: AdapterId;
  label: string;
  shortCode: string;
  mode: 'live' | 'sqlite_ro' | 'import';
  detected: boolean;
  sourceHint: string;
}

export interface ActiveSessionInfo {
  adapter: AdapterId;
  sessionId: string;
  projectPath: string | null;
  label: string;
  modelRaw: string | null;
  lastActivity: string;
  eventCountHint: number;
}

export interface StepItem {
  id: string;
  taskId: string;
  projectId: string;
  timestamp: string;
  adapter: AdapterId;
  modelRaw: string;
  modelCanonical: string;
  reasoningEffort: string | null;
  accuracy: 'exact' | 'estimated';
  inputUncached: number;
  cachedRead: number | null;
  cachedWrite: number | null;
  reasoningTokens: number | null;
  outputTokens: number;
  reasoningIncludedInOutput: boolean;
  totalTokens: number;
  tierApplied: string;
  costTotalUsd: number;
  cacheSavingsUsd: number | null;
  stepLabel: string | null;
  gitBranch: string | null;
  sessionExternalId: string;
}

export interface TaskGroup {
  id: string;
  projectId: string;
  projectName: string;
  title: string;
  groupingSource: string;
  gitBranch: string | null;
  isRenamed: boolean;
  startedAt: string;
  endedAt: string;
  adapters: AdapterId[];
  primaryAdapter: AdapterId;
  primaryModel: string;
  primaryEffort: string | null;
  accuracy: 'exact' | 'estimated' | 'mixed';
  inputUncached: number;
  cachedRead: number | null;
  cachedWrite: number | null;
  reasoningTokens: number | null;
  outputTokens: number;
  totalTokens: number;
  costTotalUsd: number;
  cacheSavingsUsd: number;
  cacheHitRatio: number | null;
  steps: StepItem[];
}

export interface RhythmBucket {
  label: string;
  tokens: number;
  costUsd: number;
  isLive: boolean;
}

export interface LiveHeroState {
  hasActivity: boolean;
  projectId: string | null;
  projectName: string | null;
  gitBranch: string | null;
  taskTitle: string | null;
  adapter: AdapterId | null;
  model: string | null;
  reasoningEffort: string | null;
  accuracy: string;
  totalTokens: number;
  inputUncached: number;
  cachedRead: number | null;
  cachedWrite: number | null;
  reasoningTokens: number | null;
  outputTokens: number;
  costTotalUsd: number;
  cacheSavingsUsd: number;
  cacheHitRatio: number | null;
  lastEventAt: string | null;
  isTrackingActive: boolean;
  isGeneratingNow: boolean;
  globalPaused: boolean;
}

export interface LiveDashboardPayload {
  hero: LiveHeroState;
  rhythm: RhythmBucket[];
  tasks: TaskGroup[];
  totalTasks: number;
  totalSteps: number;
  detectedProcesses: DetectedProcess[];
  runningApps: RunningToolApp[];
  ignoredSuggestions: string[];
}

export interface TokenBreakdownItem {
  key: string;
  label: string;
  tokens: number;
  exactTokens: number;
  estimatedTokens: number;
  sharePct: number;
  costUsd: number;
}

export interface ReportTokenTotals {
  grandTotal: number;
  inputUncached: number;
  cachedRead: number;
  cachedReadAvailable: boolean;
  cachedWrite: number;
  cachedWriteAvailable: boolean;
  reasoningTokens: number;
  reasoningAvailable: boolean;
  outputTokens: number;
  byAdapter: TokenBreakdownItem[];
  byModel: TokenBreakdownItem[];
  byEffort: TokenBreakdownItem[];
}

export interface ReportCostTotals {
  grandTotalUsd: number;
  exactUsd: number;
  estimatedUsd: number;
  cacheSavingsUsd: number;
}

export interface ReportProjectSection {
  projectId: string;
  projectName: string;
  adapterCount: number;
  taskCount: number;
  tasks: TaskGroup[];
  totalTokens: number;
  costTotalUsd: number;
}

export interface DetailedReport {
  generatedAt: string;
  projectFilter: string | null;
  range: string;
  accuracyFilter: string;
  projects: ReportProjectSection[];
  totalTokens: ReportTokenTotals;
  totalCost: ReportCostTotals;
}

export interface PricingSnapshot {
  id: string;
  name: string;
  effectiveFrom: string;
  sourceNote: string | null;
  isDefault: boolean;
  createdAt: string;
}

export interface ModelPrice {
  id: string;
  snapshotId: string;
  modelKey: string;
  displayName: string;
  provider: string;
  matchPrefixes: string[];
  inputPer1m: number;
  cacheReadPer1m: number | null;
  cacheWritePer1m: number | null;
  reasoningPer1m: number | null;
  outputPer1m: number;
  longContextThreshold: number | null;
  longInputPer1m: number | null;
  longCacheReadPer1m: number | null;
  longCacheWritePer1m: number | null;
  longReasoningPer1m: number | null;
  longOutputPer1m: number | null;
  isCustom: boolean;
}

export interface ChatGptChatPreview {
  id: string;
  title: string;
  turnCount: number;
  modelRaw: string;
  estimatedInput: number;
  estimatedOutput: number;
  estimatedCostUsd: number;
  updatedAt: string;
}

export interface ChatGptPastePreview {
  encodingName: string;
  modelRaw: string;
  estimatedInput: number;
  estimatedOutput: number;
  totalTokens: number;
  estimatedCostUsd: number;
}

export interface AppBootstrapState {
  settings: AppSettings;
  projects: ProjectSummary[];
  adapters: AdapterStatus[];
  dashboard: LiveDashboardPayload;
  snapshots: PricingSnapshot[];
  detectedProcesses: DetectedProcess[];
  runningApps: RunningToolApp[];
  dbPath: string;
}

export interface ExportResult {
  format: string;
  content: string;
  savedPath: string | null;
}
