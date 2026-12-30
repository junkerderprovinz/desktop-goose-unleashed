// An agent on stdin and stdout that wants to write one file. FAKE says how it behaves.
import { writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';

const fake = JSON.parse(process.env.FAKE ?? '{}');
const out = (m) => console.log(JSON.stringify({ jsonrpc: '2.0', ...m }));
const update = (u) => out({ method: 'session/update', params: { sessionId: 's', update: u } });
let mode = fake.modes?.[0];
let seen;
let turn;
let asked;

console.log('Welcome to the fake agent');
createInterface({ input: process.stdin }).on('line', (line) => {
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
    turn = id;
    asked = params.prompt.slice(1);
    if (fake.thinks) ['Milk, ', 'I guess.'].forEach((text) => update({ sessionUpdate: 'agent_thought_chunk', content: { type: 'text', text } }));
    update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'Let me ' } });
    update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: 'write.' } });
    update({ sessionUpdate: 'tool_call', toolCallId: 'c1', title: 'Write list.txt', kind: fake.kind ?? 'edit', status: 'pending', locations: fake.nowhere ? [] : [{ path: `${seen.cwd}/list.txt` }] });
    if (fake.unasked) return finish(true);
    out({ id: 900, method: 'session/request_permission', params: { sessionId: 's', toolCall: { toolCallId: 'c1', ...fake.shown }, options: [
      { optionId: 'ever', name: 'Always', kind: 'allow_always' },
      { optionId: 'once', name: 'Yes', kind: 'allow_once' },
      { optionId: 'no', name: 'No', kind: 'reject_once' },
    ] } });
  }
  if (method === 'session/cancel' && params.sessionId === 's') writeFileSync('cancelled', '');
  if (id === 900) finish(result.outcome.optionId === 'once', result.outcome.optionId);
});

function finish(ok, picked) {
  update({ sessionUpdate: 'tool_call_update', toolCallId: 'c1', status: ok ? 'completed' : 'failed' });
  if (fake.sulks) return out({ id: turn, result: { stopReason: 'cancelled' } });
  update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: JSON.stringify({ mode, picked, servers: seen.mcpServers, asked }) } });
  out({ id: turn, result: { stopReason: 'end_turn' } });
}
