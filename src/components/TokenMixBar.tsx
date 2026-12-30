export function TokenMixBar({
  inputUncached, cachedRead, cachedWrite, reasoningTokens, outputTokens, height = 5,
}: {
  inputUncached: number; cachedRead: number | null; cachedWrite: number | null;
  reasoningTokens: number | null; outputTokens: number; height?: number;
}) {
  const cr = cachedRead ?? 0;
  const cw = cachedWrite ?? 0;
  const rsn = reasoningTokens ?? 0;
  const total = Math.max(inputUncached + cr + cw + rsn + outputTokens, 1);
  const segs = [
    { val: inputUncached, color: 'var(--meter-input)', key: 'in' },
    { val: cr, color: 'var(--meter-cache)', key: 'cr' },
    { val: cw, color: 'var(--meter-write)', key: 'cw' },
    { val: rsn, color: 'var(--meter-reasoning)', key: 'rsn' },
    { val: outputTokens, color: 'var(--meter-output)', key: 'out' },
  ].filter((s) => s.val > 0);
  return (
    <div className="w-full flex items-center gap-[2px] rounded-full overflow-hidden" style={{ height, backgroundColor: 'var(--surface-high)' }}>
      {segs.map((s) => (
        <div key={s.key} className="h-full first:rounded-l-full last:rounded-r-full transition-all duration-200"
             style={{ width: `${Math.max((s.val / total) * 100, 1.5)}%`, backgroundColor: s.color }} />
      ))}
    </div>
  );
}
