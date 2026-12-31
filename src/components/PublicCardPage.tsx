import { useEffect, useState } from 'react';
import { ArrowUpRight } from 'lucide-react';
import { fetchPublicCard, type CardSnapshot } from '../lib/api';
import { cardDateLabel } from '../lib/cardImage';
import { ProofCardView } from './ProofCard';
import { Spinner, Wordmark } from './ui';

const REPO_URL = 'https://github.com/zzu6404-crypto/open-push-up';

/** Public verification page behind the QR code: /c/:token */
export function PublicCardPage({ token }: { token: string }) {
  const [snapshot, setSnapshot] = useState<CardSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(false);
    fetchPublicCard(token)
      .then((snap) => {
        if (!cancelled) setSnapshot(snap);
      })
      .catch(() => {
        if (!cancelled) setError(true);
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [token]);

  return (
    <main className="public-page">
      <div className="public-inner">
        <header className="public-top">
          <Wordmark />
          <span className="quiet-tag">Open Source</span>
        </header>

        {loading ? (
          <div className="public-loading">
            <Spinner label="Karte wird geladen …" />
          </div>
        ) : snapshot ? (
          <>
            <div className="public-heading">
              <p className="eyebrow">Beweis-Karte · Open Push-Up</p>
              <h1 className="public-title">
                {snapshot.displayName} hält durch.
              </h1>
            </div>
            <ProofCardView data={snapshot} qrDataUrl={null} published />
            <p className="card-note">
              Ausgestellt am {cardDateLabel(snapshot.issuedAt)} von Open Push-Up. Die Karte zeigt den Stand, den
              {' '}
              {snapshot.username ? `@${snapshot.username}` : snapshot.displayName} in der App erreicht hat.
            </p>
            <div className="glass public-proof-note">
              <p>
                <strong>So funktioniert der KI-Nachweis:</strong> Im Beweis-Modus nimmt die App pro Tag einen Clip von 4–15
                Sekunden auf. Das Modell MediaPipe Pose zählt die Wiederholungen direkt auf dem Handy. Nur Zahlen, ein
                Hash und ein Fingerabdruck gehen an den Server – das Video bleibt auf dem Gerät.
              </p>
            </div>
            <a className="btn btn-primary btn-block" href="/">
              Selbst mitmachen
            </a>
            <p className="fineprint">
              Open Push-Up ist Open Source unter der MIT-Lizenz.{' '}
              <a href={REPO_URL} target="_blank" rel="noreferrer noopener">
                Quellcode auf GitHub <ArrowUpRight size={13} strokeWidth={1.75} aria-hidden="true" />
              </a>
            </p>
          </>
        ) : (
          <div className="glass public-missing">
            <p className="eyebrow">Beweis-Karte</p>
            <h1 className="display">Karte nicht gefunden</h1>
            <p className="sheet-lede">
              {error
                ? 'Der Server antwortet gerade nicht. Versuche es später noch einmal.'
                : 'Diese Karte gibt es nicht oder sie wurde gelöscht.'}
            </p>
            <a className="btn btn-glass btn-block" href="/">
              Zur App
            </a>
          </div>
        )}
      </div>
    </main>
  );
}
