import { useEffect, useRef, useState, type ChangeEvent } from 'react';
import { AlertCircle, Camera, Check, ScanFace, ShieldCheck } from 'lucide-react';
import { useApp } from '../state';
import { useToast } from './Toast';
import { Sheet, Spinner, cx } from './ui';
import { exerciseFor, PROOF_MAX_MS, PROOF_MIN_MS, type ExerciseDef } from '../shared/logic';
import { analyzeVideoFile, analysisToProof, type ProofAnalysis } from '../lib/proof';
import { ApiError } from '../lib/api';

const MIN_RECORD_MS = 3900;
const MAX_RECORD_MS = PROOF_MAX_MS - 200;

type Stage = 'idle' | 'requesting' | 'recording' | 'analyzing' | 'failed' | 'passed' | 'saving';

export function ProofSheet({ onClose }: { onClose: () => void }) {
  const app = useApp();
  const toast = useToast();
  const exercise: ExerciseDef = app.challenge ? exerciseFor(app.challenge) : { id: 'pushups', name: 'Liegestütze', aiMode: 'elbow' };

  const [stage, setStage] = useState<Stage>('idle');
  const [error, setError] = useState('');
  const [analysis, setAnalysis] = useState<ProofAnalysis | null>(null);
  const [progress, setProgress] = useState(0);
  const [elapsedMs, setElapsedMs] = useState(0);

  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const startRef = useRef(0);
  const timerRef = useRef<number | null>(null);
  const cancelledRef = useRef(false);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const mountedRef = useRef(true);

  function stopStream() {
    if (timerRef.current != null) {
      window.clearInterval(timerRef.current);
      timerRef.current = null;
    }
    const stream = streamRef.current;
    streamRef.current = null;
    if (stream) stream.getTracks().forEach((track) => track.stop());
    const video = videoRef.current;
    if (video) {
      try {
        video.pause();
      } catch {
        // ignore
      }
      video.srcObject = null;
    }
  }

  function stopRecorder() {
    const rec = recorderRef.current;
    if (rec && rec.state !== 'inactive') {
      try {
        rec.stop();
      } catch {
        // ignore
      }
    }
  }

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      cancelledRef.current = true;
      stopRecorder();
      stopStream();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  async function runAnalysis(blob: Blob, durationMs?: number) {
    stopStream();
    if (!mountedRef.current) return;
    setAnalysis(null);
    setError('');
    setProgress(0);
    setStage('analyzing');
    try {
      const result = await analyzeVideoFile(blob, {
        mode: exercise.aiMode,
        durationMs,
        onProgress: (p) => {
          if (mountedRef.current) setProgress(p);
        },
      });
      if (!mountedRef.current) return;
      setAnalysis(result);
      if (result.ok) {
        setStage('passed');
      } else {
        setError(result.message);
        setStage('failed');
      }
    } catch (err) {
      console.warn('[proof] analysis error', err);
      if (!mountedRef.current) return;
      setError('Die Prüfung ist fehlgeschlagen. Bitte versuche es noch einmal.');
      setStage('failed');
    }
  }

  async function startRecording() {
    setError('');
    setAnalysis(null);
    cancelledRef.current = false;
    if (!navigator.mediaDevices?.getUserMedia || typeof MediaRecorder === 'undefined') {
      setError('Kamera nicht verfügbar. Du kannst stattdessen ein Video auswählen.');
      setStage('failed');
      return;
    }
    setStage('requesting');
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: 'user', width: { ideal: 1280 }, height: { ideal: 720 } },
        audio: false,
      });
      if (!mountedRef.current || cancelledRef.current) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      streamRef.current = stream;
      const video = videoRef.current;
      if (video) {
        video.srcObject = stream;
        try {
          await video.play();
        } catch {
          // The preview may still play once the element is painted.
        }
      }
      const candidates = ['video/webm;codecs=vp8', 'video/webm;codecs=vp9', 'video/webm', 'video/mp4'];
      const mime = candidates.find((type) => MediaRecorder.isTypeSupported(type)) ?? '';
      const recorder = mime
        ? new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 1_800_000 })
        : new MediaRecorder(stream);
      chunksRef.current = [];
      recorder.ondataavailable = (event) => {
        if (event.data && event.data.size > 0) chunksRef.current.push(event.data);
      };
      recorder.onstop = () => {
        const duration = Math.max(0, Math.round(performance.now() - startRef.current));
        const blob = new Blob(chunksRef.current, { type: recorder.mimeType || 'video/webm' });
        chunksRef.current = [];
        recorderRef.current = null;
        if (timerRef.current != null) {
          window.clearInterval(timerRef.current);
          timerRef.current = null;
        }
        if (cancelledRef.current || !mountedRef.current) return;
        if (duration < MIN_RECORD_MS || blob.size < 1000) {
          stopStream();
          setError('Bitte nimm mindestens 4 Sekunden auf.');
          setStage('failed');
          return;
        }
        void runAnalysis(blob, Math.min(duration, PROOF_MAX_MS));
      };
      recorder.onerror = () => {
        stopStream();
        if (!mountedRef.current) return;
        setError('Die Aufnahme ist fehlgeschlagen. Bitte versuche es noch einmal.');
        setStage('failed');
      };
      recorderRef.current = recorder;
      startRef.current = performance.now();
      setElapsedMs(0);
      recorder.start(250);
      setStage('recording');
      timerRef.current = window.setInterval(() => {
        const elapsed = performance.now() - startRef.current;
        if (mountedRef.current) setElapsedMs(elapsed);
        if (elapsed >= MAX_RECORD_MS) {
          if (timerRef.current != null) {
            window.clearInterval(timerRef.current);
            timerRef.current = null;
          }
          stopRecorder();
        }
      }, 100);
    } catch (err) {
      console.warn('[proof] camera failed', err);
      stopStream();
      if (!mountedRef.current) return;
      setError('Kamera nicht verfügbar oder Zugriff verweigert. Du kannst stattdessen ein Video auswählen.');
      setStage('failed');
    }
  }

  function handleStop() {
    if (elapsedMs < MIN_RECORD_MS) return;
    stopRecorder();
  }

  function handleFile(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files?.[0];
    event.target.value = '';
    if (!file) return;
    cancelledRef.current = false;
    if (file.size > 80 * 1024 * 1024) {
      setError('Das Video ist zu groß (maximal 80 MB).');
      setStage('failed');
      return;
    }
    void runAnalysis(file, undefined);
  }

  async function saveProof() {
    if (!analysis?.ok) return;
    setStage('saving');
    setError('');
    try {
      await app.setProof(analysisToProof(analysis));
      toast(app.ledger?.today && app.ledger.today.done >= app.ledger.today.target ? 'Tag geschafft' : 'Beweis gespeichert', 'success');
      onClose();
    } catch (err) {
      if (!mountedRef.current) return;
      const message =
        err instanceof ApiError
          ? err.message
          : err instanceof Error
            ? err.message
            : 'Der Beweis konnte nicht gespeichert werden.';
      setError(
        message.includes('schon einmal verwendet') || message.includes('zu ähnlich')
          ? `${message} Nimm ein neues Video auf.`
          : message,
      );
      setStage('failed');
    }
  }

  function handleClose() {
    cancelledRef.current = true;
    stopRecorder();
    stopStream();
    onClose();
  }

  const isLive = stage === 'requesting' || stage === 'recording';
  const stopEnabled = elapsedMs >= MIN_RECORD_MS;
  const secondsLeft = Math.max(0, Math.ceil((MIN_RECORD_MS - elapsedMs) / 1000));
  const pct = Math.round(Math.max(0, Math.min(1, progress)) * 100);

  return (
    <Sheet title="Videobeweis" onClose={handleClose}>
      <div className="proof">
        <div className={cx('proof-stage', !isLive && 'is-hidden')}>
          <video ref={videoRef} className="proof-video" muted playsInline autoPlay />
          <div className="proof-stage-top">
            <span className={cx('rec-pill', stage === 'recording' && 'is-recording')}>
              <span className="rec-dot" />
              {stage === 'recording'
                ? `${Math.floor(elapsedMs / 1000)} s / ${Math.round(MAX_RECORD_MS / 1000)} s`
                : 'Kamera wird geöffnet'}
            </span>
          </div>
        </div>

        <input
          ref={fileInputRef}
          type="file"
          accept="video/*"
          className="visually-hidden"
          onChange={handleFile}
          tabIndex={-1}
          aria-hidden="true"
          data-testid="proof-file-input"
        />

        {stage === 'idle' && (
          <>
            <div className="proof-hero">
              <ScanFace size={36} strokeWidth={1.5} aria-hidden="true" />
            </div>
            <p className="sheet-lede">
              Nimm 4–15 Sekunden auf, während du ein paar {exercise.name} machst. Die KI zählt die Wiederholungen
              direkt auf deinem Gerät. Das Video verlässt dein Handy nicht.
            </p>
            <ul className="proof-tips">
              <li>Ganzer Körper ist sichtbar, am besten von der Seite oder schräg von vorn.</li>
              <li>Mindestens {PROOF_MIN_MS >= 3500 ? 3 : 3} saubere Wiederholungen.</li>
              <li>Gleiche Videos werden erkannt und abgelehnt.</li>
            </ul>
            <button type="button" className="btn btn-primary btn-block" onClick={() => void startRecording()} data-testid="proof-record">
              <Camera size={18} strokeWidth={1.75} aria-hidden="true" /> Video aufnehmen
            </button>
            <button type="button" className="btn btn-quiet btn-block" onClick={() => fileInputRef.current?.click()}>
              Video auswählen
            </button>
          </>
        )}

        {stage === 'requesting' && (
          <p className="proof-hint">Erlaube den Kamerazugriff. Die Aufnahme startet danach automatisch.</p>
        )}

        {stage === 'recording' && (
          <>
            <p className="proof-hint">
              {stopEnabled ? 'Fertig? Dann stoppe die Aufnahme.' : `Noch ${secondsLeft} s aufnehmen …`}
            </p>
            <button
              type="button"
              className="record-btn"
              onClick={handleStop}
              disabled={!stopEnabled}
              aria-label="Aufnahme stoppen"
              data-testid="proof-stop"
            >
              <span className="record-btn-inner" />
            </button>
            <button type="button" className="btn btn-quiet btn-block" onClick={handleClose}>
              Abbrechen
            </button>
          </>
        )}

        {stage === 'analyzing' && (
          <div className="proof-analyzing">
            <Spinner />
            <h3 className="proof-title">KI prüft dein Video …</h3>
            <p className="sheet-lede">
              MediaPipe Pose zählt die Wiederholungen auf deinem Gerät. Das dauert ungefähr so lange wie das Video.
            </p>
            <div className="progress" aria-hidden="true">
              <span className="progress-fill" style={{ width: `${Math.max(4, pct)}%` }} />
            </div>
            <p className="proof-percent" data-testid="proof-progress">
              {pct} %
            </p>
          </div>
        )}

        {(stage === 'failed' || stage === 'passed' || stage === 'saving') && (
          <>
            {stage === 'failed' && (
              <div className="proof-result is-fail" role="alert">
                <span className="result-badge">
                  <AlertCircle size={28} strokeWidth={1.75} aria-hidden="true" />
                </span>
                <h3 className="proof-title">Nicht bestanden</h3>
                <p className="proof-message" data-testid="proof-error">
                  {error}
                </p>
              </div>
            )}

            {analysis?.ok && (stage === 'passed' || stage === 'saving') && (
              <div className="proof-result is-pass">
                <span className="result-badge is-pass">
                  <ShieldCheck size={30} strokeWidth={1.75} aria-hidden="true" />
                </span>
                <h3 className="proof-title">KI-Prüfung bestanden</h3>
                <p className="proof-big" data-testid="proof-reps">
                  {analysis.reps}
                </p>
                <p className="proof-unit">{analysis.reps === 1 ? 'Wiederholung erkannt' : 'Wiederholungen erkannt'}</p>
                <p className="proof-meta">
                  {Math.round(analysis.durationMs / 1000)} s Clip · MediaPipe Pose auf dem Gerät
                </p>
              </div>
            )}

            <div className="sheet-actions">
              {stage === 'failed' ? (
                <>
                  <button type="button" className="btn btn-primary btn-block" onClick={() => void startRecording()}>
                    <Camera size={18} strokeWidth={1.75} aria-hidden="true" /> Nochmal aufnehmen
                  </button>
                  <button
                    type="button"
                    className="btn btn-quiet btn-block"
                    onClick={() => fileInputRef.current?.click()}
                  >
                    Video auswählen
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    className="btn btn-primary btn-block"
                    onClick={() => void saveProof()}
                    disabled={stage === 'saving'}
                    data-testid="proof-save"
                  >
                    {stage === 'saving' ? (
                      'Wird gespeichert …'
                    ) : (
                      <>
                        <Check size={18} strokeWidth={2} aria-hidden="true" /> Beweis speichern
                      </>
                    )}
                  </button>
                  <button
                    type="button"
                    className="btn btn-quiet btn-block"
                    onClick={() => void startRecording()}
                    disabled={stage === 'saving'}
                  >
                    Neu aufnehmen
                  </button>
                </>
              )}
            </div>
          </>
        )}
      </div>
    </Sheet>
  );
}
