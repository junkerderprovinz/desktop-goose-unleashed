import { createHash, timingSafeEqual } from 'node:crypto';
import { greet, knock, models, search, work } from '../src/brain/index.js';
import { agenda } from '../src/calendar.js';
import { host, keep } from './host.mjs';

const LOCKED = 4401;

const digest = (text) => createHash('sha256').update(text).digest();
const password = digest(process.env.GOOSE_PASSWORD ?? '');

// The first message on a socket is the password, the second says what is wanted.
export function admit(socket) {
  // A broken frame closes the socket, and an error nobody listens for would end the server.
  socket.on('error', () => {});
  socket.once('message', (given) => {
    if (!timingSafeEqual(digest(given), password)) return setTimeout(() => socket.close(LOCKED), 1000);
    socket.send('open');
    socket.once('message', (wish) => serve(socket, JSON.parse(wish)));
  });
}

// A key typed into the settings is tried before it is kept.
const trying = ({ key }) => (key ? { ...host, secret: async () => key } : host);
const withKey = async (brain) => ({ ...brain, key: brain.key || (await host.secret(brain.id)) });

const wishes = {
  greet: ({ brain, folder }) => greet(brain, folder, trying(brain)),
  knock: ({ tool, folder }) => knock(tool, folder, trying(tool)),
  models: async ({ brain }) => models(await withKey(brain), host),
  agenda: ({ calendars, from, to }) => agenda(calendars, from, to, host),
  search: ({ query }) => search(query, host),
  keep: ({ id, value }) => keep(id, value),
};

async function serve(socket, { wish, ...params }) {
  if (wish === 'work') return task(socket, params);
  try {
    socket.send(JSON.stringify({ result: (await wishes[wish](params)) ?? null }));
  } catch (e) {
    socket.send(JSON.stringify({ problem: e.id ?? 'said', params: e.params ?? { text: e.message } }));
  }
  socket.close(1000);
}

// The page hears every step as it happens, and answers the questions.
function task(socket, params) {
  const answers = new Map();
  const tell = (event, ...args) => socket.send(JSON.stringify({ event, args }));
  const running = work(params, host, {
    step: (id, action) => tell('step', id, action),
    stepDone: (id, how) => tell('stepDone', id, how),
    say: (text) => tell('say', text),
    confirm: (id, action) =>
      new Promise((resolve) => {
        answers.set(id, resolve);
        tell('confirm', id, action);
      }),
    done: (how) => {
      tell('done', how);
      socket.close(1000);
    },
  });
  socket.on('message', (text) => {
    const { id, ok } = JSON.parse(text);
    answers.get(id)?.(ok === true);
    answers.delete(id);
  });
  socket.on('close', () => running.stop());
}
