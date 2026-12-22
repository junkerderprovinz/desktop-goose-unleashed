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
import { settings, spoken } from '../src/store.js';
import { Glyph } from './Glyph.jsx';
import { t } from './text.js';

const words = () => componentText(spoken());
const invoke = window.__TAURI__?.core.invoke;
const scenes = new URL('../scenes/', import.meta.url).href;
const client = (id) => MCP_PROVIDERS.entries.find((e) => e.id === id);

// What each kind of connection asks for. Keys and passwords never reach the store.
const SECRET = ['key', 'password'];
const program = (id, command, label = client(id).name, mark = client(id).mark) => ({ id, label, mark, group: 'installed', fields: { command } });
const cloud = (id, label, mark, sub) => ({ id, label, mark, sub, group: 'key', fields: { key: '', model: '' } });
const local = (id, label, mark, address) => ({ id, label, mark, group: 'local', fields: { address, model: '' } });

const account = (id, label, mark) => ({ id, label, mark, group: 'account', fields: { user: '', password: '' } });
const server = (id, label, mark) => ({ id, label, mark, group: 'address', fields: { address: 'https://', user: '', password: '' } });

export const BRAINS = {
  groups: ['installed', 'key', 'local'],
  items: [
    program('claude-code', 'claude'),
    program('codex', 'codex'),
    program('copilot-cli', 'copilot'),
    program('gemini', 'gemini'),
    program('amp', 'amp', 'Amp', MARKS.amp),
    program('antigravity', 'agy'),
    program('cline', 'cline'),
    program('continue', 'cn'),
    program('cursor', 'cursor-agent'),
    program('goose', 'goose'),
    program('hermes', 'hermes', 'Hermes Agent', MARKS.hermes),
    program('kilocode', 'kilo', 'Kilo Code', MARKS.kilocode),
    program('kimi', 'kimi'),
    program('vibe', 'vibe'),
    program('openclaw', 'openclaw', 'OpenClaw', MARKS.openclaw),
    program('opencode', 'opencode'),
    program('openhands', 'openhands', 'OpenHands', MARKS.openhands),
    program('pi', 'pi', 'Pi', MARKS.pi),
    program('qwen', 'qwen'),
    { ...program('own', '', 'CLI', <Glyph name="Code" />), last: true },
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
const OPTIONAL = ['model', 'name', 'key'];

function ConnectWindow({ kinds, wording, edited, onSave, onClose }) {
  const [kind, setKind] = useState(edited ? kinds.items.find((i) => i.id === edited.client) : null);
  const [form, setForm] = useState(edited ? { ...kind.fields, ...edited } : {});
  const pick = (id) => {
    const next = kinds.items.find((i) => i.id === id);
    setKind(next);
    setForm({ name: '', ...next.fields });
  };
  const set = (name) => (e) => setForm({ ...form, [name]: e.target.value });
  const missing = kind && Object.keys(kind.fields).some((f) => !OPTIONAL.includes(f) && !filled(form[f]));
  const save = () => onSave(Object.fromEntries(Object.entries({ ...form, client: kind.id }).filter(([k]) => !SECRET.includes(k))));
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
              <TextField value={form.name ?? ''} placeholder={wording.kinds?.[kind.id]?.[0] ?? kind.label} maxLength={40} onChange={set('name')} />
            </FieldRow>
            {Object.keys(kind.fields).map((field) => (
              <FieldRow key={field} label={t().fields[field][0]} hint={t().fields[field][1]}>
                {SECRET.includes(field) ? (
                  <PasswordField value={form[field] ?? ''} autoComplete="off" text={words().passwordField} onChange={set(field)} />
                ) : (
                  <TextField mono={field !== 'model'} value={form[field] ?? ''} placeholder={field === 'model' ? t().modelPlaceholder : undefined} onChange={set(field)} />
                )}
              </FieldRow>
            ))}
          </FieldRowGroup>
          {(kind.id === 'google' || kind.id === 'outlook') && <Notice>{t().signIn}</Notice>}
        </div>
      )}
    </PickerWindow>
  );
}

async function check(item) {
  if (item.command) {
    if (!invoke) throw new Error(t().onlyInApp);
    return invoke('probe', { command: item.command });
  }
  const res = await fetch(`${item.address}/models`, { signal: AbortSignal.timeout(4000) });
  if (!res.ok) throw new Error(String(res.status));
  return t().someoneHome;
}

function Row({ item, kind, label, active, onUse, onEdit, onRemove, testable }) {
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
      setTest({ tone: 'ok', title: await check(item), state: 'ok' });
    } catch (e) {
      setTest({ tone: 'danger', title: e.message === t().onlyInApp ? e.message : t().nobodyHome, state: 'fail' });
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
        onTest={testable(item) ? run : undefined}
        onEdit={onEdit}
        onRemove={remove}
      />
    </div>
  );
}

export function ConnectionsCard({ title, hint, kinds, wording, empty, art, list, onChange, active, onUse, testable = () => false }) {
  const [open, setOpen] = useState(null);
  const connect = <Button label={t().add} labelKey="Add" onClick={() => setOpen({})} />;
  const save = (item) => {
    const { edited } = open;
    const id = edited?.id ?? Date.now();
    onChange(edited ? list.map((x) => (x.id === id ? { ...item, id } : x)) : [...list, { ...item, id }]);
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
                  onRemove={() => onChange(list.filter((x) => x.id !== item.id))}
                  testable={testable}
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
