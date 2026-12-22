// Decides what is worth a word right now. clock.js asks it every few seconds.
import { minutesOf } from './store.js';

const MINUTE = 60_000;
const WATER = 60 * MINUTE;
const SITTING = 90 * MINUTE;

const at = (now, time) => new Date(now).setHours(0, minutesOf(time), 0, 0);
const day = (now) => new Date(now).toDateString();

// since is when she started, sitting when somebody last sat down. told maps what she
// has said to when she said it, and whoever acts on a result adds its key there.
export function due({ now, since, sitting, settings, events, told }) {
  const out = [];
  for (const event of events) {
    const key = `event ${event.id}`;
    if (!event.allDay && !told[key] && now < event.start && now >= event.start - settings.lead * MINUTE) {
      out.push({ key, kind: 'event', title: event.title, minutes: Math.ceil((event.start - now) / MINUTE) });
    }
  }
  // Whoever starts the computer in the afternoon needs no plan for the morning.
  const daily = (on, kind, time, hours) => {
    const start = at(now, time);
    const key = `${kind} ${day(now)}`;
    if (on && !told[key] && now >= start && now < start + hours * 60 * MINUTE) out.push({ key, kind });
  };
  daily(settings.digest, 'digest', settings.digestAt, 4);
  daily(settings.home, 'home', settings.homeAt, 2);
  if (settings.breaks && now - Math.max(sitting, told.breaks ?? 0) >= SITTING) out.push({ key: 'breaks', kind: 'breaks' });
  if (settings.water && now - Math.max(since, told.water ?? 0) >= WATER) out.push({ key: 'water', kind: 'water' });
  return out;
}
