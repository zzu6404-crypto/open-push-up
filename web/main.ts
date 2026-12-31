// Thin browser bridge for the Rust/WebAssembly app.
// Holds every direct browser/Capacitor/MediaPipe call; all app logic lives in Rust.
import { analyzeVideo, preloadPose } from './proof';

type AnyObj = Record<string, any>;

const cap = () => (globalThis as AnyObj).Capacitor;
const isNative = (): boolean => {
  try {
    return Boolean(cap()?.isNativePlatform?.());
  } catch {
    return false;
  }
};

function lsGet(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function todayLocal(): string {
  const d = new Date();
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

function parseDate(dateStr: string): Date {
  const [y, m, d] = dateStr.split('-').map((v) => Number(v));
  return new Date(y, (m || 1) - 1, d || 1, 12, 0, 0);
}

function formatDate(dateStr: string, kind: string): string {
  const date = parseDate(dateStr);
  try {
    if (kind === 'weekday') {
      return new Intl.DateTimeFormat('de-DE', { weekday: 'long', day: 'numeric', month: 'long' }).format(date);
    }
    if (kind === 'long') {
      return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'long', year: 'numeric' }).format(date);
    }
    if (kind === 'short') {
      return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'short', year: 'numeric' }).format(date);
    }
    return new Intl.DateTimeFormat('de-DE', { day: 'numeric', month: 'short' }).format(date);
  } catch {
    return dateStr;
  }
}

function cardDateLabel(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const p = (n: number) => String(n).padStart(2, '0');
  return `${p(d.getDate())}.${p(d.getMonth() + 1)}.${d.getFullYear()}`;
}

// ---------- HTTP ----------

type HttpResult = { status: number; ok: boolean; text: string; error: string };

async function http(
  method: string,
  url: string,
  headersJson: string,
  body: string | null | undefined,
  timeoutMs: number,
): Promise<HttpResult> {
  const headers: Record<string, string> = headersJson ? JSON.parse(headersJson) : {};
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), timeoutMs || 15_000);
  try {
    const res = await fetch(url, {
      method,
      headers,
      body: body ?? undefined,
      signal: ctrl.signal,
    });
    const text = await res.text();
    return { status: res.status, ok: res.ok, text, error: '' };
  } catch (err: any) {
    if (err?.name === 'AbortError' || err?.name === 'TimeoutError') {
      return { status: 0, ok: false, text: '', error: 'timeout' };
    }
    return { status: 0, ok: false, text: '', error: 'network' };
  } finally {
    clearTimeout(timer);
  }
}

// ---------- OAuth (Google / GitHub) ----------

const OAUTH_STORE = 'opu_oauth_pending';
const OAUTH_RESULT = 'opu_oauth_result';

function parseOAuthUrl(url: string): { provider: string; code: string; error: string } | null {
  try {
    const u = new URL(url);
    const code = u.searchParams.get('oauth_code') ?? '';
    const error = u.searchParams.get('oauth_error') ?? '';
    const provider = u.searchParams.get('provider') ?? '';
    if (!code && !error) return null;
    return { provider, code, error };
  } catch {
    return null;
  }
}

let oauthCallback: ((provider: string, code: string, error: string) => void) | null = null;
let nativeListenersReady = false;

async function setupNativeOAuth(): Promise<void> {
  if (nativeListenersReady || !isNative()) return;
  nativeListenersReady = true;
  try {
    const app = cap()?.Plugins?.App;
    if (!app) return;
    const handle = (url: string | undefined) => {
      if (!url) return;
      const parsed = parseOAuthUrl(url);
      if (parsed && oauthCallback) {
        try {
          cap()?.Plugins?.Browser?.close?.();
        } catch {
          // ignore
        }
        oauthCallback(parsed.provider, parsed.code, parsed.error);
      }
    };
    app.addListener?.('appUrlOpen', (ev: AnyObj) => handle(ev?.url));
    try {
      const launch = await app.getLaunchUrl?.();
      if (launch?.url) {
        const parsed = parseOAuthUrl(launch.url);
        if (parsed) sessionStorage.setItem(OAUTH_RESULT, JSON.stringify(parsed));
      }
    } catch {
      // ignore
    }
  } catch (err) {
    console.warn('[oauth] native listener failed', err);
  }
}

async function oauthStart(provider: string, startUrl: string, native: boolean): Promise<void> {
  const u = new URL(startUrl);
  u.searchParams.set('native', native ? '1' : '0');
  const finalUrl = u.toString();
  if (native) {
    await setupNativeOAuth();
    const browser = cap()?.Plugins?.Browser;
    if (browser?.open) {
      await browser.open({ url: finalUrl, windowName: '_system' });
      return;
    }
    window.location.assign(finalUrl);
    return;
  }
  window.location.assign(finalUrl);
}

/** Result of a finished OAuth redirect (web query or native deep link), consumed once. */
function oauthTakeResult(): string | null {
  try {
    const nativeStored = sessionStorage.getItem(OAUTH_RESULT);
    if (nativeStored) {
      sessionStorage.removeItem(OAUTH_RESULT);
      return nativeStored;
    }
    if (window.location.pathname.replace(/\/+$/, '') === '/oauth-callback') {
      const params = new URLSearchParams(window.location.search);
      const code = params.get('oauth_code') ?? '';
      const error = params.get('oauth_error') ?? '';
      const provider = params.get('provider') ?? '';
      window.history.replaceState(null, '', '/');
      if (!code && !error) return null;
      return JSON.stringify({ provider, code, error });
    }
  } catch {
    // ignore
  }
  return null;
}

/** Stores a parsed result from a native appUrlOpen event that arrives while the app runs. */
function oauthSetNativeCallback(cb: (json: string) => void): void {
  oauthCallback = (provider, code, error) => cb(JSON.stringify({ provider, code, error }));
  void setupNativeOAuth();
}

// ---------- Widget + reminders (Capacitor) ----------

async function widgetUpdate(json: string): Promise<void> {
  if (!isNative()) return;
  try {
    const c = cap();
    if (!c?.Plugins?.OpenPushUpWidget) {
      c?.registerPlugin?.('OpenPushUpWidget');
    }
    const plugin = c?.Plugins?.OpenPushUpWidget;
    await plugin?.update?.(JSON.parse(json));
  } catch (err) {
    console.warn('[widget]', err);
  }
}

const REMINDER_BASE = 4200;
const REMINDER_SPAN = 10;
let permissionAsked = false;

function addDaysStr(dateStr: string, n: number): string {
  const d = parseDate(dateStr);
  d.setDate(d.getDate() + n);
  const p = (x: number) => String(x).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

async function remindersSync(challengeJson: string, ledgerJson: string, today: string): Promise<void> {
  if (!isNative()) return;
  try {
    const challenge = JSON.parse(challengeJson);
    const ledger = JSON.parse(ledgerJson);
    const mod: any = await import('@capacitor/local-notifications');
    const LN = mod.LocalNotifications;
    const pending = await LN.getPending();
    const mine = pending.notifications
      .filter((n: AnyObj) => n.id >= REMINDER_BASE && n.id < REMINDER_BASE + 1000)
      .map((n: AnyObj) => ({ id: n.id }));
    if (mine.length) await LN.cancel({ notifications: mine });
    if (!challenge.reminderEnabled || ledger.ended) return;

    let display = (await LN.checkPermissions()).display;
    if (display !== 'granted') {
      if (permissionAsked) return;
      permissionAsked = true;
      display = (await LN.requestPermissions()).display;
      if (display !== 'granted') return;
    }

    const [hh, mm] = String(challenge.reminderTime || '19:00')
      .split(':')
      .map((v: string) => Number(v) || 0);
    const notifications: AnyObj[] = [];
    for (let i = 0; i < REMINDER_SPAN; i++) {
      const date = addDaysStr(today, i);
      // Day number relative to challenge start
      const start = parseDate(challenge.startDate);
      const cur = parseDate(date);
      const n = Math.round((cur.getTime() - start.getTime()) / 86_400_000) + 1;
      if (n < 1 || n > 365) continue;
      if (i === 0 && ledger.today && ledger.today.status !== 'pending') continue;
      const at = parseDate(date);
      at.setHours(hh, mm, 0, 0);
      if (at.getTime() <= Date.now()) continue;
      const exerciseName = ledger.exerciseName || 'Wiederholungen';
      const debt = i === 0 ? ledger.today?.debtIn ?? 0 : 0;
      notifications.push({
        id: REMINDER_BASE + n,
        title: `Tag ${n}: ${n} ${exerciseName}`,
        body:
          debt > 0
            ? `Heute warten ${ledger.today?.target} ${exerciseName} auf dich (inkl. Nachholen).`
            : `Heute warten ${n} ${exerciseName} auf dich.`,
        schedule: { at, allowWhileIdle: true },
        extra: { dayNumber: n },
      });
    }
    if (notifications.length) await LN.schedule({ notifications });
  } catch (err) {
    console.warn('[reminders]', err);
  }
}

// ---------- Proof recording (camera) ----------

const MAX_RECORD_MS = 15_800;
const MIN_RECORD_MS = 3900;

type RecState = {
  stream: MediaStream | null;
  recorder: MediaRecorder | null;
  chunks: Blob[];
  start: number;
  timer: number | null;
  onUpdate: ((state: string, elapsedMs: number) => void) | null;
  onDone: ((blob: Blob, durationMs: number) => void) | null;
  onError: ((code: string) => void) | null;
};

const rec: RecState = {
  stream: null,
  recorder: null,
  chunks: [],
  start: 0,
  timer: null,
  onUpdate: null,
  onDone: null,
  onError: null,
};

function stopStream(): void {
  if (rec.timer != null) {
    clearInterval(rec.timer);
    rec.timer = null;
  }
  if (rec.stream) {
    rec.stream.getTracks().forEach((t) => t.stop());
    rec.stream = null;
  }
  const video = document.getElementById('proof-video') as HTMLVideoElement | null;
  if (video) {
    try {
      video.pause();
    } catch {
      // ignore
    }
    video.srcObject = null;
  }
}

function recorderCancel(): void {
  const r = rec.recorder;
  rec.onDone = null;
  rec.onUpdate = null;
  rec.onError = null;
  if (r && r.state !== 'inactive') {
    try {
      r.stop();
    } catch {
      // ignore
    }
  }
  rec.recorder = null;
  rec.chunks = [];
  stopStream();
}

function recorderStop(): void {
  const r = rec.recorder;
  if (r && r.state !== 'inactive') {
    try {
      r.stop();
    } catch {
      // ignore
    }
  }
}

async function recorderStart(
  updateCb: (state: string, elapsedMs: number) => void,
  doneCb: (blob: Blob, durationMs: number) => void,
  errorCb: (code: string) => void,
): Promise<boolean> {
  recorderCancel();
  const md = navigator.mediaDevices;
  if (!md?.getUserMedia || typeof MediaRecorder === 'undefined') return false;
  rec.onUpdate = updateCb;
  rec.onDone = doneCb;
  rec.onError = errorCb;
  updateCb('requesting', 0);
  try {
    const stream = await md.getUserMedia({
      video: { facingMode: 'user', width: { ideal: 1280 }, height: { ideal: 720 } },
      audio: false,
    });
    rec.stream = stream;
    const video = document.getElementById('proof-video') as HTMLVideoElement | null;
    if (video) {
      video.srcObject = stream;
      try {
        await video.play();
      } catch {
        // preview may still start once painted
      }
    }
    const candidates = ['video/webm;codecs=vp8', 'video/webm;codecs=vp9', 'video/webm', 'video/mp4'];
    const mime = candidates.find((t) => MediaRecorder.isTypeSupported(t)) ?? '';
    const recorder = mime ? new MediaRecorder(stream, { mimeType: mime, videoBitsPerSecond: 1_800_000 }) : new MediaRecorder(stream);
    rec.chunks = [];
    recorder.ondataavailable = (ev: BlobEvent) => {
      if (ev.data && ev.data.size > 0) rec.chunks.push(ev.data);
    };
    recorder.onstop = () => {
      const duration = Math.max(0, Math.round(performance.now() - rec.start));
      const blob = new Blob(rec.chunks, { type: recorder.mimeType || 'video/webm' });
      rec.chunks = [];
      rec.recorder = null;
      if (rec.timer != null) {
        clearInterval(rec.timer);
        rec.timer = null;
      }
      const done = rec.onDone;
      stopStream();
      if (duration < MIN_RECORD_MS || blob.size < 1000) {
        const err = rec.onError;
        if (err) err('too_short');
        return;
      }
      if (done) done(blob, Math.min(duration, 16_000));
    };
    recorder.onerror = () => {
      stopStream();
      if (rec.onError) rec.onError('recorder');
    };
    rec.recorder = recorder;
    rec.start = performance.now();
    recorder.start(250);
    updateCb('recording', 0);
    rec.timer = window.setInterval(() => {
      const elapsed = performance.now() - rec.start;
      if (rec.onUpdate) rec.onUpdate('recording', elapsed);
      if (elapsed >= MAX_RECORD_MS) {
        if (rec.timer != null) {
          clearInterval(rec.timer);
          rec.timer = null;
        }
        recorderStop();
      }
    }, 100);
    return true;
  } catch (err) {
    console.warn('[proof] camera failed', err);
    stopStream();
    if (rec.onError) rec.onError('camera');
    return false;
  }
}

// ---------- Proof analysis ----------

async function analyzeVideoJson(
  blob: Blob,
  mode: string,
  knownDurationMs: number,
  progressCb: (p: number) => void,
): Promise<string> {
  const res = await analyzeVideo(blob, mode === 'knee' ? 'knee' : 'elbow', knownDurationMs > 0 ? knownDurationMs : undefined, progressCb);
  return JSON.stringify(res);
}

// ---------- Proof card (SVG -> PNG, share, download) ----------

let cardBlob: Blob | null = null;
let cardSvgUrl: string | null = null;

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error('image'));
    img.src = src;
  });
}

async function cardRender(svg: string): Promise<boolean> {
  cardBlob = null;
  if (cardSvgUrl) {
    URL.revokeObjectURL(cardSvgUrl);
    cardSvgUrl = null;
  }
  try {
    const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml;charset=utf-8' }));
    cardSvgUrl = url;
    const img = await loadImage(url);
    const canvas = document.createElement('canvas');
    canvas.width = 1080;
    canvas.height = 680;
    const ctx = canvas.getContext('2d');
    if (!ctx) return false;
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
    if (!blob) return false;
    cardBlob = blob;
    return true;
  } catch (err) {
    console.warn('[card] render failed', err);
    return false;
  }
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const s = String(reader.result || '');
      resolve(s.slice(s.indexOf(',') + 1));
    };
    reader.onerror = () => reject(new Error('read'));
    reader.readAsDataURL(blob);
  });
}

async function cardShare(filename: string): Promise<string> {
  if (!cardBlob) return 'none';
  if (isNative()) {
    try {
      const base64 = await blobToBase64(cardBlob);
      const c = cap();
      const written = await c.Plugins.Filesystem.writeFile({ path: filename, data: base64, directory: 'CACHE' });
      await c.Plugins.Share.share({
        title: 'Open Push-Up',
        text: 'Meine Open Push-Up Beweis-Karte',
        files: [written.uri],
        dialogTitle: 'Beweis-Karte teilen',
      });
      return 'shared';
    } catch (err) {
      console.warn('[share] native share failed', err);
    }
  }
  try {
    const file = new File([cardBlob], filename, { type: 'image/png' });
    const nav = navigator as AnyObj;
    if (nav.canShare && nav.canShare({ files: [file] })) {
      try {
        await nav.share({ files: [file], title: 'Open Push-Up', text: 'Meine Open Push-Up Beweis-Karte' });
        return 'shared';
      } catch (err: any) {
        if (err?.name === 'AbortError') return 'shared';
      }
    }
  } catch {
    // fall through to download
  }
  cardDownload(filename);
  return 'downloaded';
}

function cardDownload(filename: string): boolean {
  if (!cardBlob) return false;
  const url = URL.createObjectURL(cardBlob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  a.rel = 'noopener';
  document.body.appendChild(a);
  a.click();
  a.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 5000);
  return true;
}

// ---------- expose bridge ----------

const bridge = {
  isNative,
  lsGet,
  lsSet: (k: string, v: string) => {
    try {
      localStorage.setItem(k, v);
    } catch {
      // ignore
    }
  },
  lsRemove: (k: string) => {
    try {
      localStorage.removeItem(k);
    } catch {
      // ignore
    }
  },
  origin: () => window.location.origin,
  pathname: () => window.location.pathname,
  search: () => window.location.search,
  todayLocal,
  nowIso: () => new Date().toISOString(),
  nowMs: () => Date.now(),
  formatDate,
  cardDateLabel,
  http,
  oauthStart,
  oauthTakeResult,
  oauthSetNativeCallback,
  widgetUpdate,
  remindersSync,
  preloadPose,
  recorderStart,
  recorderStop,
  recorderCancel,
  analyzeVideoJson,
  cardRender,
  cardShare,
  cardDownload,
  cardHasPng: () => cardBlob != null,
  copyText: async (text: string): Promise<boolean> => {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return false;
    }
  },
  navigate: (url: string) => window.location.assign(url),
  reload: () => window.location.reload(),
  scrollTop: () => window.scrollTo({ top: 0 }),
  setBodyOverflow: (v: string) => {
    document.body.style.overflow = v;
  },
  historyReplaceRoot: () => {
    try {
      if (window.location.pathname !== '/') window.history.replaceState(null, '', '/');
    } catch {
      // ignore
    }
  },
  setTicker: (cb: () => void, ms: number): number => window.setInterval(cb, ms),
  setTimer: (cb: () => void, ms: number): number => window.setTimeout(cb, ms),
  clearTimer: (id: number) => {
    window.clearTimeout(id);
    window.clearInterval(id);
  },
  reloadWithUrl: () => window.location.reload(),
  href: () => window.location.href,
};

(globalThis as AnyObj).opu = bridge;
