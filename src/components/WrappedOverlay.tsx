import { useEffect, useState, type ReactNode } from 'react';
import { ArrowUpRight, ChevronLeft, ChevronRight, Flame, ShieldCheck, X } from 'lucide-react';
import { useApp } from '../state';
import { Avatar, Wordmark, cx } from './ui';
import {
  MONTH_SHORT,
  exerciseFor,
  formatNumber,
  seasonLabel,
} from '../shared/logic';

const SLIDE_COUNT = 6;

export function WrappedOverlay({ onClose, onOpenCard }: { onClose: () => void; onOpenCard: () => void }) {
  const app = useApp();
  const { challenge, ledger, today } = app;
  const [index, setIndex] = useState(0);

  useEffect(() => {
    const previous = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    return () => {
      document.body.style.overflow = previous;
    };
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
      if (event.key === 'ArrowRight') setIndex((i) => Math.min(SLIDE_COUNT - 1, i + 1));
      if (event.key === 'ArrowLeft') setIndex((i) => Math.max(0, i - 1));
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [onClose]);

  if (!challenge || !ledger) return null;

  const exercise = exerciseFor(challenge);
  const season = seasonLabel(challenge.startDate);
  const percentYear = Math.round((ledger.daysDone / 365) * 100);
  const tests = ledger.maxTests;
  const first = tests[0];
  const last = tests[tests.length - 1];
  const deltaPct =
    tests.length >= 2 && first && last && first.value > 0
      ? Math.round(((last.value - first.value) / first.value) * 100)
      : null;

  const monthBars = (() => {
    const totals = ledger.monthTotals;
    if (totals.length === 0) return null;
    const max = Math.max(...totals.map((m) => m.reps), 1);
    return (
      <div className="wrap-bars" aria-label="Wiederholungen pro Monat">
        {totals.map((m) => (
          <div className="wrap-bar-col" key={m.key} title={`${m.label}: ${formatNumber(m.reps)}`}>
            <span
              className={cx('wrap-bar-fill', ledger.bestMonth?.key === m.key && 'is-best')}
              style={{ height: `${Math.max(8, Math.round((m.reps / max) * 100))}%` }}
            />
            <span className="wrap-bar-label">{MONTH_SHORT[m.month - 1].slice(0, 1)}</span>
          </div>
        ))}
      </div>
    );
  })();

  const slides: { key: string; content: ReactNode }[] = [
    {
      key: 'total',
      content: (
        <>
          <p className="wrap-eyebrow">Dein Jahr {season}</p>
          <div className="wrap-big" data-testid="wrap-total">
            {formatNumber(ledger.totalReps)}
          </div>
          <p className="wrap-unit">{exercise.name} insgesamt</p>
          <p className="wrap-sub">
            {ledger.daysDone} von 365 Tagen erledigt. Vom ersten bis zum letzten Tag.
          </p>
        </>
      ),
    },
    {
      key: 'streak',
      content: (
        <>
          <p className="wrap-eyebrow">Dranbleiben</p>
          <div className="wrap-big">{ledger.daysDone}</div>
          <p className="wrap-unit">Tage erledigt</p>
          <div className="wrap-chips">
            <span className="wrap-chip">
              <Flame size={15} strokeWidth={1.75} aria-hidden="true" /> Längste Serie {ledger.longestStreak} Tage
            </span>
            <span className="wrap-chip">Joker {ledger.daysJoker}</span>
          </div>
          <p className="wrap-sub">
            {ledger.currentStreak > 0
              ? `Deine aktuelle Serie: ${ledger.currentStreak} ${ledger.currentStreak === 1 ? 'Tag' : 'Tage'}.`
              : 'Deine aktuelle Serie: 0 Tage.'}
          </p>
        </>
      ),
    },
    {
      key: 'month',
      content: ledger.bestMonth ? (
        <>
          <p className="wrap-eyebrow">Dein stärkster Monat</p>
          <div className="wrap-big">{formatNumber(ledger.bestMonth.reps)}</div>
          <p className="wrap-unit">
            {ledger.bestMonth.label} {ledger.bestMonth.year}
          </p>
          {monthBars}
          <p className="wrap-sub">Wiederholungen in diesem Monat.</p>
        </>
      ) : (
        <>
          <p className="wrap-eyebrow">Dein stärkster Monat</p>
          <div className="wrap-big">—</div>
          <p className="wrap-unit">Noch keine Daten</p>
          <p className="wrap-sub">Sobald du die ersten Wiederholungen einträgst, wächst hier dein Jahr.</p>
        </>
      ),
    },
    {
      key: 'strong',
      content:
        tests.length >= 2 && first && last ? (
          <>
            <p className="wrap-eyebrow">Stärker geworden</p>
            <div className="wrap-big">{deltaPct != null ? `${deltaPct > 0 ? '+' : ''}${deltaPct} %` : '—'}</div>
            <p className="wrap-unit">Veränderung beim Max-Test</p>
            <div className="wrap-compare">
              <div>
                <span className="wrap-compare-value">{first.value}</span>
                <span className="wrap-compare-label">Tag {first.dayNumber}</span>
              </div>
              <ArrowUpRight size={22} strokeWidth={1.75} aria-hidden="true" />
              <div>
                <span className="wrap-compare-value is-now">{last.value}</span>
                <span className="wrap-compare-label">Tag {last.dayNumber}</span>
              </div>
            </div>
            <p className="wrap-sub">So viele {exercise.name} am Stück. Der Vergleich misst deinen Max-Test.</p>
          </>
        ) : tests.length === 1 && first ? (
          <>
            <p className="wrap-eyebrow">Dein Max-Test</p>
            <div className="wrap-big">{first.value}</div>
            <p className="wrap-unit">am Stück · Tag {first.dayNumber}</p>
            <p className="wrap-sub">
              Ein zweiter Test zeigt dir deinen Fortschritt. Den nächsten trag im Profil ein.
            </p>
          </>
        ) : (
          <>
            <p className="wrap-eyebrow">Wie stark bist du geworden?</p>
            <div className="wrap-big">—</div>
            <p className="wrap-unit">Noch kein Max-Test</p>
            <p className="wrap-sub">
              Trag im Profil ein, wie viele {exercise.name} du am Stück schaffst. Dann zeigt dein Rückblick, wie viel
              besser du geworden bist.
            </p>
          </>
        ),
    },
    {
      key: 'proof',
      content:
        ledger.verifiedDays > 0 ? (
          <>
            <p className="wrap-eyebrow">KI-geprüft</p>
            <div className="wrap-big">{ledger.verifiedDays}</div>
            <p className="wrap-unit">Tage mit Videobeweis</p>
            <div className="wrap-chips">
              <span className="wrap-chip">
                <ShieldCheck size={15} strokeWidth={1.75} aria-hidden="true" /> MediaPipe Pose
              </span>
              <span className="wrap-chip">{formatNumber(ledger.aiRepsTotal)} Wiederholungen erkannt</span>
            </div>
            <p className="wrap-sub">Die KI hat jeden Clip auf deinem Gerät geprüft. Kein Video wurde hochgeladen.</p>
          </>
        ) : challenge.proofMode ? (
          <>
            <p className="wrap-eyebrow">Videobeweis</p>
            <div className="wrap-big">0</div>
            <p className="wrap-unit">Noch kein Clip</p>
            <p className="wrap-sub">
              Im Beweis-Modus zählt ein Tag erst mit bestandenem Clip. Die KI prüft auf deinem Gerät.
            </p>
          </>
        ) : (
          <>
            <p className="wrap-eyebrow">Ohne Videobeweis</p>
            <div className="wrap-big">{ledger.daysDone}</div>
            <p className="wrap-unit">Tage erledigt</p>
            <p className="wrap-sub">
              Du trainierst im Vertrauensmodus. Den Videobeweis mit KI kannst du im Profil anschalten.
            </p>
          </>
        ),
    },
    {
      key: 'card',
      content: (
        <>
          <p className="wrap-eyebrow">Zum Herzeigen</p>
          <div className="wrap-final">
            <Avatar name={app.displayName} size={64} />
            <div className="wrap-final-name">{app.displayName}</div>
            <div className="wrap-final-sub">
              {app.user ? `@${app.user.username}` : 'Lokal auf diesem Gerät'}
            </div>
            <div className="wrap-final-percent">{percentYear} %</div>
            <p className="wrap-sub">des Jahres erledigt. Deine Beweis-Karte hält es fest – als Bild zum Teilen.</p>
          </div>
          <button
            type="button"
            className="btn btn-primary btn-block"
            onClick={onOpenCard}
            data-testid="wrapped-card"
          >
            Beweis-Karte ansehen
          </button>
          <button type="button" className="btn btn-quiet btn-block" onClick={onClose}>
            Rückblick schließen
          </button>
        </>
      ),
    },
  ];

  const safeIndex = Math.min(index, slides.length - 1);
  const isLast = safeIndex === slides.length - 1;

  return (
    <div className="wrapped" role="dialog" aria-modal="true" aria-label="Jahres-Rückblick">
      <div className="wrapped-inner">
        <header className="wrapped-top">
          <Wordmark compact />
          <span className="wrapped-title">Rückblick {season}</span>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Rückblick schließen" data-testid="wrapped-close">
            <X size={20} strokeWidth={1.75} />
          </button>
        </header>

        <div className="wrapped-progress" aria-hidden="true">
          {slides.map((slide, i) => (
            <span key={slide.key} className={cx('wrap-seg', i <= safeIndex && 'is-active')} />
          ))}
        </div>

        <div className="wrapped-slide" key={slides[safeIndex].key} data-testid={`wrapped-slide-${safeIndex}`}>
          {slides[safeIndex].content}
        </div>

        {!isLast && (
          <footer className="wrapped-controls">
            <button
              type="button"
              className="icon-btn wrap-prev"
              onClick={() => setIndex((i) => Math.max(0, i - 1))}
              disabled={safeIndex === 0}
              aria-label="Zurück"
              data-testid="wrapped-prev"
            >
              <ChevronLeft size={20} strokeWidth={1.75} />
            </button>
            <button
              type="button"
              className="btn btn-primary wrap-next"
              onClick={() => setIndex((i) => Math.min(slides.length - 1, i + 1))}
              data-testid="wrapped-next"
            >
              Weiter <ChevronRight size={18} strokeWidth={1.75} aria-hidden="true" />
            </button>
          </footer>
        )}
      </div>
    </div>
  );
}
