import { useEffect, useState } from 'react';
import {
  ArrowLeft, ArrowRight, ChevronDown, ChevronRight, Code2, FileJson, FileText,
  Merge, Pencil, Play, Plus, Radio, Scissors, Trash2,
} from 'lucide-react';
import { useI18n } from '../i18n';
import { exportReport, getDetailedReport, pickExportSavePath } from '../lib/api';
import { adapterName, fmtCompact, fmtInt, fmtTimeShort, fmtUsd, naLabel } from '../lib/format';
import type {
  AccuracyFilter, DateRange, DetailedReport, DetectedProcess, LiveDashboardPayload, ProjectSummary, TaskGroup,
} from '../types/tally';
import { AccuracyBadge } from '../components/AccuracyBadge';
import { ProcessRadarPanel } from '../components/ProcessRadarPanel';
import { ReportTotalsCard } from '../components/ReportTotalsCard';
import { TokenMixBar } from '../components/TokenMixBar';

export function LiveTasksView({
  dashboard,
  projects,
  selectedProject,
  range,
  onChangeRange,
  refreshToken,
  onOpenAddModal,
  onQuickTrackProcess,
  onDismissSuggestion,
  onRestoreIgnored,
  onSelectProject,
  onToggleProject,
  onRenameProject,
  onDeleteProject,
  onOpenChatGpt,
  onOpenProcesses,
  onRenameTask,
  onSplitTask,
  onMergeTasks,
}: {
  dashboard: LiveDashboardPayload;
  projects: ProjectSummary[];
  selectedProject: ProjectSummary | null;
  range: DateRange;
  onChangeRange: (r: DateRange) => void;
  refreshToken: number;
  onOpenAddModal: (mode: 'folder' | 'single_session') => void;
  onQuickTrackProcess: (proc: DetectedProcess, mode: 'folder' | 'single_session') => Promise<void>;
  onDismissSuggestion: (key: string) => Promise<void>;
  onRestoreIgnored: () => Promise<void>;
  onSelectProject: (id: string | null) => void;
  onToggleProject: (id: string) => Promise<void>;
  onRenameProject: (id: string, name: string) => Promise<void>;
  onDeleteProject: (id: string) => Promise<void>;
  onOpenChatGpt: () => void;
  onOpenProcesses: () => void;
  onRenameTask: (taskId: string, title: string) => Promise<void>;
  onSplitTask: (taskId: string, eventId: string, title: string) => Promise<void>;
  onMergeTasks: (targetId: string, sourceId: string) => Promise<void>;
}) {
  const { lang, t } = useI18n();
  const [accFilter, setAccFilter] = useState<AccuracyFilter>('all');
  const [report, setReport] = useState<DetailedReport | null>(null);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [editingTaskId, setEditingTaskId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState('');
  const [editingProjName, setEditingProjName] = useState(false);
  const [projNameDraft, setProjNameDraft] = useState('');
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [mergeSourceId, setMergeSourceId] = useState<string | null>(null);
  const [exportNotice, setExportNotice] = useState<string | null>(null);

  useEffect(() => {
    setEditingProjName(false);
    setConfirmDelete(false);
    getDetailedReport(selectedProject?.id ?? null, range, accFilter)
      .then((res) => {
        setReport(res);
        if (selectedProject) {
          const auto: Record<string, boolean> = {};
          res.projects.flatMap((p) => p.tasks).slice(0, 5).forEach((tk) => { auto[tk.id] = true; });
          setExpanded(auto);
        }
      })
      .catch(() => setReport(null));
  }, [selectedProject?.id, range, accFilter, refreshToken]);

  const handleExport = async (format: 'markdown' | 'html' | 'json') => {
    const ext = format === 'markdown' ? 'md' : format;
    const savePath = await pickExportSavePath(`tally-${selectedProject ? 'project' : 'all'}-${range}.${ext}`, ext);
    if (!savePath) return;
    const res = await exportReport({
      projectId: selectedProject?.id ?? null,
      range,
      accuracyFilter: accFilter,
      format,
      lang,
      savePath,
    });
    if (res.savedPath) {
      setExportNotice(`${t.report.exportedOk} ${res.savedPath}`);
      setTimeout(() => setExportNotice(null), 4000);
    }
  };

  // CASE 0: First run — no projects added yet
  if (projects.length === 0) {
    return (
      <div className="space-y-5 pt-2">
        <div className="tactile-card max-w-[520px] mx-auto p-8 text-center space-y-5">
          <div className="space-y-2">
            <h2 className="text-[20px] font-semibold tracking-tight">{t.empty.title}</h2>
            <p className="text-[13px]" style={{ color: 'var(--on-surface-muted)' }}>{t.empty.desc}</p>
          </div>
          <div className="flex flex-col sm:flex-row items-center justify-center gap-2.5">
            <button
              type="button"
              onClick={() => onOpenAddModal('folder')}
              className="w-full sm:w-auto px-5 py-2.5 rounded-full text-[13px] font-semibold cursor-pointer inline-flex items-center justify-center gap-2"
              style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
            >
              <Plus size={14} />{t.empty.addFolderBtn}
            </button>
            <button
              type="button"
              onClick={() => onOpenAddModal('single_session')}
              className="w-full sm:w-auto px-5 py-2.5 rounded-full text-[13px] font-medium cursor-pointer inline-flex items-center justify-center gap-2"
              style={{ backgroundColor: 'transparent', border: '1px solid var(--outline)', color: 'var(--on-surface)' }}
            >
              <Radio size={13} style={{ color: 'var(--accent)' }} />{t.empty.sessionBtn}
            </button>
          </div>
        </div>

        <ProcessRadarPanel
          runningApps={dashboard.runningApps}
          detectedProcesses={dashboard.detectedProcesses}
          ignoredCount={dashboard.ignoredSuggestions.length}
          compact
          onQuickTrack={onQuickTrackProcess}
          onDismiss={onDismissSuggestion}
          onRestoreIgnored={onRestoreIgnored}
          onOpenProject={(id) => onSelectProject(id)}
          onOpenChatGpt={onOpenChatGpt}
          onOpenWhitelist={onOpenProcesses}
        />
      </div>
    );
  }

  const Toolbar = (
    <div className="flex flex-wrap items-center justify-between gap-2.5">
      <div className="flex flex-wrap items-center gap-2">
        <div className="inline-flex items-center gap-0.5 p-1 rounded-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
          {(['today', '7d', '30d', 'all'] as DateRange[]).map((r) => (
            <button
              key={r}
              type="button"
              onClick={() => onChangeRange(r)}
              className="px-3 py-1 rounded-full text-[12px] font-medium cursor-pointer"
              style={{
                backgroundColor: range === r ? 'var(--surface-card)' : 'transparent',
                color: range === r ? 'var(--on-surface)' : 'var(--on-surface-muted)',
                boxShadow: range === r ? 'var(--shadow-pill)' : 'none',
              }}
            >
              {t.ranges[r]}
            </button>
          ))}
        </div>

        <div className="inline-flex items-center gap-0.5 p-1 rounded-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
          {(['all', 'exact', 'estimated'] as AccuracyFilter[]).map((f) => (
            <button
              key={f}
              type="button"
              onClick={() => setAccFilter(f)}
              className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer"
              style={{
                backgroundColor: accFilter === f ? 'var(--surface-card)' : 'transparent',
                color: accFilter === f ? 'var(--on-surface)' : 'var(--on-surface-muted)',
              }}
            >
              {t.accuracy[f]}
            </button>
          ))}
        </div>
      </div>

      <div className="flex items-center gap-1.5">
        <button type="button" onClick={() => handleExport('markdown')} className="px-2.5 py-1.5 rounded-full text-[11px] font-medium cursor-pointer inline-flex items-center gap-1" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)' }}>
          <FileText size={12} />{t.report.exportMd}
        </button>
        <button type="button" onClick={() => handleExport('html')} className="px-2.5 py-1.5 rounded-full text-[11px] font-medium cursor-pointer inline-flex items-center gap-1" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)' }}>
          <Code2 size={12} />{t.report.exportHtml}
        </button>
        <button type="button" onClick={() => handleExport('json')} className="px-3 py-1.5 rounded-full text-[11px] font-semibold cursor-pointer inline-flex items-center gap-1" style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)' }}>
          <FileJson size={12} />{t.report.exportJson}
        </button>
      </div>
    </div>
  );

  // CASE 1: Focused Single Project / Chat Detail View
  if (selectedProject) {
    const projectTasks: TaskGroup[] = report?.projects.flatMap((p) => p.tasks) ?? [];
    const tt = report?.totalTokens;
    const tc = report?.totalCost;
    const primaryTask = projectTasks[0];
    const totalStepsCount = projectTasks.reduce((acc, tk) => acc + tk.steps.length, 0);
    const latestStepTime = primaryTask?.steps[0]?.timestamp;
    const isGeneratingThis =
      dashboard.hero.isGeneratingNow && dashboard.hero.projectId === selectedProject.id;

    return (
      <div className="space-y-4">
        {/* Flat Header */}
        <div className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex flex-wrap items-center gap-2.5 min-w-0 flex-1">
              <button
                type="button"
                onClick={() => onSelectProject(null)}
                title={t.projectHeader.allProjectsBack}
                className="p-2 rounded-full cursor-pointer shrink-0"
                style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
              >
                <ArrowLeft size={14} />
              </button>

              {editingProjName ? (
                <form
                  className="flex items-center gap-2 flex-1 max-w-[420px]"
                  onSubmit={async (e) => {
                    e.preventDefault();
                    const trimmed = projNameDraft.trim();
                    if (trimmed) await onRenameProject(selectedProject.id, trimmed);
                    setEditingProjName(false);
                  }}
                >
                  <input
                    autoFocus
                    value={projNameDraft}
                    onChange={(e) => setProjNameDraft(e.target.value)}
                    className="flex-1 px-3 py-1 rounded-md text-[17px] font-semibold outline-none"
                    style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--accent)', color: 'var(--on-surface)' }}
                  />
                  <button type="submit" className="px-3 py-1 rounded-md text-[12px] font-medium cursor-pointer" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>{t.tasks.save}</button>
                  <button type="button" onClick={() => setEditingProjName(false)} className="px-2 py-1 text-[12px] cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}>{t.tasks.cancel}</button>
                </form>
              ) : (
                <div className="flex items-center gap-2 min-w-0">
                  <h1 className="text-[20px] font-semibold tracking-tight truncate">{selectedProject.name}</h1>
                  <button
                    type="button"
                    title={t.tasks.rename}
                    onClick={() => { setProjNameDraft(selectedProject.name); setEditingProjName(true); }}
                    className="p-1 rounded-md cursor-pointer opacity-60 hover:opacity-100 shrink-0"
                    style={{ color: 'var(--on-surface-muted)' }}
                  >
                    <Pencil size={13} />
                  </button>
                </div>
              )}

              <button
                type="button"
                onClick={() => onToggleProject(selectedProject.id)}
                className="px-2.5 py-1 rounded-full text-[11px] font-semibold cursor-pointer inline-flex items-center gap-1.5 shrink-0"
                style={{
                  backgroundColor: selectedProject.status === 'active' ? 'var(--sage-tint)' : 'var(--surface-low)',
                  border: selectedProject.status === 'active' ? '1px solid var(--sage-border)' : '1px solid var(--outline)',
                  color: selectedProject.status === 'active' ? 'var(--sage)' : 'var(--on-surface-muted)',
                }}
              >
                <span
                  className="w-2 h-2 rounded-full"
                  style={{
                    backgroundColor: selectedProject.status === 'active' ? 'var(--sage)' : 'transparent',
                    border: selectedProject.status === 'active' ? 'none' : '1.5px solid var(--on-surface-muted)',
                  }}
                />
                {selectedProject.status === 'active' ? t.projectHeader.trackingOn : t.projectHeader.trackingPaused}
              </button>
            </div>

            {confirmDelete ? (
              <div className="flex items-center gap-1.5 shrink-0">
                <button
                  type="button"
                  onClick={() => { setConfirmDelete(false); onDeleteProject(selectedProject.id); }}
                  className="px-3 py-1.5 rounded-full text-[12px] font-semibold cursor-pointer"
                  style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                >
                  {t.whitelist.confirmDeleteShort}
                </button>
                <button
                  type="button"
                  onClick={() => setConfirmDelete(false)}
                  className="px-2.5 py-1.5 rounded-full text-[12px] cursor-pointer"
                  style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
                >
                  {t.tasks.cancel}
                </button>
              </div>
            ) : (
              <button
                type="button"
                title={t.whitelist.remove}
                onClick={() => setConfirmDelete(true)}
                className="p-2 rounded-full cursor-pointer opacity-65 hover:opacity-100 shrink-0"
                style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
              >
                <Trash2 size={14} />
              </button>
            )}
          </div>

          {Toolbar}
          {exportNotice && (
            <div className="px-4 py-2 rounded-[10px] font-mono-num text-[12px]" style={{ backgroundColor: 'var(--sage-tint)', border: '1px solid var(--sage-border)', color: 'var(--sage)' }}>
              {exportNotice}
            </div>
          )}
        </div>

        {/* Empty state for this project */}
        {projectTasks.length === 0 ? (
          <div className="tactile-card p-10 text-center space-y-4">
            {selectedProject.eventCount > 0 ? (
              <>
                <div className="space-y-1">
                  <p className="text-[14px] font-medium">{t.projectHeader.hasOtherRangeHint}</p>
                  <p className="font-mono-num text-[16px] font-semibold" style={{ color: 'var(--accent)' }}>
                    {fmtInt(selectedProject.totalTokens, lang)} {t.hero.tokens} · {fmtUsd(selectedProject.totalCostUsd)}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => onChangeRange('all')}
                  className="px-5 py-2 rounded-full text-[13px] font-semibold cursor-pointer"
                  style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                >
                  {t.projectHeader.showAllTime}
                </button>
              </>
            ) : (
              <>
                <p className="text-[13px]" style={{ color: 'var(--on-surface-muted)' }}>
                  {selectedProject.status === 'paused' ? t.projectHeader.pausedEmptyHint : t.empty.noEventsDesc}
                </p>
                <div className="flex flex-wrap items-center justify-center gap-2">
                  {selectedProject.status === 'paused' && (
                    <button
                      type="button"
                      onClick={() => onToggleProject(selectedProject.id)}
                      className="px-4 py-2 rounded-full text-[12px] font-semibold cursor-pointer inline-flex items-center gap-1.5"
                      style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                    >
                      <Play size={12} />{t.projectHeader.turnOn}
                    </button>
                  )}
                  {confirmDelete ? (
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => { setConfirmDelete(false); onDeleteProject(selectedProject.id); }}
                        className="px-4 py-2 rounded-full text-[12px] font-semibold cursor-pointer"
                        style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                      >
                        {t.whitelist.confirmDeleteShort}
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmDelete(false)}
                        className="px-3 py-2 rounded-full text-[12px] cursor-pointer"
                        style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
                      >
                        {t.tasks.cancel}
                      </button>
                    </div>
                  ) : (
                    <button
                      type="button"
                      onClick={() => setConfirmDelete(true)}
                      className="px-4 py-2 rounded-full text-[12px] font-medium cursor-pointer inline-flex items-center gap-1.5"
                      style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline)', color: 'var(--on-surface)' }}
                    >
                      <Trash2 size={12} />{t.projectHeader.deleteEmpty}
                    </button>
                  )}
                </div>
              </>
            )}
          </div>
        ) : (
          <>
            {/* 4 Clean Metric Tiles */}
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <div className="tactile-card p-4 space-y-2">
                <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.overview.metricTokens}</div>
                <div className="font-mono-num text-[24px] font-semibold leading-none">{fmtInt(tt?.grandTotal ?? 0, lang)}</div>
                <TokenMixBar
                  inputUncached={tt?.inputUncached ?? 0}
                  cachedRead={tt?.cachedReadAvailable ? tt.cachedRead : null}
                  cachedWrite={tt?.cachedWriteAvailable ? tt.cachedWrite : null}
                  reasoningTokens={tt?.reasoningAvailable ? tt.reasoningTokens : null}
                  outputTokens={tt?.outputTokens ?? 0}
                  height={4}
                />
                <div className="font-mono-num text-[10px] flex flex-wrap gap-x-2" style={{ color: 'var(--on-surface-muted)' }}>
                  <span>In {fmtCompact(tt?.inputUncached ?? 0, lang)}</span>
                  <span>CR {tt?.cachedReadAvailable ? fmtCompact(tt.cachedRead, lang) : naLabel(lang)}</span>
                  <span>Out {fmtCompact(tt?.outputTokens ?? 0, lang)}</span>
                </div>
              </div>

              <div className="tactile-card p-4 space-y-2">
                <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.overview.metricApi}</div>
                <div className="flex items-center gap-2">
                  <span className="font-mono-num text-[24px] font-semibold leading-none">{fmtUsd(tc?.grandTotalUsd ?? 0)}</span>
                  {primaryTask && <AccuracyBadge accuracy={primaryTask.accuracy} />}
                </div>
                {(tc?.cacheSavingsUsd ?? 0) > 0 && (
                  <div className="font-mono-num text-[11px]" style={{ color: 'var(--sage)' }}>
                    -{fmtUsd(tc?.cacheSavingsUsd ?? 0)} {t.tasks.cachedPct}
                  </div>
                )}
              </div>

              <div className="tactile-card p-4 space-y-2">
                <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.overview.metricModel}</div>
                <div className="text-[15px] font-semibold leading-snug truncate" title={primaryTask?.primaryModel}>
                  {primaryTask?.primaryModel ?? '—'}
                </div>
                <div className="flex flex-wrap items-center gap-1.5 text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
                  {primaryTask && (
                    <span className="px-2 py-0.5 rounded-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
                      {adapterName(primaryTask.primaryAdapter)}
                    </span>
                  )}
                  {primaryTask?.primaryEffort && (
                    <span className="font-mono-num px-2 py-0.5 rounded-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
                      {primaryTask.primaryEffort}
                    </span>
                  )}
                </div>
              </div>

              <div className="tactile-card p-4 space-y-2">
                <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.overview.metricSteps}</div>
                <div className="font-mono-num text-[24px] font-semibold leading-none">{totalStepsCount}</div>
                <div className="font-mono-num text-[11px]" style={{ color: isGeneratingThis ? 'var(--accent)' : 'var(--on-surface-muted)' }}>
                  {isGeneratingThis ? t.app.generating : latestStepTime ? fmtTimeShort(latestStepTime) : '—'}
                </div>
              </div>
            </div>

            {/* Auto-expanded Tasks & Step-by-Step Table */}
            <div className="space-y-3">
              {projectTasks.map((task) => {
                const isOpen = !!expanded[task.id];
                const isEditing = editingTaskId === task.id;
                const mergeCandidates = projectTasks.filter((other) => other.id !== task.id);
                return (
                  <div key={task.id} className="tactile-card overflow-hidden">
                    <div className="px-4 py-3 flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0 flex-1">
                        <button
                          type="button"
                          onClick={() => setExpanded((prev) => ({ ...prev, [task.id]: !prev[task.id] }))}
                          className="p-1 rounded-md cursor-pointer"
                          style={{ backgroundColor: 'var(--surface-high)', color: 'var(--on-surface-muted)' }}
                        >
                          {isOpen ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
                        </button>
                        {isEditing ? (
                          <form
                            className="flex items-center gap-2 flex-1 max-w-[360px]"
                            onSubmit={async (e) => { e.preventDefault(); await onRenameTask(task.id, editTitle); setEditingTaskId(null); }}
                          >
                            <input autoFocus value={editTitle} onChange={(e) => setEditTitle(e.target.value)} className="flex-1 px-2.5 py-1 rounded-md text-[13px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--accent)', color: 'var(--on-surface)' }} />
                            <button type="submit" className="px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>{t.tasks.save}</button>
                            <button type="button" onClick={() => setEditingTaskId(null)} className="px-2 py-1 text-[11px] cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}>{t.tasks.cancel}</button>
                          </form>
                        ) : (
                          <span onClick={() => setExpanded((prev) => ({ ...prev, [task.id]: !prev[task.id] }))} className="text-[14px] font-semibold truncate cursor-pointer">
                            {task.title}
                          </span>
                        )}
                        <button
                          type="button"
                          title={t.tasks.rename}
                          onClick={() => { setEditingTaskId(task.id); setEditTitle(task.title); }}
                          className="p-1 rounded-md cursor-pointer opacity-60 hover:opacity-100 shrink-0"
                          style={{ color: 'var(--on-surface-muted)' }}
                        >
                          <Pencil size={12} />
                        </button>
                        {mergeCandidates.length > 0 && (
                          <div className="relative">
                            <button
                              type="button"
                              title={t.tasks.mergeWith}
                              onClick={() => setMergeSourceId(mergeSourceId === task.id ? null : task.id)}
                              className="p-1 rounded-md cursor-pointer opacity-60 hover:opacity-100"
                              style={{ color: 'var(--on-surface-muted)' }}
                            >
                              <Merge size={12} />
                            </button>
                            {mergeSourceId === task.id && (
                              <div className="fixed sm:absolute left-0 top-7 z-30 w-56 p-2 rounded-[12px] space-y-1" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline)', boxShadow: 'var(--shadow-card)' }}>
                                <div className="px-2 py-1 text-[10px] font-semibold" style={{ color: 'var(--on-surface-muted)' }}>{t.tasks.pickMergeTarget}</div>
                                {mergeCandidates.map((cand) => (
                                  <button key={cand.id} type="button" onClick={async () => { await onMergeTasks(cand.id, task.id); setMergeSourceId(null); }} className="w-full text-left px-2 py-1.5 rounded-md text-[12px] truncate cursor-pointer" style={{ backgroundColor: 'var(--surface-low)', color: 'var(--on-surface)' }}>{cand.title}</button>
                                ))}
                              </div>
                            )}
                          </div>
                        )}
                      </div>

                      <div className="flex items-center gap-3 font-mono-num text-[12px] shrink-0">
                        <span style={{ color: 'var(--on-surface-muted)' }}>{fmtInt(task.totalTokens, lang)}</span>
                        <span className="font-semibold">{fmtUsd(task.costTotalUsd)}</span>
                        <AccuracyBadge accuracy={task.accuracy} />
                      </div>
                    </div>

                    {isOpen && (
                      <div className="overflow-x-auto" style={{ borderTop: '1px solid var(--outline-variant)', backgroundColor: 'var(--surface-low)' }}>
                        <table className="w-full text-[11px] font-mono-num">
                          <thead>
                            <tr style={{ color: 'var(--on-surface-muted)', borderBottom: '1px solid var(--outline-variant)' }}>
                              <th className="py-2 px-4 text-left font-medium">{t.overview.colTime}</th>
                              <th className="py-2 px-2 text-left font-medium">{t.overview.colStep}</th>
                              <th className="py-2 px-2 text-left font-medium">{t.report.colModel}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colInput}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colCacheR}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colCacheW}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colRsn}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colOutput}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colTotal}</th>
                              <th className="py-2 px-2 text-right font-medium">{t.report.colCost}</th>
                              <th className="py-2 px-3 text-right font-medium">{t.report.colAcc}</th>
                            </tr>
                          </thead>
                          <tbody>
                            {task.steps.map((s, idx) => (
                              <tr key={s.id} style={{ borderTop: idx > 0 ? '1px solid var(--outline-variant)' : 'none' }}>
                                <td className="py-2 px-4 whitespace-nowrap" style={{ color: 'var(--on-surface-muted)' }}>{fmtTimeShort(s.timestamp)}</td>
                                <td className="py-2 px-2 whitespace-nowrap">
                                  <span className="inline-flex items-center gap-1.5">
                                    <span>{s.stepLabel ?? `#${idx + 1}`}</span>
                                    {idx > 0 && idx < task.steps.length - 1 && (
                                      <button
                                        type="button"
                                        title={t.tasks.splitHere}
                                        onClick={() => onSplitTask(task.id, s.id, `${task.title} (2)`)}
                                        className="p-0.5 rounded opacity-50 hover:opacity-100 cursor-pointer"
                                        style={{ color: 'var(--on-surface-muted)' }}
                                      >
                                        <Scissors size={10} />
                                      </button>
                                    )}
                                  </span>
                                </td>
                                <td className="py-2 px-2 whitespace-nowrap" style={{ color: 'var(--on-surface-muted)' }}>
                                  {s.modelCanonical}{s.reasoningEffort ? ` · ${s.reasoningEffort}` : ''}
                                </td>
                                <td className="py-2 px-2 text-right">{fmtInt(s.inputUncached, lang)}</td>
                                <td className="py-2 px-2 text-right">{fmtInt(s.cachedRead, lang)}</td>
                                <td className="py-2 px-2 text-right">{fmtInt(s.cachedWrite, lang)}</td>
                                <td className="py-2 px-2 text-right">{fmtInt(s.reasoningTokens, lang)}</td>
                                <td className="py-2 px-2 text-right">{fmtInt(s.outputTokens, lang)}</td>
                                <td className="py-2 px-2 text-right font-medium">{fmtInt(s.totalTokens, lang)}</td>
                                <td className="py-2 px-2 text-right font-semibold">{fmtUsd(s.costTotalUsd)}</td>
                                <td className="py-2 px-3 text-right"><AccuracyBadge accuracy={s.accuracy} /></td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>

            {report && <ReportTotalsCard report={report} range={range} />}
          </>
        )}
      </div>
    );
  }

  // CASE 2: All Projects Overview
  const reportByProjId = new Map((report?.projects ?? []).map((rp) => [rp.projectId, rp]));
  const totalInReport = report?.totalTokens.grandTotal ?? 0;

  return (
    <div className="space-y-4">
      {dashboard.hero.isGeneratingNow && dashboard.hero.projectName && (
        <button
          type="button"
          onClick={() => dashboard.hero.projectId && onSelectProject(dashboard.hero.projectId)}
          className="w-full px-4 py-2.5 rounded-[12px] flex flex-wrap items-center justify-between gap-2 text-[12px] cursor-pointer"
          style={{ backgroundColor: 'var(--accent-soft)', border: '1px solid var(--accent)', color: 'var(--on-surface)' }}
        >
          <span className="inline-flex items-center gap-2 font-medium">
            <span className="w-2 h-2 rounded-[2px] animate-pulse" style={{ backgroundColor: 'var(--accent)' }} />
            <span>{t.overview.liveNow}</span>
            <strong>{dashboard.hero.projectName}</strong>
            {dashboard.hero.model && (
              <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
                {adapterName(dashboard.hero.adapter ?? '')} · {dashboard.hero.model}{dashboard.hero.reasoningEffort ? ` · ${dashboard.hero.reasoningEffort}` : ''}
              </span>
            )}
          </span>
          <ArrowRight size={13} style={{ color: 'var(--accent)' }} />
        </button>
      )}

      {Toolbar}
      {exportNotice && (
        <div className="px-4 py-2 rounded-[10px] font-mono-num text-[12px]" style={{ backgroundColor: 'var(--sage-tint)', border: '1px solid var(--sage-border)', color: 'var(--sage)' }}>
          {exportNotice}
        </div>
      )}

      {/* Clickable Projects Table */}
      <section className="tactile-card overflow-hidden">
        <div className="px-5 py-2.5 flex items-center justify-between text-[11px] font-semibold tracking-[0.06em]" style={{ backgroundColor: 'var(--surface-low)', borderBottom: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}>
          <span>{t.overview.projectsList}</span>
          <span className="font-mono-num">{projects.length}</span>
        </div>

        <div className="overflow-x-auto">
          <table className="w-full text-[13px]">
            <thead>
              <tr className="text-[11px]" style={{ color: 'var(--on-surface-muted)', borderBottom: '1px solid var(--outline-variant)' }}>
                <th className="py-2.5 px-5 text-left font-medium">{t.overview.colProject}</th>
                <th className="py-2.5 px-3 text-left font-medium">{t.overview.colStatus}</th>
                <th className="py-2.5 px-3 text-left font-medium">{t.overview.colTools}</th>
                <th className="py-2.5 px-3 text-right font-medium">{t.overview.colSteps}</th>
                <th className="py-2.5 px-3 text-right font-medium">{t.overview.colTokens}</th>
                <th className="py-2.5 px-3 text-right font-medium">{t.overview.colCost}</th>
                <th className="py-2.5 px-5 text-right font-medium" />
              </tr>
            </thead>
            <tbody>
              {projects.map((p, idx) => {
                const rp = reportByProjId.get(p.id);
                const stepCount = rp ? rp.tasks.reduce((acc, tk) => acc + tk.steps.length, 0) : 0;
                const tokens = rp?.totalTokens ?? 0;
                const cost = rp?.costTotalUsd ?? 0;
                const isActive = p.status === 'active';
                return (
                  <tr
                    key={p.id}
                    onClick={() => onSelectProject(p.id)}
                    className="cursor-pointer transition-colors hover:bg-[var(--surface-low)]"
                    style={{ borderTop: idx > 0 ? '1px solid var(--outline-variant)' : 'none' }}
                  >
                    <td className="py-3 px-5 font-medium">
                      <span className="inline-flex items-center gap-2">
                        <span
                          className="w-2 h-2 rounded-[2px] shrink-0"
                          style={{
                            backgroundColor: isActive ? 'var(--accent)' : 'transparent',
                            border: isActive ? 'none' : '1.5px solid var(--on-surface-muted)',
                          }}
                        />
                        <span className="truncate max-w-[320px]">{p.name}</span>
                      </span>
                    </td>
                    <td className="py-3 px-3 text-[11px] font-mono-num" style={{ color: isActive ? 'var(--sage)' : 'var(--on-surface-muted)' }}>
                      {isActive ? t.whitelist.on : t.whitelist.off}
                    </td>
                    <td className="py-3 px-3 text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>
                      {p.enabledAdapters.map(adapterName).join(', ')}
                    </td>
                    <td className="py-3 px-3 text-right font-mono-num text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>
                      {stepCount}
                    </td>
                    <td className="py-3 px-3 text-right font-mono-num text-[12px]">
                      {fmtInt(tokens, lang)}
                    </td>
                    <td className="py-3 px-3 text-right font-mono-num font-semibold">
                      {fmtUsd(cost)}
                    </td>
                    <td className="py-3 px-5 text-right">
                      <span className="inline-flex items-center gap-1 text-[12px] font-medium" style={{ color: 'var(--accent)' }}>
                        <span>{t.overview.openDetails}</span>
                        <ArrowRight size={13} />
                      </span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>

      {report && totalInReport > 0 ? (
        <ReportTotalsCard report={report} range={range} />
      ) : (
        <div className="tactile-card p-6 text-center text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>
          {t.overview.emptyAllProjects}
        </div>
      )}
    </div>
  );
}
