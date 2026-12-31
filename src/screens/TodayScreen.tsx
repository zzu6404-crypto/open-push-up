import { useEffect, useState } from 'react';
import { Check, Clock, Hand, ShieldCheck, ShieldOff, Undo2, Video } from 'lucide-react';
import { useApp } from '../state';
import { useToast } from '../components/Toast';
import { Ring, cx } from '../components/ui';
import { ProofSheet } from '../components/ProofSheet';
import { MaxTestSheet } from '../components/MaxTestSheet';
import {
  diffDays,
  exerciseFor,
  formatNumber,
  suggestedSets,
} from '../shared/logic';
import { formatClock, formatLongDate, formatWeekdayDate } from '../lib/format';

const TEST_DAYS = [1, 100, 200, 365];
const REST_MS = 60_000;

interface RestState {
  endAt: number;
  total: number;
}

export function TodayScreen({ onOpenWrapped, onOpenCard }: { onOpenWrapped: () => void; onOpenCard: () => void }) {
  const app = useApp();
  const toast = useToast();
  const { challenge, ledger, today, entries } = app;

  const [proofOpen, setProofOpen] = useState(false);
  const [maxTestOpen, setMaxTestOpen] = useState(false);
  const [rest, setRest] = useState<RestState | null>(null);
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    setRest(null);
  }, [today]);

  useEffect(() => {
    if (!rest) return;
    const id = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(id);
  }, [rest]);

  useEffect(() => {
    if (rest && now >= rest.endAt) setRest(null);
  }, [rest, now]);

  if (!challenge || !ledger) return null;

  const exercise = exerciseFor(challenge);
  const day = ledger.today;
  const dayEntry = entries[today];
  const proof = dayEntry?.proof ?? null;
  const nudges = app.friends?.nudges ?? [];

  const dateLabel = formatWeekdayDate(today);

  const nudgeBanner = nudges.length > 0 && (
    <div className="nudge-banner glass" role="status">
      <span className="nudge-icon" aria-hidden="true">
        <Hand size={18} strokeWidth={1.75} />
      </span>
      <div className="nudge-copy">
        <strong>{nudges[0].displayName}</strong> hat dich angestupst{nudges.length > 1 ? ` · +${nudges.length - 1}` : ''}
      </div>
      <button
        type="button"
        className="btn-quiet btn-small"
        onClick={() => void app.markNudgesSeen(nudges.map((nudge) => nudge.id))}
      >
        Gesehen
      </button>
    </div>
  );

  // ---------- before the start date ----------
  if (!ledger.started) {
    const daysLeft = diffDays(today, challenge.startDate);
    return (
      <div className="screen">
        <header className="screen-head">
          <div>
            <h1 className="screen-title">Heute</h1>
            <p className="screen-sub">{dateLabel}</p>
          </div>
        </header>
        {nudgeBanner}
        <section className="glass prestart">
          <p className="eyebrow">{daysLeft === 1 ? 'Start in 1 Tag' : `Start in ${daysLeft} Tagen`}</p>
          <div className="prestart-ring">
            <Ring size={212} stroke={12} value={0} color="var(--accent-dim)" ariaLabel="Tag 1 wartet">
              <span className="hero-caption">Tag 1 von 365</span>
              <span className="hero-number is-2">1</span>
              <span className="hero-unit">{exercise.name}</span>
            </Ring>
          </div>
          <h2 className="prestart-title">Los geht’s am {formatLongDate(challenge.startDate)}</h2>
          <p className="muted prestart-copy">
            Tag 1 wartet: 1 {exercise.name}. Danach jeden Tag eine Wiederholung mehr, bis Tag 365.
          </p>
          <div className="prestart-meta">
            <div>
              <span className="meta-label">Beweis</span>
              <span className="meta-value">{challenge.proofMode ? 'Video mit KI' : 'Vertrauensmodus'}</span>
            </div>
            <div>
              <span className="meta-label">Erinnerung</span>
              <span className="meta-value">
                {challenge.reminderEnabled ? `${challenge.reminderTime} Uhr` : 'Aus'}
              </span>
            </div>
          </div>
        </section>
      </div>
    );
  }

  // ---------- challenge finished ----------
  if (!day) {
    return (
      <div className="screen">
        <header className="screen-head">
          <div>
            <h1 className="screen-title">Heute</h1>
            <p className="screen-sub">{dateLabel}</p>
          </div>
        </header>
        {nudgeBanner}
        <section className="glass ended-card">
          <Ring size={220} stroke={14} value={1} ariaLabel="365 Tage geschafft">
            <span className="hero-caption">365 Tage</span>
            <span className="hero-number is-2">365</span>
            <span className="hero-unit">{exercise.name}</span>
          </Ring>
          <h2 className="prestart-title">Jahr vollbracht</h2>
          <p className="muted prestart-copy">
            {formatNumber(ledger.totalReps)} {exercise.name} in 365 Tagen. Sieh dir an, was du geschafft hast.
          </p>
          <div className="btn-row">
            <button type="button" className="btn btn-primary" onClick={onOpenWrapped}>
              Jahres-Rückblick
            </button>
            <button type="button" className="btn btn-glass" onClick={onOpenCard}>
              Beweis-Karte
            </button>
          </div>
        </section>
      </div>
    );
  }

  // ---------- normal day ----------
  const done = day.status === 'done';
  const remaining = Math.max(0, day.target - day.done);
  const plan = remaining > 0 ? suggestedSets(remaining) : [];
  const nextSet = plan[0] ?? remaining;
  const progressValue = day.target > 0 ? day.done / day.target : 0;
  const proofRequired = challenge.proofMode;
  const proofMissing = proofRequired && !day.proofOk;
  const repsComplete = remaining === 0;
  const isTestDay = TEST_DAYS.includes(day.dayNumber);
  const todayMaxTest = dayEntry?.maxTest ?? null;

  const restLeft = rest ? Math.max(0, rest.endAt - now) : 0;
  const restProgress = rest ? 1 - restLeft / rest.total : 0;

  async function afterAdd(remainingAfter: number) {
    if (remainingAfter > 0) return;
    if (proofRequired && !proof) {
      setProofOpen(true);
    } else {
      toast('Tag geschafft', 'success');
    }
  }

  async function handleSet() {
    if (remaining <= 0) return;
    const amount = nextSet;
    const remainingAfter = Math.max(0, remaining - amount);
    try {
      setRest(null);
      await app.addReps(amount);
      if (remainingAfter > 0) {
        const start = Date.now();
        setNow(start);
        setRest({ endAt: start + REST_MS, total: REST_MS });
      } else {
        await afterAdd(remainingAfter);
      }
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Eintragen fehlgeschlagen.', 'error');
    }
  }

  async function handleQuick(amount: number) {
    if (remaining <= 0) return;
    const add = Math.min(remaining, amount);
    const remainingAfter = remaining - add;
    try {
      await app.addReps(add);
      await afterAdd(remainingAfter);
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Eintragen fehlgeschlagen.', 'error');
    }
  }

  async function handleAll() {
    if (remaining <= 0) return;
    try {
      setRest(null);
      await app.addReps(remaining);
      await afterAdd(0);
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Eintragen fehlgeschlagen.', 'error');
    }
  }

  async function handleUndo() {
    try {
      await app.undoLast();
    } catch (err) {
      toast(err instanceof Error ? err.message : 'Rückgängig fehlgeschlagen.', 'error');
    }
  }

  return (
    <div className="screen">
      <header className="screen-head">
        <div>
          <h1 className="screen-title">Heute</h1>
          <p className="screen-sub">
            {dateLabel} · Tag {day.dayNumber} von 365
          </p>
        </div>
        <span
          className={cx('pill', ledger.jokerAvailableThisMonth ? 'pill-joker' : 'pill-muted')}
          title="Ein Joker pro Monat hält deine Serie, wenn du einen Tag auslässt. Offene Wiederholungen bleiben trotzdem."
        >
          <span className="pill-dot" aria-hidden="true" />
          {ledger.jokerAvailableThisMonth ? 'Joker frei' : 'Joker genutzt'}
        </span>
      </header>

      {nudgeBanner}

      <section className="today-hero">
        <div className="hero-glow" aria-hidden="true" />
        <Ring
          size={268}
          stroke={14}
          value={progressValue}
          ariaLabel={`${day.done} von ${day.target} ${exercise.name} erledigt`}
        >
          <span className="hero-caption">Tag {day.dayNumber}</span>
          <span className={cx('hero-number', day.target >= 100 ? 'is-3' : day.target >= 10 ? 'is-2' : '')}>
            {day.target}
          </span>
          <span className="hero-unit">{exercise.name} heute</span>
          {done && (
            <span className="hero-done">
              <Check size={14} strokeWidth={2.25} aria-hidden="true" /> Erledigt
            </span>
          )}
        </Ring>
        <div className="hero-sub">
          <span>
            {formatNumber(day.done)} von {formatNumber(day.target)} erledigt
          </span>
          {day.debtIn > 0 && !done && (
            <span className="debt-chip">{formatNumber(day.debtIn)} offen aus verpassten Tagen</span>
          )}
        </div>
      </section>

      {!done && (
        <section className="today-actions" aria-label="Wiederholungen eintragen">
          {repsComplete && proofMissing ? (
            <div className="glass finish-card">
              <div className="finish-copy">
                <div className="finish-title">Wiederholungen voll</div>
                <p className="finish-desc">Jetzt noch der kurze Videobeweis. Die KI prüft ihn auf deinem Gerät.</p>
              </div>
              <button type="button" className="btn btn-primary btn-block" onClick={() => setProofOpen(true)} data-testid="open-proof">
                <Video size={18} strokeWidth={1.75} aria-hidden="true" /> Video-Beweis aufnehmen
              </button>
            </div>
          ) : (
            <>
              {plan.length > 0 && (
                <div className="set-plan">
                  <div className="set-plan-head">
                    <span className="set-plan-label">Satzvorschlag</span>
                    <span className="set-plan-meta">noch {plan.length} {plan.length === 1 ? 'Satz' : 'Sätze'}</span>
                  </div>
                  <div className="set-chips" data-testid="set-plan">
                    {plan.map((size, index) => (
                      <span key={index} className={cx('set-chip', index === 0 && 'is-next')}>
                        {size}
                      </span>
                    ))}
                  </div>
                </div>
              )}

              <div className="quick-row" role="group" aria-label="Schnell eintragen">
                {[1, 5, 10].map((amount) => (
                  <button
                    key={amount}
                    type="button"
                    className="btn btn-glass quick-btn"
                    onClick={() => void handleQuick(amount)}
                    disabled={amount > remaining && amount !== 1}
                    data-testid={`quick-${amount}`}
                  >
                    +{amount}
                  </button>
                ))}
              </div>

              <button type="button" className="btn btn-primary btn-block btn-set" onClick={() => void handleSet()} data-testid="log-set">
                Satz erledigt · {nextSet}
              </button>

              {rest && (
                <div className="glass rest-card" role="timer" aria-live="off">
                  <div className="rest-top">
                    <span className="rest-label">
                      <Clock size={15} strokeWidth={1.75} aria-hidden="true" /> Pause
                    </span>
                    <span className="rest-time" data-testid="rest-time">
                      {formatClock(restLeft)}
                    </span>
                  </div>
                  <div className="progress" aria-hidden="true">
                    <span className="progress-fill" style={{ width: `${Math.round(restProgress * 100)}%` }} />
                  </div>
                  <div className="rest-actions">
                    <button
                      type="button"
                      className="btn-quiet btn-small"
                      onClick={() =>
                        setRest((current) => {
                          if (!current) return current;
                          const start = Date.now();
                          return { endAt: Math.max(current.endAt, start) + 30_000, total: current.total + 30_000 };
                        })
                      }
                    >
                      +30 s
                    </button>
                    <button type="button" className="btn-quiet btn-small" onClick={() => setRest(null)}>
                      Weiter
                    </button>
                  </div>
                </div>
              )}

              <div className="quiet-row">
                <button type="button" className="btn-quiet btn-small" onClick={() => void handleAll()} data-testid="finish-all">
                  Alles geschafft
                </button>
                {day.done > 0 && (
                  <button type="button" className="btn-quiet btn-small" onClick={() => void handleUndo()} data-testid="undo">
                    <Undo2 size={14} strokeWidth={1.75} aria-hidden="true" /> Rückgängig
                  </button>
                )}
              </div>
            </>
          )}
        </section>
      )}

      {done && (
        <div className="glass done-note">
          <span className="done-check" aria-hidden="true">
            <Check size={18} strokeWidth={2.25} />
          </span>
          <div>
            <div className="done-title">Tag {day.dayNumber} abgeschlossen</div>
            <p className="done-desc">Bis morgen. Deine Serie liegt bei {ledger.currentStreak} {ledger.currentStreak === 1 ? 'Tag' : 'Tagen'}.</p>
          </div>
        </div>
      )}

      <div className="glass proof-card">
        <span className={cx('proof-card-icon', proofRequired && proof ? 'is-ok' : '')} aria-hidden="true">
          {proofRequired ? proof ? <ShieldCheck size={20} strokeWidth={1.75} /> : <Video size={20} strokeWidth={1.75} /> : <ShieldOff size={20} strokeWidth={1.75} />}
        </span>
        <div className="proof-copy">
          <div className="proof-title">
            {proofRequired ? (proof ? 'KI-geprüft' : 'Videobeweis offen') : 'Vertrauensmodus'}
          </div>
          <p className="proof-desc">
            {proofRequired
              ? proof
                ? `${proof.aiReps} ${proof.aiReps === 1 ? 'Wiederholung' : 'Wiederholungen'} erkannt · ${Math.round(proof.durationMs / 1000)} s Clip`
                : 'Beim Abschluss nimmst du 4–15 s auf. Die KI zählt auf deinem Gerät.'
              : 'Kein Video nötig. Du kannst den Videobeweis im Profil anschalten.'}
          </p>
        </div>
        {proofRequired && !proof && !done && !(repsComplete && proofMissing) && (
          <button type="button" className="btn btn-glass btn-small" onClick={() => setProofOpen(true)}>
            Video
          </button>
        )}
      </div>

      {isTestDay && (
        <div className="glass proof-card">
          <div className="proof-copy">
            <div className="proof-title">
              {todayMaxTest ? `Max-Test: ${todayMaxTest} am Stück` : 'Max-Test heute'}
            </div>
            <p className="proof-desc">
              {todayMaxTest
                ? 'Stark. Der Wert erscheint in deinem Jahres-Rückblick.'
                : `Wie viele ${exercise.name} schaffst du gerade am Stück?`}
            </p>
          </div>
          {!todayMaxTest && (
            <button type="button" className="btn btn-glass btn-small" onClick={() => setMaxTestOpen(true)} data-testid="max-test-open">
              Eintragen
            </button>
          )}
        </div>
      )}

      {proofOpen && <ProofSheet onClose={() => setProofOpen(false)} />}
      {maxTestOpen && <MaxTestSheet onClose={() => setMaxTestOpen(false)} />}
    </div>
  );
}
