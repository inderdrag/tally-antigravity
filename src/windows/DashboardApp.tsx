import { useCallback, useEffect, useState } from 'react';
import { AppWindow, Pause, Play, RefreshCw } from 'lucide-react';
import { AddProjectModal } from '../components/AddProjectModal';
import { Sidebar } from '../components/Sidebar';
import { I18nProvider, useI18n } from '../i18n';
import {
  addProject, clearIgnoredSuggestions, deleteProject, dismissSuggestion, getAppState,
  listenStateChanges, listPricingSnapshots, mergeTasks, renameTask, splitTask,
  toggleMiniWidget, toggleProjectStatus, triggerRescan, updateProject, updateSettings,
} from '../lib/api';
import type { AppBootstrapState, AppSettings, DateRange, DetectedProcess, NewProjectRequest, TabId } from '../types/tally';
import { ChatGptImportView } from '../views/ChatGptImportView';
import { LiveTasksView } from '../views/LiveTasksView';
import { PricingView } from '../views/PricingView';
import { WhitelistView } from '../views/WhitelistView';

export function DashboardApp() {
  const [state, setState] = useState<AppBootstrapState | null>(null);
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [range, setRange] = useState<DateRange>('7d');
  const [tab, setTab] = useState<TabId>('live');
  const [modalMode, setModalMode] = useState<'folder' | 'single_session' | null>(null);
  const [refreshToken, setRefreshToken] = useState(0);

  const load = useCallback(async (projId: string | null = selectedProjectId, rng: DateRange = range) => {
    setState(await getAppState(projId, rng));
    setRefreshToken((n) => n + 1);
  }, [selectedProjectId, range]);

  useEffect(() => { load(selectedProjectId, range); }, [selectedProjectId, range, load]);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    listenStateChanges(() => { load(selectedProjectId, range); }).then((fn) => { unlisten = fn; });
    return () => { if (unlisten) unlisten(); };
  }, [selectedProjectId, range, load]);

  useEffect(() => {
    const theme = state?.settings.theme ?? 'dark';
    document.documentElement.classList.toggle('dark', theme === 'dark');
    document.documentElement.lang = state?.settings.language ?? 'ru';
  }, [state?.settings.theme, state?.settings.language]);

  const handleUpdateSettings = async (next: AppSettings) => {
    setState((prev) => (prev ? { ...prev, settings: next } : prev));
    await updateSettings(next);
  };
  const handleAddProject = async (req: NewProjectRequest) => {
    const created = await addProject(req);
    setSelectedProjectId(created.id);
    setTab('live');
    await load(created.id, range);
  };
  const handleQuickTrackProcess = async (proc: DetectedProcess, mode: 'folder' | 'single_session') => {
    await handleAddProject(
      mode === 'folder' && proc.projectPath
        ? { name: proc.projectLabel, rootPath: proc.projectPath, trackMode: 'folder', sessionFilter: [], enabledAdapters: ['antigravity', 'claude_code', 'opencode', 'codex', 'chatgpt'], groupingMode: 'session_branch', metadataOnly: true, scanExisting: true }
        : { name: proc.sessionTitle ?? proc.projectLabel, rootPath: proc.projectPath, trackMode: 'single_session', sessionFilter: [proc.sessionId], enabledAdapters: [proc.adapter], groupingMode: 'session_branch', metadataOnly: true, scanExisting: true },
    );
  };

  if (!state) {
    return (
      <div className="min-h-screen flex items-center justify-center font-mono-num text-[13px]" style={{ backgroundColor: 'var(--surface)', color: 'var(--on-surface-muted)' }}>
        Loading Tally…
      </div>
    );
  }

  return (
    <I18nProvider lang={state.settings.language}>
      <DashboardShell
        state={state} tab={tab} setTab={setTab} range={range} setRange={setRange}
        selectedProjectId={selectedProjectId} setSelectedProjectId={setSelectedProjectId}
        modalMode={modalMode} setModalMode={setModalMode} refreshToken={refreshToken}
        onUpdateSettings={handleUpdateSettings}
        onAddProject={handleAddProject}
        onQuickTrackProcess={handleQuickTrackProcess}
        onToggleProject={async (id) => { await toggleProjectStatus(id); await load(selectedProjectId, range); }}
        onRenameProject={async (id, name) => { await updateProject({ id, name }); await load(selectedProjectId, range); }}
        onDeleteProject={async (id) => { await deleteProject(id); const np = selectedProjectId === id ? null : selectedProjectId; setSelectedProjectId(np); await load(np, range); }}
        onDismissSuggestion={async (key) => { await dismissSuggestion(key); await load(selectedProjectId, range); }}
        onRestoreIgnored={async () => { await clearIgnoredSuggestions(); await load(selectedProjectId, range); }}
        onRefresh={() => load(selectedProjectId, range)}
        onSnapshotsChanged={async () => { const snaps = await listPricingSnapshots(); setState((prev) => (prev ? { ...prev, snapshots: snaps } : prev)); }}
      />
    </I18nProvider>
  );
}

function DashboardShell({
  state, tab, setTab, range, setRange, selectedProjectId, setSelectedProjectId, modalMode, setModalMode,
  refreshToken, onUpdateSettings, onAddProject, onQuickTrackProcess, onToggleProject, onRenameProject, onDeleteProject,
  onDismissSuggestion, onRestoreIgnored, onRefresh, onSnapshotsChanged,
}: {
  state: AppBootstrapState; tab: TabId; setTab: (t: TabId) => void; range: DateRange; setRange: (r: DateRange) => void;
  selectedProjectId: string | null; setSelectedProjectId: (id: string | null) => void;
  modalMode: 'folder' | 'single_session' | null; setModalMode: (m: 'folder' | 'single_session' | null) => void;
  refreshToken: number; onUpdateSettings: (s: AppSettings) => Promise<void>; onAddProject: (req: NewProjectRequest) => Promise<void>;
  onQuickTrackProcess: (proc: DetectedProcess, mode: 'folder' | 'single_session') => Promise<void>;
  onToggleProject: (id: string) => Promise<void>; onRenameProject: (id: string, name: string) => Promise<void>; onDeleteProject: (id: string) => Promise<void>;
  onDismissSuggestion: (key: string) => Promise<void>; onRestoreIgnored: () => Promise<void>;
  onRefresh: () => Promise<void>; onSnapshotsChanged: () => Promise<void>;
}) {
  const { t } = useI18n();
  const [rescanning, setRescanning] = useState(false);
  const untrackedCount = state.dashboard.detectedProcesses.filter((p) => p.matchedProjectId === null && !p.isIgnored).length;
  const selectedProject = state.projects.find((p) => p.id === selectedProjectId) ?? null;

  const handleSelectProject = (id: string | null) => {
    setSelectedProjectId(id);
    setTab('live');
  };

  const handleRescan = async () => {
    setRescanning(true);
    try {
      await triggerRescan();
      await onRefresh();
    } finally {
      setTimeout(() => setRescanning(false), 350);
    }
  };

  const tabs: { id: TabId; label: string; badge?: number; dot?: string }[] = [
    { id: 'live', label: t.tabs.live },
    { id: 'whitelist', label: t.tabs.whitelist, badge: untrackedCount > 0 ? untrackedCount : undefined },
    { id: 'pricing', label: t.tabs.pricing },
    { id: 'chatgpt', label: t.tabs.chatgpt, dot: 'var(--est-ochre)' },
  ];

  const statusText = state.settings.globalPaused
    ? t.app.paused
    : state.dashboard.hero.isGeneratingNow
      ? t.app.generating
      : state.dashboard.hero.isTrackingActive
        ? t.app.live
        : t.app.idle;

  return (
    <div className="min-h-screen flex" style={{ backgroundColor: 'var(--surface)' }}>
      <Sidebar
        projects={state.projects}
        selectedProjectId={selectedProjectId}
        onSelectProject={handleSelectProject}
        onToggleProject={onToggleProject}
        onDeleteProject={onDeleteProject}
        onOpenAddModal={setModalMode}
        onOpenWidget={() => { toggleMiniWidget().catch(() => {}); }}
        onNavigateTab={setTab}
        adapters={state.adapters}
        settings={state.settings}
        onUpdateSettings={onUpdateSettings}
      />

      <main className="flex-1 min-w-0 px-6 pb-8 pt-0 overflow-y-auto tally-scroll">
        <header
          className="sticky top-0 z-20 -mx-6 px-6 py-3 flex flex-wrap items-center justify-between gap-3 mb-5"
          style={{ backgroundColor: 'var(--surface)', borderBottom: '1px solid var(--outline-variant)' }}
        >
          <nav
            aria-label="Workspace Tabs"
            className="inline-flex flex-wrap items-center gap-1 p-1 rounded-full"
            style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}
          >
            {tabs.map((item) => {
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setTab(item.id)}
                  className="px-3.5 py-1.5 rounded-full text-[12px] font-medium cursor-pointer transition-all inline-flex items-center gap-1.5"
                  style={{
                    backgroundColor: active ? 'var(--surface-card)' : 'transparent',
                    color: active ? 'var(--on-surface)' : 'var(--on-surface-muted)',
                    border: active ? '1px solid var(--outline-variant)' : '1px solid transparent',
                    boxShadow: active ? 'var(--shadow-pill)' : 'none',
                  }}
                >
                  {active && <span className="w-1.5 h-1.5 rounded-[1px]" style={{ backgroundColor: item.dot ?? 'var(--accent)' }} />}
                  <span>{item.label}</span>
                  {item.badge !== undefined && (
                    <span
                      className="font-mono-num px-1.5 py-0 rounded-full text-[10px] font-semibold leading-[16px]"
                      style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>

          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={handleRescan}
              title={t.hero.rescan}
              className="p-2 rounded-full cursor-pointer"
              style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
            >
              <RefreshCw size={13} className={rescanning ? 'animate-spin' : ''} />
            </button>
            <button
              type="button"
              onClick={() => onUpdateSettings({ ...state.settings, globalPaused: !state.settings.globalPaused })}
              className="px-3 py-1.5 rounded-full text-[12px] font-medium cursor-pointer inline-flex items-center gap-1.5"
              style={{
                backgroundColor: state.settings.globalPaused ? 'var(--accent)' : 'var(--surface-card)',
                border: state.settings.globalPaused ? '1px solid var(--accent)' : '1px solid var(--outline-variant)',
                color: state.settings.globalPaused ? '#FFFFFF' : 'var(--on-surface)',
              }}
            >
              {state.settings.globalPaused ? <Play size={12} /> : <Pause size={12} />}
              <span>{state.settings.globalPaused ? t.hero.resume : t.hero.pause}</span>
            </button>
            <button
              type="button"
              onClick={() => { toggleMiniWidget().catch(() => {}); }}
              title={t.hero.popOut}
              className="p-2 rounded-full cursor-pointer"
              style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
            >
              <AppWindow size={13} />
            </button>
            <div className="pl-2 flex items-center gap-1.5 font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
              <span
                className={`w-2 h-2 rounded-[2px] ${state.dashboard.hero.isGeneratingNow ? 'animate-pulse' : ''}`}
                style={{
                  backgroundColor: state.dashboard.hero.isTrackingActive ? 'var(--accent)' : 'transparent',
                  border: state.dashboard.hero.isTrackingActive ? 'none' : '1.5px solid var(--on-surface-muted)',
                }}
              />
              <span>{statusText}</span>
            </div>
          </div>
        </header>

        <div className="max-w-[1160px] mx-auto space-y-5">
          {tab === 'live' && (
            <LiveTasksView
              dashboard={state.dashboard}
              projects={state.projects}
              selectedProject={selectedProject}
              range={range}
              onChangeRange={setRange}
              refreshToken={refreshToken}
              onOpenAddModal={setModalMode}
              onQuickTrackProcess={onQuickTrackProcess}
              onDismissSuggestion={onDismissSuggestion}
              onRestoreIgnored={onRestoreIgnored}
              onSelectProject={handleSelectProject}
              onToggleProject={onToggleProject}
              onRenameProject={onRenameProject}
              onDeleteProject={onDeleteProject}
              onOpenChatGpt={() => setTab('chatgpt')}
              onOpenProcesses={() => setTab('whitelist')}
              onRenameTask={async (tid, title) => { await renameTask(tid, title); await onRefresh(); }}
              onSplitTask={async (tid, evId, title) => { await splitTask(tid, evId, title); await onRefresh(); }}
              onMergeTasks={async (targetId, sourceId) => { await mergeTasks(targetId, sourceId); await onRefresh(); }}
            />
          )}

          {tab === 'whitelist' && (
            <WhitelistView
              projects={state.projects}
              runningApps={state.runningApps}
              detectedProcesses={state.dashboard.detectedProcesses}
              ignoredCount={state.dashboard.ignoredSuggestions.length}
              dbPath={state.dbPath}
              onToggleProject={onToggleProject}
              onRenameProject={onRenameProject}
              onDeleteProject={onDeleteProject}
              onOpenProject={handleSelectProject}
              onOpenAddModal={setModalMode}
              onQuickTrackProcess={onQuickTrackProcess}
              onDismissSuggestion={onDismissSuggestion}
              onRestoreIgnored={onRestoreIgnored}
              onOpenChatGpt={() => setTab('chatgpt')}
            />
          )}

          {tab === 'pricing' && (
            <PricingView
              snapshots={state.snapshots}
              activeSnapshotId={state.settings.activePricingSnapshotId}
              settings={state.settings}
              onSelectSnapshot={(id) => onUpdateSettings({ ...state.settings, activePricingSnapshotId: id })}
              onUpdateSettings={onUpdateSettings}
              onSnapshotsChanged={onSnapshotsChanged}
            />
          )}

          {tab === 'chatgpt' && (
            <ChatGptImportView
              projects={state.projects}
              selectedProjectId={selectedProjectId}
              onImported={onRefresh}
            />
          )}
        </div>
      </main>

      {modalMode && (
        <AddProjectModal
          initialMode={modalMode}
          adapters={state.adapters}
          onClose={() => setModalMode(null)}
          onCreate={onAddProject}
        />
      )}
    </div>
  );
}
