// On-device video proof: dHash fingerprint, SHA-256, MediaPipe Pose repetition counting.
// The video never leaves the device. Only the small proof object is sent to the server.

import {
  FINGERPRINT_FRAMES,
  MIN_AI_REPS,
  PROOF_MAX_MS,
  PROOF_MIN_MS,
  hammingHex,
  type AiMode,
  type Proof,
} from '../shared/logic';
import { ELBOW_THRESHOLDS, KNEE_THRESHOLDS, analyzeAngles, landmarksToAngle, type PosePoint } from './reps';

export const PROOF_ENGINE = 'mediapipe-pose-lite';

export type ProofFailReason =
  | 'too_short'
  | 'too_long'
  | 'unreadable'
  | 'static'
  | 'no_person'
  | 'too_few_reps'
  | 'model_error';

export interface ProofAnalysis {
  ok: boolean;
  reason?: ProofFailReason;
  message: string;
  reps: number;
  poseFrames: number;
  sampledFrames: number;
  durationMs: number;
  motion: number;
  hash: string;
  fingerprint: string;
  engine: string;
}

type PoseLandmarkerInstance = import('@mediapipe/tasks-vision').PoseLandmarker;

let landmarkerPromise: Promise<PoseLandmarkerInstance> | null = null;

async function getLandmarker(): Promise<PoseLandmarkerInstance> {
  if (!landmarkerPromise) {
    landmarkerPromise = (async () => {
      const { FilesetResolver, PoseLandmarker } = await import('@mediapipe/tasks-vision');
      const base = (import.meta.env.BASE_URL || '/').replace(/\/?$/, '/');
      const fileset = await FilesetResolver.forVisionTasks(`${base}mediapipe/wasm`);
      return PoseLandmarker.createFromOptions(fileset, {
        baseOptions: {
          modelAssetPath: `${base}mediapipe/pose_landmarker_lite.task`,
          delegate: 'CPU',
        },
        runningMode: 'VIDEO',
        numPoses: 1,
      });
    })().catch((err) => {
      landmarkerPromise = null;
      throw err;
    });
  }
  return landmarkerPromise;
}

/** Warm up the model in the background (optional). */
export function preloadPoseModel(): void {
  getLandmarker().catch(() => undefined);
}

export async function sha256Hex(blob: Blob): Promise<string> {
  const buf = await blob.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', buf);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

function dHashFromVideo(video: HTMLVideoElement, ctx: CanvasRenderingContext2D): string {
  ctx.drawImage(video, 0, 0, 9, 8);
  const data = ctx.getImageData(0, 0, 9, 8).data;
  const gray = new Float32Array(9 * 8);
  for (let i = 0; i < 9 * 8; i++) {
    gray[i] = 0.299 * data[i * 4] + 0.587 * data[i * 4 + 1] + 0.114 * data[i * 4 + 2];
  }
  let hex = '';
  for (let nib = 0; nib < 16; nib++) {
    let v = 0;
    for (let b = 0; b < 4; b++) {
      const idx = nib * 4 + b;
      const y = Math.floor(idx / 8);
      const x = idx % 8;
      v = (v << 1) | (gray[y * 9 + x] > gray[y * 9 + x + 1] ? 1 : 0);
    }
    hex += v.toString(16);
  }
  return hex;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function waitForEvent(el: HTMLVideoElement, event: string, timeoutMs: number): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = window.setTimeout(() => {
      cleanup();
      reject(new Error(`timeout:${event}`));
    }, timeoutMs);
    const onOk = () => {
      cleanup();
      resolve();
    };
    const onErr = () => {
      cleanup();
      reject(new Error('video_error'));
    };
    const cleanup = () => {
      window.clearTimeout(timer);
      el.removeEventListener(event, onOk);
      el.removeEventListener('error', onErr);
    };
    el.addEventListener(event, onOk, { once: true });
    el.addEventListener('error', onErr, { once: true });
  });
}

export interface AnalyzeOptions {
  mode: AiMode;
  /** Recording length in ms, needed when the browser reports Infinity for MediaRecorder blobs. */
  durationMs?: number;
  onProgress?: (progress: number, phase: 'play' | 'analyze') => void;
}

function fail(reason: ProofFailReason, message: string, base: Partial<ProofAnalysis> = {}): ProofAnalysis {
  return {
    ok: false,
    reason,
    message,
    reps: 0,
    poseFrames: 0,
    sampledFrames: 0,
    durationMs: 0,
    motion: 0,
    hash: '',
    fingerprint: '',
    engine: PROOF_ENGINE,
    ...base,
  };
}

/**
 * Plays the clip once (muted, real time) and samples pose landmarks + dHash frames.
 * For a 4–15 s clip this takes about 4–15 s.
 */
export async function analyzeVideoFile(blob: Blob, opts: AnalyzeOptions): Promise<ProofAnalysis> {
  const thresholds = opts.mode === 'knee' ? KNEE_THRESHOLDS : ELBOW_THRESHOLDS;

  let hash = '';
  try {
    hash = await sha256Hex(blob);
  } catch {
    return fail('unreadable', 'Das Video konnte nicht gelesen werden.');
  }

  let landmarker: PoseLandmarkerInstance;
  try {
    landmarker = await getLandmarker();
  } catch (err) {
    console.warn('[proof] model load failed', err);
    return fail('model_error', 'Das KI-Modell konnte nicht geladen werden. Bitte versuche es noch einmal.', {
      hash,
    });
  }

  const url = URL.createObjectURL(blob);
  const video = document.createElement('video');
  video.muted = true;
  video.playsInline = true;
  video.preload = 'auto';
  video.src = url;
  video.style.cssText =
    'position:fixed;left:-20px;top:-20px;width:2px;height:2px;opacity:0.01;pointer-events:none;z-index:-1';
  document.body.appendChild(video);

  const canvas = document.createElement('canvas');
  canvas.width = 9;
  canvas.height = 8;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });

  let lastTime = -1;
  let sampledFrames = 0;
  let poseFrames = 0;
  let timedOut = false;
  const frameHashes: string[] = [];
  const angles: number[] = [];
  let nextCapture = 0.35;

  try {
    await waitForEvent(video, 'loadeddata', 10_000);
    const knownDurationMs =
      Number.isFinite(video.duration) && video.duration > 0 ? Math.round(video.duration * 1000) : opts.durationMs ?? 0;

    if (knownDurationMs > 0 && knownDurationMs < PROOF_MIN_MS - 200) {
      return fail('too_short', 'Das Video ist zu kurz. Nimm 4 bis 15 Sekunden auf.', { hash });
    }
    if (knownDurationMs > PROOF_MAX_MS + 400) {
      return fail('too_long', 'Das Video ist zu lang. Nimm 4 bis 15 Sekunden auf.', { hash });
    }

    const expectedSeconds = knownDurationMs > 0 ? knownDurationMs / 1000 : 15;

    try {
      await video.play();
    } catch {
      return fail('unreadable', 'Das Video konnte nicht abgespielt werden. Bitte nimm es noch einmal auf.', {
        hash,
      });
    }

    const wallStart = performance.now();
    let lastProgressAt = 0;
    while (!video.ended) {
      const ct = video.currentTime;
      if (ct > lastTime + 0.0001) {
        lastTime = ct;
        sampledFrames++;

        if (ctx && ct >= nextCapture && frameHashes.length < 12) {
          frameHashes.push(dHashFromVideo(video, ctx));
          nextCapture += 1.2;
        }

        try {
          const res = landmarker.detectForVideo(video, Math.max(1, Math.round(ct * 1000)));
          const lm = res?.landmarks?.[0] as PosePoint[] | undefined;
          if (lm && lm.length >= 29) {
            const a = landmarksToAngle(lm, opts.mode);
            if (a) {
              angles.push(a.angle);
              poseFrames++;
            }
          }
        } catch {
          // A single failed frame should not abort the whole analysis.
        }

        const now = performance.now();
        if (now - lastProgressAt > 120) {
          lastProgressAt = now;
          opts.onProgress?.(Math.max(0, Math.min(1, ct / expectedSeconds)), 'analyze');
        }
      }
      if (performance.now() - wallStart > 25_000) {
        timedOut = true;
        break;
      }
      await sleep(24);
    }

    const durationMs = knownDurationMs > 0 ? knownDurationMs : Math.round(lastTime * 1000);
    if (durationMs < PROOF_MIN_MS - 200) {
      return fail('too_short', 'Das Video ist zu kurz. Nimm 4 bis 15 Sekunden auf.', { hash, durationMs });
    }
    if (durationMs > PROOF_MAX_MS + 400) {
      return fail('too_long', 'Das Video ist zu lang. Nimm 4 bis 15 Sekunden auf.', { hash, durationMs });
    }
    if (frameHashes.length < 3) {
      return fail('unreadable', 'Das Video konnte nicht ausgewertet werden. Bitte nimm es noch einmal auf.', {
        hash,
        durationMs,
      });
    }

    const fingerprint = frameHashes.join(',');
    let motionSum = 0;
    for (let i = 1; i < frameHashes.length; i++) motionSum += hammingHex(frameHashes[i - 1], frameHashes[i]);
    const motion = motionSum / (frameHashes.length - 1);
    const analysis = analyzeAngles(angles, thresholds);

    const base: Partial<ProofAnalysis> = {
      hash,
      fingerprint,
      durationMs,
      reps: analysis.reps,
      poseFrames,
      sampledFrames,
      motion,
    };

    if (timedOut) {
      return fail('unreadable', 'Das Video dauert zu lange für die Prüfung. Bitte nimm es noch einmal auf.', base);
    }
    if (motion < 2) {
      return fail('static', 'Im Video ist keine Bewegung zu erkennen. Bitte film dich beim Trainieren.', base);
    }
    if (poseFrames === 0) {
      return fail('no_person', 'Die KI hat keine Person erkannt. Film deinen Körper von der Seite oder schräg von vorn.', base);
    }
    if (analysis.reps < MIN_AI_REPS) {
      return fail(
        'too_few_reps',
        `Die KI hat nur ${analysis.reps} ${analysis.reps === 1 ? 'Wiederholung' : 'Wiederholungen'} erkannt. Nötig sind mindestens ${MIN_AI_REPS}.`,
        base,
      );
    }

    opts.onProgress?.(1, 'analyze');
    return {
      ok: true,
      message: `KI-Prüfung bestanden: ${analysis.reps} ${analysis.reps === 1 ? 'Wiederholung' : 'Wiederholungen'} erkannt.`,
      reps: analysis.reps,
      poseFrames,
      sampledFrames,
      durationMs,
      motion,
      hash,
      fingerprint,
      engine: PROOF_ENGINE,
    };
  } catch (err) {
    console.warn('[proof] analysis failed', err);
    return fail('unreadable', 'Das Video konnte nicht ausgewertet werden. Bitte versuche es noch einmal.', { hash });
  } finally {
    try {
      video.pause();
    } catch {
      // ignore
    }
    video.removeAttribute('src');
    try {
      video.load();
    } catch {
      // ignore
    }
    video.remove();
    URL.revokeObjectURL(url);
  }
}

export function analysisToProof(a: ProofAnalysis): Proof {
  return {
    hash: a.hash,
    fingerprint: a.fingerprint,
    aiReps: a.reps,
    durationMs: a.durationMs,
    engine: a.engine,
    at: new Date().toISOString(),
    aiVerified: true,
  };
}

export { FINGERPRINT_FRAMES };
