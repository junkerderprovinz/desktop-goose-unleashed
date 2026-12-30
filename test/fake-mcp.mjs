import { createInterface } from 'node:readline';

createInterface({ input: process.stdin }).on('line', (line) => {
  const { id, method, params } = JSON.parse(line);
  const answer = {
    initialize: () => ({ protocolVersion: '2025-06-18', capabilities: { tools: {} }, serverInfo: { name: 'fake', version: '1' } }),
    'tools/list': () => ({ tools: [{ name: 'weather', description: 'Tells the weather', inputSchema: { type: 'object', properties: { town: { type: 'string' } } } }] }),
    'tools/call': () => {
      const { town, picture, gives, words } = params.arguments;
      if (gives) return { content: gives };
      if (words) return { content: [{ type: 'text', text: JSON.stringify(process.argv.slice(2)) }] };
      const said = { type: 'text', text: `${process.env.SKY ?? 'Rain'} in ${town}` };
      return { content: picture ? [said, { type: 'image', data: picture, mimeType: 'image/png' }] : [said] };
    },
  }[method];
  if (id !== undefined) console.log(JSON.stringify({ jsonrpc: '2.0', id, result: answer() }));
});
