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
import { t as said } from '../src/i18n.js';
import { settings, spoken } from '../src/store.js';
import { Glyph } from './Glyph.jsx';
import { t } from './text.js';

const words = () => componentText(spoken());
const fill = (text, vars) => text.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
const scenes = new URL('../scenes/', import.meta.url).href;
const client = (id) => MCP_PROVIDERS.entries.find((e) => e.id === id);

// What each kind of connection asks for.
const SECRET = ['key', 'password'];
const program = (id, label = client(id).name, mark = client(id).mark) => ({ id, label, mark, group: 'installed', fields: { command: AGENTS[id].command } });
const cloud = (id, label, mark, sub) => ({ id, label, mark, sub, group: 'key', fields: { key: '', model: '' } });
const local = (id, label, mark, address) => ({ id, label, mark, group: 'local', fields: { address, model: '' } });

const account = (id, label, mark) => ({ id, label, mark, group: 'account', fields: { user: '', password: '' } });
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
    { id: 'google', label: 'Google', mark: MARKS.google, group: 'account', fields: {} },
    { id: 'outlook', label: 'Outlook', mark: MARKS.outlook, group: 'account', fields: {} },
    account('icloud', 'iCloud', STORAGE_MARKS.icloud),
    account('fastmail', 'Fastmail', MARKS.fastmail),
    account('gmx', 'GMX', MARKS.gmx),
    account('infomaniak', 'Infomaniak', MARKS.infomaniak),
    account('yahoo', 'Yahoo', MARKS.yahoo),
    account('zoho', 'Zoho', STORAGE_MARKS.zoho),
    server('baikal', 'Baïkal', MARKS.baikal),
    server('nextcloud', 'Nextcloud', STORAGE_MARKS.nextcloud),
    server('owncloud', 'ownCloud', STORAGE_MARKS.owncloud),
    { id: 'proton', label: 'Proton', mark: MARKS.proton, group: 'address', fields: { address: 'https://' } },
    server('radicale', 'Radicale', MARKS.radicale),
    server('sogo', 'SOGo', MARKS.sogo),
    server('synology', 'Synology', MARKS.synology),
    server('caldav', 'CalDAV', <Glyph name="Server" />),
    { id: 'link', label: 'ICS', mark: <Glyph name="Link" />, group: 'address', fields: { address: 'https://' }, last: true },
  ],
};

export const TOOLS = {
  groups: ['mcp'],
  items: [
    { id: 'server', label: 'HTTP', mark: <Glyph name="Network" />, group: 'mcp', fields: { address: 'https://', key: '' } },
    { id: 'program', label: 'stdio', mark: <Glyph name="Code" />, group: 'mcp', fields: { command: '' } },
  ],
};

const filled = (value) => value.trim() !== '' && value !== 'https://';
const optional = (kind, field) => ['name', 'key'].includes(field) ? kind.group !== 'key' : field === 'model' && kind.group !== 'key';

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

function ConnectWindow({ kinds, wording, edited, onSave, onClose }) {
  const [kind, setKind] = useState(edited ? kinds.items.find((i) => i.id === edited.client) : null);
  const [form, setForm] = useState(edited ? { ...kind.fields, ...edited } : {});
  const [trouble, setTrouble] = useState('');
  const pick = (id) => {
    const next = kinds.items.find((i) => i.id === id);
    setKind(next);
    setForm({ name: '', ...next.fields });
  };
  const put = (name, value) => setForm({ ...form, [name]: value });
  const kept = (field) => Boolean(edited) && SECRET.includes(field);
  const missing = kind && Object.keys(kind.fields).some((f) => !optional(kind, f) && !kept(f) && !filled(form[f]));
  const label = kind && (wording.kinds?.[kind.id]?.[0] ?? kind.label);
  // The window waits for the key to be kept, so it closes only after that.
  const save = () => {
    onSave({ ...form, client: kind.id }).then(onClose, (e) => setTrouble(sorry(e, label)));
    return false;
  };
  const field = (name) => {
    if (SECRET.includes(name)) {
      return <PasswordField value={form[name] ?? ''} placeholder={edited && t().keyKept} autoComplete="off" text={words().passwordField} onChange={(e) => put(name, e.target.value)} />;
    }
    if (name === 'model') return <ModelField item={{ ...form, client: kind.id }} needed={!optional(kind, name)} onChange={(model) => put(name, model)} />;
    return <TextField mono value={form[name] ?? ''} onChange={(e) => put(name, e.target.value)} />;
  };
  return (
    <PickerWindow
      title={wording.title}
      hint={wording.hint}
      items={kinds.items.map((item) => ({ ...item, label: wording.kinds?.[item.id]?.[0] ?? item.label, tip: wording.kinds?.[item.id]?.[1] }))}
      groups={kinds.groups.map((id) => ({ id, title: wording.groups[id] }))}
      text={t().window}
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
          </FieldRowGroup>
          <Manners kind={kind} name={label} />
          {trouble && <Notice tone="fail">{trouble}</Notice>}
          {(kind.id === 'google' || kind.id === 'outlook') && <Notice>{t().signIn}</Notice>}
        </div>
      )}
    </PickerWindow>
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
  const save = async ({ key, password, ...item }) => {
    const { edited } = open;
    const id = edited?.id ?? Date.now();
    if (key || password) await agent.keep(id, key || password);
    onChange(edited ? list.map((x) => (x.id === id ? { ...item, id } : x)) : [...list, { ...item, id }]);
  };
  const remove = (id) => {
    agent.keep(id, '').catch(() => {});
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
              const kind = kinds.items.find((i) => i.id === item.client);
              return (
                <Row
                  key={item.id}
                  item={item}
                  kind={kind}
                  label={wording.kinds?.[kind.id]?.[0] ?? kind.label}
                  active={item.id === active}
                  onUse={onUse && (() => onUse(item.id))}
                  onEdit={() => setOpen({ edited: item })}
                  onRemove={() => remove(item.id)}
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
