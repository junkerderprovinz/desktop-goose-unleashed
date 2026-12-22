// Keeps an eye on the time: reads the calendars now and then and passes on what is due.
import { agent } from './agent.js';
import { due } from './reminders.js';
import { onChange, settings } from './store.js';

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;
const LOOK = 15_000;
const REFRESH = 10 * MINUTE;
// So long away from the pointer counts as having been up.
const REST = 5 * MINUTE;
const KEY = 'goose-told';

export const today = () => {
  const from = new Date().setHours(0, 0, 0, 0);
  return [from, new Date(from).setDate(new Date(from).getDate() + 1)];
};

// tell(item, events) says whether it got through. If not, the item stays due.
export function clock({ pointer, tell }) {
  const since = Date.now();
  const seat = { x: pointer.x, y: pointer.y, moved: since, since };
  let told = JSON.parse(localStorage.getItem(KEY)) ?? {};
  let events = [];

  async function refresh() {
    if (!settings.calendars.length) return void (events = []);
    const [from] = today();
    // A calendar out of reach for a moment must not make her forget the day.
    const read = await agent.agenda(settings.calendars, from, from + 2 * DAY).catch(() => null);
    if (read && !read.troubles.length) events = read.events;
    else if (read) events = [...new Map([...events, ...read.events].map((e) => [e.id, e])).values()];
  }

  function sit(now) {
    if (pointer.x === seat.x && pointer.y === seat.y) return;
    if (now - seat.moved > REST) seat.since = now;
    Object.assign(seat, { x: pointer.x, y: pointer.y, moved: now });
  }

  function look() {
    const now = Date.now();
    sit(now);
    const [item] = due({ now, since, sitting: seat.since, settings, events, told });
    if (!item || !tell(item, events)) return;
    told = Object.fromEntries(Object.entries({ ...told, [item.key]: now }).filter(([, at]) => now - at < 2 * DAY));
    localStorage.setItem(KEY, JSON.stringify(told));
  }

  let known = '';
  const follow = () => {
    const wanted = JSON.stringify(settings.calendars);
    if (wanted === known) return;
    known = wanted;
    refresh();
  };
  onChange(follow);
  follow();
  setInterval(refresh, REFRESH);
  setInterval(look, LOOK);
}
