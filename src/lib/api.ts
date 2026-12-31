import type { Challenge, DayEntry, EntryMap, FriendSummary } from '../shared/logic';
import { getServerBase } from './storage';

export class ApiError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
  }
}

export interface User {
  id: number;
  email: string;
  username: string;
  displayName: string;
}

export interface Nudge {
  id: number;
  fromId: number;
  username: string;
  displayName: string;
  day: string;
  createdAt: string;
}

export interface StateResponse {
  user: User;
  challenge: Challenge | null;
  entries: EntryMap;
  nudges: Nudge[];
}

export interface IncomingRequest {
  requestId: number;
  id: number;
  username: string;
  displayName: string;
}

export interface FriendEntry {
  id: number;
  username: string;
  displayName: string;
  summary: FriendSummary | null;
}

export interface FriendsPayload {
  friends: FriendEntry[];
  incoming: IncomingRequest[];
  outgoing: IncomingRequest[];
  nudges: Nudge[];
  sentToday: number[];
}

export interface CardSnapshot {
  v: number;
  displayName: string;
  username: string | null;
  exercise: string;
  season: string;
  startDate: string;
  issuedAt: string;
  totalReps: number;
  yearGoal: number;
  daysDone: number;
  jokers: number;
  longestStreak: number;
  currentStreak: number;
  verifiedDays: number;
  aiRepsTotal: number;
  proofMode: boolean;
  percent: number;
  dayNumberToday: number | null;
}

export interface CardPublishResponse {
  token: string;
  snapshot: CardSnapshot;
  path: string;
}

interface ApiOptions {
  method?: string;
  body?: unknown;
  token?: string | null;
  today?: string;
  timeoutMs?: number;
}

export async function api<T>(path: string, opts: ApiOptions = {}): Promise<T> {
  const headers: Record<string, string> = {};
  if (opts.body !== undefined) headers['Content-Type'] = 'application/json';
  if (opts.token) headers.Authorization = `Bearer ${opts.token}`;
  if (opts.today) headers['X-Local-Date'] = opts.today;

  let res: Response;
  try {
    res = await fetch(getServerBase() + path, {
      method: opts.method ?? 'GET',
      headers,
      body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
      signal: AbortSignal.timeout(opts.timeoutMs ?? 15_000),
    });
  } catch (err: any) {
    if (err?.name === 'TimeoutError' || err?.name === 'AbortError') {
      throw new ApiError(0, 'timeout', 'Der Server antwortet nicht. Bitte versuche es noch einmal.');
    }
    throw new ApiError(0, 'network', 'Server nicht erreichbar. Prüfe deine Verbindung.');
  }

  let data: any = null;
  try {
    data = await res.json();
  } catch {
    data = null;
  }
  if (!res.ok) {
    throw new ApiError(res.status, data?.error ?? 'error', data?.message ?? 'Etwas ist schiefgelaufen.');
  }
  return data as T;
}

/** Public endpoints on the web origin (used by /c/:token pages). */
export async function fetchPublicCard(token: string): Promise<CardSnapshot | null> {
  const res = await fetch(`${getServerBase()}/api/public/card/${encodeURIComponent(token)}`, {
    signal: AbortSignal.timeout(12_000),
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new ApiError(res.status, 'error', 'Die Karte konnte nicht geladen werden.');
  const data = await res.json();
  return (data?.snapshot as CardSnapshot) ?? null;
}

export type EntryResponse = { entry: DayEntry };
