// Reads calendars, from a CalDAV server or from a link to an .ics file.
import { Problem } from './brain/problem.js';
import ICAL from './vendor/ical.js';

const SERVERS = {
  icloud: 'https://caldav.icloud.com/',
  fastmail: 'https://caldav.fastmail.com/',
  gmx: 'https://caldav.gmx.net/',
  infomaniak: 'https://sync.infomaniak.com/',
  yahoo: 'https://caldav.calendar.yahoo.com/',
  zoho: 'https://calendar.zoho.com/caldav/',
};

// Where a server keeps its calendars when it does not answer at the well-known address.
const PATHS = {
  baikal: '/dav.php/',
  nextcloud: '/remote.php/dav/',
  owncloud: '/remote.php/dav/',
  sogo: '/SOGo/dav/',
  synology: '/caldav.php/',
};

const REDIRECTS = 5;
// A daily event from ten years ago takes 3650 steps to reach today.
const OCCURRENCES = 20_000;

// The password goes to the server it was typed in for and to hosts below it. iCloud keeps
// each account on a sibling of the address everybody starts at.
function trusted(home, to) {
  const [a, b] = [new URL(home), new URL(to)];
  if (a.origin === b.origin) return true;
  const apple = (url) => url.hostname.endsWith('.icloud.com');
  return b.protocol === 'https:' && (b.hostname === a.hostname || b.hostname.endsWith(`.${a.hostname}`) || (apple(a) && apple(b)));
}

function basic({ user, password }) {
  const bytes = new TextEncoder().encode(`${user}:${password}`);
  return `Basic ${btoa(String.fromCharCode(...bytes))}`;
}

async function ask(host, url, { method = 'GET', headers = {}, body, account } = {}) {
  let at = url;
  for (let i = 0; i <= REDIRECTS; i++) {
    const auth = account && trusted(account.home, at) ? { authorization: basic(account) } : {};
    const res = await host.request({ url: at, method, headers: { ...headers, ...auth }, body }).catch(() => {
      throw new Problem('noAnswer', { address: new URL(at).host });
    });
    if (res.status === 401 || res.status === 403) throw new Problem('badLogin');
    if (res.status < 300 || res.status >= 400) return { ...res, url: at };
    at = new URL(res.headers.location, at).href;
  }
  throw new Problem('noCalendar');
}

// The answers use whatever prefixes the server likes, so only the names count.
const plain = (text) =>
  text.replace(/<!\[CDATA\[([\s\S]*?)\]\]>|&(#x?[\da-f]+|\w+);/gi, (_, cdata, entity) => {
    if (cdata !== undefined) return cdata;
    if (entity[0] === '#') return String.fromCodePoint(entity[1] === 'x' ? parseInt(entity.slice(2), 16) : Number(entity.slice(1)));
    return { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" }[entity] ?? '';
  });
const all = (xml, name) => [...xml.matchAll(new RegExp(`<(?:[\\w-]+:)?${name}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[\\w-]+:)?${name}>`, 'g'))].map((m) => m[1]);
const has = (xml, name) => new RegExp(`<(?:[\\w-]+:)?${name}[\\s/>]`).test(xml);

const XML = { 'content-type': 'application/xml; charset=utf-8' };
const wanted = (...props) =>
  `<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop>${props.map((p) => `<${p}/>`).join('')}</d:prop></d:propfind>`;

async function look(host, url, account, depth, ...props) {
  const res = await ask(host, url, { method: 'PROPFIND', headers: { ...XML, depth: String(depth) }, body: wanted(...props), account });
  if (res.status !== 207) return [];
  return all(res.text, 'response').map((xml) => ({ xml, url: new URL(plain(all(xml, 'href')[0]).trim(), res.url).href, at: res.url }));
}

async function pointer(host, url, account, prop) {
  const [found] = await look(host, url, account, 0, prop);
  const href = found && all(all(found.xml, prop.split(':')[1])[0] ?? '', 'href')[0];
  return href && new URL(plain(href).trim(), found.at).href;
}

const isCalendar = ({ xml }) => has(all(xml, 'resourcetype')[0] ?? '', 'calendar') && (!has(xml, 'comp') || /name=["']VEVENT["']/.test(xml));
const KIND = ['d:resourcetype', 'c:supported-calendar-component-set'];

async function calendarsOn(host, start, client, account) {
  const own = await look(host, start, account, 0, ...KIND);
  if (own.some(isCalendar)) return [start];
  const doors = [start, new URL('/.well-known/caldav', start).href, PATHS[client] && new URL(PATHS[client], start).href];
  for (const door of doors.filter(Boolean)) {
    const principal = await pointer(host, door, account, 'd:current-user-principal');
    const home = principal && (await pointer(host, principal, account, 'c:calendar-home-set'));
    if (home) return (await look(host, home, account, 1, ...KIND)).filter(isCalendar).map((c) => c.url);
  }
  return [];
}

const stamp = (ms) => new Date(ms).toISOString().replace(/[-:]|\.\d+/g, '');

async function overDav(calendar, password, from, to, host) {
  const start = SERVERS[calendar.client] ?? calendar.address;
  const account = { user: calendar.user, password, home: start };
  const urls = await calendarsOn(host, start, calendar.client, account);
  if (!urls.length) throw new Problem('noCalendar');
  const query =
    '<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-data/></d:prop>' +
    `<c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="${stamp(from)}" end="${stamp(to)}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>`;
  const found = await Promise.all(urls.map((url) => ask(host, url, { method: 'REPORT', headers: { ...XML, depth: '1' }, body: query, account })));
  return found.flatMap((res) => all(res.text, 'calendar-data').map(plain));
}

async function overLink(link, host) {
  const { status, text } = await ask(host, link.trim().replace(/^webcals?:/i, 'https:'));
  if (status !== 200 || !text.includes('BEGIN:VCALENDAR')) throw new Problem('noCalendar');
  return [text];
}

// Unfolds an iCalendar file into the single events between from and to.
export function eventsIn(ics, from, to) {
  const file = new ICAL.Component(ICAL.parse(ics));
  const out = [];
  const add = (item, start, end) => {
    const [a, b] = [start.toJSDate().getTime(), end.toJSDate().getTime()];
    if (a >= to || Math.max(b, a + 1) <= from || item.component.getFirstPropertyValue('status') === 'CANCELLED') return;
    out.push({ id: `${item.uid}/${a}`, title: item.summary ?? '', start: a, end: b, allDay: start.isDate });
  };
  for (const part of file.getAllSubcomponents('vevent')) {
    const event = new ICAL.Event(part);
    if (event.isRecurrenceException() || !event.startDate) continue;
    if (!event.isRecurring()) {
      add(event, event.startDate, event.endDate);
      continue;
    }
    const steps = event.iterator();
    for (let i = 0, next; i < OCCURRENCES && (next = steps.next()) && next.toJSDate().getTime() < to; i++) {
      const { item, startDate, endDate } = event.getOccurrenceDetails(next);
      add(item, startDate, endDate);
    }
  }
  return out;
}

async function read(calendar, from, to, host) {
  const secret = await host.secret(calendar.id);
  if (!secret) throw new Problem('badLogin');
  const files = calendar.user ? await overDav(calendar, secret, from, to, host) : await overLink(secret, host);
  return files.flatMap((ics) => eventsIn(ics, from, to));
}

// Everything between from and to, and the calendars that could not be read with the reason.
export async function agenda(calendars, from, to, host) {
  const troubles = [];
  const found = await Promise.all(
    calendars.map((calendar) =>
      read(calendar, from, to, host).catch((e) => {
        troubles.push({ id: calendar.id, problem: e.id ?? 'said', params: e.params ?? { text: e.message } });
        return [];
      }),
    ),
  );
  const single = new Map(found.flat().map((e) => [e.id, e]));
  return { events: [...single.values()].sort((a, b) => a.start - b.start), troubles };
}
