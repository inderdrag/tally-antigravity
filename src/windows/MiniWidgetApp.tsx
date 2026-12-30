import { useCallback, useEffect, useState } from 'react';
import { ExternalLink, Maximize2, Minimize2, Pause, Play } from 'lucide-react';
import { AccuracyBadge } from '../components/AccuracyBadge';
import { TallyMiniBars } from '../components/TallyLogo';
import { TokenMixBar } from '../components/TokenMixBar';
import { I18nProvider, useI18n } from '../i18n';
import { focusMainWindow, getAppState, listenStateChanges, setMiniWidgetMode, updateSettings } from '../lib/api';
import { adapterName, fmtCompact, fmtInt, fmtUsd } from '../lib/format';
import type { AppBootstrapState } from '../types/tally';

export function MiniWidgetApp() {
  const [state, setState] = useState<AppBootstrapState | null>(null);
  const load = useCallback(async () => { setState(await getAppState(null, 'today')); }, []);
  useEffect(() => {
    load();
    let unlisten: (() => void) | undefined;
    listenStateChanges(load).then((fn) => { unlisten = fn; });
    return () => { if (unlisten) unlisten(); };
  }, [load]);
  useEffect(() => { document.documentElement.classList.toggle('dark', (state?.settings.theme ?? 'dark') === 'dark'); }, [state?.settings.theme]);
  if (!state) return null;
  return <I18nProvider lang={state.settings.language}><WidgetBody state={state} onReload={load} /></I18nProvider>;
}

function WidgetBody({ state, onReload }: { state: AppBootstrapState; onReload: () => Promise<void> }) {
  const { lang, t } = useI18n();
  const hero = state.dashboard.hero;
  const slim = state.settings.widgetMode === 'slim';
  const togglePause = async () => { await updateSettings({ ...state.settings, globalPaused: !state.settings.globalPaused }); await onReload(); };
  const toggleMode = async () => { await setMiniWidgetMode(slim ? 'expanded' : 'slim'); await onReload(); };

  if (slim) {
    return (
      <div data-tauri-drag-region className="w-full h-screen flex items-center justify-between gap-2.5 px-3.5 rounded-full select-none cursor-grab active:cursor-grabbing" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline)', color: 'var(--on-surface)', boxShadow: 'var(--shadow-card)' }}>
        <div className="flex items-center gap-2 min-w-0" data-tauri-drag-region>
          <span className={`w-2 h-2 rounded-[2px] shrink-0 ${hero.isGeneratingNow ? 'animate-pulse' : ''}`} style={{ backgroundColor: hero.isTrackingActive ? 'var(--accent)' : 'transparent', border: hero.isTrackingActive ? 'none' : '1.5px solid var(--on-surface-muted)' }} />
          <TallyMiniBars size={13} />
          <span className="text-[12px] font-semibold truncate max-w-[96px]">{hero.projectName ?? 'Tally'}</span>
          <span className="font-mono-num text-[11px] truncate" style={{ color: 'var(--on-surface-muted)' }}>{hero.adapter ? `${adapterName(hero.adapter)}${hero.reasoningEffort ? ` · ${hero.reasoningEffort}` : ''}` : t.app.idle}</span>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <span className="font-mono-num text-[12px] font-medium">{fmtCompact(hero.totalTokens, lang)} · {fmtUsd(hero.costTotalUsd)}</span>
          <button type="button" onClick={togglePause} className="p-1 rounded-full cursor-pointer" style={{ backgroundColor: 'var(--surface-high)' }}>{state.settings.globalPaused ? <Play size={11} /> : <Pause size={11} />}</button>
          <button type="button" onClick={toggleMode} className="p-1 rounded-full cursor-pointer" style={{ backgroundColor: 'var(--surface-high)' }} title={t.widget.expand}><Maximize2 size={11} /></button>
        </div>
      </div>
    );
  }

  return (
    <div data-tauri-drag-region className="w-full h-screen p-3.5 rounded-[18px] flex flex-col justify-between select-none cursor-grab active:cursor-grabbing" style={{ backgroundColor: 'var(--surface-card)', border: '1px solid var(--outline)', color: 'var(--on-surface)', boxShadow: 'var(--shadow-card)' }}>
      <div className="flex items-center justify-between gap-2" data-tauri-drag-region>
        <div className="flex items-center gap-2 min-w-0" data-tauri-drag-region>
          <span className={`w-2 h-2 rounded-[2px] shrink-0 ${hero.isGeneratingNow ? 'animate-pulse' : ''}`} style={{ backgroundColor: hero.isTrackingActive ? 'var(--accent)' : 'transparent', border: hero.isTrackingActive ? 'none' : '1.5px solid var(--on-surface-muted)' }} />
          <span className="text-[12px] font-semibold truncate">{hero.projectName ?? 'Tally'}</span>
          {hero.isGeneratingNow && <span className="font-mono-num px-1.5 py-0.5 rounded-full text-[9px] font-semibold" style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}>{t.app.generating}</span>}
        </div>
        <div className="flex items-center gap-1 shrink-0">
          <button type="button" onClick={togglePause} className="p-1.5 rounded-full cursor-pointer" style={{ backgroundColor: 'var(--surface-high)' }}>{state.settings.globalPaused ? <Play size={11} /> : <Pause size={11} />}</button>
          <button type="button" onClick={toggleMode} className="p-1.5 rounded-full cursor-pointer" style={{ backgroundColor: 'var(--surface-high)' }} title={t.widget.compact}><Minimize2 size={11} /></button>
          <button type="button" onClick={() => focusMainWindow()} className="p-1.5 rounded-full cursor-pointer" style={{ backgroundColor: 'var(--surface-high)' }} title={t.widget.openMain}><ExternalLink size={11} /></button>
        </div>
      </div>
      <div className="flex items-baseline justify-between gap-2" data-tauri-drag-region>
        <div className="flex items-baseline gap-1.5">
          <span className="font-mono-num text-[24px] font-semibold tracking-tight leading-none">{fmtInt(hero.totalTokens, lang)}</span>
          <span className="text-[10px] font-medium" style={{ color: 'var(--on-surface-muted)' }}>{t.widget.tokens}</span>
        </div>
        <div className="flex items-center gap-1.5">
          <TallyMiniBars size={14} />
          <span className="font-mono-num text-[22px] font-semibold tracking-tight leading-none">{fmtUsd(hero.costTotalUsd)}</span>
          {hero.hasActivity && <AccuracyBadge accuracy={hero.accuracy} />}
        </div>
      </div>
      <TokenMixBar inputUncached={hero.inputUncached} cachedRead={hero.cachedRead} cachedWrite={hero.cachedWrite} reasoningTokens={hero.reasoningTokens} outputTokens={hero.outputTokens} height={4} />
      <div className="space-y-0.5">
        <span className="font-mono-num px-2 py-0.5 rounded-full text-[11px] inline-block truncate max-w-full" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}>
          {hero.adapter ? `${adapterName(hero.adapter)}${hero.model ? ` · ${hero.model}` : ''}${hero.reasoningEffort ? ` · ${hero.reasoningEffort}` : ''}` : t.widget.noActivity}
        </span>
        <div className="font-mono-num text-[10px] truncate" style={{ color: 'var(--on-surface-muted)' }}>
          {t.hero.inputShort} {fmtCompact(hero.inputUncached, lang)} · {t.hero.cacheShort} {fmtCompact(hero.cachedRead, lang)} · {t.hero.rsnShort} {fmtCompact(hero.reasoningTokens, lang)} · {t.hero.outShort} {fmtCompact(hero.outputTokens, lang)}
        </div>
      </div>
    </div>
  );
}
