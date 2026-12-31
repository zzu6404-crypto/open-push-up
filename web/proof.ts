// Browser glue for the on-device video proof (MediaPipe Pose, SHA-256, dHash).
// The video never leaves the device. Rep counting itself happens in Rust (frontend/src/proof.rs).

const PROOF_MIN_MS = 3500;
const PROOF_MAX_MS = 16000;
const MIN_VISIBILITY = 0.5;

type PosePoint = { x: number; y: number; z?: number; visibility?: number };

const SIDES_ELBOW: [number, number, number][] = [
  [11, 13, 15],
  [12, 14, 16],
];
const SIDES_KNEE: [number, number, number][] = [
  [23, 25, 27],
  [24, 26, 28],
];

function angleAt(a: PosePoint, b: PosePoint, c: PosePoint): number {
  const abx = a.x - b.x;
  const aby = a.y - b.y;
  const cbx = c.x - b.x;
  const cby = c.y - b.y;
  const mag = Math.hypot(abx, aby) * Math.hypot(cbx, cby);
  if (!mag) return 180;
  const cos = Math.max(-1, Math.min(1, (abx * cbx + aby * cby) / mag));
  return (Math.acos(cos) * 180) / Math.PI;
}

function landmarksToAngle(landmarks: PosePoint[], mode: 'elbow' | 'knee'): number | null {
  if (!landmarks || landmarks.length < 29) return null;
  const sides = mode === 'knee' ? SIDES_KNEE : SIDES_ELBOW;
  let best: { angle: number; vis: number } | null = null;
  for (const [ia, ib, ic] of sides) {
    const a = landmarks[ia];
    const b = landmarks[ib];
    const c = landmarks[ic];
    if (!a || !b || !c) continue;
    const vis = Math.min(a.visibility ?? 1, b.visibility ?? 1, c.visibility ?? 1);
    if (vis < MIN_VISIBILITY) continue;
    const angle = angleAt(a, b, c);
    if (!best || vis > best.vis) best = { angle, vis };
  }
  return best ? best.angle : null;
}

let landmarkerPromise: Promise<any> | null = null;

async function getLandmarker(): Promise<any> {
  if (!landmarkerPromise) {
    landmarkerPromise = (async () => {
      const vision: any = await import('@mediapipe/tasks-vision');
      const base = '/';
      const fileset = await vision.FilesetResolver.forVisionTasks(`${base}mediapipe/wasm`);
      return vision.PoseLandmarker.createFromOptions(fileset, {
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

export function preloadPose(): void {
  getLandmarker().catch(() => undefined);
}

async function sha256Hex(blob: Blob): Promise<string> {
  const buf = await blob.arrayBuffer();
  const digest = await crypto.subtle.digest('SHA-256', buf);
  return Array.from(new Uint8Array(digest))
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('');
}

function hammingHex(a: string, b: string): number {
  if (a.length !== b.length) return 999;
  let bits = 0;
  for (let i = 0; i < a.length; i++) {
    let x = parseInt(a[i], 16) ^ parseInt(b[i], 16);
    while (x) {
      bits += x & 1;
      x >>= 1;
    }
  }
  return bits;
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

export interface RawAnalysis {
  hash: string;
  fingerprint: string;
  durationMs: number;
  poseFrames: number;
  sampledFrames: number;
  motion: number;
  frames: number;
  angles: number[];
  fail: string | null;
}

export async function analyzeVideo(
  blob: Blob,
  mode: 'elbow' | 'knee',
  knownDurationMs: number | undefined,
  onProgress: (p: number) => void,
): Promise<RawAnalysis> {
  const base: RawAnalysis = {
    hash: '',
    fingerprint: '',
    durationMs: 0,
    poseFrames: 0,
    sampledFrames: 0,
    motion: 0,
    frames: 0,
    angles: [],
    fail: null,
  };

  let hash = '';
  try {
    hash = await sha256Hex(blob);
  } catch {
    return { ...base, fail: 'unreadable' };
  }
  base.hash = hash;

  let landmarker: any;
  try {
    landmarker = await getLandmarker();
  } catch (err) {
    console.warn('[proof] model load failed', err);
    return { ...base, fail: 'model_error' };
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
    const dur = Number.isFinite(video.duration) && video.duration > 0 ? Math.round(video.duration * 1000) : knownDurationMs ?? 0;

    if (dur > 0 && dur < PROOF_MIN_MS - 200) return { ...base, hash, durationMs: dur, fail: 'too_short' };
    if (dur > PROOF_MAX_MS + 400) return { ...base, hash, durationMs: dur, fail: 'too_long' };

    const expectedSeconds = dur > 0 ? dur / 1000 : 15;
    try {
      await video.play();
    } catch {
      return { ...base, hash, fail: 'unreadable' };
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
            const a = landmarksToAngle(lm, mode);
            if (a != null) {
              angles.push(a);
              poseFrames++;
            }
          }
        } catch {
          // A single failed frame should not abort the whole analysis.
        }
        const now = performance.now();
        if (now - lastProgressAt > 120) {
          lastProgressAt = now;
          onProgress(Math.max(0, Math.min(1, ct / expectedSeconds)));
        }
      }
      if (performance.now() - wallStart > 25_000) {
        timedOut = true;
        break;
      }
      await sleep(24);
    }

    const durationMs = dur > 0 ? dur : Math.round(lastTime * 1000);
    const out: RawAnalysis = {
      ...base,
      hash,
      durationMs,
      poseFrames,
      sampledFrames,
      frames: frameHashes.length,
      angles,
    };
    if (durationMs < PROOF_MIN_MS - 200) return { ...out, fail: 'too_short' };
    if (durationMs > PROOF_MAX_MS + 400) return { ...out, fail: 'too_long' };
    if (frameHashes.length < 3) return { ...out, fail: 'unreadable' };

    out.fingerprint = frameHashes.join(',');
    let motionSum = 0;
    for (let i = 1; i < frameHashes.length; i++) motionSum += hammingHex(frameHashes[i - 1], frameHashes[i]);
    out.motion = motionSum / (frameHashes.length - 1);
    if (timedOut) return { ...out, fail: 'timeout' };
    if (out.motion < 2) return { ...out, fail: 'static' };
    if (poseFrames === 0) return { ...out, fail: 'no_person' };
    onProgress(1);
    return out;
  } catch (err) {
    console.warn('[proof] analysis failed', err);
    return { ...base, hash, fail: 'unreadable' };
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
