import { useEffect, useState } from 'react';
import { FolderOpen, Lock, Radio, X } from 'lucide-react';
import { useI18n } from '../i18n';
import { listRecentSessions, pickFolderDialog } from '../lib/api';
import { ALL_ADAPTERS, adapterName } from '../lib/format';
import type { ActiveSessionInfo, AdapterId, AdapterStatus, NewProjectRequest } from '../types/tally';

export function AddProjectModal({
  initialMode,
  adapters,
  onClose,
  onCreate,
}: {
  initialMode: 'folder' | 'single_session';
  adapters: AdapterStatus[];
  onClose: () => void;
  onCreate: (req: NewProjectRequest) => Promise<void>;
}) {
  const { t } = useI18n();
  const [mode, setMode] = useState<'folder' | 'single_session'>(initialMode);
  const [folderPath, setFolderPath] = useState('');
  const [displayName, setDisplayName] = useState('');
  const [userEditedName, setUserEditedName] = useState(false);
  const [selectedAdapters, setSelectedAdapters] = useState<AdapterId[]>([...ALL_ADAPTERS]);
  const [groupingMode, setGroupingMode] = useState<'session_branch' | 'pause_30m'>('session_branch');
  const [scanExisting, setScanExisting] = useState(true);
  const [sessions, setSessions] = useState<ActiveSessionInfo[]>([]);
  const [selectedSessionKey, setSelectedSessionKey] = useState('');
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    if (mode === 'single_session') listRecentSessions().then(setSessions).catch(() => setSessions([]));
  }, [mode]);

  const toggleAdapter = (id: AdapterId) => setSelectedAdapters((prev) => prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]);
  const handleBrowse = async () => {
    const picked = await pickFolderDialog();
    if (picked) {
      setFolderPath(picked);
      if (!userEditedName) {
        const parts = picked.replace(/\\/g, '/').split('/').filter(Boolean);
        setDisplayName(parts[parts.length - 1] ?? '');
      }
    }
  };
  const canSubmit = selectedAdapters.length > 0 && (mode === 'folder' ? folderPath.trim().length > 0 : selectedSessionKey.length > 0);
  const handleSubmit = async () => {
    if (!canSubmit || submitting) return;
    setSubmitting(true);
    try {
      if (mode === 'folder') {
        await onCreate({ name: displayName.trim(), rootPath: folderPath.trim(), trackMode: 'folder', sessionFilter: [], enabledAdapters: selectedAdapters, groupingMode, metadataOnly: true, scanExisting });
      } else {
        const sess = sessions.find((s) => `${s.adapter}:${s.sessionId}` === selectedSessionKey);
        if (!sess) return;
        await onCreate({ name: displayName.trim() || sess.label, rootPath: sess.projectPath, trackMode: 'single_session', sessionFilter: [sess.sessionId], enabledAdapters: [sess.adapter], groupingMode, metadataOnly: true, scanExisting: true });
      }
      onClose();
    } finally { setSubmitting(false); }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4" style={{ backgroundColor: 'rgba(0,0,0,0.55)', backdropFilter: 'blur(3px)' }} onClick={onClose}>
      <div className="w-full max-w-[540px] tactile-card p-6 space-y-5 max-h-[90vh] overflow-y-auto tally-scroll" onClick={(e) => e.stopPropagation()}>
        <div className="flex items-start justify-between gap-4">
          <div>
            <h2 className="text-[17px] font-semibold tracking-tight" style={{ color: 'var(--on-surface)' }}>{t.modal.title}</h2>
            <p className="text-[12px] mt-0.5" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.subtitle}</p>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded-lg cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}><X size={16} /></button>
        </div>

        <div className="grid grid-cols-2 p-1 rounded-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
          {(['folder', 'single_session'] as const).map((m) => (
            <button key={m} type="button" onClick={() => setMode(m)} className="py-2 rounded-full text-[12px] font-medium cursor-pointer"
                    style={{ backgroundColor: mode === m ? 'var(--surface-card)' : 'transparent', color: mode === m ? 'var(--on-surface)' : 'var(--on-surface-muted)', boxShadow: mode === m ? 'var(--shadow-pill)' : 'none' }}>
              {m === 'folder' ? t.modal.tabFolder : t.modal.tabSession}
            </button>
          ))}
        </div>

        {mode === 'folder' ? (
          <div className="space-y-3">
            <div>
              <label className="block text-[11px] font-semibold tracking-[0.06em] mb-1.5" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.folderLabel}</label>
              <div className="flex gap-2">
                <input type="text" value={folderPath} onChange={(e) => setFolderPath(e.target.value)} placeholder="C:\Projects\my-app" className="font-mono-num flex-1 px-3 py-2 rounded-[10px] text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }} />
                <button type="button" onClick={handleBrowse} className="px-3.5 py-2 rounded-[10px] text-[12px] font-medium cursor-pointer inline-flex items-center gap-1.5" style={{ backgroundColor: 'var(--surface-high)', border: '1px solid var(--outline)', color: 'var(--on-surface)' }}>
                  <FolderOpen size={13} />{t.modal.browse}
                </button>
              </div>
            </div>
            <div>
              <label className="block text-[11px] font-semibold tracking-[0.06em] mb-1.5" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.displayName}</label>
              <input type="text" value={displayName} onChange={(e) => { setUserEditedName(true); setDisplayName(e.target.value); }} placeholder={t.modal.displayNamePlaceholder} className="w-full px-3 py-2 rounded-[10px] text-[13px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }} />
            </div>
          </div>
        ) : (
          <div className="space-y-2">
            <label className="block text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.pickSession}</label>
            <div className="max-h-[200px] overflow-y-auto tally-scroll space-y-1.5 pr-1">
              {sessions.length === 0 ? (
                <div className="p-4 rounded-[12px] text-[12px] text-center" style={{ border: '1px dashed var(--outline-variant)', color: 'var(--on-surface-muted)' }}>{t.modal.noSessions}</div>
              ) : sessions.map((s) => {
                const k = `${s.adapter}:${s.sessionId}`;
                const active = selectedSessionKey === k;
                return (
                  <button key={k} type="button" onClick={() => { setSelectedSessionKey(k); if (!userEditedName) setDisplayName(s.label); }}
                          className="w-full text-left px-3 py-2.5 rounded-[12px] cursor-pointer flex items-center justify-between gap-2"
                          style={{ backgroundColor: active ? 'var(--accent-soft)' : 'var(--surface-low)', border: active ? '1px solid var(--accent)' : '1px solid var(--outline-variant)' }}>
                    <div className="min-w-0">
                      <div className="text-[12px] font-medium flex items-center gap-2" style={{ color: 'var(--on-surface)' }}>
                        <Radio size={11} className="shrink-0" style={{ color: 'var(--accent)' }} /><span className="truncate">{s.label}</span>
                      </div>
                      <div className="font-mono-num text-[11px] mt-0.5 truncate" style={{ color: 'var(--on-surface-muted)' }}>{adapterName(s.adapter)}{s.modelRaw ? ` · ${s.modelRaw}` : ''} · #{s.sessionId.slice(0, 8)}</div>
                    </div>
                    {s.eventCountHint > 0 && <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{s.eventCountHint}</span>}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {mode === 'folder' && (
          <div>
            <div className="flex items-center justify-between mb-2">
              <span className="text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.toolsLabel}</span>
              <span className="text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.autoDetected}</span>
            </div>
            <div className="grid grid-cols-2 gap-2">
              {adapters.map((a) => {
                const checked = selectedAdapters.includes(a.id);
                const statusText = a.mode === 'import' ? t.modal.importMode : !a.detected ? t.modal.notFound : a.mode === 'sqlite_ro' ? t.modal.sqliteReady : t.modal.logReady;
                return (
                  <button key={a.id} type="button" onClick={() => toggleAdapter(a.id)} className={`p-3 rounded-[12px] text-left cursor-pointer ${a.id === 'chatgpt' ? 'col-span-2' : ''}`}
                          style={{ backgroundColor: checked ? 'var(--surface-high)' : 'var(--surface-low)', border: checked ? '1px solid var(--accent)' : '1px solid var(--outline-variant)' }}>
                    <div className="flex items-center justify-between gap-2">
                      <span className="text-[12px] font-medium" style={{ color: 'var(--on-surface)' }}>{a.label}</span>
                      <span className="font-mono-num text-[10px] px-1.5 py-0.5 rounded-full"
                            style={{ color: a.mode === 'import' ? 'var(--est-ochre)' : a.detected ? 'var(--sage)' : 'var(--on-surface-muted)', backgroundColor: a.mode === 'import' ? 'var(--est-tint)' : a.detected ? 'var(--sage-tint)' : 'transparent', border: a.mode === 'import' ? '1px dashed var(--est-ochre)' : 'none' }}>
                        {statusText}
                      </span>
                    </div>
                  </button>
                );
              })}
            </div>
          </div>
        )}

        <div>
          <span className="block text-[11px] font-semibold tracking-[0.06em] mb-2" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.groupingLabel}</span>
          <div className="flex gap-2">
            {(['session_branch', 'pause_30m'] as const).map((g) => (
              <button key={g} type="button" onClick={() => setGroupingMode(g)} className="px-3 py-1.5 rounded-full text-[12px] font-medium cursor-pointer"
                      style={{ backgroundColor: groupingMode === g ? 'var(--surface-high)' : 'transparent', border: groupingMode === g ? '1px solid var(--accent)' : '1px solid var(--outline-variant)', color: groupingMode === g ? 'var(--on-surface)' : 'var(--on-surface-muted)' }}>
                {g === 'session_branch' ? t.modal.groupSessionBranch : t.modal.groupPause30}
              </button>
            ))}
          </div>
        </div>

        <div className="space-y-2.5">
          <div className="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-[12px]" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
            <div className="flex items-center gap-2 text-[12px]" style={{ color: 'var(--on-surface)' }}><Lock size={13} style={{ color: 'var(--sage)' }} /><span>{t.modal.privacyToggle}</span></div>
            <div className="w-7 h-4 rounded-full relative shrink-0" style={{ backgroundColor: 'var(--accent)' }}><span className="absolute top-[2px] left-[14px] w-3 h-3 rounded-full bg-white" /></div>
          </div>
          {mode === 'folder' && (
            <label className="flex items-center gap-2 text-[12px] cursor-pointer px-1" style={{ color: 'var(--on-surface-muted)' }}>
              <input type="checkbox" checked={scanExisting} onChange={(e) => setScanExisting(e.target.checked)} className="accent-[#C8521A]" />
              <span>{t.modal.scanExisting}</span>
            </label>
          )}
        </div>

        <div className="flex items-center justify-end gap-2.5 pt-1">
          <button type="button" onClick={onClose} className="px-4 py-2 rounded-full text-[13px] font-medium cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}>{t.modal.cancel}</button>
          <button type="button" disabled={!canSubmit || submitting} onClick={handleSubmit} className="px-5 py-2 rounded-full text-[13px] font-semibold cursor-pointer disabled:opacity-40" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>{t.modal.submit}</button>
        </div>
      </div>
    </div>
  );
}
