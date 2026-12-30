import { useEffect, useState } from 'react';
import { Upload } from 'lucide-react';
import { useI18n } from '../i18n';
import { estimateChatGptPaste, importChatGptChats, pickChatGptExportFile, previewChatGptExport, saveChatGptEstimate } from '../lib/api';
import { fmtCompact, fmtUsd } from '../lib/format';
import type { ChatGptChatPreview, ChatGptPastePreview, ProjectSummary } from '../types/tally';

export function ChatGptImportView({ projects, selectedProjectId, onImported }: { projects: ProjectSummary[]; selectedProjectId: string | null; onImported: () => Promise<void> }) {
  const { lang, t } = useI18n();
  const [targetProjectId, setTargetProjectId] = useState(selectedProjectId ?? projects[0]?.id ?? '');
  const [filePath, setFilePath] = useState<string | null>(null);
  const [chats, setChats] = useState<ChatGptChatPreview[]>([]);
  const [checkedIds, setCheckedIds] = useState<Record<string, boolean>>({});
  const [importStatus, setImportStatus] = useState<string | null>(null);
  const [loadingFile, setLoadingFile] = useState(false);
  const [pasteModel, setPasteModel] = useState('gpt-5');
  const [taskTitle, setTaskTitle] = useState('');
  const [inputText, setInputText] = useState('');
  const [outputText, setOutputText] = useState('');
  const [preview, setPreview] = useState<ChatGptPastePreview | null>(null);
  const [savedToast, setSavedToast] = useState<string | null>(null);

  useEffect(() => { if (selectedProjectId) setTargetProjectId(selectedProjectId); else if (!targetProjectId && projects[0]) setTargetProjectId(projects[0].id); }, [selectedProjectId, projects, targetProjectId]);
  useEffect(() => {
    if (!inputText.trim() && !outputText.trim()) { setPreview(null); return; }
    const timer = setTimeout(() => { estimateChatGptPaste(inputText, outputText, pasteModel).then(setPreview).catch(() => setPreview(null)); }, 180);
    return () => clearTimeout(timer);
  }, [inputText, outputText, pasteModel]);

  const handlePickFile = async () => {
    const picked = await pickChatGptExportFile();
    if (!picked) return;
    setLoadingFile(true); setImportStatus(null);
    try {
      const list = await previewChatGptExport(picked);
      setFilePath(picked); setChats(list);
      const next: Record<string, boolean> = {};
      list.slice(0, 5).forEach((c) => { next[c.id] = true; });
      setCheckedIds(next);
    } catch (err) { setImportStatus(String(err)); } finally { setLoadingFile(false); }
  };

  const selectedCount = Object.values(checkedIds).filter(Boolean).length;

  return (
    <div className="space-y-5">
      <div className="px-4 py-2.5 rounded-[12px] flex flex-wrap items-center justify-between gap-2" style={{ backgroundColor: 'var(--est-tint)', border: '1px dashed var(--est-ochre)' }}>
        <span className="text-[12px] font-medium">{t.chatgpt.bannerTitle}</span>
        <span className="font-mono-num px-2 py-0.5 rounded-full text-[10px] font-medium" style={{ color: 'var(--est-ochre)', border: '1px dashed var(--est-ochre)', backgroundColor: 'var(--surface-card)' }}>{t.accuracy.estimated}</span>
      </div>

      <div className="flex flex-wrap items-center gap-3">
        <span className="text-[12px] font-medium" style={{ color: 'var(--on-surface-muted)' }}>{t.chatgpt.targetProject}</span>
        {projects.length === 0 ? <span className="text-[12px]" style={{ color: 'var(--est-ochre)' }}>{t.chatgpt.noProjectWarning}</span> : (
          <select value={targetProjectId} onChange={(e) => setTargetProjectId(e.target.value)} className="px-3 py-1.5 rounded-full text-[12px] font-medium outline-none cursor-pointer" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)' }}>
            {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        )}
      </div>

      <div className="grid grid-cols-1 xl:grid-cols-2 gap-5 items-start">
        <div className="tactile-card p-5 space-y-4">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-[15px] font-semibold">{t.chatgpt.importTitle}</h2>
            {importStatus && <span className="font-mono-num text-[11px]" style={{ color: 'var(--sage)' }}>{importStatus}</span>}
          </div>
          <button type="button" onClick={handlePickFile} className="w-full py-7 px-4 rounded-[14px] cursor-pointer flex flex-col items-center gap-2" style={{ backgroundColor: 'var(--surface-low)', border: '1.5px dashed var(--outline)' }}>
            <Upload size={20} style={{ color: 'var(--on-surface-muted)' }} />
            <span className="text-[13px] font-medium">{loadingFile ? '...' : t.chatgpt.dropHint}</span>
            <span className="text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{t.chatgpt.dropSub}</span>
          </button>
          {chats.length > 0 && (
            <div className="space-y-2.5">
              <div className="max-h-[260px] overflow-y-auto tally-scroll space-y-1.5 pr-1">
                {chats.map((c) => {
                  const checked = !!checkedIds[c.id];
                  return (
                    <label key={c.id} className="flex items-center justify-between gap-2 px-3 py-2.5 rounded-[10px] cursor-pointer" style={{ backgroundColor: checked ? 'var(--surface-high)' : 'var(--surface-low)', border: checked ? '1px solid var(--accent)' : '1px solid var(--outline-variant)' }}>
                      <div className="flex items-center gap-2.5 min-w-0">
                        <input type="checkbox" checked={checked} onChange={(e) => setCheckedIds((prev) => ({ ...prev, [c.id]: e.target.checked }))} className="accent-[#C8521A]" />
                        <span className="text-[12px] font-medium truncate">{c.title}</span>
                      </div>
                      <span className="font-mono-num text-[11px] shrink-0" style={{ color: 'var(--on-surface-muted)' }}>{c.turnCount} {t.chatgpt.turns} · ~{fmtCompact(c.estimatedInput + c.estimatedOutput, lang)} · ~{fmtUsd(c.estimatedCostUsd)}</span>
                    </label>
                  );
                })}
              </div>
              <button type="button" disabled={!targetProjectId || selectedCount === 0} onClick={async () => { if (!filePath) return; const ids = Object.entries(checkedIds).filter(([, v]) => v).map(([k]) => k); const count = await importChatGptChats(filePath, targetProjectId, ids); setImportStatus(`${t.chatgpt.importedCount} ${count}`); await onImported(); }} className="w-full py-2.5 rounded-full text-[13px] font-semibold cursor-pointer disabled:opacity-40" style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)' }}>
                {t.chatgpt.importSelected} ({selectedCount})
              </button>
            </div>
          )}
        </div>

        <div className="tactile-card p-5 space-y-3.5">
          <div className="flex items-center justify-between gap-2">
            <h2 className="text-[15px] font-semibold">{t.chatgpt.pasteTitle}</h2>
            <select value={pasteModel} onChange={(e) => setPasteModel(e.target.value)} className="font-mono-num px-3 py-1 rounded-full text-[11px] outline-none cursor-pointer" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
              {['gpt-5', 'gpt-5.2', 'gpt-4o', 'o3', 'o4-mini'].map((m) => <option key={m} value={m}>{m}</option>)}
            </select>
          </div>
          <input type="text" value={taskTitle} onChange={(e) => setTaskTitle(e.target.value)} placeholder={t.chatgpt.taskTitlePlaceholder} className="w-full px-3 py-2 rounded-[10px] text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
          <textarea rows={3} value={inputText} onChange={(e) => setInputText(e.target.value)} placeholder={t.chatgpt.pasteInputPlaceholder} className="w-full px-3 py-2 rounded-[10px] text-[12px] outline-none resize-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
          <textarea rows={4} value={outputText} onChange={(e) => setOutputText(e.target.value)} placeholder={t.chatgpt.pasteOutputPlaceholder} className="w-full px-3 py-2 rounded-[10px] text-[12px] outline-none resize-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
          <div className="px-3.5 py-2.5 rounded-[10px] flex flex-wrap items-center justify-between gap-2 font-mono-num text-[12px]" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
            <span>{preview ? `~${fmtCompact(preview.totalTokens, lang)} tok · ~${fmtUsd(preview.estimatedCostUsd)} (${preview.encodingName})` : '~0 tok · ~$0.00'}</span>
            <span className="text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{t.chatgpt.cacheRsnNA}</span>
          </div>
          <button type="button" disabled={!targetProjectId || (!inputText.trim() && !outputText.trim())} onClick={async () => { await saveChatGptEstimate(targetProjectId, taskTitle, pasteModel, inputText, outputText); setInputText(''); setOutputText(''); setTaskTitle(''); setPreview(null); setSavedToast(t.chatgpt.savedToast); setTimeout(() => setSavedToast(null), 3000); await onImported(); }} className="w-full py-2.5 rounded-full text-[13px] font-semibold cursor-pointer disabled:opacity-40" style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)' }}>
            {t.chatgpt.saveCountsOnly}
          </button>
          {savedToast && <div className="text-center text-[12px]" style={{ color: 'var(--sage)' }}>{savedToast}</div>}
        </div>
      </div>
    </div>
  );
}
