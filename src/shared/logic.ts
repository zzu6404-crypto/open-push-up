// Shared between app and server. Pure functions only, no DOM, no React.

export const DAYS = 365;
export const YEAR_GOAL = (DAYS * (DAYS + 1)) / 2; // 66,795
export const JOKERS_PER_MONTH = 1;
export const DEFAULT_REMINDER_TIME = '19:00';
export const CHALLENGE_DEFAULT_START = '2027-01-01';
export const MIN_AI_REPS = 3;
export const PROOF_MIN_MS = 3500;
export const PROOF_MAX_MS = 16000;
export const FINGERPRINT_FRAMES = 6;

export type AiMode = 'elbow' | 'knee';

export interface ExerciseDef {
  id: string;
  name: string;
  aiMode: AiMode;
}

export const EXERCISES: ExerciseDef[] = [
  { id: 'pushups', name: 'Liegestütze', aiMode: 'elbow' },
  { id: 'knee_pushups', name: 'Knie-Liegestütze', aiMode: 'elbow' },
  { id: 'pullups', name: 'Klimmzüge', aiMode: 'elbow' },
  { id: 'dips', name: 'Dips', aiMode: 'elbow' },
  { id: 'squats', name: 'Kniebeugen', aiMode: 'knee' },
  { id: 'custom', name: 'Eigene Übung', aiMode: 'elbow' },
];

export const EXERCISE_IDS = EXERCISES.map((e) => e.id);

export function exerciseFor(challenge: Pick<Challenge, 'exerciseId' | 'customExercise'>): ExerciseDef {
  const def = EXERCISES.find((e) => e.id === challenge.exerciseId) ?? EXERCISES[0];
  if (def.id === 'custom') {
    const name = (challenge.customExercise ?? '').trim() || 'Eigene Übung';
    return { ...def, name };
  }
  return def;
}

export interface Proof {
  hash: string;
  fingerprint: string;
  aiReps: number;
  durationMs: number;
  engine: string;
  at: string;
  aiVerified: boolean;
}

export interface DayEntry {
  reps: number;
  sets: number[];
  proof?: Proof | null;
  proofRequired?: boolean;
  maxTest?: number | null;
  updatedAt?: string;
}

export type EntryMap = Record<string, DayEntry>;

export interface Challenge {
  startDate: string;
  exerciseId: string;
  customExercise?: string | null;
  proofMode: boolean;
  reminderEnabled: boolean;
  reminderTime: string;
}

export type DayStatus = 'done' | 'joker' | 'open' | 'pending' | 'future';

export interface DayLedger {
  date: string;
  dayNumber: number;
  base: number;
  debtIn: number;
  target: number;
  done: number;
  open: number;
  status: DayStatus;
  jokerUsed: boolean;
  proofRequired: boolean;
  proofOk: boolean;
  hasProof: boolean;
  setsLogged: number;
}

export interface MaxTest {
  date: string;
  dayNumber: number;
  value: number;
}

export interface MonthTotal {
  key: string;
  month: number;
  year: number;
  label: string;
  reps: number;
}

export interface Ledger {
  days: DayLedger[];
  today: DayLedger | null;
  started: boolean;
  ended: boolean;
  dayNumberToday: number | null;
  totalReps: number;
  totalTargetSoFar: number;
  daysDone: number;
  daysJoker: number;
  daysOpen: number;
  openDebt: number;
  currentStreak: number;
  longestStreak: number;
  bestMonth: MonthTotal | null;
  monthTotals: MonthTotal[];
  jokersUsedByMonth: Record<string, number>;
  jokersUsedTotal: number;
  jokerAvailableThisMonth: boolean;
  weekDone: number;
  weekElapsed: number;
  weekJoker: number;
  maxTests: MaxTest[];
  verifiedDays: number;
  aiRepsTotal: number;
  proofDays: number;
  totalSets: number;
}

const MONTH_NAMES = [
  'Januar',
  'Februar',
  'März',
  'April',
  'Mai',
  'Juni',
  'Juli',
  'August',
  'September',
  'Oktober',
  'November',
  'Dezember',
];

export const MONTH_SHORT = ['Jan', 'Feb', 'Mär', 'Apr', 'Mai', 'Jun', 'Jul', 'Aug', 'Sep', 'Okt', 'Nov', 'Dez'];

export function toDateStr(d: Date): string {
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

export function parseDateStr(s: string): Date {
  const [y, m, d] = s.split('-').map(Number);
  return new Date(y, (m || 1) - 1, d || 1);
}

export function isValidDateStr(s: unknown): s is string {
  if (typeof s !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(s)) return false;
  const d = parseDateStr(s);
  return toDateStr(d) === s;
}

export function addDays(s: string, n: number): string {
  const d = parseDateStr(s);
  d.setDate(d.getDate() + n);
  return toDateStr(d);
}

/** Calendar days from a to b (b - a). */
export function diffDays(a: string, b: string): number {
  const [ay, am, ad] = a.split('-').map(Number);
  const [by, bm, bd] = b.split('-').map(Number);
  const A = Date.UTC(ay, am - 1, ad);
  const B = Date.UTC(by, bm - 1, bd);
  return Math.round((B - A) / 86_400_000);
}

export function monthKey(s: string): string {
  return s.slice(0, 7);
}

export function monthLabel(key: string): string {
  const m = Number(key.slice(5, 7));
  return MONTH_NAMES[m - 1] ?? key;
}

/** Monday of the week that contains s. */
export function weekStartStr(s: string): string {
  const d = parseDateStr(s);
  const offset = (d.getDay() + 6) % 7;
  d.setDate(d.getDate() - offset);
  return toDateStr(d);
}

export function defaultStartDate(today: string): string {
  return today < CHALLENGE_DEFAULT_START ? CHALLENGE_DEFAULT_START : today;
}

export function seasonLabel(startDate: string): string {
  const startYear = startDate.slice(0, 4);
  const endYear = addDays(startDate, DAYS - 1).slice(0, 4);
  return startYear === endYear ? startYear : `${startYear}/${endYear.slice(2)}`;
}

/** Day number 1..365 for a date, or null when outside the challenge. */
export function dayNumberFor(startDate: string, date: string): number | null {
  const n = diffDays(startDate, date) + 1;
  return n >= 1 && n <= DAYS ? n : null;
}

/** Splits reps into a suggested set plan (max 15 sets, about 10 reps each). */
export function suggestedSets(remaining: number): number[] {
  const n = Math.floor(remaining);
  if (n <= 0) return [];
  const count = Math.min(15, Math.max(1, Math.round(n / 10)));
  const base = Math.floor(n / count);
  const rest = n % count;
  return Array.from({ length: count }, (_, i) => base + (i < rest ? 1 : 0));
}

/**
 * Computes the day-by-day ledger from challenge, entries and "today" (local date).
 *
 * Rules:
 * - Day n has base target n.
 * - A day is complete when reps >= target and (no proof needed or an AI-verified proof exists).
 * - On a closed missed day: 1 joker per calendar month is used automatically. It keeps the
 *   streak and skips that day's own base reps. Carried debt from earlier days stays. Further
 *   missed days carry their unpaid reps (including old debt) to the next day.
 * - Today is never closed automatically.
 */
export function computeLedger(challenge: Challenge, entries: EntryMap, today: string): Ledger {
  const start = challenge.startDate;
  const end = addDays(start, DAYS - 1);
  const started = today >= start;
  const ended = today > end;

  const days: DayLedger[] = [];
  const jokerCounts: Record<string, number> = {};
  const monthReps: Record<string, number> = {};
  const monthOrder: string[] = [];
  let carry = 0;
  let todayLedger: DayLedger | null = null;

  for (let n = 1; n <= DAYS; n++) {
    const date = addDays(start, n - 1);
    const base = n;
    const entry = entries[date];

    if (date > today) {
      days.push({
        date,
        dayNumber: n,
        base,
        debtIn: 0,
        target: base,
        done: 0,
        open: base,
        status: 'future',
        jokerUsed: false,
        proofRequired: false,
        proofOk: true,
        hasProof: false,
        setsLogged: 0,
      });
      continue;
    }

    const isToday = date === today;
    const debtIn = carry;
    const target = base + debtIn;
    const repsRaw = Math.max(0, Math.floor(Number(entry?.reps) || 0));
    const done = Math.min(repsRaw, target);
    const hasProof = !!entry?.proof?.aiVerified;
    // Today follows the current setting. Closed days use the snapshot taken when reps were logged.
    const proofRequired = isToday ? !!challenge.proofMode : !!(challenge.proofMode && entry?.proofRequired);
    const proofOk = !proofRequired || hasProof;
    const complete = target > 0 && done >= target && proofOk;

    let status: DayStatus;
    let jokerUsed = false;
    if (complete) {
      status = 'done';
      carry = 0;
    } else if (isToday) {
      status = 'pending';
    } else {
      const mk = monthKey(date);
      if ((jokerCounts[mk] ?? 0) < JOKERS_PER_MONTH) {
        status = 'joker';
        jokerUsed = true;
        jokerCounts[mk] = (jokerCounts[mk] ?? 0) + 1;
        carry = debtIn; // old debt stays; only this day's base reps are skipped
      } else {
        status = 'open';
        carry = target - done;
      }
    }

    if (done > 0) {
      const mk = monthKey(date);
      if (!(mk in monthReps)) {
        monthReps[mk] = 0;
        monthOrder.push(mk);
      }
      monthReps[mk] += done;
    }

    const day: DayLedger = {
      date,
      dayNumber: n,
      base,
      debtIn,
      target,
      done,
      open: complete ? 0 : target - done,
      status,
      jokerUsed,
      proofRequired,
      proofOk,
      hasProof,
      setsLogged: Array.isArray(entry?.sets) ? entry.sets.length : 0,
    };
    days.push(day);
    if (isToday) todayLedger = day;
  }

  // Streaks. A pending today does not break the running streak yet.
  let currentStreak = 0;
  {
    let i = todayLedger ? days.indexOf(todayLedger) : days.length - 1;
    if (i >= 0 && days[i].status === 'pending') i--;
    while (i >= 0 && (days[i].status === 'done' || days[i].status === 'joker')) {
      currentStreak++;
      i--;
    }
  }

  let longestStreak = 0;
  let run = 0;
  for (const d of days) {
    if (d.status === 'done' || d.status === 'joker') {
      run++;
      if (run > longestStreak) longestStreak = run;
    } else if (d.status === 'open') {
      run = 0;
    }
    // pending and future days are skipped without breaking the run
  }

  let totalReps = 0;
  let totalTargetSoFar = 0;
  let daysDone = 0;
  let daysJoker = 0;
  let daysOpen = 0;
  let verifiedDays = 0;
  let aiRepsTotal = 0;
  let proofDays = 0;
  let totalSets = 0;
  for (const d of days) {
    if (d.status === 'future') continue;
    totalTargetSoFar += d.base;
    totalReps += d.done;
    if (d.status === 'done') daysDone++;
    else if (d.status === 'joker') daysJoker++;
    else if (d.status === 'open') daysOpen++;
    const e = entries[d.date];
    if (e?.proof?.aiVerified) {
      verifiedDays++;
      aiRepsTotal += Number(e.proof.aiReps) || 0;
    }
    if (e?.proof) proofDays++;
    if (Array.isArray(e?.sets)) totalSets += e.sets.length;
  }

  let openDebt = 0;
  if (todayLedger) openDebt = todayLedger.debtIn;
  else if (ended) openDebt = carry;
  const jokersUsedTotal = Object.values(jokerCounts).reduce((a, b) => a + b, 0);
  const jokerAvailableThisMonth = todayLedger
    ? (jokerCounts[monthKey(today)] ?? 0) < JOKERS_PER_MONTH
    : false;

  // Current week (Monday to today).
  let weekDone = 0;
  let weekElapsed = 0;
  let weekJoker = 0;
  if (todayLedger) {
    const ws = weekStartStr(today);
    for (const d of days) {
      if (d.status === 'future') continue;
      if (d.date >= ws && d.date <= today) {
        weekElapsed++;
        if (d.status === 'done') weekDone++;
        else if (d.status === 'joker') weekJoker++;
      }
    }
  }

  const monthTotals: MonthTotal[] = monthOrder
    .slice()
    .sort()
    .map((key) => ({
      key,
      month: Number(key.slice(5, 7)),
      year: Number(key.slice(0, 4)),
      label: monthLabel(key),
      reps: monthReps[key] ?? 0,
    }));
  let bestMonth: MonthTotal | null = null;
  for (const mt of monthTotals) {
    if (!bestMonth || mt.reps > bestMonth.reps) bestMonth = mt;
  }

  const maxTests: MaxTest[] = [];
  for (const d of days) {
    if (d.status === 'future') continue;
    const v = entries[d.date]?.maxTest;
    if (typeof v === 'number' && v > 0) maxTests.push({ date: d.date, dayNumber: d.dayNumber, value: Math.floor(v) });
  }

  return {
    days,
    today: todayLedger,
    started,
    ended,
    dayNumberToday: todayLedger?.dayNumber ?? null,
    totalReps,
    totalTargetSoFar,
    daysDone,
    daysJoker,
    daysOpen,
    openDebt,
    currentStreak,
    longestStreak,
    bestMonth,
    monthTotals,
    jokersUsedByMonth: jokerCounts,
    jokersUsedTotal,
    jokerAvailableThisMonth,
    weekDone,
    weekElapsed,
    weekJoker,
    maxTests,
    verifiedDays,
    aiRepsTotal,
    proofDays,
    totalSets,
  };
}

export interface FriendSummary {
  exercise: string;
  startDate: string;
  season: string;
  started: boolean;
  ended: boolean;
  dayNumber: number | null;
  todayTarget: number;
  todayDone: number;
  todayComplete: boolean;
  todayProofRequired: boolean;
  todayProofOk: boolean;
  currentStreak: number;
  longestStreak: number;
  daysDone: number;
  percentDays: number;
  totalReps: number;
  verifiedDays: number;
  aiRepsTotal: number;
  weekDone: number;
  weekElapsed: number;
  jokerAvailableThisMonth: boolean;
  openDebt: number;
  recent: { date: string; status: DayStatus }[];
}

/** Compact progress summary shown to friends (and on public cards). */
export function buildFriendSummary(
  challenge: Challenge,
  entries: EntryMap,
  today: string,
  recentDays = 14,
): FriendSummary {
  const ledger = computeLedger(challenge, entries, today);
  const processed = ledger.days.filter((d) => d.status !== 'future');
  const recent = processed.slice(-recentDays).map((d) => ({ date: d.date, status: d.status }));
  return {
    exercise: exerciseFor(challenge).name,
    startDate: challenge.startDate,
    season: seasonLabel(challenge.startDate),
    started: ledger.started,
    ended: ledger.ended,
    dayNumber: ledger.dayNumberToday,
    todayTarget: ledger.today?.target ?? 0,
    todayDone: ledger.today?.done ?? 0,
    todayComplete: ledger.today?.status === 'done',
    todayProofRequired: ledger.today?.proofRequired ?? false,
    todayProofOk: ledger.today?.proofOk ?? true,
    currentStreak: ledger.currentStreak,
    longestStreak: ledger.longestStreak,
    daysDone: ledger.daysDone,
    percentDays: Math.round((ledger.daysDone / DAYS) * 1000) / 10,
    totalReps: ledger.totalReps,
    verifiedDays: ledger.verifiedDays,
    aiRepsTotal: ledger.aiRepsTotal,
    weekDone: ledger.weekDone,
    weekElapsed: ledger.weekElapsed,
    jokerAvailableThisMonth: ledger.jokerAvailableThisMonth,
    openDebt: ledger.openDebt,
    recent,
  };
}

// ---------- Fingerprint helpers (dHash frames) ----------

export function isValidFingerprint(fp: string): boolean {
  if (typeof fp !== 'string') return false;
  const parts = fp.split(',');
  if (parts.length < 3 || parts.length > 12) return false;
  return parts.every((p) => /^[0-9a-f]{16}$/.test(p));
}

export function isValidHash(hash: string): boolean {
  return typeof hash === 'string' && /^[0-9a-f]{64}$/.test(hash);
}

function popcount(x: number): number {
  let c = 0;
  let v = x;
  while (v) {
    v &= v - 1;
    c++;
  }
  return c;
}

/** Hamming distance between two 64-bit hex strings (0..64). */
export function hammingHex(a: string, b: string): number {
  if (a.length !== b.length) return 64;
  let dist = 0;
  for (let i = 0; i < a.length; i++) {
    const x = parseInt(a[i], 16) ^ parseInt(b[i], 16);
    if (Number.isNaN(x)) return 64;
    dist += popcount(x);
  }
  return dist;
}

/** Average per-frame dHash distance between two fingerprints (0..64). */
export function fingerprintDistance(a: string, b: string): number {
  const fa = a.split(',');
  const fb = b.split(',');
  const n = Math.min(fa.length, fb.length);
  if (n === 0) return 64;
  let sum = 0;
  for (let i = 0; i < n; i++) sum += hammingHex(fa[i], fb[i]);
  return sum / n;
}

/** True when two fingerprints look like the same footage. */
export function fingerprintsSimilar(a: string, b: string, maxAvgBits = 8): boolean {
  if (!isValidFingerprint(a) || !isValidFingerprint(b)) return false;
  return fingerprintDistance(a, b) <= maxAvgBits;
}

export function formatNumber(n: number): string {
  return Math.round(n).toLocaleString('de-DE');
}

export function formatPercent(part: number, whole: number): string {
  if (whole <= 0) return '0 %';
  const p = (part / whole) * 100;
  return `${p >= 10 ? Math.round(p) : Math.round(p * 10) / 10} %`.replace('.', ',');
}
