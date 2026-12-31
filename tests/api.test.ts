import test, { after, before } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import type { AddressInfo } from 'node:net';
import type { Server } from 'node:http';
import { createApp } from '../server/index.ts';

let server: Server;
let base = '';
let tmpDir = '';

before(async () => {
  tmpDir = mkdtempSync(join(process.cwd(), 'api-test-'));
  const app = createApp(tmpDir);
  server = await new Promise<Server>((resolve) => {
    const s = app.listen(0, '127.0.0.1', () => resolve(s));
  });
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});

after(async () => {
  await new Promise<void>((resolve) => server.close(() => resolve()));
  rmSync(tmpDir, { recursive: true, force: true });
});

interface ApiOptions {
  token?: string;
  body?: unknown;
  today?: string;
}

async function api(method: string, path: string, opts: ApiOptions = {}) {
  const headers: Record<string, string> = {};
  if (opts.body !== undefined) headers['content-type'] = 'application/json';
  if (opts.token) headers.authorization = `Bearer ${opts.token}`;
  if (opts.today) headers['x-local-date'] = opts.today;
  const res = await fetch(base + path, {
    method,
    headers,
    body: opts.body !== undefined ? JSON.stringify(opts.body) : undefined,
  });
  let json: any = null;
  try {
    json = await res.json();
  } catch {
    json = null;
  }
  return { status: res.status, json };
}

const challenge2027 = {
  startDate: '2027-01-01',
  exerciseId: 'pushups',
  proofMode: true,
  reminderEnabled: true,
  reminderTime: '19:00',
};

function fp(seed: number): string {
  // Deterministic, well-mixed 64-bit frames so different seeds are far apart in Hamming space.
  const mask = (1n << 64n) - 1n;
  let x = (BigInt(seed) + 1n) * 0x9e3779b97f4a7c15n & mask;
  const frames: string[] = [];
  for (let i = 0; i < 6; i++) {
    x ^= x >> 33n;
    x = (x * 0xff51afd7ed558ccdn) & mask;
    x ^= x >> 29n;
    frames.push(x.toString(16).padStart(16, '0'));
  }
  return frames.join(',');
}

function hash(seed: number): string {
  return seed.toString(16).padStart(64, '0');
}

function proofBody(seed: number, date: string, over: Record<string, unknown> = {}) {
  return { date, hash: hash(seed), fingerprint: fp(seed), aiReps: 5, durationMs: 6000, engine: 'test', ...over };
}

const token: Record<string, string> = {};
const id: Record<string, number> = {};

test('health endpoint', async () => {
  const r = await api('GET', '/api/health');
  assert.equal(r.status, 200);
  assert.equal(r.json.ok, true);
});

test('registration validates input and rejects duplicates', async () => {
  const alice = await api('POST', '/api/auth/register', {
    body: {
      email: 'Alice@Example.com',
      username: '@Alice',
      displayName: 'Alice',
      password: 'password123',
      challenge: challenge2027,
    },
  });
  assert.equal(alice.status, 201);
  assert.equal(alice.json.user.username, 'alice');
  assert.equal(alice.json.user.email, 'alice@example.com');
  assert.equal(alice.json.challenge.proofMode, true);
  assert.ok(alice.json.token);
  token.alice = alice.json.token;
  id.alice = alice.json.user.id;

  const dupName = await api('POST', '/api/auth/register', {
    body: { email: 'other@example.com', username: 'alice', displayName: 'Other', password: 'password123' },
  });
  assert.equal(dupName.status, 409);
  assert.equal(dupName.json.error, 'username_taken');

  const dupMail = await api('POST', '/api/auth/register', {
    body: { email: 'alice@example.com', username: 'alice2', displayName: 'Other', password: 'password123' },
  });
  assert.equal(dupMail.status, 409);
  assert.equal(dupMail.json.error, 'email_taken');

  for (const bad of [
    { email: 'nope', username: 'validname', displayName: 'X', password: 'password123' },
    { email: 'ok@example.com', username: 'a!', displayName: 'X', password: 'password123' },
    { email: 'ok@example.com', username: 'validname', displayName: 'X', password: 'short' },
    { email: 'ok@example.com', username: 'validname', displayName: '', password: 'password123' },
  ]) {
    const r = await api('POST', '/api/auth/register', { body: bad });
    assert.equal(r.status, 400, JSON.stringify(bad));
  }

  const bob = await api('POST', '/api/auth/register', {
    body: {
      email: 'bob@example.com',
      username: 'bob',
      displayName: 'Bob',
      password: 'password123',
      challenge: { ...challenge2027, proofMode: false },
    },
  });
  assert.equal(bob.status, 201);
  token.bob = bob.json.token;
  id.bob = bob.json.user.id;

  const carol = await api('POST', '/api/auth/register', {
    body: {
      email: 'carol@example.com',
      username: 'carol',
      displayName: 'Carol',
      password: 'password123',
      challenge: { ...challenge2027, proofMode: false },
    },
  });
  assert.equal(carol.status, 201);
  token.carol = carol.json.token;
  id.carol = carol.json.user.id;
});

test('login and auth', async () => {
  const wrong = await api('POST', '/api/auth/login', { body: { login: 'alice', password: 'wrongpassword' } });
  assert.equal(wrong.status, 401);
  const byMail = await api('POST', '/api/auth/login', { body: { login: 'alice@example.com', password: 'password123' } });
  assert.equal(byMail.status, 200);
  assert.equal(byMail.json.user.username, 'alice');
  const byHandle = await api('POST', '/api/auth/login', { body: { login: '@Alice', password: 'password123' } });
  assert.equal(byHandle.status, 200);

  const anon = await api('GET', '/api/state');
  assert.equal(anon.status, 401);
  const forged = await api('GET', '/api/state', { token: 'abc.def' });
  assert.equal(forged.status, 401);
  const state = await api('GET', '/api/state', { token: token.alice });
  assert.equal(state.status, 200);
  assert.equal(state.json.challenge.startDate, '2027-01-01');
  assert.equal(state.json.challenge.exerciseId, 'pushups');
});

test('entries: create, validate dates, preserve proofs', async () => {
  let r = await api('PUT', '/api/entries/2027-01-01', {
    token: token.alice,
    body: { reps: 1, sets: [1], proofRequired: true },
  });
  assert.equal(r.status, 200);
  assert.equal(r.json.entry.reps, 1);
  assert.deepEqual(r.json.entry.sets, [1]);
  assert.equal(r.json.entry.proofRequired, true);

  r = await api('PUT', '/api/entries/2028-01-01', { token: token.alice, body: { reps: 1, sets: [1] } });
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'invalid_date');

  r = await api('PUT', '/api/entries/2027-01-01', { token: token.bob, body: { reps: 1 } });
  assert.equal(r.status, 200);

  r = await api('PUT', '/api/entries/2027-01-01', { token: token.alice, body: 'kaputt' });
  assert.equal(r.status, 400);
});

test('proofs: AI threshold, duplicates across accounts, same day guard', async () => {
  // valid proof for Alice on Jan 2 (entry does not need reps yet)
  let r = await api('POST', '/api/proofs', { token: token.alice, body: proofBody(101, '2027-01-02') });
  assert.equal(r.status, 200, JSON.stringify(r.json));
  assert.equal(r.json.entry.proof.aiReps, 5);
  assert.equal(r.json.entry.proof.aiVerified, true);
  assert.equal(r.json.entry.proofRequired, true);

  // second proof for the same day
  r = await api('POST', '/api/proofs', { token: token.alice, body: proofBody(105, '2027-01-02') });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'proof_exists');

  // exact same video from another account
  r = await api('POST', '/api/proofs', { token: token.bob, body: proofBody(101, '2027-01-02') });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'duplicate_video');

  // near-duplicate fingerprint (one nibble different) from another account
  const near = fp(101).replace(/.$/, (c) => (c === '0' ? '1' : '0'));
  r = await api('POST', '/api/proofs', {
    token: token.bob,
    body: { ...proofBody(106, '2027-01-02'), fingerprint: near },
  });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'duplicate_video');

  // AI found too few reps
  r = await api('POST', '/api/proofs', { token: token.carol, body: proofBody(103, '2027-01-02', { aiReps: 2 }) });
  assert.equal(r.status, 400);
  assert.equal(r.json.error, 'invalid_proof');

  // invalid fingerprint / hash
  r = await api('POST', '/api/proofs', {
    token: token.carol,
    body: { ...proofBody(104, '2027-01-02'), fingerprint: 'zz' },
  });
  assert.equal(r.status, 400);
  r = await api('POST', '/api/proofs', { token: token.carol, body: { ...proofBody(104, '2027-01-02'), hash: 'abc' } });
  assert.equal(r.status, 400);

  // distinct video from Carol is accepted
  r = await api('POST', '/api/proofs', { token: token.carol, body: proofBody(104, '2027-01-02') });
  assert.equal(r.status, 200);

  // proof outside the challenge window
  r = await api('POST', '/api/proofs', { token: token.alice, body: proofBody(107, '2028-02-01') });
  assert.equal(r.status, 400);
});

test('challenge update (trust mode) and second entry keep the proof', async () => {
  let r = await api('PUT', '/api/challenge', {
    token: token.alice,
    body: { ...challenge2027, proofMode: false },
  });
  assert.equal(r.status, 200);
  assert.equal(r.json.challenge.proofMode, false);

  r = await api('PUT', '/api/entries/2027-01-02', {
    token: token.alice,
    body: { reps: 2, sets: [2], proofRequired: false },
  });
  assert.equal(r.status, 200);
  assert.equal(r.json.entry.reps, 2);
  assert.equal(r.json.entry.proof.aiReps, 5);

  r = await api('PUT', '/api/entries/2027-01-01', { token: token.bob, body: { reps: 1, sets: [1] } });
  r = await api('PUT', '/api/entries/2027-01-02', { token: token.bob, body: { reps: 2, sets: [2] } });
  assert.equal(r.status, 200);

  r = await api('GET', '/api/state', { token: token.alice, today: '2027-01-02' });
  assert.equal(r.status, 200);
  assert.equal(r.json.entries['2027-01-01'].reps, 1);
  assert.equal(r.json.entries['2027-01-02'].reps, 2);
  assert.equal(r.json.entries['2027-01-02'].proof.aiReps, 5);
});

test('friend requests, acceptance and auto-accept', async () => {
  // not friends yet
  let r = await api('POST', '/api/friends/request', { token: token.carol, body: { username: 'nobody' } });
  assert.equal(r.status, 404);
  r = await api('POST', '/api/friends/request', { token: token.carol, body: { username: 'carol' } });
  assert.equal(r.status, 400);

  r = await api('POST', '/api/friends/request', { token: token.alice, body: { username: '@Bob' } });
  assert.equal(r.status, 201);
  assert.equal(r.json.status, 'pending');
  r = await api('POST', '/api/friends/request', { token: token.alice, body: { username: 'bob' } });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'already_sent');

  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-02' });
  assert.equal(r.status, 200);
  assert.equal(r.json.incoming.length, 1);
  assert.equal(r.json.incoming[0].username, 'alice');
  const requestId = r.json.incoming[0].requestId;

  r = await api('GET', '/api/friends', { token: token.alice, today: '2027-01-02' });
  assert.equal(r.json.outgoing.length, 1);
  assert.equal(r.json.friends.length, 0);

  r = await api('POST', '/api/friends/respond', { token: token.alice, body: { id: requestId, accept: true } });
  assert.equal(r.status, 404); // only the addressee can respond

  r = await api('POST', '/api/friends/respond', { token: token.bob, body: { id: requestId, accept: true } });
  assert.equal(r.status, 200);

  r = await api('GET', '/api/friends', { token: token.alice, today: '2027-01-02' });
  assert.equal(r.json.friends.length, 1);
  const bob = r.json.friends[0];
  assert.equal(bob.username, 'bob');
  assert.equal(bob.summary.daysDone, 2);
  assert.equal(bob.summary.totalReps, 3);
  assert.equal(bob.summary.weekDone, 2);
  assert.equal(bob.summary.weekElapsed, 2);
  assert.equal(bob.summary.currentStreak, 2);
  assert.equal(bob.summary.exercise, 'Liegestütze');
  assert.equal(bob.summary.season, '2027');
  assert.equal(bob.summary.todayComplete, true);

  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-02' });
  const alice = r.json.friends[0];
  assert.equal(alice.username, 'alice');
  assert.equal(alice.summary.daysDone, 2);
  assert.equal(alice.summary.totalReps, 3);
  assert.equal(alice.summary.verifiedDays, 1);
  assert.equal(alice.summary.aiRepsTotal, 5);

  // Carol asks Bob, Bob already… not friends: pending. Bob asks Carol while pending -> auto-accept.
  r = await api('POST', '/api/friends/request', { token: token.carol, body: { username: 'bob' } });
  assert.equal(r.json.status, 'pending');
  r = await api('POST', '/api/friends/request', { token: token.bob, body: { username: 'carol' } });
  assert.equal(r.json.status, 'accepted');
  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-02' });
  assert.equal(r.json.friends.length, 2);
});

test('nudges only between friends, once per day, and can be marked seen', async () => {
  let r = await api('POST', `/api/friends/${id.carol}/nudge`, { token: token.alice, today: '2027-01-02' });
  assert.equal(r.status, 403);

  r = await api('POST', `/api/friends/${id.bob}/nudge`, { token: token.alice, today: '2027-01-02' });
  assert.equal(r.status, 201);
  r = await api('POST', `/api/friends/${id.bob}/nudge`, { token: token.alice, today: '2027-01-02' });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'already_nudged');

  // next day is allowed again
  r = await api('POST', `/api/friends/${id.bob}/nudge`, { token: token.alice, today: '2027-01-03' });
  assert.equal(r.status, 201);

  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-03' });
  assert.equal(r.json.nudges.length, 2);
  assert.equal(r.json.nudges[0].username, 'alice');
  assert.equal(r.json.nudges[0].displayName, 'Alice');
  const nudgeId = r.json.nudges[0].id;

  r = await api('POST', '/api/nudges/seen', { token: token.bob, body: { ids: [nudgeId] } });
  assert.equal(r.status, 200);
  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-03' });
  assert.equal(r.json.nudges.length, 1);
  r = await api('POST', '/api/nudges/seen', { token: token.bob, body: {} });
  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-03' });
  assert.equal(r.json.nudges.length, 0);

  r = await api('GET', '/api/friends', { token: token.alice, today: '2027-01-02' });
  assert.ok(r.json.sentToday.includes(id.bob));
});

test('proof card: publish keeps token, snapshot is public', async () => {
  let r = await api('POST', '/api/card/publish', { token: token.alice, today: '2027-01-02' });
  assert.equal(r.status, 200);
  const token1 = r.json.token;
  assert.ok(token1.length >= 16);
  assert.equal(r.json.path, `/c/${token1}`);
  assert.equal(r.json.snapshot.username, 'alice');
  assert.equal(r.json.snapshot.displayName, 'Alice');
  assert.equal(r.json.snapshot.exercise, 'Liegestütze');
  assert.equal(r.json.snapshot.season, '2027');
  assert.equal(r.json.snapshot.totalReps, 3);
  assert.equal(r.json.snapshot.daysDone, 2);
  assert.equal(r.json.snapshot.verifiedDays, 1);
  assert.equal(r.json.snapshot.aiRepsTotal, 5);
  assert.equal(r.json.snapshot.proofMode, false);
  assert.ok(r.json.snapshot.totalReps <= r.json.snapshot.yearGoal);

  r = await api('POST', '/api/card/publish', { token: token.alice, today: '2027-01-02' });
  assert.equal(r.json.token, token1);

  r = await api('GET', `/api/public/card/${token1}`);
  assert.equal(r.status, 200);
  assert.equal(r.json.snapshot.displayName, 'Alice');
  assert.equal(r.json.snapshot.totalReps, 3);

  r = await api('GET', '/api/public/card/doesnotexist');
  assert.equal(r.status, 404);
});

test('registration imports local progress and proofs', async () => {
  const importedProof = {
    hash: hash(201),
    fingerprint: fp(201),
    aiReps: 6,
    durationMs: 7000,
    engine: 'test',
    at: '2027-01-01T09:00:00.000Z',
    aiVerified: true,
  };
  let r = await api('POST', '/api/auth/register', {
    body: {
      email: 'dave@example.com',
      username: 'dave',
      displayName: 'Dave',
      password: 'password123',
      challenge: challenge2027,
      entries: {
        '2027-01-01': { reps: 1, sets: [1], proofRequired: true, proof: importedProof },
        '2026-12-31': { reps: 99, sets: [99], proofRequired: false },
        '2027-01-02': { reps: 2, sets: [2], proofRequired: true, proof: { ...importedProof } },
      },
    },
  });
  assert.equal(r.status, 201, JSON.stringify(r.json));
  const daveToken = r.json.token;
  // 2027-01-02 reuses the same hypothetical video -> proof dropped, entry still imported
  assert.equal(r.json.entries['2027-01-01'].proof.aiReps, 6);
  assert.ok(!r.json.entries['2027-01-02'].proof);
  assert.ok(!r.json.entries['2026-12-31']);

  r = await api('GET', '/api/state', { token: daveToken, today: '2027-01-01' });
  assert.equal(r.json.entries['2027-01-01'].reps, 1);

  // the imported proof is now globally blocked
  r = await api('POST', '/api/proofs', { token: token.carol, body: proofBody(201, '2027-01-03') });
  assert.equal(r.status, 409);
  assert.equal(r.json.error, 'duplicate_video');
});

test('profile rename and friend removal', async () => {
  let r = await api('PATCH', '/api/profile', { token: token.bob, body: { displayName: 'Bobby' } });
  assert.equal(r.status, 200);
  assert.equal(r.json.user.displayName, 'Bobby');
  r = await api('GET', '/api/friends', { token: token.alice, today: '2027-01-02' });
  const bob = r.json.friends.find((f: any) => f.username === 'bob');
  assert.equal(bob.displayName, 'Bobby');

  r = await api('DELETE', `/api/friends/${id.carol}`, { token: token.bob });
  assert.equal(r.status, 200);
  r = await api('GET', '/api/friends', { token: token.bob, today: '2027-01-02' });
  assert.equal(r.json.friends.length, 1);
});
