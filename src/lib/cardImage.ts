import { formatNumber } from '../shared/logic';
import type { CardSnapshot } from './api';

export const CARD_W = 1080;
export const CARD_H = 680;

const FONT = '"Manrope Variable", "Manrope", system-ui, -apple-system, "Segoe UI", sans-serif';
const TEXT = '#F5F6F2';
const ACCENT = '#C8F560';
const MUTED = 'rgba(245,246,242,0.60)';
const HAIRLINE = 'rgba(255,255,255,0.12)';

function loadImage(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error('Bild konnte nicht geladen werden.'));
    img.src = src;
  });
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + rr, y);
  ctx.arcTo(x + w, y, x + w, y + h, rr);
  ctx.arcTo(x + w, y + h, x, y + h, rr);
  ctx.arcTo(x, y + h, x, y, rr);
  ctx.arcTo(x, y, x + w, y, rr);
  ctx.closePath();
}

function fitFont(
  ctx: CanvasRenderingContext2D,
  text: string,
  maxWidth: number,
  startSize: number,
  weight = 600,
  minSize = 26,
): number {
  let size = startSize;
  for (;;) {
    ctx.font = `${weight} ${size}px ${FONT}`;
    if (ctx.measureText(text).width <= maxWidth || size <= minSize) return size;
    size -= 2;
  }
}

function drawMonogram(ctx: CanvasRenderingContext2D, x: number, y: number, size: number) {
  ctx.save();
  ctx.translate(x, y);
  ctx.scale(size / 48, size / 48);
  ctx.lineCap = 'round';
  ctx.strokeStyle = ACCENT;
  ctx.lineWidth = 3.2;
  ctx.beginPath();
  ctx.moveTo(8, 38);
  ctx.lineTo(40, 38);
  ctx.stroke();
  ctx.fillStyle = TEXT;
  ctx.beginPath();
  ctx.arc(12.5, 19, 3.5, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = TEXT;
  ctx.lineWidth = 5.2;
  ctx.beginPath();
  ctx.moveTo(18.5, 21.5);
  ctx.lineTo(36.5, 27);
  ctx.stroke();
  ctx.strokeStyle = ACCENT;
  ctx.lineWidth = 3.6;
  ctx.beginPath();
  ctx.moveTo(20.5, 23.5);
  ctx.lineTo(22.5, 38);
  ctx.stroke();
  ctx.restore();
}

export function sealText(data: CardSnapshot): string {
  if (data.verifiedDays > 0) {
    return `KI-geprüft · ${data.verifiedDays} ${data.verifiedDays === 1 ? 'Tag' : 'Tage'}`;
  }
  return data.proofMode ? 'Video-Beweis · noch offen' : 'Vertrauensmodus';
}

export function cardDateLabel(issuedAt: string): string {
  const date = new Date(issuedAt);
  if (Number.isNaN(date.getTime())) return '';
  return date.toLocaleDateString('de-DE', { day: '2-digit', month: '2-digit', year: 'numeric' });
}

/** Renders the proof card as a 1080 × 680 PNG. */
export async function renderCardPng(data: CardSnapshot, qrDataUrl: string | null): Promise<Blob> {
  try {
    await document.fonts.ready;
    await document.fonts.load(`600 66px ${FONT}`);
    await document.fonts.load(`500 22px ${FONT}`);
  } catch {
    // Font loading is best effort; canvas falls back to system fonts.
  }

  const canvas = document.createElement('canvas');
  canvas.width = CARD_W;
  canvas.height = CARD_H;
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Canvas wird nicht unterstützt.');

  let qrImg: HTMLImageElement | null = null;
  if (qrDataUrl) {
    try {
      qrImg = await loadImage(qrDataUrl);
    } catch {
      qrImg = null;
    }
  }

  ctx.save();
  roundRect(ctx, 0, 0, CARD_W, CARD_H, 52);
  ctx.clip();

  // Background
  const bg = ctx.createLinearGradient(0, 0, CARD_W, CARD_H);
  bg.addColorStop(0, '#171C14');
  bg.addColorStop(0.5, '#0D100C');
  bg.addColorStop(1, '#080A08');
  ctx.fillStyle = bg;
  ctx.fillRect(0, 0, CARD_W, CARD_H);

  // Lime sheen from the top right
  const sheen = ctx.createLinearGradient(CARD_W, 0, CARD_W - 460, 460);
  sheen.addColorStop(0, 'rgba(200,245,96,0.22)');
  sheen.addColorStop(1, 'rgba(200,245,96,0)');
  ctx.fillStyle = sheen;
  ctx.fillRect(0, 0, CARD_W, CARD_H);

  // Decorative arcs
  ctx.strokeStyle = 'rgba(200,245,96,0.22)';
  ctx.lineWidth = 2.5;
  ctx.beginPath();
  ctx.arc(1120, 10, 220, Math.PI * 0.5, Math.PI);
  ctx.stroke();
  ctx.strokeStyle = 'rgba(245,246,242,0.10)';
  ctx.beginPath();
  ctx.arc(1120, 10, 290, Math.PI * 0.5, Math.PI);
  ctx.stroke();

  // Top row: brand + kind
  drawMonogram(ctx, 64, 50, 40);
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'left';
  ctx.fillStyle = TEXT;
  ctx.font = `600 24px ${FONT}`;
  ctx.fillText('OPEN PUSH-UP', 118, 71);
  ctx.textAlign = 'right';
  ctx.fillStyle = MUTED;
  ctx.font = `500 20px ${FONT}`;
  ctx.fillText('BEWEIS-KARTE', CARD_W - 64, 71);

  // Name + handle + exercise
  ctx.textAlign = 'left';
  ctx.textBaseline = 'alphabetic';
  const name = data.displayName || 'Du';
  fitFont(ctx, name, 640, 66, 600, 34);
  ctx.fillStyle = TEXT;
  ctx.fillText(name, 64, 180);

  ctx.font = `500 26px ${FONT}`;
  ctx.fillStyle = MUTED;
  ctx.fillText(data.username ? `@${data.username}` : 'Lokal erstellt', 64, 220);

  ctx.font = `600 24px ${FONT}`;
  ctx.fillStyle = ACCENT;
  ctx.fillText(`${data.exercise} · ${data.season}`, 64, 270);

  // QR block
  const qrBox = { x: 846, y: 150, w: 170, h: 170 };
  if (qrImg) {
    roundRect(ctx, qrBox.x, qrBox.y, qrBox.w, qrBox.h, 26);
    ctx.fillStyle = TEXT;
    ctx.fill();
    ctx.drawImage(qrImg, qrBox.x + 11, qrBox.y + 11, qrBox.w - 22, qrBox.h - 22);
  } else {
    roundRect(ctx, qrBox.x, qrBox.y, qrBox.w, qrBox.h, 26);
    ctx.fillStyle = 'rgba(255,255,255,0.05)';
    ctx.fill();
    ctx.strokeStyle = HAIRLINE;
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.textAlign = 'center';
    ctx.textBaseline = 'middle';
    ctx.fillStyle = MUTED;
    ctx.font = `500 20px ${FONT}`;
    ctx.fillText('Lokal', qrBox.x + qrBox.w / 2, qrBox.y + qrBox.h / 2 - 14);
    ctx.fillText('erstellt', qrBox.x + qrBox.w / 2, qrBox.y + qrBox.h / 2 + 14);
  }

  // Stats
  const stats: Array<{ label: string; value: string }> = [
    { label: 'Wiederholungen', value: formatNumber(data.totalReps) },
    { label: 'Tage erledigt', value: String(data.daysDone) },
    { label: 'Längste Serie', value: String(data.longestStreak) },
    { label: 'Tage KI-belegt', value: String(data.verifiedDays) },
  ];
  const colX = [64, 330, 596, 840];
  ctx.textAlign = 'left';
  ctx.textBaseline = 'alphabetic';
  stats.forEach((stat, i) => {
    ctx.fillStyle = TEXT;
    ctx.font = `600 54px ${FONT}`;
    ctx.fillText(stat.value, colX[i], 410);
    ctx.fillStyle = MUTED;
    ctx.font = `500 21px ${FONT}`;
    ctx.fillText(stat.label, colX[i], 448);
  });

  // Divider
  ctx.strokeStyle = HAIRLINE;
  ctx.lineWidth = 2;
  ctx.beginPath();
  ctx.moveTo(64, 492);
  ctx.lineTo(CARD_W - 64, 492);
  ctx.stroke();

  // Seal pill
  const verified = data.verifiedDays > 0;
  const seal = sealText(data);
  ctx.font = `600 22px ${FONT}`;
  const sealW = ctx.measureText(seal).width + 60;
  roundRect(ctx, 64, 574, sealW, 48, 24);
  if (verified) {
    ctx.fillStyle = ACCENT;
    ctx.fill();
    ctx.fillStyle = '#0A0C0A';
  } else {
    ctx.fillStyle = 'rgba(255,255,255,0.04)';
    ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,0.20)';
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.fillStyle = MUTED;
  }
  ctx.textAlign = 'left';
  ctx.textBaseline = 'middle';
  ctx.fillText(seal, 64 + 30, 599);

  // Issued date
  ctx.textAlign = 'right';
  ctx.fillStyle = MUTED;
  ctx.font = `500 21px ${FONT}`;
  ctx.fillText(`Stand ${cardDateLabel(data.issuedAt)}`, CARD_W - 64, 599);

  // Inner border
  roundRect(ctx, 2.5, 2.5, CARD_W - 5, CARD_H - 5, 50);
  ctx.strokeStyle = 'rgba(255,255,255,0.14)';
  ctx.lineWidth = 3;
  ctx.stroke();

  ctx.restore();

  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, 'image/png'));
  if (!blob) throw new Error('Das Bild konnte nicht erstellt werden.');
  return blob;
}
