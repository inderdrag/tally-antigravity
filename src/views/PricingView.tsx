import { useEffect, useMemo, useState } from 'react';
import { Globe, Plus, RefreshCw, Search, Trash2, Upload } from 'lucide-react';
import { useI18n } from '../i18n';
import { createPricingSnapshot, deleteModelPrice, getModelPrices, importPricingJson, syncPricingOnline, upsertModelPrice } from '../lib/api';
import { fmtTimeShort } from '../lib/format';
import type { AppSettings, ModelPrice, PricingSnapshot } from '../types/tally';

const PROVIDER_FILTERS = ['All', 'Anthropic', 'OpenAI', 'Google', 'DeepSeek', 'xAI', 'Mistral', 'Other'];

export function PricingView({ snapshots, activeSnapshotId, settings, onSelectSnapshot, onUpdateSettings, onSnapshotsChanged }: {
  snapshots: PricingSnapshot[]; activeSnapshotId: string; settings: AppSettings;
  onSelectSnapshot: (id: string) => void; onUpdateSettings: (next: AppSettings) => Promise<void>; onSnapshotsChanged: () => Promise<void>;
}) {
  const { lang, t } = useI18n();
  const [models, setModels] = useState<ModelPrice[]>([]);
  const [toast, setToast] = useState<{ msg: string; isError?: boolean } | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [search, setSearch] = useState('');
  const [providerFilter, setProviderFilter] = useState('All');
  const [showAll, setShowAll] = useState(false);
  const [adding, setAdding] = useState(false);
  const [newModel, setNewModel] = useState<Partial<ModelPrice>>({ modelKey: '', displayName: '', provider: 'Custom', inputPer1m: 1.0, cacheReadPer1m: 0.1, cacheWritePer1m: null, reasoningPer1m: null, outputPer1m: 5.0 });

  useEffect(() => { if (activeSnapshotId) getModelPrices(activeSnapshotId).then(setModels).catch(() => setModels([])); }, [activeSnapshotId]);
  const notify = (msg: string, isError = false) => { setToast({ msg, isError }); setTimeout(() => setToast(null), 4000); };

  const filteredModels = useMemo(() => {
    const q = search.trim().toLowerCase();
    return models.filter((m) => {
      if (providerFilter !== 'All') {
        const known = ['Anthropic', 'OpenAI', 'Google', 'DeepSeek', 'xAI', 'Mistral'];
        if (providerFilter === 'Other') { if (known.includes(m.provider)) return false; } else if (m.provider !== providerFilter) return false;
      }
      if (!q) return true;
      return m.displayName.toLowerCase().includes(q) || m.modelKey.toLowerCase().includes(q) || m.provider.toLowerCase().includes(q);
    });
  }, [models, search, providerFilter]);
  const visibleModels = showAll ? filteredModels : filteredModels.slice(0, 60);

  const handleSyncOnline = async () => {
    setSyncing(true);
    try {
      const res = await syncPricingOnline();
      await onSnapshotsChanged();
      onSelectSnapshot(res.snapshotId);
      setModels(await getModelPrices(res.snapshotId));
      notify(`${t.pricing.syncedModelsToast} ${res.modelsLoaded}`);
    } catch (err) {
      notify(`${t.pricing.syncErrorPrefix} ${String(err)}`, true);
    } finally { setSyncing(false); }
  };

  const handleSaveField = async (m: ModelPrice, field: keyof ModelPrice, raw: string) => {
    const trimmed = raw.trim();
    const num = trimmed === '' ? null : Number(trimmed);
    if (trimmed !== '' && Number.isNaN(num)) return;
    const saved = await upsertModelPrice({ ...m, [field]: field === 'inputPer1m' || field === 'outputPer1m' ? num ?? 0 : num, isCustom: true });
    setModels((prev) => prev.map((x) => (x.id === m.id ? { ...saved, isCustom: true } : x)));
    notify(t.pricing.saved);
  };

  const handleAddModel = async () => {
    if (!newModel.modelKey?.trim() || !newModel.displayName?.trim()) return;
    await upsertModelPrice({
      id: '', snapshotId: activeSnapshotId, modelKey: newModel.modelKey.trim(), displayName: newModel.displayName.trim(),
      provider: newModel.provider?.trim() || 'Custom', matchPrefixes: [newModel.modelKey.trim().toLowerCase()],
      inputPer1m: Number(newModel.inputPer1m ?? 0), cacheReadPer1m: newModel.cacheReadPer1m ?? null,
      cacheWritePer1m: newModel.cacheWritePer1m ?? null, reasoningPer1m: newModel.reasoningPer1m ?? null,
      outputPer1m: Number(newModel.outputPer1m ?? 0), longContextThreshold: null, longInputPer1m: null,
      longCacheReadPer1m: null, longCacheWritePer1m: null, longReasoningPer1m: null, longOutputPer1m: null, isCustom: true,
    });
    setModels(await getModelPrices(activeSnapshotId));
    setAdding(false);
    setNewModel({ modelKey: '', displayName: '', provider: 'Custom', inputPer1m: 1.0, cacheReadPer1m: 0.1, cacheWritePer1m: null, reasoningPer1m: null, outputPer1m: 5.0 });
    notify(t.pricing.saved);
  };

  return (
    <div className="space-y-4">
      <div className="tactile-card p-5 space-y-4">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-3">
              <h1 className="text-[18px] font-semibold">{t.pricing.title}</h1>
              <select value={activeSnapshotId} onChange={(e) => onSelectSnapshot(e.target.value)} className="font-mono-num px-3 py-1 rounded-full text-[11px] outline-none cursor-pointer" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }}>
                {snapshots.map((s) => <option key={s.id} value={s.id}>{t.pricing.snapshotLabel} {s.effectiveFrom} — {s.name}</option>)}
              </select>
              <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{models.length} {t.pricing.modelsCount}</span>
              {toast && <span className="font-mono-num text-[11px] px-2.5 py-0.5 rounded-full" style={{ backgroundColor: toast.isError ? 'var(--est-tint)' : 'var(--sage-tint)', color: toast.isError ? 'var(--est-ochre)' : 'var(--sage)' }}>{toast.msg}</span>}
            </div>
            {t.pricing.subtitle && <p className="text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>{t.pricing.subtitle}</p>}
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button type="button" disabled={syncing} onClick={handleSyncOnline} className="px-4 py-2 rounded-full text-[12px] font-semibold cursor-pointer inline-flex items-center gap-1.5 disabled:opacity-60" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>
              <RefreshCw size={12} className={syncing ? 'animate-spin' : ''} />{syncing ? t.pricing.syncing : t.pricing.syncNow}
            </button>
            <button type="button" onClick={async () => { const d = new Date().toISOString().slice(0, 10); const s = await createPricingSnapshot(`Snapshot (${d})`, d, 'Cloned', activeSnapshotId); await onSnapshotsChanged(); onSelectSnapshot(s.id); notify(t.pricing.saved); }} className="px-3.5 py-2 rounded-full text-[12px] font-medium cursor-pointer" style={{ backgroundColor: 'var(--surface-high)', border: '1px solid var(--outline-variant)' }}>{t.pricing.newSnapshot}</button>
            <button type="button" onClick={() => { const i = document.createElement('input'); i.type = 'file'; i.accept = '.json'; i.onchange = async () => { const f = i.files?.[0]; if (!f) return; const s = await importPricingJson(await f.text()); await onSnapshotsChanged(); onSelectSnapshot(s.id); notify(t.pricing.saved); }; i.click(); }} className="px-3.5 py-2 rounded-full text-[12px] font-medium cursor-pointer inline-flex items-center gap-1.5" style={{ backgroundColor: 'var(--surface-high)', border: '1px solid var(--outline-variant)' }}><Upload size={12} />{t.pricing.importJson}</button>
            <button type="button" onClick={() => setAdding((v) => !v)} className="px-3.5 py-2 rounded-full text-[12px] font-semibold cursor-pointer inline-flex items-center gap-1.5" style={{ backgroundColor: 'var(--primary-btn)', color: 'var(--primary-btn-text)' }}><Plus size={13} />{t.pricing.addModel.replace(/^\+\s*/, '')}</button>
          </div>
        </div>

        <div className="px-3.5 py-2.5 rounded-[12px] flex flex-wrap items-center justify-between gap-3 text-[12px]" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
          <div className="flex flex-wrap items-center gap-3">
            <span className="inline-flex items-center gap-1.5 font-medium"><Globe size={13} style={{ color: 'var(--sage)' }} />{t.pricing.syncSource}</span>
            <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{settings.lastPricingSyncAt ? `${t.pricing.lastSynced} ${settings.lastPricingSyncAt.slice(0, 10)} ${fmtTimeShort(settings.lastPricingSyncAt)}` : t.pricing.neverSynced}</span>
          </div>
          <label className="inline-flex items-center gap-2 cursor-pointer text-[12px]">
            <span>{t.pricing.autoSync24h}</span>
            <button type="button" onClick={() => onUpdateSettings({ ...settings, autoSyncPricing: !settings.autoSyncPricing })} className="relative w-8 h-4.5 rounded-full cursor-pointer transition-colors" style={{ backgroundColor: settings.autoSyncPricing ? 'var(--accent)' : 'var(--outline)' }}>
              <span className="absolute top-[2px] w-3.5 h-3.5 rounded-full bg-white transition-all" style={{ left: settings.autoSyncPricing ? '16px' : '2px' }} />
            </button>
          </label>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="relative flex-1 min-w-[220px] max-w-[380px]">
            <Search size={13} className="absolute left-3 top-1/2 -translate-y-1/2 pointer-events-none" style={{ color: 'var(--on-surface-muted)' }} />
            <input type="text" value={search} onChange={(e) => { setSearch(e.target.value); setShowAll(false); }} placeholder={t.pricing.searchPlaceholder} className="w-full pl-8 pr-3 py-1.5 rounded-full text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface)' }} />
          </div>
          <div className="flex flex-wrap items-center gap-1">
            {PROVIDER_FILTERS.map((prov) => (
              <button key={prov} type="button" onClick={() => { setProviderFilter(prov); setShowAll(false); }} className="px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer"
                      style={{ backgroundColor: providerFilter === prov ? 'var(--surface-high)' : 'transparent', border: providerFilter === prov ? '1px solid var(--outline)' : '1px solid transparent', color: providerFilter === prov ? 'var(--on-surface)' : 'var(--on-surface-muted)' }}>
                {prov === 'All' ? t.pricing.allProviders : prov}
              </button>
            ))}
          </div>
        </div>
      </div>

      {adding && (
        <div className="tactile-card p-5 space-y-3" style={{ borderColor: 'var(--accent)' }}>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            <input placeholder={t.pricing.modelKey} value={newModel.modelKey ?? ''} onChange={(e) => setNewModel({ ...newModel, modelKey: e.target.value })} className="font-mono-num px-3 py-2 rounded-[10px] text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
            <input placeholder={t.pricing.displayName} value={newModel.displayName ?? ''} onChange={(e) => setNewModel({ ...newModel, displayName: e.target.value })} className="px-3 py-2 rounded-[10px] text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
            <input placeholder={t.pricing.provider} value={newModel.provider ?? ''} onChange={(e) => setNewModel({ ...newModel, provider: e.target.value })} className="px-3 py-2 rounded-[10px] text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
          </div>
          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
            {([['inputPer1m', t.pricing.input], ['cacheReadPer1m', t.pricing.cacheR], ['cacheWritePer1m', t.pricing.cacheW], ['reasoningPer1m', t.pricing.reasoning], ['outputPer1m', t.pricing.output]] as const).map(([key, label]) => (
              <label key={key} className="space-y-1">
                <span className="text-[10px] font-semibold tracking-[0.05em]" style={{ color: 'var(--on-surface-muted)' }}>{label}</span>
                <input type="number" step="0.01" value={newModel[key] ?? ''} onChange={(e) => setNewModel({ ...newModel, [key]: e.target.value === '' ? null : Number(e.target.value) })} className="font-mono-num w-full px-3 py-1.5 rounded-full text-[12px] outline-none" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }} />
              </label>
            ))}
          </div>
          <div className="flex justify-end gap-2">
            <button type="button" onClick={() => setAdding(false)} className="px-3 py-1.5 text-[12px] cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}>{t.tasks.cancel}</button>
            <button type="button" onClick={handleAddModel} className="px-4 py-1.5 rounded-full text-[12px] font-semibold cursor-pointer" style={{ backgroundColor: 'var(--accent)', color: '#FFFFFF' }}>{t.pricing.saveBtn}</button>
          </div>
        </div>
      )}

      <div className="space-y-3">
        {visibleModels.map((m) => (
          <div key={m.id} className="tactile-card p-4 space-y-3" style={{ borderColor: m.isCustom ? 'var(--accent)' : 'var(--outline-variant)' }}>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-[14px] font-semibold">{m.displayName}</span>
                <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{m.provider}</span>
                {m.longContextThreshold && <span className="font-mono-num px-2 py-0.5 rounded-full text-[10px]" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}>&gt;{Math.round(m.longContextThreshold / 1000)}k {t.pricing.longCtx}</span>}
                {m.isCustom && <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full text-[10px] font-medium" style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}><span className="w-1.5 h-1.5 rounded-[1px]" style={{ backgroundColor: 'var(--accent)' }} />{t.pricing.custom}</span>}
              </div>
              <div className="flex items-center gap-3">
                <span className="font-mono-num text-[11px]" style={{ color: 'var(--on-surface-muted)' }}>{t.pricing.per1m}</span>
                {m.isCustom && <button type="button" title={t.pricing.deleteBtn} onClick={async () => { await deleteModelPrice(m.id); setModels((prev) => prev.filter((x) => x.id !== m.id)); }} className="p-1 rounded opacity-60 hover:opacity-100 cursor-pointer" style={{ color: 'var(--on-surface-muted)' }}><Trash2 size={13} /></button>}
              </div>
            </div>
            <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5">
              {([['inputPer1m', t.pricing.input], ['cacheReadPer1m', t.pricing.cacheR], ['cacheWritePer1m', t.pricing.cacheW], ['reasoningPer1m', t.pricing.reasoning], ['outputPer1m', t.pricing.output]] as const).map(([field, label]) => {
                const val = m[field];
                return (
                  <label key={field} className="space-y-1">
                    <span className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{label}</span>
                    <input type="text" defaultValue={val === null ? '' : `$${val.toFixed(val > 0 && val < 0.05 ? 4 : 2)}`} placeholder={lang === 'ru' ? 'н/д' : 'n/a'}
                           onBlur={(e) => { const clean = e.target.value.replace(/[$,\s]/g, ''); if ((val === null && clean === '') || Number(clean) === val) return; handleSaveField(m, field, clean); }}
                           className="font-mono-num w-full px-3 py-1.5 rounded-full text-[12px] text-right outline-none"
                           style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: val === null ? 'var(--on-surface-muted)' : 'var(--on-surface)' }} />
                  </label>
                );
              })}
            </div>
          </div>
        ))}
        {filteredModels.length > visibleModels.length && (
          <div className="text-center pt-1">
            <button type="button" onClick={() => setShowAll(true)} className="px-4 py-2 rounded-full text-[12px] font-medium cursor-pointer" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline-variant)' }}>{t.pricing.showAll} ({filteredModels.length})</button>
          </div>
        )}
      </div>
    </div>
  );
}
