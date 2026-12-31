import { Capacitor } from '@capacitor/core';
import { isValidDateStr, toDateStr, type Challenge, type EntryMap } from '../shared/logic';

export const isNative = (): boolean => Capacitor.isNativePlatform();

/** Developer helpers (time travel, demo data) are only available in the web preview build. */
export const DEV_TOOLS: boolean =
  !isNative() && (import.meta.env.DEV === true || import.meta.env.VITE_DEV_TOOLS === 'true');

export const DEFAULT_NATIVE_SERVER = String(
  (import.meta.env.VITE_API_URL as string | undefined) || 'https://dlbs8zsvda-3001.agent37.app',
).replace(/\/+$/, '');

const TOKEN_KEY = 'opu_token';
const SERVER_KEY = 'opu_server';
const LOCAL_KEY = 'opu_local_v1';
const DEV_DATE_KEY = 'opu_dev_date';

export interface SeenProof {
  hash: string;
  fingerprint: string;
  date: string;
}

export interface LocalState {
  v: 1;
  displayName: string;
  challenge: Challenge;
  entries: EntryMap;
  seenProofs: SeenProof[];
}

export function loadLocal(): LocalState | null {
  try {
    const raw = localStorage.getItem(LOCAL_KEY);
    if (!raw) return null;
    const data = JSON.parse(raw) as LocalState;
    if (!data || data.v !== 1 || !data.challenge || typeof data.entries !== 'object') return null;
    if (!isValidDateStr(data.challenge.startDate)) return null;
    if (!Array.isArray(data.seenProofs)) data.seenProofs = [];
    return data;
  } catch {
    return null;
  }
}

export function saveLocal(state: LocalState): void {
  try {
    localStorage.setItem(LOCAL_KEY, JSON.stringify(state));
  } catch (err) {
    console.warn('[storage] local save failed', err);
  }
}

export function clearLocal(): void {
  localStorage.removeItem(LOCAL_KEY);
}

export function getToken(): string | null {
  return localStorage.getItem(TOKEN_KEY);
}

export function setToken(token: string | null): void {
  if (token) localStorage.setItem(TOKEN_KEY, token);
  else localStorage.removeItem(TOKEN_KEY);
}

export function getServerBase(): string {
  const stored = localStorage.getItem(SERVER_KEY);
  if (stored) return stored.replace(/\/+$/, '');
  if (isNative()) return DEFAULT_NATIVE_SERVER;
  return window.location.origin;
}

export function setServerBase(url: string): void {
  const clean = url.trim().replace(/\/+$/, '');
  if (clean) localStorage.setItem(SERVER_KEY, clean);
  else localStorage.removeItem(SERVER_KEY);
}

export function initDevDate(): void {
  if (!DEV_TOOLS) return;
  try {
    const q = new URLSearchParams(window.location.search).get('devDate');
    if (q && isValidDateStr(q)) localStorage.setItem(DEV_DATE_KEY, q);
  } catch {
    // ignore
  }
}

export function getDevDate(): string | null {
  if (!DEV_TOOLS) return null;
  const v = localStorage.getItem(DEV_DATE_KEY);
  return v && isValidDateStr(v) ? v : null;
}

export function setDevDate(date: string | null): void {
  if (!DEV_TOOLS) return;
  if (date) localStorage.setItem(DEV_DATE_KEY, date);
  else localStorage.removeItem(DEV_DATE_KEY);
}

/** Local calendar date (YYYY-MM-DD), with the dev time-travel override in the preview build. */
export function getToday(): string {
  if (DEV_TOOLS) {
    const d = getDevDate();
    if (d) return d;
  }
  return toDateStr(new Date());
}
