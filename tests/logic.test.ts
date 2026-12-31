import test from 'node:test';
import assert from 'node:assert/strict';
import {
  DAYS,
  YEAR_GOAL,
  addDays,
  buildFriendSummary,
  computeLedger,
  dayNumberFor,
  defaultStartDate,
  fingerprintDistance,
  fingerprintsSimilar,
  isValidFingerprint,
  seasonLabel,
  suggestedSets,
  weekStartStr,
  type Challenge,
  type EntryMap,
  type Proof,
} from '../src/shared/logic.ts';

const base: Challenge = {
  startDate: '2027-01-01',
  exerciseId: 'pushups',
  proofMode: false,
  reminderEnabled: true,
  reminderTime: '19:00',
};

const ch = (over: Partial<Challenge> = {}): Challenge => ({ ...base, ...over });
const FP = Array(6).fill('0f0f0f0f0f0f0f0f').join(',');

function proof(over: Partial<Proof> = {}): Proof {
  return {
    hash: 'a'.repeat(64),
    fingerprint: FP,
    aiReps: 5,
    durationMs: 6000,
    engine: 'test',
    at: '2027-01-01T10:00:00.000Z',
    aiVerified: true,
    ...over,
  };
}

test('date helpers and constants', () => {
  assert.equal(DAYS, 365);
  assert.equal(YEAR_GOAL, 66795);
  assert.equal(addDays('2027-01-01', 364), '2027-12-31');
  assert.equal(dayNumberFor('2027-01-01', '2027-01-01'), 1);
  assert.equal(dayNumberFor('2027-01-01', '2027-12-31'), 365);
  assert.equal(dayNumberFor('2027-01-01', '2028-01-01'), null);
  assert.equal(dayNumberFor('2027-01-01', '2026-12-31'), null);
  assert.equal(seasonLabel('2027-01-01'), '2027');
  assert.equal(seasonLabel('2027-10-01'), '2027/28');
  assert.equal(weekStartStr('2027-01-01'), '2026-12-28'); // Friday -> Monday
  assert.equal(defaultStartDate('2026-12-31'), '2027-01-01');
  assert.equal(defaultStartDate('2027-03-05'), '2027-03-05');
});

test('suggestedSets splits into 1..15 sets summing to the remaining reps', () => {
  assert.deepEqual(suggestedSets(0), []);
  assert.deepEqual(suggestedSets(-3), []);
  assert.deepEqual(suggestedSets(1), [1]);
  assert.deepEqual(suggestedSets(5), [5]);
  assert.deepEqual(suggestedSets(42), [11, 11, 10, 10]);
  assert.equal(suggestedSets(100).length, 10);
  assert.ok(suggestedSets(100).every((n) => n === 10));
  const big = suggestedSets(365);
  assert.equal(big.length, 15);
  assert.equal(big.reduce((a, b) => a + b, 0), 365);
  for (const n of [2, 12, 37, 99, 250, 511, 900]) {
    const sets = suggestedSets(n);
    assert.equal(sets.reduce((a, b) => a + b, 0), n);
    assert.ok(sets.length >= 1 && sets.length <= 15);
    assert.ok(Math.max(...sets) - Math.min(...sets) <= 1);
  }
});

test('day 1: one rep completes the day', () => {
  const l = computeLedger(ch(), { '2027-01-01': { reps: 1, sets: [1] } }, '2027-01-01');
  assert.equal(l.today?.status, 'done');
  assert.equal(l.today?.target, 1);
  assert.equal(l.today?.done, 1);
  assert.equal(l.currentStreak, 1);
  assert.equal(l.longestStreak, 1);
  assert.equal(l.totalReps, 1);
  assert.equal(l.daysDone, 1);
  assert.equal(l.openDebt, 0);
  assert.equal(l.jokerAvailableThisMonth, true);
  assert.equal(l.weekDone, 1);
  assert.equal(l.weekElapsed, 1);
  assert.equal(l.started, true);
  assert.equal(l.ended, false);
});

test('joker covers the first missed day, the next miss is carried over', () => {
  const entries: EntryMap = { '2027-01-01': { reps: 1, sets: [1] } };
  const l = computeLedger(ch(), entries, '2027-01-04');
  assert.equal(l.days[0].status, 'done');
  assert.equal(l.days[1].status, 'joker'); // Jan 2
  assert.equal(l.days[1].jokerUsed, true);
  assert.equal(l.days[2].status, 'open'); // Jan 3
  assert.equal(l.days[2].target, 3);
  assert.equal(l.days[2].open, 3);
  assert.equal(l.today?.date, '2027-01-04');
  assert.equal(l.today?.status, 'pending');
  assert.equal(l.today?.debtIn, 3);
  assert.equal(l.today?.target, 7);
  assert.equal(l.openDebt, 3);
  assert.equal(l.currentStreak, 0);
  assert.equal(l.longestStreak, 2);
  assert.equal(l.jokersUsedTotal, 1);
  assert.equal(l.jokerAvailableThisMonth, false);
});

test('partial reps and second miss accumulate into the next target', () => {
  const entries: EntryMap = {
    '2027-01-01': { reps: 1, sets: [1] },
    '2027-01-04': { reps: 2, sets: [2] },
  };
  const l = computeLedger(ch(), entries, '2027-01-05');
  assert.equal(l.days[1].status, 'joker'); // Jan 2
  assert.equal(l.days[2].status, 'open'); // Jan 3, 3 open
  assert.equal(l.days[3].status, 'open'); // Jan 4, target 7, 2 done
  assert.equal(l.days[3].target, 7);
  assert.equal(l.days[3].open, 5);
  assert.equal(l.days[3].done, 2);
  assert.equal(l.today?.target, 10);
  assert.equal(l.openDebt, 5);
  assert.equal(l.daysOpen, 2);
  assert.equal(l.daysDone, 1);
});

test('a new month gives a new joker, but old debt is not erased', () => {
  const entries: EntryMap = { '2027-01-01': { reps: 1, sets: [1] } };
  const l = computeLedger(ch(), entries, '2027-02-02');
  // Jan 1 done, Jan 2 joker, Jan 3..31 open. Feb 1 gets the February joker.
  assert.equal(l.days[30].date, '2027-01-31');
  assert.equal(l.days[30].status, 'open');
  const feb1 = l.days[31];
  const feb2 = l.days[32];
  assert.equal(feb1.date, '2027-02-01');
  assert.equal(feb1.status, 'joker');
  assert.equal(feb1.jokerUsed, true);
  // The joker skips Feb 1's own 32 reps; the debt from January stays.
  assert.equal(feb2.debtIn, feb1.debtIn);
  assert.equal(feb1.open, feb1.target);
  assert.equal(feb2.base, 33);
  assert.equal(feb2.target, feb2.base + feb2.debtIn);
  assert.equal(l.today?.target, feb2.base + feb2.debtIn);
  assert.equal(l.jokersUsedByMonth['2027-01'], 1);
  assert.equal(l.jokersUsedByMonth['2027-02'], 1);
  assert.equal(l.jokerAvailableThisMonth, false);
});

test('a completed day pays off all carried debt', () => {
  const entries: EntryMap = {
    '2027-01-01': { reps: 1, sets: [1] },
    '2027-01-04': { reps: 7, sets: [4, 3] }, // Jan 2 joker, Jan 3 open (3), Jan 4 target 7
  };
  const l = computeLedger(ch(), entries, '2027-01-05');
  assert.equal(l.days[2].status, 'open');
  assert.equal(l.days[3].status, 'done');
  assert.equal(l.today?.target, 5);
  assert.equal(l.today?.debtIn, 0);
  assert.equal(l.openDebt, 0);
  assert.equal(l.daysDone, 2);
  assert.equal(l.totalReps, 8);
});

test('proof mode: a day needs an AI-verified proof', () => {
  const c = ch({ proofMode: true });

  // Yesterday: full reps, no proof -> not done, closed as joker.
  let l = computeLedger(c, { '2027-01-01': { reps: 1, sets: [1], proofRequired: true } }, '2027-01-02');
  assert.equal(l.days[0].status, 'joker');
  assert.equal(l.days[0].proofRequired, true);
  assert.equal(l.days[0].proofOk, false);
  assert.equal(l.days[0].open, 0);

  // Yesterday: full reps + verified proof -> done.
  l = computeLedger(
    c,
    { '2027-01-01': { reps: 1, sets: [1], proofRequired: true, proof: proof({ aiReps: 1 }) } },
    '2027-01-02',
  );
  assert.equal(l.days[0].status, 'done');
  assert.equal(l.verifiedDays, 1);
  assert.equal(l.aiRepsTotal, 1);

  // Today: full reps without proof stays pending with 0 open.
  l = computeLedger(c, { '2027-01-01': { reps: 1, sets: [1] } }, '2027-01-01');
  assert.equal(l.today?.status, 'pending');
  assert.equal(l.today?.proofRequired, true);
  assert.equal(l.today?.proofOk, false);
  assert.equal(l.today?.open, 0);
  assert.equal(l.today?.done, 1);

  // Today: proof before reps is fine; with reps it completes.
  l = computeLedger(c, { '2027-01-01': { reps: 1, sets: [1], proof: proof() } }, '2027-01-01');
  assert.equal(l.today?.status, 'done');

  // An entry logged in trust mode stays valid after proof mode is switched on later.
  l = computeLedger(c, { '2027-01-01': { reps: 1, sets: [1], proofRequired: false } }, '2027-01-02');
  assert.equal(l.days[0].status, 'done');

  // Switching proof mode off turns a complete, unproven day into done.
  l = computeLedger(ch({ proofMode: false }), { '2027-01-01': { reps: 1, sets: [1], proofRequired: true } }, '2027-01-02');
  assert.equal(l.days[0].status, 'done');
});

test('streak counts joker days and ignores a pending today', () => {
  const entries: EntryMap = {
    '2027-01-01': { reps: 1, sets: [1] },
    '2027-01-03': { reps: 3, sets: [3] },
    '2027-01-04': { reps: 4, sets: [4] },
  };
  const l = computeLedger(ch(), entries, '2027-01-04');
  assert.equal(l.days[1].status, 'joker');
  assert.equal(l.currentStreak, 4);
  assert.equal(l.longestStreak, 4);
  assert.equal(l.daysDone, 3);
  assert.equal(l.daysJoker, 1);
  assert.equal(l.totalReps, 8);
});

test('capping: logged reps above the target do not inflate totals', () => {
  const l = computeLedger(ch(), { '2027-01-01': { reps: 9, sets: [9] } }, '2027-01-01');
  assert.equal(l.today?.done, 1);
  assert.equal(l.totalReps, 1);
});

test('future days stay future and before-start has no today', () => {
  const pre = computeLedger(ch(), {}, '2026-12-31');
  assert.equal(pre.started, false);
  assert.equal(pre.today, null);
  assert.equal(pre.totalReps, 0);
  assert.ok(pre.days.every((d) => d.status === 'future'));
  assert.equal(pre.jokerAvailableThisMonth, false);

  const early = computeLedger(ch(), {}, '2027-01-01');
  assert.equal(early.today?.status, 'pending');
  assert.equal(early.days[1].status, 'future');
  assert.equal(early.days[364].status, 'future');
});

test('after day 365 the challenge is ended', () => {
  const l = computeLedger(ch(), {}, '2028-01-01');
  assert.equal(l.ended, true);
  assert.equal(l.today, null);
  assert.ok(l.days.every((d) => d.status !== 'future'));
  assert.equal(l.days[364].date, '2027-12-31');
});

test('best month, max tests, totals and friend summary', () => {
  const entries: EntryMap = {
    '2027-01-01': { reps: 1, sets: [1], maxTest: 20 },
    '2027-01-02': { reps: 2, sets: [2], maxTest: 25 },
  };
  const l = computeLedger(ch(), entries, '2027-01-02');
  assert.equal(l.totalReps, 3);
  assert.equal(l.daysDone, 2);
  assert.equal(l.bestMonth?.label, 'Januar');
  assert.equal(l.bestMonth?.reps, 3);
  assert.deepEqual(l.maxTests, [
    { date: '2027-01-01', dayNumber: 1, value: 20 },
    { date: '2027-01-02', dayNumber: 2, value: 25 },
  ]);
  assert.equal(l.totalSets, 2);

  const s = buildFriendSummary(ch({ exerciseId: 'pullups' }), entries, '2027-01-02');
  assert.equal(s.exercise, 'Klimmzüge');
  assert.equal(s.season, '2027');
  assert.equal(s.daysDone, 2);
  assert.equal(s.percentDays, 0.5);
  assert.equal(s.totalReps, 3);
  assert.equal(s.weekDone, 2);
  assert.equal(s.weekElapsed, 2);
  assert.equal(s.currentStreak, 2);
  assert.equal(s.todayComplete, true);
  assert.deepEqual(s.recent, [
    { date: '2027-01-01', status: 'done' },
    { date: '2027-01-02', status: 'done' },
  ]);
});

test('fingerprint validation and similarity', () => {
  const a = FP;
  const oneBit = Array(6).fill('0f0f0f0f0f0f0f0e').join(',');
  const far = Array(6).fill('ffffffffffffffff').join(',');
  assert.equal(isValidFingerprint(a), true);
  assert.equal(isValidFingerprint('zz'), false);
  assert.equal(isValidFingerprint('0f0f0f0f0f0f0f0f'), false); // only one frame
  assert.ok(fingerprintDistance(a, a) === 0);
  assert.ok(fingerprintDistance(a, oneBit) <= 1);
  assert.equal(fingerprintsSimilar(a, oneBit), true);
  assert.equal(fingerprintsSimilar(a, far), false);
  assert.equal(fingerprintsSimilar(a, 'kaputt'), false);
});
