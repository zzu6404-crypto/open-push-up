import { Capacitor, registerPlugin } from '@capacitor/core';
import { LocalNotifications, type LocalNotificationSchema } from '@capacitor/local-notifications';
import {
  addDays,
  dayNumberFor,
  exerciseFor,
  parseDateStr,
  type Challenge,
  type Ledger,
} from '../shared/logic';

export interface WidgetData {
  startDate: string;
  exerciseName: string;
  proofMode: boolean;
  today: string;
  dayNumber: number;
  target: number;
  done: number;
  completed: boolean;
  ended: boolean;
  streak: number;
  jokerFree: boolean;
}

interface OpenPushUpWidgetPlugin {
  update(options: WidgetData): Promise<void>;
}

const Widget = registerPlugin<OpenPushUpWidgetPlugin>('OpenPushUpWidget');

export async function syncWidget(data: WidgetData | null): Promise<void> {
  if (!Capacitor.isNativePlatform() || !data) return;
  try {
    await Widget.update(data);
  } catch (err) {
    console.warn('[widget]', err);
  }
}

const REMINDER_BASE = 4200;
const REMINDER_SPAN = 10;
let permissionAsked = false;

/** Schedules the next 10 daily reminders (local notifications, no server needed). */
export async function syncReminders(challenge: Challenge | null, ledger: Ledger | null, today: string): Promise<void> {
  if (!Capacitor.isNativePlatform() || !challenge || !ledger) return;
  try {
    const pending = await LocalNotifications.getPending();
    const mine = pending.notifications
      .filter((n) => n.id >= REMINDER_BASE && n.id < REMINDER_BASE + 1000)
      .map((n) => ({ id: n.id }));
    if (mine.length) await LocalNotifications.cancel({ notifications: mine });

    if (!challenge.reminderEnabled || ledger.ended) return;

    let display = (await LocalNotifications.checkPermissions()).display;
    if (display !== 'granted') {
      if (permissionAsked) return;
      permissionAsked = true;
      display = (await LocalNotifications.requestPermissions()).display;
      if (display !== 'granted') return;
    }

    const [hh, mm] = challenge.reminderTime.split(':').map((v) => Number(v) || 0);
    const exerciseName = exerciseFor(challenge).name;
    const notifications: LocalNotificationSchema[] = [];

    for (let i = 0; i < REMINDER_SPAN; i++) {
      const date = addDays(today, i);
      const n = dayNumberFor(challenge.startDate, date);
      if (n == null) continue;
      if (i === 0 && ledger.today && ledger.today.status !== 'pending') continue;
      const at = parseDateStr(date);
      at.setHours(hh, mm, 0, 0);
      if (at.getTime() <= Date.now()) continue;
      const debt = i === 0 ? ledger.today?.debtIn ?? 0 : 0;
      notifications.push({
        id: REMINDER_BASE + n,
        title: `Tag ${n}: ${n} ${exerciseName}`,
        body: debt > 0 ? `Heute warten ${ledger.today?.target} ${exerciseName} auf dich (inkl. Nachholen).` : `Heute warten ${n} ${exerciseName} auf dich.`,
        schedule: { at, allowWhileIdle: true },
        extra: { dayNumber: n },
      });
    }

    if (notifications.length) await LocalNotifications.schedule({ notifications });
  } catch (err) {
    console.warn('[reminders]', err);
  }
}
