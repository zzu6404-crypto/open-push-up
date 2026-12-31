import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react';
import {
  DAYS,
  YEAR_GOAL,
  addDays,
  buildFriendSummary,
  computeLedger,
  exerciseFor,
  fingerprintsSimilar,
  suggestedSets,
  type Challenge,
  type DayEntry,
  type EntryMap,
  type FriendSummary,
  type Ledger,
  type Proof,
} from './shared/logic';
import {
  ApiError,
  api,
  type CardPublishResponse,
  type FriendsPayload,
  type StateResponse,
  type User,
} from './lib/api';
import {
  DEV_TOOLS,
  clearLocal,
  getToday,
  getToken,
  loadLocal,
  saveLocal,
  setDevDate,
  setServerBase,
  setToken as setStoredToken,
  type LocalState,
} from './lib/storage';
import { syncReminders, syncWidget } from './lib/native';

export type Mode = 'loading' | 'onboarding' | 'local' | 'account';

export interface StartInput {
  displayName: string;
  exerciseId: string;
  customExercise?: string;
  startDate: string;
  proofMode: boolean;
  reminderEnabled: boolean;
  reminderTime: string;
}

interface AccountData {
  user: User;
  challenge: Challenge;
  entries: EntryMap;
}

interface AppContextValue {
  mode: Mode;
  bootError: string | null;
  retryBoot: () => Promise<void>;
  today: string;
  user: User | null;
  token: string | null;
  displayName: string;
  challenge: Challenge | null;
  entries: EntryMap;
  ledger: Ledger | null;
  meSummary: FriendSummary | null;
  friends: FriendsPayload | null;
  friendsError: string | null;
  refreshFriends: () => Promise<void>;
  startChallenge: (input: StartInput) => void;
  addReps: (amount: number) => Promise<void>;
  undoLast: () => Promise<void>;
  setProof: (proof: Proof) => Promise<void>;
  setProofMode: (on: boolean) => Promise<void>;
  setReminder: (enabled: boolean, time: string) => Promise<void>;
  setDisplayName: (name: string) => Promise<void>;
  setMaxTest: (value: number) => Promise<void>;
  register: (input: { email: string; username: string; password: string }) => Promise<void>;
  login: (input: { login: string; password: string }) => Promise<void>;
  logout: () => void;
  publishCard: () => Promise<CardPublishResponse>;
  changeServer: (url: string) => void;
  addFriend: (username: string) => Promise<{ status: string }>;
  respondRequest: (id: number, accept: boolean) => Promise<void>;
  nudge: (friendId: number) => Promise<void>;
  markNudgesSeen: (ids?: number[]) => Promise<void>;
  devSetDate: (date: string | null) => void;
  devLoadDemo: () => void;
  devReset: () => void;
}

const EMPTY_ENTRIES: EntryMap = {};

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const [mode, setMode] = useState<Mode>('loading');
  const [bootError, setBootError] = useState<string | null>(null);
  const [local, setLocal] = useState<LocalState | null>(null);
  const [account, setAccount] = useState<AccountData | null>(null);
  const [token, setTokenState] = useState<string | null>(null);
  const [today, setToday] = useState<string>(() => getToday());
  const [friends, setFriends] = useState<FriendsPayload | null>(null);
  const [friendsError, setFriendsError] = useState<string | null>(null);

  const persistLocal = useCallback((next: LocalState) => {
    setLocal(next);
    saveLocal(next);
  }, []);

  const boot = useCallback(async () => {
    setBootError(null);
    const l = loadLocal();
    setLocal(l);
    const tok = getToken();
    if (tok) {
      try {
        const data = await api<StateResponse>('/api/state', { token: tok, today: getToday() });
        if (!data.challenge) throw new ApiError(500, 'no_challenge', 'Auf diesem Konto fehlt die Challenge.');
        setTokenState(tok);
        setAccount({ user: data.user, challenge: data.challenge, entries: data.entries });
        setToday(getToday());
        setMode('account');
        return;
      } catch (err) {
        if (err instanceof ApiError && err.status === 401) {
          setStoredToken(null);
        } else {
          setBootError(err instanceof Error ? err.message : 'Server nicht erreichbar.');
          return;
        }
      }
    }
    setMode(l ? 'local' : 'onboarding');
  }, []);

  useEffect(() => {
    void boot();
  }, [boot]);

  // Keep the local calendar date fresh (midnight rollover).
  useEffect(() => {
    const timer = window.setInterval(() => {
      const t = getToday();
      setToday((prev) => (prev === t ? prev : t));
    }, 20_000);
    return () => window.clearInterval(timer);
  }, []);

  const challenge = mode === 'account' ? account?.challenge ?? null : local?.challenge ?? null;
  const entries = mode === 'account' ? account?.entries ?? EMPTY_ENTRIES : local?.entries ?? EMPTY_ENTRIES;
  const displayName = mode === 'account' ? account?.user.displayName ?? '' : local?.displayName ?? '';
  const user = mode === 'account' ? account?.user ?? null : null;

  const ledger = useMemo(
    () => (challenge ? computeLedger(challenge, entries, today) : null),
    [challenge, entries, today],
  );

  const meSummary = useMemo(
    () => (challenge ? buildFriendSummary(challenge, entries, today) : null),
    [challenge, entries, today],
  );

  const fetchFriends = useCallback(async (tok: string, forToday: string) => {
    try {
      const data = await api<FriendsPayload>('/api/friends', { token: tok, today: forToday });
      setFriends(data);
      setFriendsError(null);
    } catch (err) {
      setFriendsError(err instanceof Error ? err.message : 'Freunde konnten nicht geladen werden.');
    }
  }, []);

  useEffect(() => {
    if (mode === 'account' && token) void fetchFriends(token, today);
  }, [mode, token, today, fetchFriends]);

  useEffect(() => {
    if (mode !== 'account' || !token) return;
    const onFocus = () => {
      const t = getToday();
      void fetchFriends(token, t);
    };
    window.addEventListener('focus', onFocus);
    return () => window.removeEventListener('focus', onFocus);
  }, [mode, token, fetchFriends]);

  // Widget + local reminders follow the current state.
  useEffect(() => {
    if (!challenge || !ledger) return;
    const t = ledger.today;
    void syncWidget({
      startDate: challenge.startDate,
      exerciseName: exerciseFor(challenge).name,
      proofMode: challenge.proofMode,
      today,
      dayNumber: ledger.dayNumberToday ?? 0,
      target: t?.target ?? 0,
      done: t?.done ?? 0,
      completed: t?.status === 'done',
      ended: ledger.ended,
      streak: ledger.currentStreak,
      jokerFree: ledger.jokerAvailableThisMonth,
    });
    void syncReminders(challenge, ledger, today);
  }, [
    mode,
    challenge,
    today,
    ledger?.ended,
    ledger?.currentStreak,
    ledger?.dayNumberToday,
    ledger?.today?.status,
    ledger?.today?.target,
    ledger?.today?.done,
    ledger?.today?.debtIn,
    ledger?.today?.proofOk,
    ledger?.jokerAvailableThisMonth,
  ]);

  const refreshFriends = useCallback(async () => {
    if (mode === 'account' && token) await fetchFriends(token, today);
  }, [mode, token, today, fetchFriends]);

  const storeEntry = useCallback(
    async (date: string, next: DayEntry): Promise<DayEntry> => {
      if (mode === 'account' && token) {
        const res = await api<{ entry: DayEntry }>(`/api/entries/${date}`, {
          method: 'PUT',
          token,
          today,
          body: {
            reps: next.reps,
            sets: next.sets ?? [],
            proofRequired: !!next.proofRequired,
            maxTest: next.maxTest ?? null,
          },
        });
        setAccount((a) => (a ? { ...a, entries: { ...a.entries, [date]: res.entry } } : a));
        return res.entry;
      }
      if (!local) throw new Error('Keine Challenge gefunden.');
      const saved: DayEntry = { ...next, updatedAt: new Date().toISOString() };
      persistLocal({ ...local, entries: { ...local.entries, [date]: saved } });
      return saved;
    },
    [mode, token, today, local, persistLocal],
  );

  const addReps = useCallback(
    async (amount: number) => {
      if (!challenge || !ledger?.today) return;
      const day = ledger.today;
      if (day.status === 'done') return;
      const cur = entries[today] ?? { reps: 0, sets: [] };
      const reps = cur.reps ?? 0;
      const add = Math.max(0, Math.floor(amount));
      const newReps = Math.min(day.target, reps + add);
      if (newReps <= reps) return;
      const next: DayEntry = {
        ...cur,
        reps: newReps,
        sets: [...(cur.sets ?? []), newReps - reps],
        proofRequired: cur.proofRequired ?? challenge.proofMode,
      };
      const saved = await storeEntry(today, next);
      if (mode === 'account' && token) {
        const nowDone = saved.reps >= day.target && (!challenge.proofMode || !!saved.proof);
        if (nowDone) void fetchFriends(token, today);
      }
    },
    [challenge, ledger, entries, today, storeEntry, mode, token, fetchFriends],
  );

  const undoLast = useCallback(async () => {
    if (!ledger?.today || ledger.today.status === 'done') return;
    const cur = entries[today];
    if (!cur) return;
    const sets = cur.sets ?? [];
    const last = sets.length ? sets[sets.length - 1] : (cur.reps ?? 0) > 0 ? 1 : 0;
    if (last <= 0) return;
    await storeEntry(today, {
      ...cur,
      reps: Math.max(0, (cur.reps ?? 0) - last),
      sets: sets.slice(0, sets.length ? -1 : 0),
    });
  }, [ledger, entries, today, storeEntry]);

  const setProof = useCallback(
    async (proof: Proof) => {
      if (!challenge) throw new Error('Keine Challenge.');
      if (mode === 'account' && token) {
        const res = await api<{ entry: DayEntry }>('/api/proofs', {
          method: 'POST',
          token,
          today,
          body: {
            date: today,
            hash: proof.hash,
            fingerprint: proof.fingerprint,
            aiReps: proof.aiReps,
            durationMs: proof.durationMs,
            engine: proof.engine,
          },
        });
        setAccount((a) => (a ? { ...a, entries: { ...a.entries, [today]: res.entry } } : a));
        void fetchFriends(token, today);
        return;
      }
      if (!local) throw new Error('Keine Challenge.');
      const duplicate = local.seenProofs.some(
        (p) => p.hash === proof.hash || fingerprintsSimilar(p.fingerprint, proof.fingerprint),
      );
      if (duplicate) throw new Error('Dieses Video wurde schon einmal verwendet.');
      const cur = local.entries[today] ?? { reps: 0, sets: [] };
      const nextEntry: DayEntry = {
        ...cur,
        proof: { ...proof, at: new Date().toISOString() },
        proofRequired: true,
      };
      persistLocal({
        ...local,
        entries: { ...local.entries, [today]: nextEntry },
        seenProofs: [...local.seenProofs, { hash: proof.hash, fingerprint: proof.fingerprint, date: today }],
      });
    },
    [challenge, mode, token, today, local, fetchFriends, persistLocal],
  );

  const setProofMode = useCallback(
    async (on: boolean) => {
      if (!challenge) return;
      const cur = entries[today];
      const touchToday = !!cur && ((cur.reps ?? 0) > 0 || !!cur.proof);
      if (mode === 'account' && token) {
        const res = await api<{ challenge: Challenge }>('/api/challenge', {
          method: 'PUT',
          token,
          today,
          body: { ...challenge, proofMode: on },
        });
        let updated: DayEntry | null = null;
        if (touchToday && cur) {
          const e = await api<{ entry: DayEntry }>(`/api/entries/${today}`, {
            method: 'PUT',
            token,
            today,
            body: { reps: cur.reps, sets: cur.sets ?? [], proofRequired: on, maxTest: cur.maxTest ?? null },
          });
          updated = e.entry;
        }
        setAccount((a) =>
          a
            ? {
                ...a,
                challenge: res.challenge,
                entries: updated ? { ...a.entries, [today]: updated } : a.entries,
              }
            : a,
        );
      } else if (local) {
        const nextEntries =
          touchToday && cur ? { ...local.entries, [today]: { ...cur, proofRequired: on } } : local.entries;
        persistLocal({ ...local, challenge: { ...local.challenge, proofMode: on }, entries: nextEntries });
      }
    },
    [challenge, entries, today, mode, token, local, persistLocal],
  );

  const setReminder = useCallback(
    async (enabled: boolean, time: string) => {
      if (!challenge) return;
      const nextCh: Challenge = { ...challenge, reminderEnabled: enabled, reminderTime: time };
      if (mode === 'account' && token) {
        const res = await api<{ challenge: Challenge }>('/api/challenge', {
          method: 'PUT',
          token,
          today,
          body: nextCh,
        });
        setAccount((a) => (a ? { ...a, challenge: res.challenge } : a));
      } else if (local) {
        persistLocal({ ...local, challenge: nextCh });
      }
    },
    [challenge, mode, token, today, local, persistLocal],
  );

  const setDisplayName = useCallback(
    async (name: string) => {
      const clean = name.trim().slice(0, 30);
      if (!clean) return;
      if (mode === 'account' && token && account) {
        const res = await api<{ user: User }>('/api/profile', {
          method: 'PATCH',
          token,
          today,
          body: { displayName: clean },
        });
        setAccount((a) => (a ? { ...a, user: res.user } : a));
      } else if (local) {
        persistLocal({ ...local, displayName: clean });
      }
    },
    [mode, token, account, local, today, persistLocal],
  );

  const setMaxTest = useCallback(
    async (value: number) => {
      if (!challenge || !ledger?.today) return;
      const v = Math.floor(value);
      if (!Number.isFinite(v) || v < 1 || v > 1000) {
        throw new Error('Bitte gib eine Zahl zwischen 1 und 1000 ein.');
      }
      const cur = entries[today] ?? { reps: 0, sets: [], proofRequired: challenge.proofMode };
      await storeEntry(today, { ...cur, maxTest: v });
      if (mode === 'account' && token) void fetchFriends(token, today);
    },
    [challenge, ledger, entries, today, storeEntry, mode, token, fetchFriends],
  );

  const startChallenge = useCallback(
    (input: StartInput) => {
      const next: LocalState = {
        v: 1,
        displayName: input.displayName.trim().slice(0, 30) || 'Du',
        challenge: {
          startDate: input.startDate,
          exerciseId: input.exerciseId,
          customExercise: input.exerciseId === 'custom' ? (input.customExercise ?? '').trim().slice(0, 30) || null : null,
          proofMode: input.proofMode,
          reminderEnabled: input.reminderEnabled,
          reminderTime: input.reminderTime || '19:00',
        },
        entries: {},
        seenProofs: [],
      };
      persistLocal(next);
      setMode('local');
    },
    [persistLocal],
  );

  const register = useCallback(
    async (input: { email: string; username: string; password: string }) => {
      const snap = local ?? loadLocal();
      const ch = snap?.challenge ?? challenge;
      if (!ch) throw new Error('Bitte starte zuerst deine Challenge.');
      const res = await api<StateResponse & { token: string }>('/api/auth/register', {
        method: 'POST',
        token: null,
        today,
        body: {
          email: input.email,
          username: input.username,
          password: input.password,
          displayName: snap?.displayName ?? displayName,
          challenge: ch,
          entries: snap?.entries ?? entries,
        },
      });
      if (!res.challenge) throw new Error('Das Konto konnte nicht vollständig angelegt werden.');
      setStoredToken(res.token);
      setTokenState(res.token);
      setAccount({ user: res.user, challenge: res.challenge, entries: res.entries });
      setFriends(null);
      setFriendsError(null);
      setMode('account');
      void fetchFriends(res.token, today);
    },
    [local, challenge, displayName, entries, today, fetchFriends],
  );

  const login = useCallback(
    async (input: { login: string; password: string }) => {
      const res = await api<StateResponse & { token: string }>('/api/auth/login', {
        method: 'POST',
        token: null,
        today,
        body: input,
      });
      if (!res.challenge) throw new Error('Dieses Konto hat noch keine Challenge.');
      setStoredToken(res.token);
      setTokenState(res.token);
      setAccount({ user: res.user, challenge: res.challenge, entries: res.entries });
      setFriends(null);
      setFriendsError(null);
      setMode('account');
      void fetchFriends(res.token, today);
    },
    [today, fetchFriends],
  );

  const logout = useCallback(() => {
    setStoredToken(null);
    setTokenState(null);
    setAccount(null);
    setFriends(null);
    setFriendsError(null);
    const l = loadLocal();
    setLocal(l);
    setMode(l ? 'local' : 'onboarding');
  }, []);

  const publishCard = useCallback(async () => {
    if (mode !== 'account' || !token) throw new Error('Für die Prüfseite brauchst du ein Konto.');
    return api<CardPublishResponse>('/api/card/publish', { method: 'POST', token, today });
  }, [mode, token, today]);

  const changeServer = useCallback((url: string) => {
    setServerBase(url);
    setStoredToken(null);
    window.location.reload();
  }, []);

  const addFriend = useCallback(
    async (username: string) => {
      if (mode !== 'account' || !token) throw new Error('Bitte melde dich an.');
      const res = await api<{ ok: boolean; status: string }>('/api/friends/request', {
        method: 'POST',
        token,
        today,
        body: { username },
      });
      await fetchFriends(token, today);
      return { status: res.status };
    },
    [mode, token, today, fetchFriends],
  );

  const respondRequest = useCallback(
    async (id: number, accept: boolean) => {
      if (mode !== 'account' || !token) return;
      await api('/api/friends/respond', { method: 'POST', token, today, body: { id, accept } });
      await fetchFriends(token, today);
    },
    [mode, token, today, fetchFriends],
  );

  const nudge = useCallback(
    async (friendId: number) => {
      if (mode !== 'account' || !token) throw new Error('Bitte melde dich an.');
      try {
        await api(`/api/friends/${friendId}/nudge`, { method: 'POST', token, today });
      } finally {
        await fetchFriends(token, today);
      }
    },
    [mode, token, today, fetchFriends],
  );

  const markNudgesSeen = useCallback(
    async (ids?: number[]) => {
      if (mode !== 'account' || !token) return;
      try {
        await api('/api/nudges/seen', { method: 'POST', token, today, body: ids ? { ids } : {} });
      } catch (err) {
        console.warn('[nudges]', err);
      }
      setFriends((f) =>
        f ? { ...f, nudges: ids ? f.nudges.filter((n) => !ids.includes(n.id)) : [] } : f,
      );
    },
    [mode, token, today],
  );

  const devSetDate = useCallback(
    (date: string | null) => {
      if (!DEV_TOOLS) return;
      setDevDate(date);
      setToday(getToday());
    },
    [],
  );

  const devLoadDemo = useCallback(() => {
    if (!DEV_TOOLS) return;
    const start = '2027-01-01';
    const upto = 330;
    const demoEntries: EntryMap = {};
    for (let n = 1; n <= upto; n++) {
      const date = addDays(start, n - 1);
      const maxTest = n === 1 ? 20 : n === 100 ? 38 : n === 200 ? 51 : n === 300 ? 62 : undefined;
      demoEntries[date] = {
        reps: n,
        sets: suggestedSets(n),
        proofRequired: false,
        ...(maxTest ? { maxTest } : {}),
      };
    }
    const state: LocalState = {
      v: 1,
      displayName: 'Alex',
      challenge: {
        startDate: start,
        exerciseId: 'pushups',
        customExercise: null,
        proofMode: false,
        reminderEnabled: true,
        reminderTime: '19:00',
      },
      entries: demoEntries,
      seenProofs: [],
    };
    setStoredToken(null);
    setTokenState(null);
    setAccount(null);
    setFriends(null);
    setDevDate(addDays(start, upto));
    persistLocal(state);
    setToday(getToday());
    setMode('local');
  }, [persistLocal]);

  const devReset = useCallback(() => {
    if (!DEV_TOOLS) return;
    setStoredToken(null);
    setTokenState(null);
    setDevDate(null);
    clearLocal();
    setAccount(null);
    setFriends(null);
    setLocal(null);
    setToday(getToday());
    setMode('onboarding');
  }, []);

  const value: AppContextValue = {
    mode,
    bootError,
    retryBoot: boot,
    today,
    user,
    token,
    displayName,
    challenge,
    entries,
    ledger,
    meSummary,
    friends,
    friendsError,
    refreshFriends,
    startChallenge,
    addReps,
    undoLast,
    setProof,
    setProofMode,
    setReminder,
    setDisplayName,
    setMaxTest,
    register,
    login,
    logout,
    publishCard,
    changeServer,
    addFriend,
    respondRequest,
    nudge,
    markNudgesSeen,
    devSetDate,
    devLoadDemo,
    devReset,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used inside AppProvider');
  return ctx;
}
