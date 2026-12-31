import { ShieldCheck } from 'lucide-react';
import type { CardSnapshot } from '../lib/api';
import { formatNumber } from '../shared/logic';
import { cardDateLabel, sealText } from '../lib/cardImage';
import { Mark, cx } from './ui';

/** HTML preview of the proof card. Mirrors the canvas renderer in lib/cardImage.ts. */
export function ProofCardView({
  data,
  qrDataUrl,
  published = false,
}: {
  data: CardSnapshot;
  qrDataUrl: string | null;
  /** True on the public verification page, where the card must not claim to be local-only. */
  published?: boolean;
}) {
  const verified = data.verifiedDays > 0;
  return (
    <div className="pcard" data-testid="proof-card-preview">
      <div className="pcard-sheen" aria-hidden="true" />
      <div className="pcard-arcs" aria-hidden="true" />

      <div className="pcard-top">
        <span className="pcard-brand">
          <Mark size={16} /> OPEN PUSH-UP
        </span>
        <span className="pcard-kind">BEWEIS-KARTE</span>
      </div>

      <div className="pcard-main">
        <div className="pcard-person">
          <div className="pcard-name">{data.displayName || 'Du'}</div>
          <div className="pcard-handle">{data.username ? `@${data.username}` : 'Lokal erstellt'}</div>
          <div className="pcard-ex">
            {data.exercise} · {data.season}
          </div>
        </div>
        <div className="pcard-qr">
          {qrDataUrl ? (
            <img src={qrDataUrl} alt="QR-Code zur Prüfseite" />
          ) : published ? (
            <span className="pcard-qr-seal" aria-label="Auf der Prüfseite ausgestellt">
              <ShieldCheck strokeWidth={1.75} aria-hidden="true" />
            </span>
          ) : (
            <span className="pcard-qr-none">
              Lokal
              <br />
              erstellt
            </span>
          )}
        </div>
      </div>

      <div className="pcard-stats">
        <div>
          <span className="pcard-stat-num">{formatNumber(data.totalReps)}</span>
          <span className="pcard-stat-label">Wiederholungen</span>
        </div>
        <div>
          <span className="pcard-stat-num">{data.daysDone}</span>
          <span className="pcard-stat-label">Tage erledigt</span>
        </div>
        <div>
          <span className="pcard-stat-num">{data.longestStreak}</span>
          <span className="pcard-stat-label">Längste Serie</span>
        </div>
        <div>
          <span className="pcard-stat-num">{data.verifiedDays}</span>
          <span className="pcard-stat-label">Tage KI-belegt</span>
        </div>
      </div>

      <div className="pcard-bottom">
        <span className={cx('pcard-seal', verified && 'is-verified')}>
          {verified && <ShieldCheck size={12} strokeWidth={2.25} aria-hidden="true" />}
          {sealText(data)}
        </span>
        <span className="pcard-date">Stand {cardDateLabel(data.issuedAt)}</span>
      </div>
    </div>
  );
}
