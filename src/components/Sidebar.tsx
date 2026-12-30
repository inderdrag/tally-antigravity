import { useState } from 'react';
import { AppWindow, Layers, Lock, Moon, Plus, Sun, Trash2, X } from 'lucide-react';
import { useI18n } from '../i18n';
import { fmtUsd } from '../lib/format';
import type { AdapterStatus, AppSettings, ProjectSummary, TabId } from '../types/tally';
import { TallyLogo } from './TallyLogo';

export function Sidebar({
  projects,
  selectedProjectId,
  onSelectProject,
  onToggleProject,
  onDeleteProject,
  onOpenAddModal,
  onOpenWidget,
  onNavigateTab,
  adapters,
  settings,
  onUpdateSettings,
}: {
  projects: ProjectSummary[];
  selectedProjectId: string | null;
  onSelectProject: (id: string | null) => void;
  onToggleProject: (id: string) => void;
  onDeleteProject: (id: string) => Promise<void> | void;
  onOpenAddModal: (mode: 'folder' | 'single_session') => void;
  onOpenWidget: () => void;
  onNavigateTab: (tab: TabId) => void;
  adapters: AdapterStatus[];
  settings: AppSettings;
  onUpdateSettings: (next: AppSettings) => void;
}) {
  const { t } = useI18n();
  const [confirmDeleteId, setConfirmDeleteId] = useState<string | null>(null);
  const readyCount = adapters.filter((a) => a.detected).length;
  const totalCost = projects.reduce((acc, p) => acc + p.totalCostUsd, 0);
  const adapterTooltip = `${readyCount}/${adapters.length} ${t.sidebar.ready}: ${adapters.map((a) => a.label).join(', ')}`;

  return (
    <aside
      className="w-[268px] shrink-0 h-screen sticky top-0 flex flex-col justify-between select-none"
      style={{ backgroundColor: 'var(--surface-low)', borderRight: '1px solid var(--outline-variant)' }}
    >
      <div className="flex flex-col min-h-0 flex-1 overflow-hidden">
        {/* Clean Brand Header */}
        <div className="px-4 pt-4 pb-3 flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => { onSelectProject(null); onNavigateTab('live'); }}
            className="flex items-center gap-2.5 text-left cursor-pointer"
          >
            <TallyLogo size={26} />
            <span className="text-[16px] font-semibold tracking-tight" style={{ color: 'var(--on-surface)' }}>
              Tally
            </span>
          </button>

          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => onUpdateSettings({ ...settings, language: settings.language === 'ru' ? 'en' : 'ru' })}
              className="font-mono-num px-2 py-1 rounded-md text-[11px] font-medium cursor-pointer"
              style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }}
            >
              {settings.language.toUpperCase()}
            </button>
            <button
              type="button"
              onClick={() => onUpdateSettings({ ...settings, theme: settings.theme === 'dark' ? 'light' : 'dark' })}
              title={settings.theme === 'dark' ? t.sidebar.themeLight : t.sidebar.themeDark}
              className="p-1.5 rounded-md cursor-pointer"
              style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }}
            >
              {settings.theme === 'dark' ? <Sun size={13} /> : <Moon size={13} />}
            </button>
          </div>
        </div>

        {/* Section Heading */}
        <div className="px-4 pb-2 flex items-center justify-between">
          <span className="text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
            {t.sidebar.projects}
          </span>
          <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
            {projects.length}
          </span>
        </div>

        {/* Projects & Chats List */}
        <div className="px-3 flex-1 overflow-y-auto tally-scroll space-y-1.5 pb-3">
          {projects.length > 0 && (
            <button
              type="button"
              onClick={() => onSelectProject(null)}
              className="w-full flex items-center justify-between px-3 py-2 rounded-[10px] text-[13px] cursor-pointer transition-all"
              style={{
                backgroundColor: selectedProjectId === null ? 'var(--surface-card)' : 'transparent',
                border: selectedProjectId === null ? '1px solid var(--outline-variant)' : '1px solid transparent',
                boxShadow: selectedProjectId === null ? 'var(--shadow-pill)' : 'none',
                color: 'var(--on-surface)',
              }}
            >
              <span className="flex items-center gap-2 font-medium truncate">
                <Layers size={13} style={{ color: 'var(--on-surface-muted)' }} />
                {t.sidebar.allProjects}
              </span>
              <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
                {fmtUsd(totalCost)}
              </span>
            </button>
          )}

          {projects.length === 0 ? (
            <div className="px-3 py-4 rounded-[12px] text-[12px] text-center" style={{ border: '1px dashed var(--outline-variant)', color: 'var(--on-surface-muted)' }}>
              {t.sidebar.noProjectsShort}
            </div>
          ) : (
            projects.map((p) => {
              const isSelected = selectedProjectId === p.id;
              const isActive = p.status === 'active';
              return (
                <div
                  key={p.id}
                  onClick={() => { setConfirmDeleteId(null); onSelectProject(p.id); }}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { setConfirmDeleteId(null); onSelectProject(p.id); } }}
                  className="group px-3 py-2.5 rounded-[12px] cursor-pointer transition-all space-y-1"
                  style={{
                    backgroundColor: isSelected ? 'var(--surface-card)' : 'transparent',
                    border: isSelected ? '1px solid var(--accent)' : '1px solid var(--outline-variant)',
                    boxShadow: isSelected ? 'var(--shadow-pill)' : 'none',
                    opacity: isActive || isSelected ? 1 : 0.72,
                  }}
                >
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0 flex-1">
                      <span
                        className="w-2 h-2 rounded-[2px] shrink-0"
                        style={{
                          backgroundColor: isActive ? 'var(--accent)' : 'transparent',
                          border: isActive ? 'none' : '1.5px solid var(--on-surface-muted)',
                        }}
                      />
                      <span className="text-[13px] font-medium truncate" style={{ color: 'var(--on-surface)' }} title={p.rootPath ?? p.name}>
                        {p.name}
                      </span>
                    </div>
                    <button
                      type="button"
                      onClick={(e) => { e.stopPropagation(); onToggleProject(p.id); }}
                      title={isActive ? t.whitelist.on : t.whitelist.off}
                      className="relative w-7 h-4 rounded-full cursor-pointer transition-colors shrink-0"
                      style={{ backgroundColor: isActive ? 'var(--accent)' : 'var(--outline)' }}
                    >
                      <span className="absolute top-[2px] w-3 h-3 rounded-full bg-white transition-all" style={{ left: isActive ? '14px' : '2px' }} />
                    </button>
                  </div>
                  <div className="pl-4 font-mono-num text-[11px] flex items-center justify-between gap-1.5" style={{ color: 'var(--on-surface-muted)' }}>
                    {confirmDeleteId === p.id ? (
                      <div className="flex items-center gap-1.5 w-full justify-end">
                        <button
                          type="button"
                          onClick={(e) => { e.stopPropagation(); setConfirmDeleteId(null); onDeleteProject(p.id); }}
                          className="px-2 py-0.5 rounded-full text-[10px] font-semibold cursor-pointer"
                          style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                        >
                          {t.whitelist.confirmDeleteShort}
                        </button>
                        <button
                          type="button"
                          title={t.tasks.cancel}
                          onClick={(e) => { e.stopPropagation(); setConfirmDeleteId(null); }}
                          className="p-0.5 rounded-full cursor-pointer opacity-75 hover:opacity-100"
                          style={{ color: 'var(--on-surface-muted)' }}
                        >
                          <X size={12} />
                        </button>
                      </div>
                    ) : (
                      <>
                        <span className="truncate flex items-center gap-1.5">
                          {p.eventCount > 0 ? (
                            <span>{fmtUsd(p.totalCostUsd)} · {p.eventCount} {t.sidebar.stepsShort}</span>
                          ) : (
                            <span>{t.sidebar.emptyProject} · $0.00</span>
                          )}
                          {!isActive && <span style={{ color: 'var(--est-ochre)' }}>· {t.sidebar.pausedTag}</span>}
                        </span>
                        <button
                          type="button"
                          title={t.whitelist.remove}
                          onClick={(e) => { e.stopPropagation(); setConfirmDeleteId(p.id); }}
                          className={`p-1 rounded-md cursor-pointer shrink-0 transition-opacity hover:!opacity-100 ${isSelected ? 'opacity-70' : 'opacity-0 group-hover:opacity-75'}`}
                          style={{ color: 'var(--on-surface-muted)' }}
                        >
                          <Trash2 size={12} />
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      </div>

      {/* Slim Footer: Single Primary Button + 1-line utility strip */}
      <div className="px-3 py-3 space-y-2.5" style={{ borderTop: '1px solid var(--outline-variant)' }}>
        <button
          type="button"
          onClick={() => onOpenAddModal('folder')}
          className="w-full py-2.5 px-3 rounded-full text-[13px] font-semibold cursor-pointer flex items-center justify-center gap-1.5"
          style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)', boxShadow: 'var(--shadow-pill)' }}
        >
          <Plus size={14} />
          <span>{t.sidebar.addProject}</span>
        </button>

        <div className="px-1 flex items-center justify-between text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
          <button
            type="button"
            onClick={onOpenWidget}
            className="inline-flex items-center gap-1.5 cursor-pointer hover:opacity-100 opacity-85"
          >
            <AppWindow size={12} />
            <span>{t.sidebar.openWidget}</span>
          </button>
          <span className="inline-flex items-center gap-1" title={adapterTooltip}>
            <Lock size={11} />
            <span>{t.app.localOnly}</span>
          </span>
        </div>
      </div>
    </aside>
  );
}
