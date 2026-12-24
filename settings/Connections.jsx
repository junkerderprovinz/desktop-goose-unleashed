import { useEffect, useRef, useState } from 'react';
import { componentText, confirmPress, watchArmed } from '@glimstone/core';
import { MCP_PROVIDERS } from '@glimstone/core/mcpProviders';
import { MCP_MARKS } from '@glimstone/core/mcpMarks';
import { STORAGE_MARKS } from '@glimstone/core/storageMarks';
import MARKS from './marks.json';
import { Badge } from '@glimstone/react/Badge';
import { Button } from '@glimstone/react/Button';
import { Card } from '@glimstone/react/Card';
import { ConnectionRow } from '@glimstone/react/ConnectionRow';
import { EmptyState } from '@glimstone/react/EmptyState';
import { FieldRow } from '@glimstone/react/FieldRow';
import { FieldRowGroup } from '@glimstone/react/FieldRowGroup';
import { Notice } from '@glimstone/react/Notice';
import { PasswordField } from '@glimstone/react/PasswordField';
import { PickerWindow } from '@glimstone/react/PickerWindow';
import { TextField } from '@glimstone/react/TextField';
import { Select } from '@glimstone/react/Select';
import { agent, Locked } from '../src/agent.js';
import { AGENTS } from '../src/brain/catalog.js';
import { mailServers, secretId } from '../src/brain/toolbox.js';
import { t as said } from '../src/i18n.js';
import { settings, spoken } from '../src/store.js';
import { Glyph } from './Glyph.jsx';
import { t } from './text.js';

const words = () => componentText(spoken());
const fill = (text, vars) => text.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
const scenes = new URL('../scenes/', import.meta.url).href;
const client = (id) => MCP_PROVIDERS.entries.find((e) => e.id === id);

// What each kind of connection asks for.
const SECRET = ['key', 'password', 'link'];
const program = (id, label = client(id).name, mark = client(id).mark) => ({ id, label, mark, group: 'installed', fields: { command: AGENTS[id].command } });
const cloud = (id, label, mark, sub) => ({ id, label, mark, sub, group: 'key', fields: { key: '', model: '' } });
const local = (id, label, mark, address) => ({ id, label, mark, group: 'local', fields: { address, model: '' } });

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
    { ...program('own', 'CLI', <Glyph name="Code" />), last: true },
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
    local('ollama', 'Ollama', MARKS.ollama, 'http://localhost:11434/v1'),
    local('openwebui', 'Open WebUI', MCP_MARKS.openwebui, 'http://localhost:3000/api'),
    local('vllm', 'vLLM', MARKS.vllm, 'http://localhost:8000/v1'),
    { ...local('other', 'OpenAI API', <Glyph name="Link" />, 'https://'), fields: { address: 'https://', key: '', model: '' }, last: true },
  ],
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
    server('caldav', 'CalDAV', <Glyph name="Server" />),
    { ...link('link', 'ICS', <Glyph name="Link" />), last: true },
  ],
};

const onServer = 'agent' in document.body.dataset;

// A server has no screen to look at.
const DESK = onServer
  ? []
  : [
      { id: 'browser', label: 'Browser', mark: <Glyph name="Browser" />, group: 'ready', fields: {}, needs: 'npx' },
      { id: 'knightsight', label: 'KnightSight', mark: MARKS.knightsight, group: 'ready', fields: { command: 'node "knightsight-mcp.mjs"' } },
    ];

export const TOOLS = {
  groups: ['ready', 'mcp', 'best', 'found'],
  items: [
    { id: 'mail', label: 'Email', mark: <Glyph name="Mail" />, group: 'ready', fields: { email: '', password: '', imap: '', smtp: '', writeTo: '*' }, needs: 'uvx' },
    { id: 'github', label: 'GitHub', mark: <Glyph name="GitHub" />, group: 'ready', fields: { key: '' }, locked: true },
    ...DESK,
    { id: 'server', label: 'HTTP', mark: <Glyph name="Network" />, group: 'mcp', fields: { address: 'https://', key: '' } },
    { id: 'program', label: 'stdio', mark: <Glyph name="Code" />, group: 'mcp', fields: { command: '' } },
  ],
  search: agent.search,
};

const STARTERS = { npx: 'Node.js (nodejs.org)', node: 'Node.js (nodejs.org)', uvx: 'uv (astral.sh/uv)' };

// What a tool from the directory asks for depends on the tool.
const found = (item) => ({
  id: 'found',
  label: item.title,
  mark: <Glyph name={item.command ? 'Code' : 'Network'} />,
  fields: item.command ? { command: item.command } : { address: item.address, key: '' },
});
const kindOf = (kinds, item) => (item.client === 'found' ? found(item) : kinds.items.find((i) => i.id === item.client));

const filled = (value) => value.trim() !== '' && value !== 'https://';
function optional(kind, field) {
  if (field === 'name' || field === 'writeTo') return true;
  if (field === 'key') return kind.group !== 'key' && !kind.locked;
  return field === 'model' && kind.group !== 'key';
}

function sorry(error, name) {
  if (error instanceof Locked) return t().locked;
  return error.id ? said(`problem.${error.id}`, { name, ...error.params }) : String(error.message ?? error);
}

// Offers what the connection has. Where it keeps no list, the name is typed.
function ModelField({ item, needed, onChange }) {
  const [found, setFound] = useState([]);
  const { address, key, client: kind } = item;
  useEffect(() => {
    let gone = false;
    const later = setTimeout(async () => {
      const list = await agent.models(item).catch(() => []);
      if (!gone) setFound(list);
    }, 500);
    return () => {
      gone = true;
      clearTimeout(later);
    };
  }, [address, key, kind]);
  const placeholder = needed ? t().modelPick : t().modelPlaceholder;
  if (!found.length) return <TextField value={item.model} placeholder={needed ? undefined : placeholder} onChange={(e) => onChange(e.target.value)} />;
  const names = [...new Set([...found, item.model].filter(Boolean))].sort();
  const options = names.map((value) => ({ value, label: value }));
  if (!needed) options.unshift({ value: '', label: placeholder });
  return <Select options={options} value={needed && !item.model ? null : item.model} placeholder={placeholder} onChange={onChange} />;
}

// What somebody should know about an agent's manners before connecting it.
function Manners({ kind, name }) {
  const agent = AGENTS[kind.id];
  if (!agent) return null;
  const loose = kind.id === 'own' ? 'own' : agent.asks;
  return (
    <>
      {loose !== 'all' && <Notice tone={loose === 'never' ? 'warn' : undefined}>{fill(t().loose[loose], { name })}</Notice>}
      {agent.tools === false && <Notice>{fill(t().loose.noTools, { name })}</Notice>}
    </>
  );
}

// Looks through the directory while somebody types.
function useDirectory(look) {
  const [query, setQuery] = useState('');
  const [result, setResult] = useState({ hits: [] });
  useEffect(() => {
    let gone = false;
    const wanted = query.trim();
    if (!look || wanted.length < 2) return setResult({ hits: [] });
    setResult((r) => ({ ...r, busy: true }));
    const later = setTimeout(async () => {
      const next = await look(wanted).then((hits) => ({ hits }), (error) => ({ hits: [], error }));
      if (!gone) setResult({ ...next, query });
    }, 400);
    return () => {
      gone = true;
      clearTimeout(later);
    };
  }, [query]);
  return [result, setQuery];
}

function ConnectWindow({ kinds, wording, edited, onSave, onClose }) {
  const [kind, setKind] = useState(edited ? kindOf(kinds, edited) : null);
  const [directory, look] = useDirectory(kinds.search);
  const [form, setForm] = useState(edited ? { ...kind.fields, ...edited } : {});
  const [trouble, setTrouble] = useState('');
  const pick = (id) => {
    const hit = directory.hits.find((h) => h.id === id);
    const next = hit ? found(hit) : kinds.items.find((i) => i.id === id);
    const own = hit && { title: next.label, asks: hit.asks, env: Object.fromEntries(hit.asks.filter((a) => !a.secret).map((a) => [a.name, a.value])) };
    setKind(next);
    setForm({ name: '', ...next.fields, ...own });
  };
  const put = (name, value) => setForm({ ...form, [name]: value });
  // The servers follow the address until somebody corrects them.
  const putEmail = (email) => {
    const [before, after] = [mailServers(form.email), mailServers(email)];
    const servers = ['imap', 'smtp'].filter((s) => form[s] === before[s]).map((s) => [s, after[s]]);
    setForm({ ...form, email, ...Object.fromEntries(servers) });
  };
  const kept = (field) => Boolean(edited) && SECRET.includes(field);
  // An optional key may never have been given.
  const keptNote = (name, needed) => (edited && (needed || edited.sealed?.includes(name)) ? t().keyKept : undefined);
  const missing =
    kind &&
    (Object.keys(kind.fields).some((f) => !optional(kind, f) && !kept(f) && !filled(form[f])) ||
      (form.asks ?? []).some((a) => a.required && !(a.secret ? edited || form.secrets?.[a.name] : form.env[a.name])));
  const label = kind && (wording.kinds?.[kind.id]?.[0] ?? kind.label);
  // The window waits for the key to be kept, so it closes only after that.
  const save = () => {
    onSave({ ...form, client: kind.id }).then(onClose, (e) => setTrouble(sorry(e, label)));
    return false;
  };
  const field = (name) => {
    if (SECRET.includes(name)) {
      return <PasswordField value={form[name] ?? ''} placeholder={keptNote(name, !optional(kind, name))} autoComplete="off" text={words().passwordField} onChange={(e) => put(name, e.target.value)} />;
    }
    if (name === 'model') return <ModelField item={{ ...form, client: kind.id }} needed={!optional(kind, name)} onChange={(model) => put(name, model)} />;
    return <TextField mono value={form[name] ?? ''} onChange={(e) => (name === 'email' ? putEmail(e.target.value) : put(name, e.target.value))} />;
  };
  const answer = ({ name, secret, required }) => {
    const part = secret ? 'secrets' : 'env';
    const change = (e) => put(part, { ...form[part], [name]: e.target.value });
    const value = form[part]?.[name] ?? '';
    if (!secret) return <TextField mono value={value} onChange={change} />;
    return <PasswordField value={value} placeholder={keptNote(name, required)} autoComplete="off" text={words().passwordField} onChange={change} />;
  };
  const items = kinds.items.map((item) => ({ ...item, label: wording.kinds?.[item.id]?.[0] ?? item.label, tip: wording.kinds?.[item.id]?.[1] }));
  for (const hit of directory.hits) {
    items.push({ id: hit.id, label: hit.title, sub: hit.id.split('/')[0], tip: hit.description, mark: found(hit).mark, group: hit.best ? 'best' : 'found', terms: [directory.query] });
  }
  // The container brings them along.
  const starter = !onServer && STARTERS[kind?.needs ?? form.command?.trim().split(/\s/)[0]];
  const picker = (
    <PickerWindow
      title={wording.title}
      hint={wording.hint}
      items={items}
      groups={kinds.groups.map((id) => ({ id, title: wording.groups[id], hint: id === 'found' ? wording.stranger : undefined }))}
      search={Boolean(kinds.search)}
      text={kinds.search ? { ...t().window, search: wording.search, none: directory.error ? sorry(directory.error) : directory.busy ? wording.looking : t().window.none } : t().window}
      selected={kind?.id}
      onPick={pick}
      onBack={() => setKind(null)}
      onClose={onClose}
      actions={[{ label: edited ? t().save : t().add, labelKey: edited ? 'Check' : 'Add', primary: true, disabled: missing, onClick: save }]}
    >
      {kind && (
        <div className="form">
          <FieldRowGroup>
            <FieldRow label={t().name}>
              <TextField value={form.name ?? ''} placeholder={label} maxLength={40} onChange={(e) => put('name', e.target.value)} />
            </FieldRow>
            {Object.keys(kind.fields).map((name) => (
              <FieldRow key={name} label={t().fields[name][0]} hint={t().fields[name][1]}>
                {field(name)}
              </FieldRow>
            ))}
            {form.asks?.map((ask) => (
              <FieldRow key={ask.name} label={ask.name} hint={ask.hint}>
                {answer(ask)}
              </FieldRow>
            ))}
          </FieldRowGroup>
          {('link' in kind.fields || kind.group === 'ready') && <Notice tone="neutral">{wording.kinds[kind.id][1]}</Notice>}
          {kind.id === 'found' && <Notice tone="warn">{wording.stranger}</Notice>}
          {starter && <Notice tone="neutral">{fill(t().toolWindow.needs, { name: starter })}</Notice>}
          <Manners kind={kind} name={label} />
          {trouble && <Notice tone="fail">{trouble}</Notice>}
        </div>
      )}
    </PickerWindow>
  );
  // The picker keeps its search to itself, but its events pass by here. The button and
  // the key that clear the field change it only after their event.
  const follow = (e) => {
    const field = e.target.closest('.glim-pick-window')?.querySelector('[type=search]');
    if (field) setTimeout(() => look(field.value));
  };
  return (
    <div onInput={follow} onClick={follow} onKeyUp={follow}>
      {picker}
    </div>
  );
}

function Row({ item, kind, label, active, onUse, onEdit, onRemove, onTest }) {
  const [test, setTest] = useState({});
  const [asked, setAsked] = useState(false);
  const row = useRef(null);
  useEffect(() => {
    const button = asked && row.current.querySelector('[data-connection="remove"]');
    if (button) return watchArmed(button, () => setAsked(false));
  }, [asked]);
  const remove = () => {
    const press = confirmPress(asked);
    setAsked(press.armed);
    if (press.fire) onRemove();
  };
  const run = async () => {
    setTest({ busy: true });
    try {
      setTest({ tone: 'ok', title: await onTest(item), state: 'ok' });
    } catch (e) {
      setTest({ tone: 'danger', title: sorry(e, item.name || label), state: 'fail' });
    }
  };
  const { state = 'unchecked', ...face } = test;
  return (
    <div ref={row}>
      <ConnectionRow
        name={item.name || label}
        mark={kind.mark}
        status={item.command || item.address || (item.name ? label : undefined)}
        state={state}
        stateText={words().connectionRow}
        badges={active && <Badge tone="accent" size="small">{t().thinking}</Badge>}
        actions={onUse && !active ? [{ id: 'use', label: t().use, labelKey: 'Compute', onClick: onUse }] : []}
        test={face}
        text={{ test: t().test, edit: t().edit, remove: asked ? t().reallyRemove : t().remove }}
        onTest={onTest && run}
        onEdit={onEdit}
        onRemove={remove}
      />
    </div>
  );
}

export function ConnectionsCard({ title, hint, kinds, wording, empty, art, list, onChange, active, onUse, onTest }) {
  const [open, setOpen] = useState(null);
  const connect = <Button label={t().add} labelKey="Add" onClick={() => setOpen({})} />;
  // Keys and passwords go into the safe of the system and never reach the store.
  const save = async ({ key, password, link, secrets = {}, ...item }) => {
    const secret = key || password || link;
    const { edited } = open;
    const id = edited?.id ?? Date.now();
    const given = Object.entries({ key, password, link, ...secrets }).flatMap(([name, value]) => (value ? [name] : []));
    if (given.length) item.sealed = [...new Set([...(item.sealed ?? []), ...given])];
    if (secret) await agent.keep(id, secret);
    for (const [name, value] of Object.entries(secrets)) if (value) await agent.keep(secretId({ id }, name), value);
    onChange(edited ? list.map((x) => (x.id === id ? { ...item, id } : x)) : [...list, { ...item, id }]);
  };
  const remove = ({ id, asks = [] }) => {
    const kept = [id, ...asks.filter((a) => a.secret).map((a) => secretId({ id }, a.name))];
    kept.forEach((k) => agent.keep(k, '').catch(() => {}));
    onChange(list.filter((x) => x.id !== id));
  };
  return (
    <Card title={title} hint={hint}>
      {list.length === 0 ? (
        <>
          <EmptyState nested glyph={<img className="scene" src={`${scenes}${settings.helper ?? 'goose'}-${art}.webp`} alt="" />} title={empty} />
          <div className="glim-empty-foot">{connect}</div>
        </>
      ) : (
        <>
          <div className="connections">
            {list.map((item) => {
              const kind = kindOf(kinds, item);
              return (
                <Row
                  key={item.id}
                  item={item}
                  kind={kind}
                  label={wording.kinds?.[kind.id]?.[0] ?? kind.label}
                  active={item.id === active}
                  onUse={onUse && (() => onUse(item.id))}
                  onEdit={() => setOpen({ edited: item })}
                  onRemove={() => remove(item)}
                  onTest={onTest}
                />
              );
            })}
          </div>
          <div className="foot">{connect}</div>
        </>
      )}
      {open && <ConnectWindow kinds={kinds} wording={wording} edited={open.edited} onSave={save} onClose={() => setOpen(null)} />}
    </Card>
  );
}
