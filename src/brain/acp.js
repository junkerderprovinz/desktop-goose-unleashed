import { Problem } from './problem.js';
import { rpc } from './rpc.js';
import { stays } from './paths.js';

const SIGN_IN = -32000;
const HARMLESS = ['read', 'search', 'think'];
const CHANGES = ['edit', 'delete', 'move', 'execute'];

const older = (version, wanted) => {
  const [a, b] = [version, wanted].map((v) => String(v).split('.').map((n) => parseInt(n, 10) || 0));
  const i = b.findIndex((n, at) => n !== (a[at] ?? 0));
  return i >= 0 && (a[i] ?? 0) < b[i];
};

const choices = (option) => option.options?.flatMap((o) => o.options ?? o).map((o) => o.value) ?? [];

function servers(tools, abilities) {
  const pairs = (o) => Object.entries(o).map(([name, value]) => ({ name, value }));
  return tools.flatMap(({ name, command, args, env, address, key }) => {
    if (command) return [{ name, command, args, env: pairs(env) }];
    if (!abilities.mcpCapabilities?.http) return [];
    return [{ type: 'http', name, url: address, headers: pairs(key ? { Authorization: `Bearer ${key}` } : {}) }];
  });
}

const lines = (raw) =>
  Object.entries(raw)
    .map(([name, value]) => `${name}: ${typeof value === 'string' ? value : JSON.stringify(value)}`)
    .join('\n');

// Each agent has its own way of telling what it is about to do, and nobody can say yes to a bare "Bash".
function action(call) {
  const diff = call.content?.find((c) => c.type === 'diff');
  const said = call.content?.map((c) => c.content?.text).filter(Boolean).join('\n');
  const raw = call.rawInput ?? {};
  const command = Array.isArray(raw.command) ? raw.command.join(' ') : raw.command;
  const path = diff?.path ?? call.locations?.[0]?.path ?? raw.path ?? raw.file_path ?? raw.filePath;
  return { title: call.title, kind: call.kind, detail: command ?? diff?.newText ?? (said || lines(raw) || null), path };
}

async function open({ brain, profile, place, host, onStop }, handlers) {
  let agent;
  let hello;
  const talk = rpc((text) => agent.send(text), handlers);
  const exit = () => talk.fail(new Problem(hello ? 'ended' : 'notHere', { command: brain.command }));
  agent = await host.spawn({ line: brain.command, env: profile.env, dir: place.dir }, { line: talk.line, exit });
  onStop(() => agent.stop());
  hello = await talk.call('initialize', {
    protocolVersion: 1,
    clientCapabilities: {},
    clientInfo: { name: 'desktop-goose-unleashed', title: 'Desktop Goose Unleashed', version: '1' },
  });
  if (profile.atLeast && older(hello.agentInfo?.version ?? '0', profile.atLeast)) throw new Problem('tooOld', { version: profile.atLeast });
  return { talk, agent, hello };
}

// Some agents list their modes as such, others as one of their options.
async function enter(talk, session, mode) {
  const { sessionId, modes, configOptions = [] } = session;
  if (modes?.availableModes?.some((m) => m.id === mode)) {
    if (modes.currentModeId !== mode) await talk.call('session/set_mode', { sessionId, modeId: mode });
    return;
  }
  const option = configOptions.find((o) => (o.category === 'mode' || o.id === 'mode') && choices(o).includes(mode));
  if (!option) throw new Problem('noLeash');
  if (option.currentValue !== mode) await talk.call('session/set_config_option', { sessionId, configId: option.id, value: mode });
}

export const acp = {
  async work(job) {
    const { profile, ask, tools, prompt, place, host, ui } = job;
    const calls = new Map();
    const allowed = new Set();
    let said = '';
    let refused = false;
    let talk;

    const flush = () => {
      if (said.trim()) ui.say(said.trim());
      said = '';
    };

    const track = (update) => {
      const known = calls.get(update.toolCallId);
      const call = { ...known, ...Object.fromEntries(Object.entries(update).filter(([, v]) => v != null)) };
      calls.set(call.toolCallId, call);
      if (!known) {
        flush();
        ui.step(call.toolCallId, action(call));
      }
      if (known?.status !== call.status && (call.status === 'completed' || call.status === 'failed')) {
        const unasked = ask !== 'never' && CHANGES.includes(call.kind) && !allowed.has(call.toolCallId) && call.status === 'completed';
        ui.stepDone(call.toolCallId, { failed: call.status === 'failed', unasked });
      }
      return call;
    };

    const onNote = (method, params) => {
      if (method !== 'session/update') return;
      const { sessionUpdate: kind, ...update } = params.update;
      if (kind === 'agent_message_chunk' && update.content.type === 'text') said += update.content.text;
      if (kind === 'tool_call' || kind === 'tool_call_update') track(update);
      if (kind === 'current_mode_update' && profile.mode && update.currentModeId !== profile.mode) {
        talk.call('session/set_mode', { sessionId: params.sessionId, modeId: profile.mode }).catch(() => job.stop());
      }
    };

    const onCall = async (method, params) => {
      if (method !== 'session/request_permission') return undefined;
      const call = track(params.toolCall);
      const what = action(call);
      const paths = [what.path, ...(call.locations ?? []).map((l) => l.path)].filter(Boolean);
      const known = paths.length > 0 || call.kind === 'think';
      const inside = async () => (await Promise.all(paths.map((p) => stays(host, place.dir, p)))).every(Boolean);
      const harmless = ask === 'changes' && HARMLESS.includes(call.kind) && known && (await inside());
      const ok = harmless || (await ui.confirm(call.toolCallId, what));
      if (ok) allowed.add(call.toolCallId);
      refused = !ok;
      const pick = (...kinds) => kinds.map((k) => params.options.find((o) => o.kind === k)).find(Boolean);
      // With "always" the agent would stop asking, so that answer is only the last resort for a yes.
      const option = ok ? pick('allow_once', 'allow_always') : pick('reject_once', 'reject_always');
      return { outcome: option ? { outcome: 'selected', optionId: option.optionId } : { outcome: 'cancelled' } };
    };

    const opened = await open(job, { onCall, onNote });
    talk = opened.talk;
    try {
      const mcpServers = profile.tools === false ? [] : servers(tools, opened.hello.agentCapabilities ?? {});
      const session = await talk.call('session/new', { cwd: place.dir, mcpServers });
      if (profile.mode) await enter(talk, session, profile.mode);
      const { stopReason } = await talk.call('session/prompt', {
        sessionId: session.sessionId,
        prompt: [{ type: 'text', text: place.about }, { type: 'text', text: prompt }],
      });
      if (stopReason !== 'end_turn' && !refused && !said.trim()) throw new Problem('ended');
      return said.trim();
    } catch (e) {
      if (e.code === SIGN_IN) throw new Problem('signIn');
      throw e;
    } finally {
      opened.agent.stop();
    }
  },

  async greet(job) {
    const { hello } = await open(job, {});
    return [hello.agentInfo?.title ?? hello.agentInfo?.name, hello.agentInfo?.version].filter(Boolean).join(' ');
  },
};
