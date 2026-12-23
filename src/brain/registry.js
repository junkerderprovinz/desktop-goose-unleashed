import { Problem } from './problem.js';

const DIRECTORY = 'https://registry.modelcontextprotocol.io';
const PAGES = 3;
const MOST = 18;

const quoted = (word) => (/\s/.test(word) ? `"${word}"` : word);

// The line runs in a shell, and anybody can publish in the directory.
const harmless = (word) => /^[\w@/.:=,+~{} -]*$/.test(word);

function words({ type, name, value, default: usual, valueHint, isRequired }) {
  const given = value ?? usual ?? (isRequired || type === 'positional' ? `{${valueHint ?? 'value'}}` : undefined);
  if (type === 'positional') return [given];
  return given === undefined ? [name] : [name, given];
}

const STARTERS = { npm: ['npx -y', '@'], pypi: ['uvx', '@'] };

function local({ packages = [] }) {
  const found = packages.find((p) => STARTERS[p.registryType] && p.transport?.type === 'stdio');
  if (!found) return;
  const [starter, at] = STARTERS[found.registryType];
  const line = [`${found.identifier}${found.version ? at + found.version : ''}`, ...(found.packageArguments ?? []).flatMap(words)];
  if (!line.every(harmless)) return;
  const asks = (found.environmentVariables ?? [])
    .filter((v) => v.isRequired || v.isSecret)
    .map((v) => ({ name: v.name, value: v.value ?? v.default ?? '', hint: v.description, required: Boolean(v.isRequired), secret: Boolean(v.isSecret) }));
  return { command: [starter, ...line.map(quoted)].join(' '), asks };
}

// The goose sends a key in the Authorization header and fills nothing into addresses.
function far({ remotes = [] }) {
  const found = remotes.find(
    (r) => r.type === 'streamable-http' && r.url.startsWith('https://') && !r.url.includes('{') && !(r.headers ?? []).some((h) => h.isRequired && h.name.toLowerCase() !== 'authorization'),
  );
  return found && { address: found.url, asks: [] };
}

function called({ title, name }) {
  const [publisher, own] = name.split('/');
  return title || (/^(mcp|server|mcp-server)$/i.test(own) ? publisher.split('.').pop() : own);
}

// A search finds the text anywhere in the name, so the vendor's own server would drown.
function rank(id, wanted) {
  const [publisher, own] = id.toLowerCase().split('/');
  const vendor = publisher.startsWith('io.github.') ? undefined : publisher.split('.')[1];
  return [vendor === wanted, own === wanted, own.includes(wanted), true].indexOf(true);
}

export async function search(query, host) {
  // Names in the directory have dashes where people type spaces.
  const wanted = query.trim().toLowerCase().replace(/\s+/g, '-');
  const entries = [];
  let cursor;
  for (let page = 0; page < PAGES; page++) {
    const params = new URLSearchParams({ search: wanted, version: 'latest', limit: '100', ...(cursor && { cursor }) });
    const res = await host.request({ url: `${DIRECTORY}/v0.1/servers?${params}`, method: 'GET' }).catch(() => ({}));
    if (res.status !== 200) throw new Problem('noAnswer', { address: DIRECTORY });
    const { servers, metadata } = JSON.parse(res.text);
    entries.push(...servers);
    cursor = metadata.nextCursor;
    if (!cursor) break;
  }
  return entries
    .filter((e) => e._meta['io.modelcontextprotocol.registry/official'].status === 'active')
    .flatMap(({ server }) => {
      const way = local(server) ?? far(server);
      return way ? [{ id: server.name, title: called(server), best: rank(server.name, wanted) === 0, description: server.description, ...way }] : [];
    })
    .sort((a, b) => rank(a.id, wanted) - rank(b.id, wanted))
    .slice(0, MOST);
}
