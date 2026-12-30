export function TallyLogo({ size = 28 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 28 28" fill="none" aria-hidden="true" className="shrink-0">
      <rect x="0.5" y="0.5" width="27" height="27" rx="7.5" fill="#1C1D20" stroke="#2D3038" />
      <rect x="7" y="14.5" width="2.5" height="6.5" rx="0.75" fill="#F2F1EC" />
      <rect x="12.25" y="11" width="2.5" height="10" rx="0.75" fill="#F2F1EC" />
      <rect x="17.5" y="7.5" width="2.5" height="13.5" rx="0.75" fill="#F2F1EC" />
      <rect x="17.4" y="4.1" width="2.7" height="2.7" rx="0.5" fill="#D15822" />
    </svg>
  );
}
export function TallyMiniBars({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" aria-hidden="true" className="shrink-0">
      <rect x="2" y="8" width="2.4" height="6" rx="0.6" fill="currentColor" opacity="0.55" />
      <rect x="6.6" y="5.5" width="2.4" height="8.5" rx="0.6" fill="currentColor" opacity="0.8" />
      <rect x="11.2" y="3.5" width="2.4" height="10.5" rx="0.6" fill="currentColor" />
      <rect x="11.1" y="0.6" width="2.6" height="2.4" rx="0.4" fill="var(--accent)" />
    </svg>
  );
}
