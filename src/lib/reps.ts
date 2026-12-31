// Pure repetition counting from pose landmarks. No DOM, no MediaPipe import (testable in Node).

export interface PosePoint {
  x: number;
  y: number;
  z?: number;
  visibility?: number;
}

export type PoseFrame = PosePoint[];

export interface RepThresholds {
  /** Angle at or below this means "down". */
  down: number;
  /** Angle at or above this means "up". */
  up: number;
}

export const ELBOW_THRESHOLDS: RepThresholds = { down: 100, up: 140 };
export const KNEE_THRESHOLDS: RepThresholds = { down: 105, up: 155 };

export const MIN_VISIBILITY = 0.5;

// MediaPipe Pose landmark indices.
const SIDES_ELBOW: [number, number, number][] = [
  [11, 13, 15], // left shoulder, elbow, wrist
  [12, 14, 16], // right shoulder, elbow, wrist
];
const SIDES_KNEE: [number, number, number][] = [
  [23, 25, 27], // left hip, knee, ankle
  [24, 26, 28], // right hip, knee, ankle
];

export function angleAt(a: PosePoint, b: PosePoint, c: PosePoint): number {
  const abx = a.x - b.x;
  const aby = a.y - b.y;
  const cbx = c.x - b.x;
  const cby = c.y - b.y;
  const mag = Math.hypot(abx, aby) * Math.hypot(cbx, cby);
  if (!mag) return 180;
  const cos = Math.max(-1, Math.min(1, (abx * cbx + aby * cby) / mag));
  return (Math.acos(cos) * 180) / Math.PI;
}

/** Elbow angle (push-ups, pull-ups, dips) or knee angle (squats) of the more visible side. */
export function landmarksToAngle(landmarks: PosePoint[], mode: 'elbow' | 'knee'): { angle: number; vis: number } | null {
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
  return best;
}

function median3(values: number[]): number[] {
  if (values.length < 3) return values.slice();
  const out: number[] = new Array(values.length);
  for (let i = 0; i < values.length; i++) {
    const a = values[Math.max(0, i - 1)];
    const b = values[i];
    const c = values[Math.min(values.length - 1, i + 1)];
    out[i] = [a, b, c].sort((x, y) => x - y)[1];
  }
  return out;
}

export interface AngleAnalysis {
  reps: number;
  minAngle: number;
  maxAngle: number;
  frames: number;
}

/**
 * Counts full down-up cycles with hysteresis:
 * start "up" (> up threshold) -> drop below "down" -> rise above "up" again = 1 rep.
 */
export function analyzeAngles(angles: number[], thresholds: RepThresholds = ELBOW_THRESHOLDS): AngleAnalysis {
  if (angles.length === 0) return { reps: 0, minAngle: 0, maxAngle: 0, frames: 0 };
  const smooth = median3(angles);
  let state: 'unknown' | 'up' | 'down' = 'unknown';
  let reps = 0;
  let minAngle = 180;
  let maxAngle = 0;
  let downDepth = 0;
  let upPeak = 0;
  for (const angle of smooth) {
    if (angle < minAngle) minAngle = angle;
    if (angle > maxAngle) maxAngle = angle;
    if (state === 'unknown') {
      if (angle >= thresholds.up) {
        state = 'up';
        upPeak = angle;
      } else if (angle <= thresholds.down) {
        state = 'down';
        downDepth = angle;
      }
    } else if (state === 'up') {
      if (angle > upPeak) upPeak = angle;
      if (angle <= thresholds.down) {
        state = 'down';
        downDepth = angle;
      }
    } else {
      if (angle < downDepth) downDepth = angle;
      if (angle >= thresholds.up) {
        reps++;
        state = 'up';
        upPeak = angle;
      }
    }
  }
  return { reps, minAngle, maxAngle, frames: angles.length };
}
