import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { after, test } from 'node:test';
import { agenda, eventsIn } from '../src/calendar.js';
import { host as machine } from '../web/host.mjs';

const at = (text) => Date.parse(text);
const file = (...events) => ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//test//EN', ...events.flatMap((e) => ['BEGIN:VEVENT', ...e, 'END:VEVENT']), 'END:VCALENDAR', ''].join('\r\n');
const dentist = ['UID:dentist', 'SUMMARY:Dentist & coffee', 'DTSTART:20270104T090000Z', 'DTEND:20270104T093000Z'];
const [monday, tuesday] = [at('2027-01-04T00:00Z'), at('2027-01-05T00:00Z')];

test('a repeating event shows on its day, with its exceptions', () => {
  const ics = file(
    ['UID:standup', 'SUMMARY:Stand-up', 'DTSTART:20200106T100000Z', 'DTEND:20200106T101500Z', 'RRULE:FREQ=WEEKLY', 'EXDATE:20270111T100000Z'],
    ['UID:standup', 'SUMMARY:Stand-up, late', 'RECURRENCE-ID:20270118T100000Z', 'DTSTART:20270118T140000Z', 'DTEND:20270118T141500Z'],
  );
  assert.deepEqual(eventsIn(ics, monday, tuesday).map((e) => [e.title, e.start]), [['Stand-up', at('2027-01-04T10:00Z')]]);
  assert.deepEqual(eventsIn(ics, at('2027-01-11T00:00Z'), at('2027-01-12T00:00Z')), []);
  assert.deepEqual(eventsIn(ics, at('2027-01-18T00:00Z'), at('2027-01-19T00:00Z')).map((e) => [e.title, e.start]), [['Stand-up, late', at('2027-01-18T14:00Z')]]);
});

test('time zones come from the file, and cancelled events stay out', () => {
  const zone = ['BEGIN:VTIMEZONE', 'TZID:Somewhere', 'BEGIN:STANDARD', 'DTSTART:19700101T000000', 'TZOFFSETFROM:+0500', 'TZOFFSETTO:+0500', 'END:STANDARD', 'END:VTIMEZONE'].join('\r\n');
  const ics = file(['UID:a', 'SUMMARY:Call', 'DTSTART;TZID=Somewhere:20270104T090000', 'DTEND;TZID=Somewhere:20270104T100000'], [...dentist, 'STATUS:CANCELLED']);
  const events = eventsIn(ics.replace('PRODID:-//test//EN', `PRODID:-//test//EN\r\n${zone}`), monday, tuesday);
  assert.deepEqual(events.map((e) => [e.title, e.start]), [['Call', at('2027-01-04T04:00Z')]]);
});

// A small CalDAV server: the well-known address points to the principal, that one to two collections.
const seen = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (d) => (body += d)).on('end', () => {
    seen.push(`${req.method} ${req.url}`);
    if (req.url === '/secret.ics') return res.end(file(dentist));
    if (req.url === '/page') return res.end('<html></html>');
    if (req.headers.authorization !== `Basic ${Buffer.from('jürgen:quack').toString('base64')}`) return res.writeHead(401).end();
    const reply = (...parts) => res.writeHead(207).end(`<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">${parts.join('')}</d:multistatus>`);
    const one = (href, prop) => `<d:response><d:href>${href}</d:href><d:propstat><d:prop>${prop}</d:prop></d:propstat></d:response>`;
    if (req.url === '/.well-known/caldav') return res.writeHead(301, { location: '/dav/' }).end();
    if (req.url === '/dav/') return reply(one('/dav/', '<d:current-user-principal><d:href>/dav/me/</d:href></d:current-user-principal>'));
    if (req.url === '/dav/me/') return reply(one('/dav/me/', '<cal:calendar-home-set><d:href>/dav/home/</d:href></cal:calendar-home-set>'));
    if (req.url === '/dav/home/') {
      const kind = (comp) => `<d:resourcetype><d:collection/><cal:calendar/></d:resourcetype><cal:supported-calendar-component-set><cal:comp name="${comp}"/></cal:supported-calendar-component-set>`;
      return reply(one('/dav/home/', '<d:resourcetype><d:collection/></d:resourcetype>'), one('/dav/home/work/', kind('VEVENT')), one('/dav/home/todo/', kind('VTODO')));
    }
    if (req.method === 'REPORT') return reply(one('/dav/home/work/1.ics', `<cal:calendar-data>${file(dentist).replace('&', '&amp;')}</cal:calendar-data>`));
    res.writeHead(404).end();
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
after(() => server.close());
const base = `http://127.0.0.1:${server.address().port}`;
const host = { ...machine, secret: async (id) => ({ dav: 'quack', wrong: 'honk', link: `${base}/secret.ics`, page: `${base}/page` })[id] };

test('a CalDAV server is found from its bare address, and lists of tasks are left alone', async () => {
  const { events, troubles } = await agenda([{ id: 'dav', client: 'caldav', address: `${base}/`, user: 'jürgen' }], monday, tuesday, host);
  assert.deepEqual(troubles, []);
  assert.deepEqual(events.map((e) => e.title), ['Dentist & coffee']);
  assert.deepEqual(seen.filter((s) => s.startsWith('REPORT')), ['REPORT /dav/home/work/']);
});

test('a calendar that fails does not take the others with it', async () => {
  const calendars = [{ id: 'wrong', client: 'caldav', address: `${base}/`, user: 'jürgen' }, { id: 'link', client: 'link' }, { id: 'page', client: 'link' }];
  const { events, troubles } = await agenda(calendars, monday, tuesday, host);
  assert.equal(events.length, 1);
  assert.deepEqual(troubles.map((t) => [t.id, t.problem]).sort(), [['page', 'noCalendar'], ['wrong', 'badLogin']]);
});

// The first server redirects to the second, which answers and points on to itself.
async function sawPassword(calendar, first, second) {
  const saw = { [first]: false, [second]: false };
  const request = async ({ url, headers }) => {
    const { origin } = new URL(url);
    saw[origin] ||= Boolean(headers.authorization);
    if (origin === first) return { status: 301, headers: { location: `${second}/` }, text: '' };
    const text = '<response><href>/me/</href><current-user-principal><href>/me/</href></current-user-principal></response>';
    return { status: 207, headers: {}, text };
  };
  await agenda([{ id: 'dav', user: 'me', ...calendar }], monday, tuesday, { ...host, request });
  return [saw[first], saw[second]];
}

test('a password follows a redirect only to the same server and hosts below it', async () => {
  assert.deepEqual(await sawPassword({ client: 'icloud' }, 'https://caldav.icloud.com', 'https://p34-caldav.icloud.com'), [true, true]);
  const home = 'https://example.co.uk';
  const own = { client: 'caldav', address: home };
  assert.deepEqual(await sawPassword(own, home, 'https://cloud.example.co.uk'), [true, true]);
  assert.deepEqual(await sawPassword(own, home, 'https://other.co.uk'), [true, false]);
  assert.deepEqual(await sawPassword(own, home, 'http://example.co.uk'), [true, false]);
});
