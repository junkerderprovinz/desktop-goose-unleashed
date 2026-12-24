import { CLOUDS } from './catalog.js';
import { connect } from './mcp.js';
import { resolve, stays } from './paths.js';
import { Problem } from './problem.js';

const ROUNDS = 50;
// What one tool may add to the conversation before it is cut.
const LONGEST = 40_000;

const text = (description) => ({ type: 'string', description });
const tool = (name, description, properties, required = Object.keys(properties)) => ({
  type: 'function',
  function: { name, description, parameters: { type: 'object', properties, required } },
});

const HANDS = [
  tool('list_files', 'List the files in a folder.', { path: text('The folder, relative to the work folder or absolute.') }),
  tool('read_file', 'Read a text file.', { path: text('The file, relative to the work folder or absolute.') }),
  tool('write_file', 'Write a text file and replace what it held.', { path: text('The file, relative to the work folder or absolute.'), content: text('Everything the file shall hold.') }),
  tool('run_command', 'Run a command in the shell of this system, in the work folder, and return what it prints.', { command: text('The command.') }),
];

// How the page names these, in the terms it uses for the agents.
const SHOWN = {
  list_files: ({ path }) => ({ tool: 'Glob', input: { path } }),
  read_file: ({ path }) => ({ tool: 'Read', input: { path } }),
  write_file: ({ path, content }) => ({ tool: 'Write', input: { path, content } }),
  run_command: ({ command }) => ({ tool: 'Bash', input: { command } }),
};

const base = (brain) => (CLOUDS[brain.client]?.address ?? brain.address).replace(/\/+$/, '');

async function ask(brain, host, path, body) {
  const headers = { 'content-type': 'application/json' };
  if (brain.key) Object.assign(headers, { authorization: `Bearer ${brain.key}` }, CLOUDS[brain.client]?.headers?.(brain.key));
  let res;
  try {
    res = await host.request({ url: `${base(brain)}${path}`, method: body ? 'POST' : 'GET', headers, body: body && JSON.stringify(body) });
  } catch {
    throw new Problem('noAnswer', { address: base(brain) });
  }
  if (res.status >= 300 && res.status < 400) throw new Problem('noAnswer', { address: base(brain) });
  if (res.status === 401 || res.status === 403) throw new Problem('badKey');
  if (res.status >= 400) {
    let said = res.text;
    try {
      const { error, message } = [JSON.parse(res.text)].flat()[0];
      said = error?.message ?? message ?? error ?? said;
    } catch {
      // Not every server puts its errors into JSON.
    }
    throw new Problem('said', { text: String(said).slice(0, 500), status: res.status });
  }
  return JSON.parse(res.text);
}

// These sit in the same lists but hold no conversation.
const MUTE = /embed|rerank|whisper|tts|transcri|speech|moderation|dall-e|image|imagen|veo|sora/i;

export async function models(brain, host) {
  const { data = [] } = await ask(brain, host, '/models');
  return data.map((m) => m.id.replace(/^models\//, '')).filter((id) => !MUTE.test(id));
}

function run(command, place, host, onStop) {
  return new Promise((done, reject) => {
    const out = [];
    const line = (l) => out.push(l);
    const exit = (code) => done({ failed: code !== 0, text: `${out.join('\n')}\n[exit code ${code}]` });
    host.spawn({ line: command, shell: true, dir: place.dir }, { line, err: line, exit }).then((child) => {
      onStop(() => child.stop());
      child.close();
    }, reject);
  });
}

export const chat = {
  async work({ brain, ask: leash, tools, prompt, place, host, ui, onStop }) {
    const model = brain.model || (await models(brain, host))[0];
    const boxes = new Map();
    const offered = [...HANDS];
    for (const box of tools) {
      const open = await connect(box, host, place.dir).catch(() => {
        throw new Problem('toolGone', { name: box.name });
      });
      onStop(open.close);
      for (const { name, description, inputSchema } of open.tools) {
        const id = `${box.name}__${name}`.replace(/[^\w-]/g, '_').slice(0, 64);
        boxes.set(id, { title: `${box.name}: ${name}`, call: (input) => open.call(name, input) });
        offered.push({ type: 'function', function: { name: id, description, parameters: inputSchema } });
      }
    }

    const messages = [{ role: 'system', content: place.about }, { role: 'user', content: prompt }];
    let hands = offered;
    const think = async () => {
      try {
        return await ask(brain, host, '/chat/completions', { model, messages, ...(hands.length ? { tools: hands } : {}) });
      } catch (e) {
        // A small local model may not know tools at all, and can still answer.
        if (hands.length && messages.length === 2 && e.params?.status < 500 && /tool|function/i.test(e.params.text)) {
          hands = [];
          return think();
        }
        throw e;
      }
    };

    const use = async (name, input) => {
      const box = boxes.get(name);
      if (box) return box.call(input);
      const path = input.path && resolve(place.dir, input.path);
      if (name === 'list_files') return { text: (await host.list(path)).join('\n') };
      if (name === 'read_file') return { text: await host.read(path) };
      if (name === 'write_file') return { text: (await host.write(path, input.content)) ?? 'Written.' };
      if (name === 'run_command') return run(input.command, place, host, onStop);
      return { failed: true, text: `There is no tool called ${name}.` };
    };

    for (let round = 0; round < ROUNDS; round++) {
      const { choices } = await think();
      const message = choices[0].message;
      const calls = message.tool_calls ?? [];
      const said = (message.content ?? '').trim();
      if (!calls.length) return said;
      if (said) ui.say(said);
      messages.push(message);

      for (const [i, { id, function: fn }] of calls.entries()) {
        const step = id || `${round}-${i}`;
        let result;
        try {
          const input = JSON.parse(fn.arguments || '{}');
          const shown = SHOWN[fn.name]?.(input) ?? { title: boxes.get(fn.name)?.title ?? fn.name, detail: JSON.stringify(input, null, 1) };
          ui.step(step, shown);
          const looking = (fn.name === 'list_files' || fn.name === 'read_file') && (await stays(host, place.dir, input.path));
          const ok = (looking && leash === 'changes') || (await ui.confirm(step, shown));
          result = ok ? await use(fn.name, input) : { failed: true, text: 'The user declined this action. Do not try it another way.' };
        } catch (e) {
          result = { failed: true, text: String(e.message ?? e) };
        }
        ui.stepDone(step, { failed: Boolean(result.failed) });
        messages.push({ role: 'tool', tool_call_id: id, content: result.text.slice(0, LONGEST) });
      }
    }
    throw new Problem('tooLong');
  },

  async greet({ brain, host }) {
    return brain.model || (await models(brain, host))[0] || '';
  },
};
