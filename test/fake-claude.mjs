// Claude Code without a model behind it: it wants to write a file and closes with what it was told.
import { readFileSync, writeFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { paint } from './brush.mjs';

const send = (message) => console.log(JSON.stringify(message));
const piece = (delta, parent = null) => send({ type: 'stream_event', event: { type: 'content_block_delta', index: 0, delta }, parent_tool_use_id: parent });
const flag = (name) => process.argv[process.argv.indexOf(name) + 1];
const told = { asks: false, about: '', tools: null, secrets: [], refusals: [] };
let open = 1;

createInterface({ input: process.stdin }).on('line', async (line) => {
  const { type, request, response, message } = JSON.parse(line);
  if (request?.subtype === 'interrupt') return writeFileSync('cancelled', '');
  if (type === 'control_request') {
    told.asks = request.hooks?.PreToolUse[0].hookCallbackIds.length === 1;
    send({ type: 'control_response', response: { subtype: 'success', request_id: 'init' } });
  }
  if (type === 'user') {
    if (process.argv.includes('--quits')) return process.stdin.destroy();
    if (process.argv.includes('--waits')) await new Promise((resolve) => setTimeout(resolve, 1000));
    told.prompt = message.content;
    if (process.argv.includes('--append-system-prompt-file')) told.about = readFileSync(flag('--append-system-prompt-file'), 'utf8');
    if (process.argv.includes('--mcp-config')) told.tools = JSON.parse(readFileSync(flag('--mcp-config'), 'utf8')).mcpServers;
    told.secrets = Object.entries(process.env).filter(([name]) => name.startsWith('GOOSE_TOOL_'));
    const paints = process.argv.includes('--paints');
    const input = paints ? { prompt: 'Goose' } : { file_path: 'list.txt', content: 'milk' };
    const name = paints ? 'mcp__goose__make_picture' : 'Write';
    if (process.argv.includes('--include-partial-messages')) {
      piece({ type: 'thinking_delta', thinking: 'Milk?' });
      piece({ type: 'text_delta', text: 'Somewhere else.' }, 't0');
      ['Let me ', 'write.'].forEach((text) => piece({ type: 'text_delta', text }));
    }
    send({ type: 'assistant', message: { content: [{ type: 'text', text: 'Let me write.' }, { type: 'tool_use', id: 't1', name, input }] } });
    send({ type: 'control_request', request_id: 'hook', request: { subtype: 'hook_callback' } });
    send({ type: 'control_request', request_id: 'r1', request: { subtype: 'can_use_tool', tool_name: name, tool_use_id: 't1', input } });
    if (process.argv.includes('--twice')) {
      open++;
      send({ type: 'control_request', request_id: 'r2', request: { subtype: 'can_use_tool', tool_name: 'Write', tool_use_id: 't2', input } });
    }
  }
  if (type === 'control_response' && response.request_id === 'hook') told.hook = response.response.hookSpecificOutput.permissionDecision;
  if (type === 'control_response' && ['r1', 'r2'].includes(response.request_id)) {
    const { behavior, updatedInput, message: refusal } = response.response;
    if (refusal) told.refusals.push(refusal);
    if (process.argv.includes('--paints') && behavior === 'allow') {
      const { env, ...server } = told.tools.goose;
      const known = (value) => value.replace(/\$\{(\w+)\}/g, (_, name) => process.env[name]);
      told.painted = await paint({ ...server, env: Object.fromEntries(Object.entries(env).map(([name, value]) => [name, known(value)])) });
    }
    send({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: response.request_id.replace('r', 't'), is_error: behavior !== 'allow' }] } });
    if (!--open) send({ type: 'result', is_error: false, result: JSON.stringify({ ...told, behavior, updatedInput }) });
  }
});
