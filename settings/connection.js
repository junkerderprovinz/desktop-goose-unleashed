import { mailServers } from './mail.js';

const SECRET = ['key', 'password', 'link'];
export const isSecret = (field) => SECRET.includes(field);

const filled = (value) => value.trim() !== '' && value !== 'https://';

export function isOptional(kind, field) {
  if (field === 'writeTo') return true;
  if (field === 'key') return kind.group !== 'key' && !kind.locked;
  return field === 'model' && kind.group !== 'key';
}

// A secret of a connection being edited lies in the safe already.
export function isMissing(kind, form, edited) {
  const open = (field) => !isOptional(kind, field) && !(edited && isSecret(field)) && !filled(form[field]);
  const unanswered = ({ name, secret }) => !(secret ? edited || form.secrets?.[name] : form.env[name]);
  return Object.keys(kind.fields).some(open) || (form.asks ?? []).some((ask) => ask.required && unanswered(ask));
}

// The servers follow the address until somebody corrects them.
export function withEmail(form, email) {
  const [before, after] = [mailServers(form.email), mailServers(email)];
  const servers = ['imap', 'smtp'].filter((s) => form[s] === before[s]).map((s) => [s, after[s]]);
  return { ...form, email, ...Object.fromEntries(servers) };
}

// Where a secret a tool asks for lies in the safe, as each tool can have several.
export const secretId = (id, name) => `${id}:${name}`;

// Keys and passwords go into the safe of the system and never reach the store, where only the
// stamp shows that there is a new one. `before` names the ones that lie there so far.
export function seal(id, { key, password, link, secrets = {}, sealed: left = [], ...item }, before = []) {
  const given = Object.entries({ key, password, link }).filter(([, value]) => value);
  const asked = Object.entries(secrets).filter(([, value]) => value);
  const sealed = new Set([...left, ...[...given, ...asked].map(([name]) => name)]);
  const gone = before.filter((name) => !sealed.has(name)).map((name) => [name, '']);
  const place = (name) => (isSecret(name) ? id : secretId(id, name));
  const safe = [...given, ...asked, ...gone].map(([name, value]) => [place(name), value]);
  return { item: { ...item, ...(sealed.size && { sealed: [...sealed] }), ...(safe.length && { keptAt: Date.now() }), id }, safe };
}
