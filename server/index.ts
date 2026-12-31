import express, { type NextFunction, type Request, type Response } from 'express';
import cors from 'cors';
import { DatabaseSync } from 'node:sqlite';
import { createHmac, randomBytes, randomUUID, scryptSync, timingSafeEqual } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  DAYS,
  DEFAULT_REMINDER_TIME,
  EXERCISE_IDS,
  MIN_AI_REPS,
  YEAR_GOAL,
  addDays,
  buildFriendSummary,
  computeLedger,
  dayNumberFor,
  exerciseFor,
  fingerprintsSimilar,
  isValidDateStr,
  isValidFingerprint,
  isValidHash,
  seasonLabel,
  toDateStr,
  type Challenge,
  type DayEntry,
  type EntryMap,
  type FriendSummary,
  type Proof,
} from '../src/shared/logic.ts';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');

type Row = Record<string, any>;

interface UserRow {
  id: number;
  email: string;
  username: string;
  display_name: string;
  password_hash: string;
  created_at: string;
}

interface PublicUser {
  id: number;
  email: string;
  username: string;
  displayName: string;
}

function nowIso(): string {
  return new Date().toISOString();
}

function normalizeUsername(raw: unknown): string {
  return String(raw ?? '').trim().replace(/^@+/, '').toLowerCase();
}

function validateUsername(u: string): string | null {
  if (!/^[a-z0-9_]{3,20}$/.test(u)) {
    return 'Der @Name braucht 3 bis 20 Zeichen: Kleinbuchstaben, Zahlen oder Unterstrich.';
  }
  return null;
}

function validateEmail(e: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(e) && e.length <= 120;
}

function hashPassword(password: string): string {
  const salt = randomBytes(16).toString('hex');
  const hash = scryptSync(password, salt, 32).toString('hex');
  return `${salt}:${hash}`;
}

function checkPassword(password: string, stored: string): boolean {
  const [salt, hash] = String(stored).split(':');
  if (!salt || !hash) return false;
  const calc = scryptSync(password, salt, 32);
  const expected = Buffer.from(hash, 'hex');
  return calc.length === expected.length && timingSafeEqual(calc, expected);
}

function fail(res: Response, status: number, error: string, message: string) {
  return res.status(status).json({ error, message });
}

function sanitizeChallenge(raw: any): Challenge | null {
  if (!raw || typeof raw !== 'object') return null;
  const startDate = isValidDateStr(raw.startDate) ? raw.startDate : null;
  if (!startDate) return null;
  const exerciseId = EXERCISE_IDS.includes(raw.exerciseId) ? String(raw.exerciseId) : null;
  if (!exerciseId) return null;
  const customExercise =
    exerciseId === 'custom' && typeof raw.customExercise === 'string' && raw.customExercise.trim()
      ? raw.customExercise.trim().slice(0, 30)
      : null;
  const reminderTime =
    typeof raw.reminderTime === 'string' && /^([01]\d|2[0-3]):[0-5]\d$/.test(raw.reminderTime)
      ? raw.reminderTime
      : DEFAULT_REMINDER_TIME;
  return {
    startDate,
    exerciseId,
    customExercise,
    proofMode: raw.proofMode !== false,
    reminderEnabled: raw.reminderEnabled !== false,
    reminderTime,
  };
}

function sanitizeEntry(raw: any, existing?: DayEntry | null): DayEntry | null {
  if (!raw || typeof raw !== 'object') return null;
  const reps = Math.max(0, Math.min(200_000, Math.floor(Number(raw.reps) || 0)));
  const sets = Array.isArray(raw.sets)
    ? raw.sets
        .slice(0, 300)
        .map((v: any) => Math.floor(Number(v)))
        .filter((v: number) => Number.isFinite(v) && v > 0)
    : [];
  const maxTestRaw = raw.maxTest;
  const maxTest =
    typeof maxTestRaw === 'number' && Number.isFinite(maxTestRaw) && maxTestRaw > 0
      ? Math.min(10_000, Math.floor(maxTestRaw))
      : null;
  const proofRequired = raw.proofRequired === true;
  return {
    reps,
    sets,
    maxTest,
    proofRequired,
    proof: existing?.proof ?? raw.proof ?? null,
    updatedAt: nowIso(),
  };
}

function sanitizeProof(raw: any, at = nowIso()): Proof | null {
  if (!raw || typeof raw !== 'object') return null;
  if (!isValidHash(raw.hash) || !isValidFingerprint(raw.fingerprint)) return null;
  const aiReps = Math.floor(Number(raw.aiReps));
  if (!Number.isFinite(aiReps) || aiReps < MIN_AI_REPS || aiReps > 200) return null;
  const durationMs = Math.floor(Number(raw.durationMs));
  if (!Number.isFinite(durationMs) || durationMs < 1000 || durationMs > 30_000) return null;
  const engine = String(raw.engine ?? 'mediapipe-pose').slice(0, 60);
  return {
    hash: String(raw.hash),
    fingerprint: String(raw.fingerprint),
    aiReps,
    durationMs,
    engine,
    at,
    aiVerified: true,
  };
}

export function createApp(dataDir: string) {
  mkdirSync(dataDir, { recursive: true });
  const db = new DatabaseSync(join(dataDir, 'openpushup.db'));
  db.exec('PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;');
  db.exec(`
    CREATE TABLE IF NOT EXISTS users (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      email TEXT NOT NULL UNIQUE,
      username TEXT NOT NULL UNIQUE,
      display_name TEXT NOT NULL,
      password_hash TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS challenges (
      user_id INTEGER PRIMARY KEY,
      start_date TEXT NOT NULL,
      exercise_id TEXT NOT NULL,
      custom_exercise TEXT,
      proof_mode INTEGER NOT NULL DEFAULT 1,
      reminder_enabled INTEGER NOT NULL DEFAULT 1,
      reminder_time TEXT NOT NULL DEFAULT '19:00',
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS entries (
      user_id INTEGER NOT NULL,
      date TEXT NOT NULL,
      reps INTEGER NOT NULL DEFAULT 0,
      sets_json TEXT NOT NULL DEFAULT '[]',
      proof_required INTEGER NOT NULL DEFAULT 0,
      proof_json TEXT,
      max_test INTEGER,
      updated_at TEXT NOT NULL,
      PRIMARY KEY (user_id, date)
    );
    CREATE TABLE IF NOT EXISTS proofs (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      user_id INTEGER NOT NULL,
      date TEXT NOT NULL,
      hash TEXT NOT NULL UNIQUE,
      fingerprint TEXT NOT NULL,
      ai_reps INTEGER NOT NULL,
      duration_ms INTEGER NOT NULL,
      engine TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS friendships (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      requester_id INTEGER NOT NULL,
      addressee_id INTEGER NOT NULL,
      status TEXT NOT NULL CHECK(status IN ('pending','accepted')),
      created_at TEXT NOT NULL,
      responded_at TEXT,
      UNIQUE(requester_id, addressee_id)
    );
    CREATE TABLE IF NOT EXISTS nudges (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      from_id INTEGER NOT NULL,
      to_id INTEGER NOT NULL,
      day TEXT NOT NULL,
      created_at TEXT NOT NULL,
      seen INTEGER NOT NULL DEFAULT 0,
      UNIQUE(from_id, to_id, day)
    );
    CREATE TABLE IF NOT EXISTS cards (
      user_id INTEGER PRIMARY KEY,
      token TEXT NOT NULL UNIQUE,
      snapshot_json TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );
  `);

  const secretPath = join(dataDir, 'secret.key');
  let secret: string;
  if (existsSync(secretPath)) {
    secret = readFileSync(secretPath, 'utf8').trim();
  } else {
    secret = randomBytes(32).toString('hex');
    writeFileSync(secretPath, secret, { mode: 0o600 });
  }

  // ---------- token helpers ----------
  function signToken(userId: number): string {
    const payload = Buffer.from(JSON.stringify({ uid: userId, exp: Date.now() + 60 * 86_400_000 })).toString(
      'base64url',
    );
    const sig = createHmac('sha256', secret).update(payload).digest('base64url');
    return `${payload}.${sig}`;
  }

  function verifyToken(token: string): number | null {
    const parts = token.split('.');
    if (parts.length !== 2) return null;
    const [payload, sig] = parts;
    const expected = createHmac('sha256', secret).update(payload).digest('base64url');
    const a = Buffer.from(sig);
    const b = Buffer.from(expected);
    if (a.length !== b.length || !timingSafeEqual(a, b)) return null;
    try {
      const data = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8'));
      if (typeof data.uid !== 'number' || typeof data.exp !== 'number' || data.exp < Date.now()) return null;
      return data.uid;
    } catch {
      return null;
    }
  }

  // ---------- DB read helpers ----------
  function userRowById(id: number): UserRow | undefined {
    return db.prepare('SELECT * FROM users WHERE id = ?').get(id) as UserRow | undefined;
  }

  function publicUser(row: UserRow): PublicUser {
    return { id: row.id, email: row.email, username: row.username, displayName: row.display_name };
  }

  function challengeByUser(userId: number): Challenge | null {
    const row = db.prepare('SELECT * FROM challenges WHERE user_id = ?').get(userId) as Row | undefined;
    if (!row) return null;
    return {
      startDate: row.start_date,
      exerciseId: row.exercise_id,
      customExercise: row.custom_exercise ?? null,
      proofMode: !!row.proof_mode,
      reminderEnabled: !!row.reminder_enabled,
      reminderTime: row.reminder_time,
    };
  }

  function saveChallenge(userId: number, ch: Challenge) {
    const now = nowIso();
    db.prepare(
      `INSERT INTO challenges (user_id, start_date, exercise_id, custom_exercise, proof_mode, reminder_enabled, reminder_time, created_at, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT(user_id) DO UPDATE SET
         start_date = excluded.start_date,
         exercise_id = excluded.exercise_id,
         custom_exercise = excluded.custom_exercise,
         proof_mode = excluded.proof_mode,
         reminder_enabled = excluded.reminder_enabled,
         reminder_time = excluded.reminder_time,
         updated_at = excluded.updated_at`,
    ).run(
      userId,
      ch.startDate,
      ch.exerciseId,
      ch.customExercise ?? null,
      ch.proofMode ? 1 : 0,
      ch.reminderEnabled ? 1 : 0,
      ch.reminderTime,
      now,
      now,
    );
  }

  function rowToEntry(row: Row): DayEntry {
    let proof: Proof | null = null;
    if (row.proof_json) {
      try {
        proof = JSON.parse(row.proof_json) as Proof;
      } catch {
        proof = null;
      }
    }
    let sets: number[] = [];
    try {
      const parsed = JSON.parse(row.sets_json);
      if (Array.isArray(parsed)) sets = parsed;
    } catch {
      sets = [];
    }
    return {
      reps: Number(row.reps) || 0,
      sets,
      proof,
      proofRequired: !!row.proof_required,
      maxTest: row.max_test ?? null,
      updatedAt: row.updated_at,
    };
  }

  function entryByDate(userId: number, date: string): DayEntry | null {
    const row = db.prepare('SELECT * FROM entries WHERE user_id = ? AND date = ?').get(userId, date) as Row | undefined;
    return row ? rowToEntry(row) : null;
  }

  function entriesByUser(userId: number): EntryMap {
    const rows = db.prepare('SELECT * FROM entries WHERE user_id = ? ORDER BY date').all(userId) as Row[];
    const map: EntryMap = {};
    for (const row of rows) map[row.date] = rowToEntry(row);
    return map;
  }

  function upsertEntry(userId: number, date: string, entry: DayEntry) {
    const proofJson = entry.proof ? JSON.stringify(entry.proof) : null;
    const now = nowIso();
    db.prepare(
      `INSERT INTO entries (user_id, date, reps, sets_json, proof_required, proof_json, max_test, updated_at)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?)
       ON CONFLICT(user_id, date) DO UPDATE SET
         reps = excluded.reps,
         sets_json = excluded.sets_json,
         proof_required = excluded.proof_required,
         proof_json = excluded.proof_json,
         max_test = excluded.max_test,
         updated_at = excluded.updated_at`,
    ).run(
      userId,
      date,
      Math.max(0, Math.floor(entry.reps || 0)),
      JSON.stringify(entry.sets ?? []),
      entry.proofRequired ? 1 : 0,
      proofJson,
      entry.maxTest ?? null,
      now,
    );
  }

  function unseenNudges(userId: number) {
    const rows = db
      .prepare(
        `SELECT n.id, n.from_id AS fromId, u.username, u.display_name AS displayName, n.day, n.created_at AS createdAt
         FROM nudges n JOIN users u ON u.id = n.from_id
         WHERE n.to_id = ? AND n.seen = 0 ORDER BY n.id DESC`,
      )
      .all(userId) as Row[];
    return rows.map((r) => ({
      id: Number(r.id),
      fromId: Number(r.fromId),
      username: String(r.username),
      displayName: String(r.displayName),
      day: String(r.day),
      createdAt: String(r.createdAt),
    }));
  }

  function stateFor(userId: number) {
    const row = userRowById(userId)!;
    return {
      user: publicUser(row),
      challenge: challengeByUser(userId),
      entries: entriesByUser(userId),
      nudges: unseenNudges(userId),
    };
  }

  function getToday(req: Request): string {
    const h = req.header('x-local-date');
    return isValidDateStr(h) ? h : toDateStr(new Date());
  }

  // ---------- app ----------
  const app = express();
  app.disable('x-powered-by');
  app.use(cors({ origin: true }));
  app.use(express.json({ limit: '2mb' }));

  const requireAuth = (req: Request, res: Response, next: NextFunction) => {
    const header = req.header('authorization') ?? '';
    const token = header.startsWith('Bearer ') ? header.slice(7).trim() : '';
    const uid = token ? verifyToken(token) : null;
    if (!uid || !userRowById(uid)) {
      return fail(res, 401, 'unauthorized', 'Bitte melde dich an.');
    }
    res.locals.uid = uid;
    next();
  };

  app.get('/api/health', (_req, res) => {
    res.json({ ok: true, name: 'Open Push-Up', time: nowIso() });
  });

  // ----- auth -----
  app.post('/api/auth/register', (req, res) => {
    const body = req.body ?? {};
    const email = String(body.email ?? '').trim().toLowerCase();
    const username = normalizeUsername(body.username);
    const displayName = String(body.displayName ?? '').trim().slice(0, 30);
    const password = String(body.password ?? '');

    if (!validateEmail(email)) return fail(res, 400, 'invalid_email', 'Bitte gib eine gültige E-Mail-Adresse ein.');
    const nameErr = validateUsername(username);
    if (nameErr) return fail(res, 400, 'invalid_username', nameErr);
    if (displayName.length < 1) return fail(res, 400, 'invalid_name', 'Bitte gib einen Namen ein.');
    if (password.length < 8) return fail(res, 400, 'weak_password', 'Das Passwort braucht mindestens 8 Zeichen.');

    let userId: number;
    try {
      const result = db
        .prepare('INSERT INTO users (email, username, display_name, password_hash, created_at) VALUES (?, ?, ?, ?, ?)')
        .run(email, username, displayName, hashPassword(password), nowIso());
      userId = Number(result.lastInsertRowid);
    } catch (err: any) {
      const msg = String(err?.message ?? '');
      if (msg.includes('users.email')) return fail(res, 409, 'email_taken', 'Diese E-Mail ist schon registriert.');
      if (msg.includes('users.username')) return fail(res, 409, 'username_taken', 'Dieser @Name ist schon vergeben.');
      throw err;
    }

    const ch = sanitizeChallenge(body.challenge);
    if (ch) {
      saveChallenge(userId, ch);
      // Import local progress (solo -> account).
      if (body.entries && typeof body.entries === 'object') {
        for (const [date, rawEntry] of Object.entries(body.entries as Record<string, any>)) {
          if (!isValidDateStr(date) || dayNumberFor(ch.startDate, date) == null) continue;
          const entry = sanitizeEntry(rawEntry, null);
          if (!entry) continue;
          if (rawEntry?.proof && entry.proofRequired) {
            const proof = sanitizeProof(rawEntry.proof);
            if (proof) {
              const proofs = db.prepare('SELECT hash, fingerprint FROM proofs').all() as Row[];
              const duplicate =
                proofs.some((p) => p.hash === proof.hash) ||
                proofs.some((p) => fingerprintsSimilar(String(p.fingerprint), proof.fingerprint));
              if (!duplicate) {
                db.prepare(
                  'INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
                ).run(userId, date, proof.hash, proof.fingerprint, proof.aiReps, proof.durationMs, proof.engine, proof.at);
                entry.proof = proof;
              } else {
                entry.proof = null;
              }
            } else {
              entry.proof = null;
            }
          } else {
            entry.proof = null;
          }
          upsertEntry(userId, date, entry);
        }
      }
    }

    res.status(201).json({ token: signToken(userId), ...stateFor(userId) });
  });

  app.post('/api/auth/login', (req, res) => {
    const login = String(req.body?.login ?? '').trim().toLowerCase().replace(/^@+/, '');
    const password = String(req.body?.password ?? '');
    if (!login || !password) return fail(res, 400, 'invalid_input', 'Bitte E-Mail oder @Name und Passwort eingeben.');
    const row = db.prepare('SELECT * FROM users WHERE email = ? OR username = ?').get(login, login) as
      | UserRow
      | undefined;
    if (!row || !checkPassword(password, row.password_hash)) {
      return fail(res, 401, 'invalid_credentials', 'E-Mail, @Name oder Passwort stimmt nicht.');
    }
    res.json({ token: signToken(row.id), ...stateFor(row.id) });
  });

  app.get('/api/state', requireAuth, (_req, res) => {
    res.json(stateFor(res.locals.uid));
  });

  // ----- challenge & profile -----
  app.put('/api/challenge', requireAuth, (req, res) => {
    const ch = sanitizeChallenge(req.body);
    if (!ch) return fail(res, 400, 'invalid_challenge', 'Die Challenge-Daten sind unvollständig.');
    saveChallenge(res.locals.uid, ch);
    res.json({ challenge: ch });
  });

  app.patch('/api/profile', requireAuth, (req, res) => {
    const displayName = String(req.body?.displayName ?? '').trim().slice(0, 30);
    if (displayName.length < 1) return fail(res, 400, 'invalid_name', 'Bitte gib einen Namen ein.');
    db.prepare('UPDATE users SET display_name = ? WHERE id = ?').run(displayName, res.locals.uid);
    const row = userRowById(res.locals.uid)!;
    res.json({ user: publicUser(row) });
  });

  // ----- entries -----
  app.put('/api/entries/:date', requireAuth, (req, res) => {
    const date = req.params.date;
    const uid = res.locals.uid;
    const ch = challengeByUser(uid);
    if (!ch) return fail(res, 409, 'no_challenge', 'Starte zuerst deine Challenge.');
    if (!isValidDateStr(date) || dayNumberFor(ch.startDate, date) == null) {
      return fail(res, 400, 'invalid_date', 'Dieses Datum liegt außerhalb deiner Challenge.');
    }
    const existing = entryByDate(uid, date);
    const entry = sanitizeEntry(req.body, existing);
    if (!entry) return fail(res, 400, 'invalid_entry', 'Der Eintrag ist ungültig.');
    // A proof can only be attached through /api/proofs.
    entry.proof = existing?.proof ?? null;
    upsertEntry(uid, date, entry);
    res.json({ entry: entryByDate(uid, date) });
  });

  // ----- video proof: dedupe + attach (the video never leaves the device) -----
  app.post('/api/proofs', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const ch = challengeByUser(uid);
    if (!ch) return fail(res, 409, 'no_challenge', 'Starte zuerst deine Challenge.');
    const date = String(req.body?.date ?? '');
    if (!isValidDateStr(date) || dayNumberFor(ch.startDate, date) == null) {
      return fail(res, 400, 'invalid_date', 'Dieses Datum liegt außerhalb deiner Challenge.');
    }
    const proof = sanitizeProof(req.body);
    if (!proof) {
      return fail(res, 400, 'invalid_proof', 'Der Beweis ist ungültig oder die KI hat zu wenige Wiederholungen erkannt.');
    }
    const existing = entryByDate(uid, date);
    if (existing?.proof) {
      return fail(res, 409, 'proof_exists', 'Für diesen Tag gibt es schon einen Beweis.');
    }
    const proofs = db.prepare('SELECT id, user_id, hash, fingerprint FROM proofs').all() as Row[];
    const exact = proofs.find((p) => p.hash === proof.hash);
    if (exact) {
      return fail(res, 409, 'duplicate_video', 'Dieses Video wurde schon einmal verwendet.');
    }
    const similar = proofs.find((p) => fingerprintsSimilar(String(p.fingerprint), proof.fingerprint));
    if (similar) {
      return fail(res, 409, 'duplicate_video', 'Dieses Video sieht einem schon verwendeten Video zu ähnlich.');
    }
    try {
      db.prepare(
        'INSERT INTO proofs (user_id, date, hash, fingerprint, ai_reps, duration_ms, engine, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)',
      ).run(uid, date, proof.hash, proof.fingerprint, proof.aiReps, proof.durationMs, proof.engine, proof.at);
    } catch (err: any) {
      if (String(err?.message ?? '').includes('UNIQUE')) {
        return fail(res, 409, 'duplicate_video', 'Dieses Video wurde schon einmal verwendet.');
      }
      throw err;
    }
    const entry: DayEntry = existing ?? { reps: 0, sets: [], proofRequired: true, maxTest: null };
    entry.proof = proof;
    entry.proofRequired = true;
    upsertEntry(uid, date, entry);
    res.json({ entry: entryByDate(uid, date) });
  });

  // ----- friends -----
  function friendshipAccepted(a: number, b: number): boolean {
    const row = db
      .prepare(
        `SELECT id FROM friendships WHERE status = 'accepted' AND
         ((requester_id = ? AND addressee_id = ?) OR (requester_id = ? AND addressee_id = ?))`,
      )
      .get(a, b, b, a);
    return !!row;
  }

  function friendsPayload(uid: number, today: string) {
    const rows = db
      .prepare(`SELECT * FROM friendships WHERE status = 'accepted' AND (requester_id = ? OR addressee_id = ?)`)
      .all(uid, uid) as Row[];
    const friends = rows
      .map((r) => {
        const otherId = Number(r.requester_id) === uid ? Number(r.addressee_id) : Number(r.requester_id);
        const u = userRowById(otherId);
        if (!u) return null;
        const ch = challengeByUser(otherId);
        let summary: FriendSummary | null = null;
        if (ch) summary = buildFriendSummary(ch, entriesByUser(otherId), today);
        return { id: u.id, username: u.username, displayName: u.display_name, summary };
      })
      .filter(Boolean) as Array<{ id: number; username: string; displayName: string; summary: FriendSummary | null }>;
    friends.sort((a, b) => {
      const wa = a.summary && a.summary.weekElapsed > 0 ? a.summary.weekDone / a.summary.weekElapsed : -1;
      const wb = b.summary && b.summary.weekElapsed > 0 ? b.summary.weekDone / b.summary.weekElapsed : -1;
      if (wb !== wa) return wb - wa;
      const pa = a.summary?.daysDone ?? -1;
      const pb = b.summary?.daysDone ?? -1;
      if (pb !== pa) return pb - pa;
      return a.displayName.localeCompare(b.displayName, 'de');
    });

    const incomingRows = db
      .prepare(
        `SELECT f.id AS requestId, u.id, u.username, u.display_name AS displayName
         FROM friendships f JOIN users u ON u.id = f.requester_id
         WHERE f.addressee_id = ? AND f.status = 'pending' ORDER BY f.id DESC`,
      )
      .all(uid) as Row[];
    const outgoingRows = db
      .prepare(
        `SELECT f.id AS requestId, u.id, u.username, u.display_name AS displayName
         FROM friendships f JOIN users u ON u.id = f.addressee_id
         WHERE f.requester_id = ? AND f.status = 'pending' ORDER BY f.id DESC`,
      )
      .all(uid) as Row[];
    const sentRows = db.prepare('SELECT to_id FROM nudges WHERE from_id = ? AND day = ?').all(uid, today) as Row[];

    const mapReq = (r: Row) => ({
      requestId: Number(r.requestId),
      id: Number(r.id),
      username: String(r.username),
      displayName: String(r.displayName),
    });
    return {
      friends,
      incoming: incomingRows.map(mapReq),
      outgoing: outgoingRows.map(mapReq),
      nudges: unseenNudges(uid),
      sentToday: sentRows.map((r) => Number(r.to_id)),
    };
  }

  app.get('/api/friends', requireAuth, (req, res) => {
    res.json(friendsPayload(res.locals.uid, getToday(req)));
  });

  app.post('/api/friends/request', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const username = normalizeUsername(req.body?.username);
    if (!username) return fail(res, 400, 'invalid_username', 'Bitte gib einen @Name ein.');
    const target = db.prepare('SELECT * FROM users WHERE username = ?').get(username) as UserRow | undefined;
    if (!target) return fail(res, 404, 'not_found', `Kein Konto mit @${username} gefunden.`);
    if (target.id === uid) return fail(res, 400, 'self', 'Du kannst dich nicht selbst hinzufügen.');

    const existing = db
      .prepare(
        `SELECT * FROM friendships WHERE (requester_id = ? AND addressee_id = ?) OR (requester_id = ? AND addressee_id = ?)`,
      )
      .get(uid, target.id, target.id, uid) as Row | undefined;
    if (existing) {
      if (existing.status === 'accepted') return fail(res, 409, 'already_friends', 'Ihr seid schon Freunde.');
      if (Number(existing.requester_id) === uid) {
        return fail(res, 409, 'already_sent', 'Die Anfrage ist schon unterwegs.');
      }
      // The other person already asked us: accept directly.
      db.prepare(`UPDATE friendships SET status = 'accepted', responded_at = ? WHERE id = ?`).run(
        nowIso(),
        existing.id,
      );
      return res.json({ ok: true, status: 'accepted' });
    }
    db.prepare(`INSERT INTO friendships (requester_id, addressee_id, status, created_at) VALUES (?, ?, 'pending', ?)`).run(
      uid,
      target.id,
      nowIso(),
    );
    res.status(201).json({ ok: true, status: 'pending' });
  });

  app.post('/api/friends/respond', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const id = Number(req.body?.id);
    const accept = req.body?.accept === true;
    if (!Number.isFinite(id)) return fail(res, 400, 'invalid_input', 'Anfrage nicht gefunden.');
    const row = db
      .prepare(`SELECT * FROM friendships WHERE id = ? AND addressee_id = ? AND status = 'pending'`)
      .get(id, uid) as Row | undefined;
    if (!row) return fail(res, 404, 'not_found', 'Diese Anfrage gibt es nicht mehr.');
    if (accept) {
      db.prepare(`UPDATE friendships SET status = 'accepted', responded_at = ? WHERE id = ?`).run(nowIso(), id);
    } else {
      db.prepare('DELETE FROM friendships WHERE id = ?').run(id);
    }
    res.json({ ok: true });
  });

  app.post('/api/friends/:id/nudge', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const targetId = Number(req.params.id);
    if (!Number.isFinite(targetId) || targetId === uid || !friendshipAccepted(uid, targetId)) {
      return fail(res, 403, 'not_friends', 'Du kannst nur Freunde anstupsen.');
    }
    const day = getToday(req);
    try {
      db.prepare('INSERT INTO nudges (from_id, to_id, day, seen, created_at) VALUES (?, ?, ?, 0, ?)').run(
        uid,
        targetId,
        day,
        nowIso(),
      );
    } catch (err: any) {
      if (String(err?.message ?? '').includes('UNIQUE')) {
        return fail(res, 409, 'already_nudged', 'Du hast heute schon angestupst.');
      }
      throw err;
    }
    res.status(201).json({ ok: true });
  });

  app.post('/api/nudges/seen', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const ids = Array.isArray(req.body?.ids) ? req.body.ids.map(Number).filter(Number.isFinite) : null;
    if (ids && ids.length > 0) {
      const stmt = db.prepare('UPDATE nudges SET seen = 1 WHERE id = ? AND to_id = ?');
      for (const id of ids) stmt.run(id, uid);
    } else {
      db.prepare('UPDATE nudges SET seen = 1 WHERE to_id = ? AND seen = 0').run(uid);
    }
    res.json({ ok: true });
  });

  app.delete('/api/friends/:id', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const other = Number(req.params.id);
    if (!Number.isFinite(other)) return fail(res, 400, 'invalid_input', 'Freund nicht gefunden.');
    db.prepare(
      `DELETE FROM friendships WHERE status = 'accepted' AND ((requester_id = ? AND addressee_id = ?) OR (requester_id = ? AND addressee_id = ?))`,
    ).run(uid, other, other, uid);
    res.json({ ok: true });
  });

  // ----- public proof card -----
  app.post('/api/card/publish', requireAuth, (req, res) => {
    const uid = res.locals.uid;
    const today = getToday(req);
    const ch = challengeByUser(uid);
    const user = userRowById(uid);
    if (!ch || !user) return fail(res, 409, 'no_challenge', 'Starte zuerst deine Challenge.');
    const ledger = computeLedger(ch, entriesByUser(uid), today);
    const exercise = exerciseFor(ch);
    const snapshot = {
      v: 1,
      displayName: user.display_name,
      username: user.username,
      exercise: exercise.name,
      season: seasonLabel(ch.startDate),
      startDate: ch.startDate,
      issuedAt: nowIso(),
      totalReps: ledger.totalReps,
      yearGoal: YEAR_GOAL,
      daysDone: ledger.daysDone,
      jokers: ledger.daysJoker,
      longestStreak: ledger.longestStreak,
      currentStreak: ledger.currentStreak,
      verifiedDays: ledger.verifiedDays,
      aiRepsTotal: ledger.aiRepsTotal,
      proofMode: ch.proofMode,
      percent: Math.round((ledger.daysDone / DAYS) * 1000) / 10,
      dayNumberToday: ledger.dayNumberToday,
    };
    const existing = db.prepare('SELECT token FROM cards WHERE user_id = ?').get(uid) as Row | undefined;
    const token = existing?.token ? String(existing.token) : randomBytes(12).toString('hex');
    db.prepare(
      `INSERT INTO cards (user_id, token, snapshot_json, updated_at) VALUES (?, ?, ?, ?)
       ON CONFLICT(user_id) DO UPDATE SET snapshot_json = excluded.snapshot_json, updated_at = excluded.updated_at`,
    ).run(uid, token, JSON.stringify(snapshot), nowIso());
    res.json({ token, snapshot, path: `/c/${token}` });
  });

  app.get('/api/public/card/:token', (req, res) => {
    const row = db.prepare('SELECT snapshot_json FROM cards WHERE token = ?').get(String(req.params.token)) as
      | Row
      | undefined;
    if (!row) return fail(res, 404, 'not_found', 'Diese Karte gibt es nicht.');
    try {
      res.json({ snapshot: JSON.parse(String(row.snapshot_json)) });
    } catch {
      fail(res, 500, 'corrupt', 'Die Karte konnte nicht gelesen werden.');
    }
  });

  // ----- static web app -----
  const distDir = join(ROOT, 'dist');
  if (existsSync(distDir)) {
    app.use(express.static(distDir, { index: false, maxAge: '1h' }));
  }
  app.use((req, res, next) => {
    if (req.method === 'GET' && !req.path.startsWith('/api/')) {
      const indexFile = join(distDir, 'index.html');
      if (existsSync(indexFile)) return res.sendFile(indexFile);
    }
    next();
  });

  // 404 for unknown API routes
  app.use('/api', (_req, res) => fail(res, 404, 'not_found', 'Diese Schnittstelle gibt es nicht.'));

  // error handler
  app.use((err: any, _req: Request, res: Response, _next: NextFunction) => {
    if (err?.type === 'entity.parse.failed') {
      return fail(res, 400, 'invalid_json', 'Ungültige Anfrage.');
    }
    console.error('[server error]', err);
    return fail(res, 500, 'server_error', 'Auf dem Server ist etwas schiefgelaufen.');
  });

  return app;
}

const isMain = process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const port = Number(process.env.PORT || 3001);
  const dataDir = process.env.DATA_DIR || join(ROOT, 'server', 'data');
  const app = createApp(dataDir);
  app.listen(port, '0.0.0.0', () => {
    console.log(`Open Push-Up Server läuft auf http://0.0.0.0:${port} (Daten: ${dataDir})`);
  });
}

void addDays;
