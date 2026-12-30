import type { AdapterId, Language } from '../types/tally';

export function naLabel(lang: Language): string {
  return lang === 'ru' ? 'н/д' : 'n/a';
}

export function fmtInt(n: number | null | undefined, lang: Language = 'ru'): string {
  if (n === null || n === undefined) return naLabel(lang);
  return Math.round(n).toLocaleString('en-US');
}

export function fmtCompact(n: number | null | undefined, lang: Language = 'ru'): string {
  if (n === null || n === undefined) return naLabel(lang);
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(Math.round(n));
}

export function fmtUsd(v: number, precision?: number): string {
  if (precision !== undefined) return `$${v.toFixed(precision)}`;
  if (v === 0) return '$0.00';
  if (Math.abs(v) < 0.01) return `$${v.toFixed(4)}`;
  return `$${v.toFixed(2)}`;
}

export function fmtTimeShort(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(11, 16);
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function adapterName(id: AdapterId | string | null | undefined): string {
  switch (id) {
    case 'claude_code': return 'Claude Code';
    case 'codex': return 'Codex';
    case 'opencode': return 'OpenCode';
    case 'antigravity': return 'Antigravity';
    case 'chatgpt': return 'ChatGPT';
    default: return id ?? '—';
  }
}

export const ALL_ADAPTERS: AdapterId[] = [
  'antigravity',
  'claude_code',
  'opencode',
  'codex',
  'chatgpt',
];
