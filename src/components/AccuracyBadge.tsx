import { useI18n } from '../i18n';

export function AccuracyBadge({ accuracy }: { accuracy: string }) {
  const { t } = useI18n();
  if (accuracy === 'estimated') {
    return (
      <span className="font-mono-num inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium tracking-wide whitespace-nowrap"
            style={{ color: 'var(--est-ochre)', backgroundColor: 'var(--est-tint)', border: '1px dashed var(--est-ochre)' }}>
        {t.accuracy.estimated}
      </span>
    );
  }
  if (accuracy === 'mixed') {
    return (
      <span className="font-mono-num inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium tracking-wide whitespace-nowrap"
            style={{ color: 'var(--est-ochre)', border: '1px solid var(--outline)' }}>
        {t.accuracy.mixed}
      </span>
    );
  }
  return (
    <span className="font-mono-num inline-flex items-center px-2 py-0.5 rounded-full text-[11px] font-medium tracking-wide whitespace-nowrap"
          style={{ color: 'var(--on-surface-muted)', border: '1px solid var(--outline)' }}>
      {t.accuracy.exact}
    </span>
  );
}
