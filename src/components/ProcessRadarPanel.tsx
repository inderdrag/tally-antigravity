import { useState } from 'react';
import { Check, ChevronDown, ChevronUp, Pause, Radio, RotateCcw, X } from 'lucide-react';
import { useI18n } from '../i18n';
import { adapterName } from '../lib/format';
import type { DetectedProcess, RunningToolApp } from '../types/tally';

export function ProcessRadarPanel({
  runningApps,
  detectedProcesses,
  ignoredCount,
  compact = false,
  defaultCollapsed = false,
  onQuickTrack,
  onDismiss,
  onRestoreIgnored,
  onOpenProject,
  onOpenChatGpt,
  onOpenWhitelist,
}: {
  runningApps: RunningToolApp[];
  detectedProcesses: DetectedProcess[];
  ignoredCount: number;
  compact?: boolean;
  defaultCollapsed?: boolean;
  onQuickTrack: (proc: DetectedProcess, mode: 'folder' | 'single_session') => Promise<void>;
  onDismiss: (suggestionKey: string) => Promise<void>;
  onRestoreIgnored: () => Promise<void>;
  onOpenProject: (projectId: string) => void;
  onOpenChatGpt: () => void;
  onOpenWhitelist?: () => void;
}) {
  const { t } = useI18n();
  const [busyKey, setBusyKey] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState<boolean>(defaultCollapsed);

  const handleTrack = async (proc: DetectedProcess, mode: 'folder' | 'single_session') => {
    const key = `${proc.adapter}:${proc.sessionId}`;
    if (busyKey === key) return;
    setBusyKey(key);
    try {
      await onQuickTrack(proc, mode);
    } finally {
      setBusyKey(null);
    }
  };

  const fmtAgo = (secs: number) => {
    if (secs <= 10) return t.radar.justNow;
    if (secs < 60) return `${secs} ${t.radar.secAgo}`;
    if (secs < 3600) return `${Math.floor(secs / 60)} ${t.radar.minAgo}`;
    return `${Math.floor(secs / 3600)} ${t.radar.hourAgo}`;
  };

  const untracked = detectedProcesses.filter(
    (p) => p.matchedProjectId === null && !p.isIgnored,
  );
  const tracked = detectedProcesses.filter((p) => p.matchedProjectId !== null);
  const visibleUntracked = compact ? untracked.slice(0, 4) : untracked;
  const anyRunning = runningApps.some((a) => a.isRunning);

  if (compact && !anyRunning && untracked.length === 0) {
    return null;
  }

  // Sleek single-row collapsed mode when shown on All Projects alongside existing projects
  if (compact && collapsed) {
    const runningOnly = runningApps.filter((a) => a.isRunning);
    return (
      <section className="tactile-card px-4 py-2.5 flex flex-wrap items-center justify-between gap-2.5">
        <div className="flex flex-wrap items-center gap-2 min-w-0">
          <Radio size={13} style={{ color: 'var(--accent)' }} />
          <span className="text-[12px] font-semibold" style={{ color: 'var(--on-surface)' }}>
            {t.radar.title}
          </span>
          <div className="flex flex-wrap items-center gap-1.5">
            {runningOnly.map((app) => (
              <span
                key={app.adapter}
                className="px-2 py-0.5 rounded-full text-[10px] font-mono-num inline-flex items-center gap-1"
                style={{
                  backgroundColor: 'var(--surface-low)',
                  border: '1px solid var(--outline-variant)',
                  color: app.adapter === 'chatgpt' ? 'var(--est-ochre)' : 'var(--sage)',
                }}
              >
                <span
                  className="w-1.5 h-1.5 rounded-[1px]"
                  style={{ backgroundColor: app.adapter === 'chatgpt' ? 'var(--est-ochre)' : 'var(--sage)' }}
                />
                {app.label}
              </span>
            ))}
          </div>
        </div>

        <button
          type="button"
          onClick={() => setCollapsed(false)}
          className="px-3 py-1 rounded-full text-[11px] font-medium cursor-pointer inline-flex items-center gap-1.5 transition-all"
          style={{
            backgroundColor: untracked.length > 0 ? 'var(--accent-soft)' : 'var(--surface-low)',
            border: untracked.length > 0 ? '1px solid var(--accent)' : '1px solid var(--outline-variant)',
            color: untracked.length > 0 ? 'var(--accent)' : 'var(--on-surface-muted)',
          }}
        >
          {untracked.length > 0 && (
            <span className="font-mono-num font-semibold">{untracked.length}</span>
          )}
          <span>{t.radar.expandProposals}</span>
          <ChevronDown size={12} />
        </button>
      </section>
    );
  }

  return (
    <section className="tactile-card p-4 space-y-3.5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <Radio size={13} style={{ color: 'var(--accent)' }} />
            <h3 className="text-[13px] font-semibold" style={{ color: 'var(--on-surface)' }}>
              {t.radar.title}
            </h3>
          </div>
          {!compact && (
            <p className="text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>
              {t.radar.subtitle}
            </p>
          )}
        </div>

        <div className="flex items-center gap-2">
          {!compact && ignoredCount > 0 && (
            <button
              type="button"
              onClick={onRestoreIgnored}
              className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer inline-flex items-center gap-1"
              style={{
                backgroundColor: 'var(--surface-low)',
                border: '1px solid var(--outline-variant)',
                color: 'var(--on-surface-muted)',
              }}
            >
              <RotateCcw size={11} />
              {t.radar.restoreDismissed} ({ignoredCount})
            </button>
          )}
          {compact && untracked.length > visibleUntracked.length && onOpenWhitelist && (
            <button
              type="button"
              onClick={onOpenWhitelist}
              className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer"
              style={{
                backgroundColor: 'var(--surface-low)',
                border: '1px solid var(--outline-variant)',
                color: 'var(--on-surface)',
              }}
            >
              {t.radar.showAllProposals} ({untracked.length})
            </button>
          )}
          {compact && (
            <button
              type="button"
              onClick={() => setCollapsed(true)}
              className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer inline-flex items-center gap-1"
              style={{
                backgroundColor: 'var(--surface-low)',
                border: '1px solid var(--outline-variant)',
                color: 'var(--on-surface-muted)',
              }}
            >
              <span>{t.radar.collapseProposals}</span>
              <ChevronUp size={12} />
            </button>
          )}
        </div>
      </div>

      {/* Row 1: Currently Running AI Apps Strip */}
      <div className="flex flex-wrap items-center gap-2">
        {runningApps.map((app) => {
          const isChatGpt = app.adapter === 'chatgpt';
          const interactive = isChatGpt && app.isRunning;
          return (
            <button
              key={app.adapter}
              type="button"
              onClick={interactive ? onOpenChatGpt : undefined}
              title={
                app.isRunning
                  ? `${app.label}: ${app.processNames.join(', ')}`
                  : `${app.label}: ${t.radar.stopped}`
              }
              className={`px-3 py-1.5 rounded-full text-[11px] inline-flex items-center gap-2 transition-all ${
                interactive ? 'cursor-pointer hover:opacity-90' : 'cursor-default'
              }`}
              style={{
                backgroundColor: app.isRunning ? 'var(--surface-high)' : 'var(--surface-low)',
                border: app.isRunning
                  ? isChatGpt
                    ? '1px dashed var(--est-ochre)'
                    : '1px solid var(--outline)'
                  : '1px solid var(--outline-variant)',
                opacity: app.isRunning ? 1 : 0.62,
                color: app.isRunning ? 'var(--on-surface)' : 'var(--on-surface-muted)',
              }}
            >
              <span
                className={`w-2 h-2 rounded-[2px] shrink-0 ${
                  app.isRunning && !isChatGpt ? 'animate-pulse' : ''
                }`}
                style={{
                  backgroundColor: !app.isRunning
                    ? 'transparent'
                    : isChatGpt
                      ? 'var(--est-ochre)'
                      : 'var(--sage)',
                  border: app.isRunning ? 'none' : '1.5px solid var(--on-surface-muted)',
                }}
              />
              <span className="font-medium">{app.label}</span>
              <span
                className="font-mono-num text-[10px]"
                style={{
                  color: !app.isRunning
                    ? 'var(--on-surface-muted)'
                    : isChatGpt
                      ? 'var(--est-ochre)'
                      : 'var(--sage)',
                }}
              >
                {!app.isRunning
                  ? t.radar.stopped
                  : isChatGpt
                    ? `${t.radar.running} · ${t.radar.chatgptHint}`
                    : `${t.radar.running}${app.activeSessionCount > 0 ? ` · ${app.activeSessionCount}` : ''}`}
              </span>
              {interactive && (
                <span className="underline text-[10px] font-medium" style={{ color: 'var(--est-ochre)' }}>
                  {t.radar.openEstimator}
                </span>
              )}
            </button>
          );
        })}
      </div>

      {/* Row 2: Unwhitelisted Actionable Proposals */}
      {visibleUntracked.length > 0 ? (
        <div className="space-y-2 pt-1">
          <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
            {t.radar.proposalsHeading} ({untracked.length})
          </div>
          <div className="space-y-1.5">
            {visibleUntracked.map((proc) => (
              <div
                key={`${proc.adapter}:${proc.sessionId}`}
                className="px-3.5 py-2.5 rounded-[12px] flex flex-wrap items-center justify-between gap-2.5"
                style={{
                  backgroundColor: 'var(--surface-low)',
                  border: proc.isGenerating
                    ? '1px solid var(--accent)'
                    : '1px solid var(--outline-variant)',
                }}
              >
                <div className="flex flex-wrap items-center gap-2 min-w-0">
                  <span
                    className={`w-2 h-2 rounded-[2px] shrink-0 ${proc.isGenerating ? 'animate-pulse' : ''}`}
                    style={{ backgroundColor: 'var(--accent)' }}
                  />
                  <span
                    className="px-2 py-0.5 rounded-full text-[11px] font-medium"
                    style={{
                      backgroundColor: 'var(--surface-card)',
                      border: '1px solid var(--outline-variant)',
                      color: 'var(--on-surface)',
                    }}
                  >
                    {adapterName(proc.adapter)}
                  </span>
                  <span
                    className="font-mono-num px-2 py-0.5 rounded-full text-[11px]"
                    style={{
                      backgroundColor: 'var(--surface-card)',
                      border: '1px solid var(--outline-variant)',
                      color: 'var(--on-surface)',
                    }}
                  >
                    {proc.modelCanonical}
                    {proc.reasoningEffort ? ` · ${proc.reasoningEffort}` : ''}
                  </span>
                  <span
                    className="text-[12px] font-medium truncate max-w-[300px]"
                    style={{ color: 'var(--on-surface)' }}
                    title={[proc.sessionTitle, proc.projectPath, proc.sessionId].filter(Boolean).join('\n')}
                  >
                    {proc.projectLabel}
                    {proc.sessionTitle && proc.sessionTitle !== proc.projectLabel && (
                      <span className="font-normal" style={{ color: 'var(--on-surface-muted)' }}>
                        {' · '}{proc.sessionTitle}
                      </span>
                    )}
                  </span>
                  <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>
                    {fmtAgo(proc.secondsAgo)}
                  </span>
                  {proc.isGenerating && (
                    <span
                      className="font-mono-num px-2 py-0.5 rounded-full text-[10px] font-semibold"
                      style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                    >
                      {t.app.generating}
                    </span>
                  )}
                </div>

                <div className="flex items-center gap-1.5 shrink-0">
                  {proc.projectPath && (
                    <button
                      type="button"
                      disabled={busyKey === `${proc.adapter}:${proc.sessionId}`}
                      onClick={() => handleTrack(proc, 'folder')}
                      className="px-3 py-1 rounded-full text-[11px] font-semibold cursor-pointer transition-opacity hover:opacity-90 disabled:opacity-50"
                      style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}
                    >
                      {t.radar.trackProject}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={busyKey === `${proc.adapter}:${proc.sessionId}`}
                    onClick={() => handleTrack(proc, 'single_session')}
                    className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer disabled:opacity-50"
                    style={{
                      backgroundColor: 'var(--surface-card)',
                      border: '1px solid var(--outline)',
                      color: 'var(--on-surface)',
                    }}
                  >
                    {t.radar.sessionOnly}
                  </button>
                  <button
                    type="button"
                    title={t.radar.dismiss}
                    onClick={() => onDismiss(proc.suggestionKey)}
                    className="p-1.5 rounded-full cursor-pointer opacity-60 hover:opacity-100"
                    style={{ color: 'var(--on-surface-muted)' }}
                  >
                    <X size={13} />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </div>
      ) : (
        !compact && (
          <div className="text-[12px] pt-1" style={{ color: 'var(--on-surface-muted)' }}>
            {t.radar.noProposals}
          </div>
        )
      )}

      {/* Row 3: Already Tracked Active / Paused Processes (full mode) */}
      {!compact && tracked.length > 0 && (
        <div className="space-y-1.5 pt-1">
          <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
            {t.radar.trackedActiveHeading} ({tracked.length})
          </div>
          <div className="flex flex-wrap gap-2">
            {tracked.map((proc) => {
              const isPaused = proc.matchedProjectStatus === 'paused';
              return (
                <button
                  key={`tr:${proc.adapter}:${proc.sessionId}`}
                  type="button"
                  onClick={() => proc.matchedProjectId && onOpenProject(proc.matchedProjectId)}
                  className="px-3 py-1.5 rounded-full text-[11px] cursor-pointer inline-flex items-center gap-1.5"
                  style={{
                    backgroundColor: isPaused ? 'var(--surface-low)' : 'var(--sage-tint)',
                    border: isPaused ? '1px solid var(--outline-variant)' : '1px solid var(--sage-border)',
                    color: isPaused ? 'var(--on-surface-muted)' : 'var(--sage)',
                  }}
                >
                  {isPaused ? <Pause size={11} /> : <Check size={11} />}
                  <span className="font-medium">{proc.matchedProjectName ?? proc.projectLabel}</span>
                  <span className="font-mono-num opacity-80">
                    {adapterName(proc.adapter)} · {proc.modelCanonical}
                    {isPaused ? ` · ${t.radar.pausedInList}` : ''}
                  </span>
                </button>
              );
            })}
          </div>
        </div>
      )}
    </section>
  );
}
