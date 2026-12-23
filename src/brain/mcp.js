import { Problem } from './problem.js';
import { rpc, RpcError } from './rpc.js';

const VERSION = '2025-06-18';

// The answer to a POST is either plain JSON or a stream of events that carries it.
function replyIn({ headers, text }, id) {
  const lines = headers['content-type']?.includes('text/event-stream')
    ? text.split(/\r?\n\r?\n/).map((event) => event.split(/\r?\n/).filter((l) => l.startsWith('data:')).map((l) => l.slice(5).trim()).join('\n'))
    : [text];
  return lines.filter(Boolean).map((l) => JSON.parse(l)).flat().find((m) => m.id === id);
}

function overHttp({ address, key }, host) {
  let session;
  let next = 1;
  const post = async (message) => {
    const headers = { 'content-type': 'application/json', accept: 'application/json, text/event-stream', 'mcp-protocol-version': VERSION };
    if (key) headers.authorization = `Bearer ${key}`;
    if (session) headers['mcp-session-id'] = session;
    const res = await host.request({ url: address, method: 'POST', headers, body: JSON.stringify({ jsonrpc: '2.0', ...message }) });
    if (res.status === 401 || res.status === 403) throw new Problem('badKey');
    if (res.status >= 400) throw new Error(`${address}: ${res.status}`);
    session ??= res.headers['mcp-session-id'];
    return res;
  };
  return {
    async call(method, params) {
      const id = next++;
      const reply = replyIn(await post({ id, method, params }), id);
      if (reply?.error) throw new RpcError(reply.error);
      return reply?.result ?? {};
    },
    note: (method) => post({ method }),
    close: () => {},
  };
}

async function overPipe({ command, args, env }, host, dir) {
  let server;
  const talk = rpc((text) => server.send(text));
  const line = [command, ...args].map((w) => (/\s/.test(w) ? `"${w}"` : w)).join(' ');
  server = await host.spawn({ line, dir, env }, { line: talk.line, exit: () => talk.fail(new Error(`${line} stopped`)) });
  return { call: talk.call, note: talk.note, close: () => server.stop() };
}

// Opens a tool server and returns what it offers, with a call() for each tool.
export async function connect(tool, host, dir) {
  const link = tool.command ? await overPipe(tool, host, dir) : overHttp(tool, host);
  try {
    await link.call('initialize', { protocolVersion: VERSION, capabilities: {}, clientInfo: { name: 'desktop-goose-unleashed', version: '1' } });
    await link.note('notifications/initialized');
    const tools = [];
    let cursor;
    do {
      const page = await link.call('tools/list', cursor ? { cursor } : {});
      tools.push(...page.tools);
      cursor = page.nextCursor;
    } while (cursor);
    const call = async (name, input) => {
      const { content = [], isError } = await link.call('tools/call', { name, arguments: input });
      return { failed: Boolean(isError), text: content.map((c) => c.text ?? `[${c.type}]`).join('\n') };
    };
    return { tools, call, close: link.close };
  } catch (e) {
    link.close();
    throw e;
  }
}
