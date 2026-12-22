// Serves src/ with the demo agent, or with a real one when started with --agent.
import { createServer } from 'node:http';
import { readFile } from 'node:fs/promises';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { WebSocketServer } from 'ws';
import { admit } from './agent.mjs';

const root = fileURLToPath(new URL('../src/', import.meta.url));
const port = Number(process.env.PORT) || 5173;
const url = new URL(process.env.GOOSE_URL ?? `http://localhost:${port}/`);
const withAgent = process.argv.includes('--agent');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.webp': 'image/webp' };

// A strange page that frames the goose could trick somebody into clicking "Go ahead".
const policy = `frame-ancestors 'self' ${process.env.GOOSE_SITES ?? ''}`;

const server = createServer(async (req, res) => {
  try {
    const path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^([\\/]\.\.)+/, '');
    const page = path.endsWith('/') || path.endsWith('\\');
    const file = join(root, page ? 'index.html' : path);
    let body = await readFile(file);
    if (page && withAgent) body = String(body).replace('<body>', '<body data-agent>');
    res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'content-security-policy': policy });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
});

const host = process.env.HOST ?? 'localhost';
if (withAgent && host !== 'localhost' && !process.env.GOOSE_PASSWORD) {
  console.error('Set GOOSE_PASSWORD before opening the agent to other machines.');
  process.exit(1);
}

if (withAgent) {
  // Any website can open a socket to localhost, so only the goose's own page gets through.
  // A page may point its own name at this machine too, and then only the password keeps it out.
  const { GOOSE_URL, GOOSE_PASSWORD } = process.env;
  const anyAddress = GOOSE_PASSWORD && !GOOSE_URL;
  const verifyClient = ({ origin, req }) =>
    anyAddress ? URL.canParse(origin) && new URL(origin).host === req.headers.host : origin === url.origin;
  new WebSocketServer({ server, path: `${url.pathname}agent`, verifyClient }).on('connection', admit);
}

server.listen(port, host, () => console.log(url.href));
