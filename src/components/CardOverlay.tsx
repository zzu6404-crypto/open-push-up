import { useEffect, useState } from 'react';
import QRCode from 'qrcode';
import { Download, RefreshCw, Share2, X } from 'lucide-react';
import { useApp } from '../state';
import { useToast } from './Toast';
import { ProofCardView } from './ProofCard';
import { Spinner } from './ui';
import type { CardSnapshot } from '../lib/api';
import { YEAR_GOAL, exerciseFor, seasonLabel } from '../shared/logic';
import { renderCardPng } from '../lib/cardImage';
import { downloadBlob, shareOrDownload } from '../lib/share';
import { getServerBase, isNative } from '../lib/storage';

type AppContext = ReturnType<typeof useApp>;

function localSnapshot(app: AppContext): CardSnapshot | null {
  if (!app.challenge || !app.ledger || !app.meSummary) return null;
  const challenge = app.challenge;
  return {
    v: 1,
    displayName: app.displayName || 'Du',
    username: app.user?.username ?? null,
    exercise: exerciseFor(challenge).name,
    season: seasonLabel(challenge.startDate),
    startDate: challenge.startDate,
    issuedAt: new Date().toISOString(),
    totalReps: app.ledger.totalReps,
    yearGoal: YEAR_GOAL,
    daysDone: app.ledger.daysDone,
    jokers: app.ledger.daysJoker,
    longestStreak: app.ledger.longestStreak,
    currentStreak: app.ledger.currentStreak,
    verifiedDays: app.ledger.verifiedDays,
    aiRepsTotal: app.ledger.aiRepsTotal,
    proofMode: challenge.proofMode,
    percent: app.meSummary.percentDays,
    dayNumberToday: app.ledger.dayNumberToday,
  };
}

export function CardOverlay({ onClose }: { onClose: () => void }) {
  const app = useApp();
  const toast = useToast();
  const [data, setData] = useState<CardSnapshot | null>(null);
  const [qr, setQr] = useState<string | null>(null);
  const [qrUrl, setQrUrl] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [notice, setNotice] = useState<string | null>(null);
  const [png, setPng] = useState<Blob | null>(null);
  const [imgError, setImgError] = useState<string | null>(null);
  const [sharing, setSharing] = useState(false);
  const [reloadKey, setReloadKey] = useState(0);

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
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  // Publish the card when a logged-in user opens the overlay; locals get a card without a QR code.
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setNotice(null);
    setQr(null);
    setQrUrl(null);
    setData(null);

    async function load() {
      const local = localSnapshot(app);
      if (app.mode === 'account') {
        try {
          const res = await app.publishCard();
          if (cancelled) return;
          setData(res.snapshot);
          const url = `${getServerBase()}${res.path}`;
          setQrUrl(url);
          try {
            const qrData = await QRCode.toDataURL(url, {
              errorCorrectionLevel: 'M',
              margin: 1,
              width: 320,
              color: { dark: '#0b0d0bff', light: '#f5f6f2ff' },
            });
            if (!cancelled) setQr(qrData);
          } catch {
            // The card still works without a QR image.
          }
        } catch (err) {
          if (cancelled) return;
          if (local) {
            setData({ ...local, username: app.user?.username ?? null });
            setNotice('Die Prüfseite ist gerade nicht erreichbar. Die Karte wird ohne QR-Code erstellt.');
          } else {
            setNotice(err instanceof Error ? err.message : 'Karte konnte nicht erstellt werden.');
          }
        }
      } else if (local) {
        setData(local);
      } else {
        setNotice('Keine Challenge gefunden.');
      }
      if (!cancelled) setLoading(false);
    }

    void load();
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [app.mode, reloadKey]);

  // Render the PNG whenever the snapshot or QR code changes, so sharing feels instant.
  useEffect(() => {
    let cancelled = false;
    setPng(null);
    setImgError(null);
    if (!data) return;
    renderCardPng(data, qr)
      .then((blob) => {
        if (!cancelled) setPng(blob);
      })
      .catch((err) => {
        if (!cancelled) setImgError(err instanceof Error ? err.message : 'Das Bild konnte nicht erstellt werden.');
      });
    return () => {
      cancelled = true;
    };
  }, [data, qr]);

  const filename = `open-push-up-karte-${app.today}.png`;

  async function handleShare() {
    if (!png) {
      toast('Die Karte wird noch vorbereitet.');
      return;
    }
    setSharing(true);
    try {
      const result = await shareOrDownload(png, filename);
      if (result === 'downloaded') toast('Karte gespeichert', 'success');
    } catch {
      toast('Teilen hat nicht geklappt.', 'error');
    } finally {
      setSharing(false);
    }
  }

  function handleDownload() {
    if (!png) return;
    downloadBlob(png, filename);
    toast('Karte gespeichert', 'success');
  }

  return (
    <div className="overlay card-overlay" role="dialog" aria-modal="true" aria-label="Beweis-Karte">
      <div className="overlay-inner">
        <header className="overlay-top">
          <div>
            <p className="eyebrow">Zum Teilen</p>
            <h2 className="overlay-title">Beweis-Karte</h2>
          </div>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Karte schließen" data-testid="card-overlay-close">
            <X size={20} strokeWidth={1.75} />
          </button>
        </header>

        <div className="overlay-body">
          {loading ? (
            <div className="glass card-loading">
              <Spinner label="Karte wird ausgestellt …" />
            </div>
          ) : data ? (
            <>
              <ProofCardView data={data} qrDataUrl={qr} />
              {qrUrl ? (
                <p className="card-note">
                  Der QR-Code führt auf die Prüfseite. Freunde ohne App sehen deinen Stand:
                  <span className="card-url">{qrUrl}</span>
                </p>
              ) : (
                <p className="card-note">
                  {data.username
                    ? 'Diese Karte gilt nur auf diesem Gerät, weil die Prüfseite nicht erreichbar ist.'
                    : 'Ohne Konto bleibt die Karte lokal. Mit Konto bekommt sie einen QR-Code zur Prüfseite.'}
                </p>
              )}
              {notice && (
                <p className="card-notice" role="status">
                  {notice}
                </p>
              )}
              {imgError && (
                <p className="form-error" role="alert">
                  {imgError}
                </p>
              )}
              <div className="card-actions">
                <button
                  type="button"
                  className="btn btn-primary btn-block"
                  onClick={() => void handleShare()}
                  disabled={!png || sharing}
                  data-testid="card-share"
                >
                  <Share2 size={18} strokeWidth={1.75} aria-hidden="true" />
                  {sharing ? 'Einen Moment …' : 'Teilen'}
                </button>
                {!isNative() && (
                  <button
                    type="button"
                    className="btn btn-glass btn-block"
                    onClick={handleDownload}
                    disabled={!png}
                    data-testid="card-download"
                  >
                    <Download size={18} strokeWidth={1.75} aria-hidden="true" /> Als Bild speichern
                  </button>
                )}
              </div>
              {!png && !imgError && <p className="fineprint">Bild wird vorbereitet …</p>}
              <p className="fineprint">
                Auf der Karte stehen nur dein Name, Zahlen und der KI-Nachweis. Keine Videos, keine E-Mail.
              </p>
            </>
          ) : (
            <div className="glass card-loading">
              <p className="sheet-lede">{notice ?? 'Karte konnte nicht erstellt werden.'}</p>
              <button type="button" className="btn btn-glass" onClick={() => setReloadKey((k) => k + 1)}>
                <RefreshCw size={16} strokeWidth={1.75} aria-hidden="true" /> Erneut versuchen
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
