// The way to the brain behind /agent on the server.

import { session } from './storage.js';

// The close code of the server for a wrong password.
const LOCKED = 4401;

export class Locked extends Error {}

// A failure the page can put into words: id names the sentence, params fill it in.
export class Problem extends Error {
  constructor(id, params = {}) {
    super(id);
    this.id = id;
    this.params = params;
  }
}

// Every wish opens a socket of its own, with the password first.
function socket() {
  const own = new WebSocket(new URL('agent', location.href.replace(/^http/, 'ws')));
  return new Promise((resolve, reject) => {
    own.onopen = () => own.send(session.getItem('goose-password') ?? '');
    own.onclose = (e) => reject(e.code === LOCKED ? new Locked() : new Problem('noServer'));
    own.onmessage = () => resolve(own);
  });
}

export function outcome({ result, problem, params }) {
  if (problem) throw new Problem(problem, params);
  return result;
}

export async function wish(what) {
  const own = await socket();
  return new Promise((resolve, reject) => {
    own.onclose = () => reject(new Problem('noServer'));
    own.onmessage = ({ data }) => resolve(JSON.parse(data));
    own.send(JSON.stringify(what));
  }).then(outcome);
}

/** Hands a task over. `hear` gets the news as the server words them, with done or locked as the last. */
export function work(task, hear) {
  let own = null;
  let over = false;
  const tell = (event, ...args) => {
    if (over) return;
    over = event === 'done' || event === 'locked';
    hear({ event, args });
  };

  async function start() {
    try {
      own = await socket();
    } catch (e) {
      return e instanceof Locked ? tell('locked') : tell('done', { problem: e.id });
    }
    if (over) return own.close();
    own.onclose = () => tell('done', { problem: 'ended' });
    own.onmessage = ({ data }) => {
      const { event, args } = JSON.parse(data);
      tell(event, ...args);
    };
    own.send(JSON.stringify({ wish: 'work', ...task }));
  }
  start();

  return {
    answer: (id, ok, instead) => own.send(JSON.stringify({ id, ok, instead })),
    stop() {
      over = true;
      own?.close();
    },
  };
}
