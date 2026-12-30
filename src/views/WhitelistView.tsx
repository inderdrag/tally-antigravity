import { useState } from 'react';
import { Database, Folder, Pencil, Plus, Radio, Trash2, X } from 'lucide-react';
import { ProcessRadarPanel } from '../components/ProcessRadarPanel';
import { useI18n } from '../i18n';
import { adapterName, fmtInt, fmtUsd } from '../lib/format';
import type { DetectedProcess, ProjectSummary, RunningToolApp } from '../types/tally';

export function WhitelistView({
  projects,
  runningApps,
  detectedProcesses,
  ignoredCount,
  dbPath,
  onToggleProject,
  onRenameProject,
  onDeleteProject,
  onOpenProject,
  onOpenAddModal,
  onQuickTrackProcess,
  onDismissSuggestion,
  onRestoreIgnored,
  onOpenChatGpt,
}: {
  projects: ProjectSummary[];
  runningApps: RunningToolApp[];
  detectedProcesses: DetectedProcess[];
  ignoredCount: number;
  dbPath: string;
  onToggleProject: (id: string) => void;
  onRenameProject: (id: string, name: string) => Promise<void>;
  onDeleteProject: (id: string) => void;
  onOpenProject: (id: string) => void;
  onOpenAddModal: (mode: 'folder' | 'single_session') => void;
  onQuickTrackProcess: (proc: DetectedProcess, mode: 'folder' | 'single_session') => Promise<void>;
  onDismissSuggestion: (key: string) => Promise<void>;
  onRestoreIgnored: () => Promise<void>;
  onOpenChatGpt: () => void;
}) {
  const { lang, t } = useI18n();
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editName, setEditName] = useState('');
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const activeCount = projects.filter((p) => p.status === 'active').length;

  return (
    <div className="space-y-4 max-w-[980px]">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-[19px] font-semibold tracking-tight">{t.whitelist.title}</h1>
          <p className="text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>{t.whitelist.subtitle}</p>
        </div>
        <button
          type="button"
          onClick={() => onOpenAddModal('folder')}
          className="px-4 py-2 rounded-full text-[12px] font-semibold cursor-pointer inline-flex items-center gap-1.5"
          style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)' }}
        >
          <Plus size={13} />{t.sidebar.addProject}
        </button>
      </div>

      <ProcessRadarPanel
        runningApps={runningApps}
        detectedProcesses={detectedProcesses}
        ignoredCount={ignoredCount}
        compact={false}
        onQuickTrack={onQuickTrackProcess}
        onDismiss={onDismissSuggestion}
        onRestoreIgnored={onRestoreIgnored}
        onOpenProject={onOpenProject}
        onOpenChatGpt={onOpenChatGpt}
      />

      <div className="flex items-center justify-between pt-2">
        <span className="text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
          {t.whitelist.listHeading} ({projects.length})
        </span>
        <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
          {activeCount} {t.whitelist.activeCount} · {projects.length - activeCount} {t.whitelist.pausedCount}
        </span>
      </div>

      <div className="space-y-2">
        {projects.map((p) => {
          const isActive = p.status === 'active';
          return (
            <div key={p.id} className="tactile-card px-4 py-3 flex flex-wrap items-center justify-between gap-3">
              <div className="flex items-center gap-2.5 min-w-0 flex-1">
                <span
                  className="w-2 h-2 rounded-[2px] shrink-0"
                  style={{
                    backgroundColor: isActive ? 'var(--accent)' : 'transparent',
                    border: isActive ? 'none' : '1.5px solid var(--on-surface-muted)',
                  }}
                />
                {editingId === p.id ? (
                  <form
                    className="flex items-center gap-2 flex-1 max-w-[360px]"
                    onSubmit={async (e) => {
                      e.preventDefault();
                      const trimmed = editName.trim();
                      if (trimmed) await onRenameProject(p.id, trimmed);
                      setEditingId(null);
                    }}
                  >
                    <input autoFocus value={editName} onChange={(e) => setEditName(e.target.value)} className="flex-1 px-2.5 py-1 rounded-md text-[13px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--accent)', color: 'var(--on-surface)' }} />
                    <button type="submit" className="px-2.5 py-1 rounded-md text-[11px] font-medium cursor-pointer" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>{t.tasks.save}</button>
                    <button type="button" onClick={() => setEditingId(null)} className="px-2 py-1 text-[11px] cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}>{t.tasks.cancel}</button>
                  </form>
                ) : (
                  <>
                    <button type="button" onClick={() => onOpenProject(p.id)} className="text-[14px] font-semibold truncate cursor-pointer hover:underline text-left">
                      {p.name}
                    </button>
                    <button
                      type="button"
                      title={t.tasks.rename}
                      onClick={() => { setEditingId(p.id); setEditName(p.name); }}
                      className="p-1 rounded-md cursor-pointer opacity-60 hover:opacity-100 shrink-0"
                      style={{ color: 'var(--on-surface-muted)' }}
                    >
                      <Pencil size={12} />
                    </button>
                  </>
                )}
                <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] shrink-0" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}>
                  {p.trackMode === 'folder' ? <Folder size={10} /> : <Radio size={10} />}
                  {p.trackMode === 'folder' ? t.whitelist.folderScope : t.whitelist.sessionScope}
                </span>
                <span className="hidden md:inline font-mono-num text-[11px] truncate" style={{ color: 'var(--on-surface-muted)' }}>
                  {p.enabledAdapters.map(adapterName).join(', ')}
                </span>
              </div>

              <div className="flex items-center gap-2.5 shrink-0">
                <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
                  {fmtInt(p.totalTokens, lang)} · {fmtUsd(p.totalCostUsd)}
                </span>
                <button
                  type="button"
                  onClick={() => onOpenProject(p.id)}
                  className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer"
                  style={{ backgroundColor: 'var(--surface-high)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }}
                >
                  {t.whitelist.openProject}
                </button>
                <button
                  type="button"
                  onClick={() => onToggleProject(p.id)}
                  title={isActive ? t.whitelist.on : t.whitelist.off}
                  className="relative w-8 h-4.5 rounded-full cursor-pointer transition-colors"
                  style={{ backgroundColor: isActive ? 'var(--accent)' : 'var(--outline)' }}
                >
                  <span className="absolute top-[2px] w-3.5 h-3.5 rounded-full bg-white transition-all" style={{ left: isActive ? '16px' : '2px' }} />
                </button>
                {confirmDeleteId === p.id ? (
                  <div className="flex items-center gap-1">
                    <button
                      type="button"
                      onClick={() => { setConfirmDeleteId(null); onDeleteProject(p.id); }}
                      className="px-2.5 py-1 rounded-full text-[11px] font-semibold cursor-pointer"
                      style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                    >
                      {t.whitelist.confirmDeleteShort}
                    </button>
                    <button
                      type="button"
                      title={t.tasks.cancel}
                      onClick={() => setConfirmDeleteId(null)}
                      className="p-1 rounded-full cursor-pointer opacity-75 hover:opacity-100"
                      style={{ color: 'var(--on-surface-muted)' }}
                    >
                      <X size={13} />
                    </button>
                  </div>
                ) : (
                  <button
                    type="button"
                    title={t.whitelist.remove}
                    onClick={() => setConfirmDeleteId(p.id)}
                    className="p-1.5 rounded-md cursor-pointer opacity-60 hover:opacity-100"
                    style={{ color: 'var(--on-surface-muted)' }}
                  >
                    <Trash2 size={13} />
                  </button>
                )}
              </div>
            </div>
          );
        })}
      </div>

      <div className="flex items-center gap-2 font-mono-num text-[11px] pt-1" style={{ color: 'var(--on-surface-muted)' }}>
        <Database size={12} /><span>{t.whitelist.dbLocation} {dbPath}</span>
      </div>
    </div>
  );
}
