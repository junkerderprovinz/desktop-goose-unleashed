import { MCP_MARKS } from '@glimstone/core/mcpMarks';
import { MCP_PROVIDERS } from '@glimstone/core/mcpProviders';
import { STORAGE_MARKS } from '@glimstone/core/storageMarks';
import { agent, Locked } from '../src/agent.js';
import { t as said } from '../src/i18n.js';
import { AGENTS } from './agents.js';
import { GLYPHS } from './glyphs.js';
import MARKS from './marks.json';
import { t } from './text.js';

const client = (id) => MCP_PROVIDERS.entries.find((e) => e.id === id);

// What each kind of connection asks for.
const program = (id, label = client(id).name, mark = client(id).mark) => ({ id, label, mark, group: 'installed', fields: { command: AGENTS[id].command } });
const cloud = (id, label, mark, sub) => ({ id, label, mark, sub, group: 'key', fields: { key: '', model: '' } });
const local = (id, label, mark, address) => ({ id, label, mark, group: 'local', fields: { address, key: '', model: '' } });

const account = (id, label, mark) => ({ id, label, mark, group: 'account', fields: { user: '', password: '' } });
const link = (id, label, mark) => ({ id, label, mark, group: 'address', fields: { link: '' } });
const server = (id, label, mark) => ({ id, label, mark, group: 'address', fields: { address: 'https://', user: '', password: '' } });

export const BRAINS = {
  groups: ['installed', 'key', 'local'],
  items: [
    program('claude-code'),
    program('codex'),
    program('copilot-cli'),
    program('gemini'),
    program('amp', 'Amp', MARKS.amp),
    program('antigravity'),
    program('cline'),
    program('cursor'),
    program('goose'),
    program('hermes', 'Hermes Agent', MARKS.hermes),
    program('kilocode', 'Kilo Code', MARKS.kilocode),
    program('kimi'),
    program('vibe'),
    program('openclaw', 'OpenClaw', MARKS.openclaw),
    program('opencode'),
    program('openhands', 'OpenHands', MARKS.openhands),
    program('pi', 'Pi', MARKS.pi),
    program('qwen'),
    { ...program('own', 'CLI', GLYPHS.Code), last: true },
    cloud('anthropic', 'Claude', MCP_MARKS.claude, 'Anthropic'),
    cloud('deepseek', 'DeepSeek', MARKS.deepseek),
    cloud('google', 'Gemini', MCP_MARKS.gemini, 'Google'),
    cloud('grok', 'Grok', MCP_MARKS.grok, 'xAI'),
    cloud('groq', 'Groq', MARKS.groq),
    cloud('moonshot', 'Kimi', MCP_MARKS.kimi, 'Moonshot AI'),
    cloud('mistral', 'Mistral', MCP_MARKS.mistral),
    cloud('openai', 'OpenAI', MCP_MARKS.openai),
    cloud('openrouter', 'OpenRouter', MARKS.openrouter),
    cloud('perplexity', 'Perplexity', MCP_MARKS.perplexity),
    cloud('alibaba', 'Qwen', MCP_MARKS.qwen, 'Alibaba'),
    cloud('zai', 'Z.ai', MARKS.zai),
    local('anythingllm', 'AnythingLLM', MCP_MARKS.anythingllm, 'http://localhost:3001/api/v1/openai'),
    local('jan', 'Jan', MCP_MARKS.jan, 'http://localhost:1337/v1'),
    local('lmstudio', 'LM Studio', MCP_MARKS.lmstudio, 'http://localhost:1234/v1'),
    local('localai', 'LocalAI', MARKS.localai, 'http://localhost:8080/v1'),
    local('miniassistant', 'Miniassistant', GLYPHS.Server, 'http://localhost:8765/v1'),
    local('ollama', 'Ollama', MARKS.ollama, 'http://localhost:11434/v1'),
    local('openwebui', 'Open WebUI', MCP_MARKS.openwebui, 'http://localhost:3000/api'),
    local('vllm', 'vLLM', MARKS.vllm, 'http://localhost:8000/v1'),
    { ...local('other', 'OpenAI API', GLYPHS.Link, 'https://'), last: true },
  ],
  models: agent.models,
};

// Only services with the picture API of OpenAI.
export const PAINTERS = {
  groups: ['key', 'local'],
  items: BRAINS.items.filter(({ id }) => ['google', 'grok', 'openai', 'openrouter', 'localai', 'other'].includes(id)),
  models: agent.painters,
};

export const CALENDARS = {
  groups: ['account', 'address'],
  items: [
    account('icloud', 'iCloud', STORAGE_MARKS.icloud),
    account('fastmail', 'Fastmail', MARKS.fastmail),
    account('gmx', 'GMX', MARKS.gmx),
    account('infomaniak', 'Infomaniak', MARKS.infomaniak),
    account('yahoo', 'Yahoo', MARKS.yahoo),
    account('zoho', 'Zoho', STORAGE_MARKS.zoho),
    link('google', 'Google', MARKS.google),
    link('outlook', 'Outlook', MARKS.outlook),
    server('baikal', 'Baïkal', MARKS.baikal),
    server('nextcloud', 'Nextcloud', STORAGE_MARKS.nextcloud),
    server('owncloud', 'ownCloud', STORAGE_MARKS.owncloud),
    link('proton', 'Proton', MARKS.proton),
    server('radicale', 'Radicale', MARKS.radicale),
    server('sogo', 'SOGo', MARKS.sogo),
    server('synology', 'Synology', MARKS.synology),
    server('caldav', 'CalDAV', GLYPHS.Server),
    { ...link('link', 'ICS', GLYPHS.Link), last: true },
  ],
};

export const FEEDS = {
  groups: ['address'],
  items: [link('github', 'GitHub', GLYPHS.GitHub), { ...link('feed', 'RSS', GLYPHS.Link), last: true }],
};

export const onServer = 'agent' in document.body.dataset;

// A server has no screen to look at.
const DESK = onServer ? [] : [{ id: 'browser', label: 'Browser', mark: GLYPHS.Browser, group: 'ready', fields: {}, needs: 'npx' }];

// She brings it along, so nobody picks it, but somebody may have one of their own in the list.
export const KNIGHTSIGHT = { id: 'knightsight', label: 'KnightSight', mark: MARKS.knightsight, group: 'ready', fields: { command: '' } };

export const TOOLS = {
  groups: ['ready', 'mcp', 'best', 'found'],
  items: [
    { id: 'mail', label: 'Email', mark: GLYPHS.Mail, group: 'ready', fields: { email: '', password: '', imap: '', smtp: '', writeTo: '*' }, needs: 'uvx' },
    { id: 'github', label: 'GitHub', mark: GLYPHS.GitHub, group: 'ready', fields: { key: '' }, locked: true },
    ...DESK,
    { id: 'server', label: 'HTTP', mark: GLYPHS.Network, group: 'mcp', fields: { address: 'https://', key: '' } },
    { id: 'program', label: 'stdio', mark: GLYPHS.Code, group: 'mcp', fields: { command: '' } },
  ],
  search: agent.search,
};

const STARTERS = { npx: 'Node.js (nodejs.org)', node: 'Node.js (nodejs.org)', uvx: 'uv (astral.sh/uv)' };
// The container brings them along.
export const starterOf = (kind, command) => (onServer ? undefined : STARTERS[kind.needs ?? command?.trim().split(/\s/)[0]]);

// What a tool from the directory asks for depends on the tool.
export const found = (item) => ({
  id: 'found',
  label: item.title,
  mark: item.command ? GLYPHS.Code : GLYPHS.Network,
  fields: item.command ? { command: item.command } : { address: item.address, key: '' },
});
export const kindOf = (kinds, item) => (item.client === 'found' ? found(item) : [...kinds.items, KNIGHTSIGHT].find((i) => i.id === item.client));

export const labelOf = (kind, wording) => wording.kinds?.[kind.id]?.[0] ?? kind.label;

export function sorry(error, name) {
  if (error instanceof Locked) return t().locked;
  return error.id ? said(`problem.${error.id}`, { name, ...error.params }) : String(error.message ?? error);
}
