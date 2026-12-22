import assert from 'node:assert/strict';
import { test } from 'node:test';

// The store reads the page's memory while it loads.
globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.BroadcastChannel = class {};
const { due } = await import('../src/reminders.js');

const MINUTE = 60_000;
const time = (h, m = 0) => new Date(2027, 0, 4, h, m).getTime();
const settings = { lead: 10, digest: false, digestAt: '08:00', home: false, homeAt: '17:30', water: false, breaks: false };
const ask = (now, more = {}) => due({ now, since: now, sitting: now, events: [], told: {}, ...more, settings: { ...settings, ...more.settings } });
const kinds = (list) => list.map((d) => d.kind);

test('an appointment comes up once, from its lead time until it starts', () => {
  const events = [{ id: 'a', title: 'Dentist', start: time(9) }];
  assert.deepEqual(ask(time(8, 49), { events }), []);
  assert.deepEqual(ask(time(8, 53), { events }), [{ key: 'event a', kind: 'event', title: 'Dentist', minutes: 7 }]);
  assert.deepEqual(ask(time(8, 53), { events, told: { 'event a': 1 } }), []);
  assert.deepEqual(ask(time(9), { events }), []);
});

test('whole days get no shout', () => {
  assert.deepEqual(ask(time(23, 55), { events: [{ id: 'b', title: 'Holiday', start: time(24), allDay: true }] }), []);
});

test('the plan of the day comes in the morning only', () => {
  const on = { settings: { digest: true } };
  assert.deepEqual(kinds(ask(time(7, 59), on)), []);
  assert.deepEqual(kinds(ask(time(9), on)), ['digest']);
  assert.deepEqual(kinds(ask(time(15), on)), []);
});

test('water comes every hour, a break after ninety minutes on the chair', () => {
  const now = time(12);
  const on = { settings: { water: true, breaks: true } };
  assert.deepEqual(kinds(ask(now, { ...on, since: now - 59 * MINUTE, sitting: now - 89 * MINUTE })), []);
  assert.deepEqual(kinds(ask(now, { ...on, since: now - 60 * MINUTE, sitting: now - 90 * MINUTE })), ['breaks', 'water']);
  assert.deepEqual(kinds(ask(now, { ...on, since: 0, sitting: 0, told: { water: now - MINUTE, breaks: now - MINUTE } })), []);
});
