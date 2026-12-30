import { useI18n } from '../i18n';
import { fmtCompact, fmtInt, fmtUsd, naLabel } from '../lib/format';
import type { DateRange, DetailedReport } from '../types/tally';
import { TokenMixBar } from './TokenMixBar';

export function ReportTotalsCard({
  report,
  range,
}: {
  report: DetailedReport;
  range: DateRange;
}) {
  const { lang, t } = useI18n();
  const tt = report.totalTokens;
  const tc = report.totalCost;

  return (
    <section className="tactile-card overflow-hidden">
      <div
        className="px-5 py-2.5 flex items-center justify-between text-[11px] font-semibold tracking-[0.06em]"
        style={{ backgroundColor: 'var(--surface-low)', borderBottom: '1px solid var(--outline-variant)', color: 'var(--on-surface-muted)' }}
      >
        <span>{t.report.summaryHeading}</span>
        <span className="font-mono-num">{t.ranges[range]}</span>
      </div>

      {/* Block 1: Total Tokens FIRST */}
      <div className="p-5 grid grid-cols-1 xl:grid-cols-12 gap-5 items-start">
        <div className="xl:col-span-4 space-y-1">
          <div className="text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
            {t.report.band1Title}
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-mono-num text-[32px] font-semibold tracking-tight leading-none">
              {fmtInt(tt.grandTotal, lang)}
            </span>
            <span className="text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>
              {t.hero.tokens}
            </span>
          </div>
        </div>

        <div className="xl:col-span-8 space-y-3">
          <div className="space-y-2">
            <div className="font-mono-num text-[12px] flex flex-wrap gap-x-4 gap-y-1" style={{ color: 'var(--on-surface-muted)' }}>
              <span>{t.report.colInput} <strong style={{ color: 'var(--on-surface)' }}>{fmtCompact(tt.inputUncached, lang)}</strong></span>
              <span>{t.report.colCacheR} <strong style={{ color: 'var(--on-surface)' }}>{tt.cachedReadAvailable ? fmtCompact(tt.cachedRead, lang) : naLabel(lang)}</strong></span>
              <span>{t.report.colCacheW} <strong style={{ color: 'var(--on-surface)' }}>{tt.cachedWriteAvailable ? fmtCompact(tt.cachedWrite, lang) : naLabel(lang)}</strong></span>
              <span>{t.report.colRsn} <strong style={{ color: tt.reasoningAvailable ? 'var(--on-surface)' : 'var(--on-surface-muted)' }}>{tt.reasoningAvailable ? fmtCompact(tt.reasoningTokens, lang) : naLabel(lang)}</strong></span>
              <span>{t.report.colOutput} <strong style={{ color: 'var(--on-surface)' }}>{fmtCompact(tt.outputTokens, lang)}</strong></span>
            </div>
            <TokenMixBar
              inputUncached={tt.inputUncached}
              cachedRead={tt.cachedReadAvailable ? tt.cachedRead : null}
              cachedWrite={tt.cachedWriteAvailable ? tt.cachedWrite : null}
              reasoningTokens={tt.reasoningAvailable ? tt.reasoningTokens : null}
              outputTokens={tt.outputTokens}
              height={6}
            />
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
            <div className="space-y-1.5">
              <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
                {t.report.byTool}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {tt.byAdapter.map((item) => (
                  <span
                    key={item.key}
                    className="font-mono-num text-[11px] px-2.5 py-0.5 rounded-full"
                    style={{
                      backgroundColor: 'var(--surface-low)',
                      border: item.estimatedTokens > 0 && item.exactTokens === 0 ? '1px dashed var(--est-ochre)' : '1px solid var(--outline-variant)',
                      color: item.estimatedTokens > 0 && item.exactTokens === 0 ? 'var(--est-ochre)' : 'var(--on-surface)',
                    }}
                  >
                    {item.label} {fmtCompact(item.tokens, lang)} ({item.sharePct.toFixed(0)}%)
                  </span>
                ))}
              </div>
            </div>

            <div className="space-y-1.5">
              <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
                {t.report.byModel}
              </div>
              <div className="space-y-0.5">
                {tt.byModel.slice(0, 5).map((item) => (
                  <div key={item.key} className="flex items-center justify-between font-mono-num text-[11px]">
                    <span className="truncate mr-2">{item.label}</span>
                    <span style={{ color: 'var(--on-surface-muted)' }}>
                      {fmtCompact(item.tokens, lang)} ({item.sharePct.toFixed(0)}%)
                    </span>
                  </div>
                ))}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Block 2: Total API Cost SECOND */}
      <div
        className="p-5 grid grid-cols-1 xl:grid-cols-12 gap-5 items-center"
        style={{ borderTop: '1px solid var(--outline)' }}
      >
        <div className="xl:col-span-4 space-y-1">
          <div className="text-[11px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>
            {t.report.band2Title}
          </div>
          <div className="flex items-baseline gap-2">
            <span className="font-mono-num text-[32px] font-semibold tracking-tight leading-none">
              {fmtUsd(tc.grandTotalUsd)}
            </span>
            <span className="text-[12px]" style={{ color: 'var(--on-surface-muted)' }}>USD</span>
          </div>
        </div>

        <div className="xl:col-span-8 grid grid-cols-1 sm:grid-cols-3 gap-3">
          <div className="px-4 py-3 rounded-[12px]" style={{ backgroundColor: 'var(--surface-low)', border: '1px solid var(--outline-variant)' }}>
            <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--on-surface-muted)' }}>{t.report.exactData}</div>
            <div className="font-mono-num text-[20px] font-semibold mt-0.5">{fmtUsd(tc.exactUsd)}</div>
          </div>
          <div className="px-4 py-3 rounded-[12px]" style={{ backgroundColor: 'var(--est-tint)', border: '1px dashed var(--est-ochre)' }}>
            <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--est-ochre)' }}>{t.report.estimatedData}</div>
            <div className="font-mono-num text-[20px] font-semibold mt-0.5">{fmtUsd(tc.estimatedUsd)}</div>
          </div>
          <div className="px-4 py-3 rounded-[12px]" style={{ backgroundColor: 'var(--sage-tint)', border: '1px solid var(--sage-border)' }}>
            <div className="text-[10px] font-semibold tracking-[0.06em]" style={{ color: 'var(--sage)' }}>{t.report.cacheSavings}</div>
            <div className="font-mono-num text-[20px] font-semibold mt-0.5" style={{ color: 'var(--sage)' }}>-{fmtUsd(tc.cacheSavingsUsd)}</div>
          </div>
        </div>
      </div>
    </section>
  );
}
