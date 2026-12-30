// Paints a goose with the tool server an agent was given, the way an agent would.
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';

export async function paint({ command, args, env }) {
  const server = spawn(command, args, { env: { ...process.env, ...env }, stdio: ['pipe', 'pipe', 'inherit'] });
  const lines = createInterface({ input: server.stdout })[Symbol.asyncIterator]();
  let last = 0;
  const ask = async (method, params) => {
    server.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: ++last, method, params })}\n`);
    for (;;) {
      const { value, done } = await lines.next();
      if (done) throw new Error('the tool server is gone');
      const { id, result, error } = JSON.parse(value);
      if (id === last) return result ?? error;
    }
  };
  await ask('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'fake', version: '1' } });
  server.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' })}\n`);
  const { tools } = await ask('tools/list', {});
  const painted = await ask('tools/call', { name: tools[0].name, arguments: { prompt: 'Goose' } });
  server.stdin.end();
  return painted;
}
