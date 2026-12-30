import assert from 'node:assert/strict';
import { once } from 'node:events';
import { test } from 'node:test';
import { WebSocketServer } from 'ws';

let secret;
globalThis.sessionStorage = { getItem: () => secret };
const { wish, work } = await import('../src/socket.js');

// Answers like the server does. `serve` gets the wish and the socket it came on.
async function server(t, serve) {
  const doors = new WebSocketServer({ port: 0, path: '/goose/agent' });
  t.after(() => doors.close());
  await once(doors, 'listening');
  globalThis.location = new URL(`http://localhost:${doors.address().port}/goose/?overlay`);
  doors.on('connection', (socket) =>
    socket.once('message', (password) => {
      if (String(password) !== 'honk') return socket.close(4401);
      socket.send('open');
      socket.once('message', (what) => serve(JSON.parse(what), socket));
    }),
  );
}

const know = (password) => (secret = password);

// Follows a task to its end, and does with the news what `on` says.
function follow(task, on = () => {}) {
  const heard = [];
  return new Promise((resolve) => {
    const job = work(task, (news) => {
      heard.push([news.event, ...news.args]);
      on(news, job);
      if (news.event === 'done' || news.event === 'locked') resolve(heard);
    });
  });
}

test('a task is told step by step, and its question gets an answer', async (t) => {
  know('honk');
  await server(t, (what, socket) => {
    const tell = (event, ...args) => socket.send(JSON.stringify({ event, args }));
    assert.deepEqual(what, { wish: 'work', prompt: 'Tidy up' });
    tell('confirm', '7', { tool: 'Bash' });
    socket.once('message', (answer) => {
      tell('done', { text: String(answer) });
      socket.close(1000);
    });
  });
  const heard = await follow({ prompt: 'Tidy up' }, ({ event, args }, job) => event === 'confirm' && job.answer(args[0], true));
  assert.deepEqual(heard, [['confirm', '7', { tool: 'Bash' }], ['done', { text: '{"id":"7","ok":true}' }]]);
});

test('a no can say what to do instead', async (t) => {
  know('honk');
  await server(t, (_, socket) => {
    socket.send('{"event":"confirm","args":["7",{}]}');
    socket.once('message', (answer) => {
      socket.send(JSON.stringify({ event: 'done', args: [JSON.parse(answer)] }));
      socket.close(1000);
    });
  });
  const heard = await follow({ prompt: 'Tidy up' }, ({ event, args }, job) => event === 'confirm' && job.answer(args[0], false, 'Dust off'));
  assert.deepEqual(heard.at(-1), ['done', { id: '7', ok: false, instead: 'Dust off' }]);
});

test('without the password the door stays locked', async (t) => {
  know(null);
  await server(t, () => assert.fail('it let somebody in'));
  assert.deepEqual(await follow({ prompt: 'Tidy up' }), [['locked']]);
});

test('a server that hangs up or is not there ends the task', async (t) => {
  know('honk');
  await server(t, (_, socket) => socket.close());
  assert.deepEqual(await follow({ prompt: 'Tidy up' }), [['done', { problem: 'ended' }]]);
  location.pathname = '/nobody/';
  assert.deepEqual(await follow({ prompt: 'Tidy up' }), [['done', { problem: 'noServer' }]]);
});

test('a stopped task says nothing more', async (t) => {
  know('honk');
  const gone = Promise.withResolvers();
  await server(t, (_, socket) => {
    socket.send('{"event":"say","args":["Hm"]}');
    socket.on('close', gone.resolve);
  });
  const heard = [];
  const job = work({ prompt: 'Tidy up' }, (news) => {
    heard.push(news.event);
    job.stop();
  });
  await gone.promise;
  assert.deepEqual(heard, ['say']);
});

test('a wish comes back with its result or with the reason why not', async (t) => {
  know('honk');
  await server(t, ({ wish: what }, socket) => {
    socket.send(JSON.stringify(what === 'agenda' ? { result: { events: [] } } : { problem: 'said', params: { text: 'no' } }));
    socket.close(1000);
  });
  assert.deepEqual(await wish({ wish: 'agenda' }), { events: [] });
  await assert.rejects(wish({ wish: 'greet' }), { id: 'said', params: { text: 'no' } });
});
