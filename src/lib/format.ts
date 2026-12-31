import { parseDateStr } from '../shared/logic';

export function formatWeekdayDate(date: string): string {
  return new Intl.DateTimeFormat('de-DE', { weekday: 'long', day: 'numeric', month: 'long' }).format(parseDateStr(date));
}

export function formatLongDate(date: string): string {
  return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'long', year: 'numeric' }).format(parseDateStr(date));
}

export function formatShortDate(date: string): string {
  return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'short', year: 'numeric' }).format(parseDateStr(date));
}

export function formatShortDateNoYear(date: string): string {
  return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'short' }).format(parseDateStr(date));
}

export function formatClock(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, '0')}`;
}
