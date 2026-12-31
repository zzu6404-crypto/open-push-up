import { useMemo } from 'react';
import { ArrowUpRight, Flame, QrCode, Sparkle, Trophy } from 'lucide-react';
import { useApp } from '../state';
import {
  MONTH_SHORT,
  addDays,
  exerciseFor,
  formatNumber,
  parseDateStr,
  seasonLabel,
  toDateStr,
  type DayStatus,
} from '../shared/logic';

const STATUS_LABEL: Record<string, string> = {
  done: 'Erledigt',
  joker: 'Joker',
  open: 'Offen',
  pending: 'Heute',
  future: 'Kommt noch',
  none: '',
};

interface HeatCell {
  date: string | null;
  status: DayStatus | 'none';
}

interface HeatMonth {
  key: string;
  label: string;
  cells: HeatCell[];
}

export function YearScreen({ onOpenWrapped, onOpenCard }: { onOpenWrapped: () => void; onOpenCard: () => void }) {
  const app = useApp();
  const { challenge, ledger, today } = app;

  const months = useMemo<HeatMonth[]>(() => {
    if (!challenge || !ledger) return [];
    const byDate = new Map(ledger.days.map((d) => [d.date, d]));
    const startD = parseDateStr(challenge.startDate);
    const endD = parseDateStr(addDays(challenge.startDate, 364));
    const spanYears = startD.getFullYear() !== endD.getFullYear();
    const out: HeatMonth[] = [];
    let y = startD.getFullYear();
    let m = startD.getMonth();
    while (y < endD.getFullYear() || (y === endD.getFullYear() && m <= endD.getMonth())) {
      const first = new Date(y, m, 1);
      const lead = (first.getDay() + 6) % 7;
      const dim = new Date(y, m + 1, 0).getDate();
      const cells: HeatCell[] = [];
      for (let i = 0; i < lead; i++) cells.push({ date: null, status: 'none' });
      for (let d = 1; d <= dim; d++) {
        const date = toDateStr(new Date(y, m, d));
        const entry = byDate.get(date);
        cells.push({ date, status: entry ? entry.status : 'none' });
      }
      out.push({
        key: `${y}-${m}`,
        label: `${MONTH_SHORT[m]}${spanYears ? ` ${String(y).slice(2)}` : ''}`,
        cells,
      });
      m++;
      if (m > 11) {
        m = 0;
        y++;
      }
    }
    return out;
  }, [challenge, ledger]);

  if (!challenge || !ledger || !app.meSummary) return null;

  const exercise = exerciseFor(challenge);
  const percentYear = Math.round((ledger.daysDone / 365) * 100);
  const perMonthBars = ledger.monthTotals;

  return (
    <div className="screen">
      <header className="screen-head">
        <div>
          <h1 className="screen-title">Dein Jahr</h1>
          <p className="screen-sub">
            {seasonLabel(challenge.startDate)} · {exercise.name}
          </p>
        </div>
      </header>

      <section className="glass year-summary">
        <p className="eyebrow">Gesamt</p>
        <div className="total-line">
          <span className="total-num" data-testid="year-total">
            {formatNumber(ledger.totalReps)}
          </span>
          <span className="total-unit">{exercise.name}</span>
        </div>
        <p className="muted">
          {ledger.daysDone} von 365 Tagen erledigt{ledger.ended ? ' · Jahr abgeschlossen' : ''}
        </p>
        <div className="progress" aria-hidden="true">
          <span className="progress-fill" style={{ width: `${Math.max(percentYear, ledger.totalReps > 0 ? 2 : 0)}%` }} />
        </div>
        <div className="summary-stats">
          <div>
            <span className="summary-num">{ledger.daysDone}</span>
            <span className="summary-label">Tage erledigt</span>
          </div>
          <div>
            <span className="summary-num">{ledger.currentStreak}</span>
            <span className="summary-label">Serie aktuell</span>
          </div>
          <div>
            <span className="summary-num">{ledger.longestStreak}</span>
            <span className="summary-label">Längste Serie</span>
          </div>
        </div>
      </section>

      <section className="glass heatmap-card">
        <div className="card-head">
          <h2 className="card-title">Jahreskarte</h2>
          <span className="card-caption">{ledger.daysDone} / 365</span>
        </div>
        <div className="heatmap-months">
          {months.map((month) => (
            <div className="hm-month" key={month.key}>
              <div className="hm-month-label">{month.label}</div>
              <div className="hm-grid" role="img" aria-label={`Monat ${month.label}`}>
                {month.cells.map((cell, index) =>
                  cell.date ? (
                    <span
                      key={cell.date}
                      className={`hm-cell hm-${cell.status}${cell.date === today ? ' is-today' : ''}`}
                      title={`${parseInt(cell.date.slice(8, 10), 10)}. ${month.label} · ${STATUS_LABEL[cell.status]}`}
                    />
                  ) : (
                    <span key={`b${index}`} className="hm-cell hm-none" aria-hidden="true" />
                  ),
                )}
              </div>
            </div>
          ))}
        </div>
        <div className="hm-legend" aria-hidden="true">
          <span><i className="hm-dot hm-done" /> Erledigt</span>
          <span><i className="hm-dot hm-joker" /> Joker</span>
          <span><i className="hm-dot hm-open" /> Offen</span>
          <span><i className="hm-dot hm-future" /> Kommt</span>
        </div>
      </section>

      <section className="glass stat-card">
        <div className="stat-list">
          <div>
            <span>Erledigt</span>
            <strong>{ledger.daysDone} Tage</strong>
          </div>
          <div>
            <span>Joker genutzt</span>
            <strong>{ledger.daysJoker}</strong>
          </div>
          <div>
            <span>Offene Tage</span>
            <strong>{ledger.daysOpen}</strong>
          </div>
          <div>
            <span>Längste Serie</span>
            <strong>{ledger.longestStreak} Tage</strong>
          </div>
          <div>
            <span>Bester Monat</span>
            <strong>
              {ledger.bestMonth ? `${ledger.bestMonth.label} · ${formatNumber(ledger.bestMonth.reps)}` : '—'}
            </strong>
          </div>
          {ledger.openDebt > 0 && (
            <div className="is-warn">
              <span>Nachholen offen</span>
              <strong>+{formatNumber(ledger.openDebt)} Wiederholungen</strong>
            </div>
          )}
        </div>
        {perMonthBars.length > 0 && (
          <div className="month-bars" aria-label="Wiederholungen pro Monat">
            {perMonthBars.map((m) => {
              const max = Math.max(...perMonthBars.map((x) => x.reps), 1);
              return (
                <div className="month-bar" key={m.key} title={`${m.label}: ${formatNumber(m.reps)}`}>
                  <span
                    className={`month-bar-fill${ledger.bestMonth?.key === m.key ? ' is-best' : ''}`}
                    style={{ height: `${Math.max(6, Math.round((m.reps / max) * 100))}%` }}
                  />
                  <span className="month-bar-label">{MONTH_SHORT[m.month - 1]}</span>
                </div>
              );
            })}
          </div>
        )}
      </section>

      <div className="year-actions">
        <button type="button" className="btn btn-primary btn-block" onClick={onOpenWrapped} data-testid="open-wrapped">
          <Sparkle size={18} strokeWidth={1.75} aria-hidden="true" /> Jahres-Rückblick
        </button>
        <button type="button" className="btn btn-glass btn-block" onClick={onOpenCard} data-testid="open-card">
          <QrCode size={18} strokeWidth={1.75} aria-hidden="true" /> Beweis-Karte
        </button>
      </div>

      <p className="fineprint">
        <Trophy size={13} strokeWidth={1.75} aria-hidden="true" /> {formatNumber(ledger.totalReps)} von {formatNumber(66795)}{' '}
        Wiederholungen im Jahresziel
        {ledger.currentStreak > 0 && (
          <>
            {' · '}
            <Flame size={13} strokeWidth={1.75} aria-hidden="true" /> {ledger.currentStreak} Tage Serie
          </>
        )}
        <ArrowUpRight size={13} strokeWidth={1.75} aria-hidden="true" />
      </p>
    </div>
  );
}
