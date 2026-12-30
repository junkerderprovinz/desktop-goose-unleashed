// An agent on stdin and stdout that wants to write one file. FAKE says how it behaves.
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { paint } from './brush.mjs';

const fake = JSON.parse(process.env.FAKE ?? '{}');
const out = (m) => console.log(JSON.stringify({ jsonrpc: '2.0', ...m }));
const update = (u) => out({ method: 'session/update', params: { sessionId: 's', update: u } });
let mode = fake.modes?.[0];
let seen;
let turn;
let asked;
let turns = 0;
let painted;
const outcomes = [];
const ask = (id, toolCallId) => out({ id, method: 'session/request_permission', params: { sessionId: 's', toolCall: { toolCallId, ...fake.shown }, options: [
  { optionId: 'ever', name: 'Always', kind: 'allow_always' },
  { optionId: 'once', name: 'Yes', kind: 'allow_once' },
  { optionId: 'no', name: 'No', kind: 'reject_once' },
] } });

console.log('Welcome to the fake agent');
createInterface({ input: process.stdin }).on('line', async (line) => {
  const { id, method, params, result } = JSON.parse(line);
  if (method === 'initialize') out({ id, result: { protocolVersion: 1, agentCapabilities: { mcpCapabilities: { http: true }, promptCapabilities: { image: Boolean(fake.sees) } }, agentInfo: { name: 'Fake', version: fake.version ?? '1.2.3' } } });
  if (method === 'session/new') {
    seen = params;
    if (fake.locked) return out({ id, error: { code: -32000, message: 'Authentication required' } });
    out({ id, result: { sessionId: 's', modes: fake.modes && { currentModeId: mode, availableModes: fake.modes.map((m) => ({ id: m, name: m })) } } });
  }
  if (method === 'session/set_mode') {
    mode = params.modeId;
    out({ id, result: {} });
  }
  if (method === 'session/prompt') {
    if (turn) return out({ id, error: { code: -32600, message: 'One turn at a time' } });
    turn = id;
    // Only the first prompt starts with the words about the place.
    asked = turns++ ? params.prompt : params.prompt.slice(1);
    if (fake.insists && turns > 1) return finish(true);
    if (fake.thinks) ['Milk, ', 'I guess.'].forEach((text) => update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text } }));
    update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Let me ' } });
    update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'write.' } });
    update({ sessionUpdate: 'tool_call', toolCallId: `c${turns}`, title: 'Write list.txt', kind: fake.kind ?? 'edit', status: 'pending', locations: fake.nowhere ? [] : [{ path: `${seen.cwd}/list.txt` }] });
    if (fake.paints) {
      update({ sessionUpdate: 'tool_call_update', toolCallId: `c${turns}`, title: fake.paints, kind: 'execute', rawInput: { prompt: 'Goose' } });
      const { env, ...server } = seen.mcpServers[0];
      painted = await paint({ ...server, env: Object.fromEntries(env.map(({ name, value }) => [name, value])) });
      return finish(true);
    }
    if (fake.unasked) return finish(true);
    ask(900, `c${turns}`);
    if (fake.insists) ask(901, 'x1');
  }
  if (method === 'session/cancel' && params.sessionId === 's') {
    writeFileSync('cancelled', '');
    if (fake.insists) ask(902, 'x2');
  }
  if (!fake.insists && id === 900) finish(result.outcome.optionId === 'once', result.outcome.optionId);
  // After a no it stays at its turn until that is cancelled, and reports that as an error.
  if (fake.insists && id >= 900 && outcomes.push([id, result.outcome.optionId ?? result.outcome.outcome]) === 3) {
    out({ id: turn, error: { code: -32603, message: 'Aborted' } });
    turn = null;
  }
});

function finish(ok, picked) {
  update({ sessionUpdate: 'tool_call_update', toolCallId: `c${turns}`, status: ok ? 'completed' : 'failed' });
  const id = turn;
  turn = null;
  if (fake.sulks) return out({ id, result: { stopReason: 'cancelled' } });
  update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: JSON.stringify({ mode, picked, servers: seen.mcpServers, asked, outcomes, painted }) } });
  out({ id, result: { stopReason: 'end_turn' } });
}
