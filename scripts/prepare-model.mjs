import { access, cp, mkdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dest = join(root, 'public', 'mediapipe');
const wasmDest = join(dest, 'wasm');

await mkdir(wasmDest, { recursive: true });

// 1. MediaPipe WASM runtime from the installed npm package.
const pkgDir = join(root, 'node_modules', '@mediapipe', 'tasks-vision');
const wasmCandidates = [join(pkgDir, 'wasm'), join(pkgDir, 'wasm', 'vision')];
let wasmCopied = false;
for (const src of wasmCandidates) {
  try {
    await access(join(src, 'vision_wasm_internal.js'));
    await cp(src, wasmDest, { recursive: true });
    wasmCopied = true;
    break;
  } catch {
    // try next candidate
  }
}
if (!wasmCopied) {
  console.warn('[prepare-model] MediaPipe-WASM nicht im npm-Paket gefunden. Bitte @mediapipe/tasks-vision installieren.');
}

// 2. Pose Landmarker Lite model (Apache-2.0, Google MediaPipe).
const modelPath = join(dest, 'pose_landmarker_lite.task');
const modelUrl =
  'https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/latest/pose_landmarker_lite.task';
try {
  await access(modelPath);
  console.log('[prepare-model] Pose-Modell bereits vorhanden.');
} catch {
  console.log('[prepare-model] Lade Pose-Modell (ca. 5,8 MB) ...');
  const res = await fetch(modelUrl);
  if (!res.ok) throw new Error(`Modell-Download fehlgeschlagen: HTTP ${res.status}`);
  const buf = Buffer.from(await res.arrayBuffer());
  if (buf.length < 1_000_000) throw new Error('Modell-Download unerwartet klein.');
  await writeFile(modelPath, buf);
  console.log(`[prepare-model] Pose-Modell gespeichert (${buf.length} Bytes).`);
}

await writeFile(
  join(dest, 'NOTICE.txt'),
  'MediaPipe Pose Landmarker (lite) by Google, Apache License 2.0.\n' +
    'Source: https://github.com/google-ai-edge/mediapipe\n' +
    'Model: pose_landmarker_lite (float16).\n',
);
