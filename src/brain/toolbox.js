// The tools the settings offer ready to use, and what starts them.

const HOSTS = {
  'fastmail.com': ['imap.fastmail.com', 'smtp.fastmail.com'],
  'gmail.com': ['imap.gmail.com', 'smtp.gmail.com'],
  'gmx.de': ['imap.gmx.net', 'mail.gmx.net'],
  'gmx.net': ['imap.gmx.net', 'mail.gmx.net'],
  'googlemail.com': ['imap.gmail.com', 'smtp.gmail.com'],
  'icloud.com': ['imap.mail.me.com', 'smtp.mail.me.com:587'],
  'me.com': ['imap.mail.me.com', 'smtp.mail.me.com:587'],
  'posteo.de': ['posteo.de', 'posteo.de'],
  't-online.de': ['secureimap.t-online.de', 'securesmtp.t-online.de'],
  'yahoo.com': ['imap.mail.yahoo.com', 'smtp.mail.yahoo.com'],
  'yahoo.de': ['imap.mail.yahoo.com', 'smtp.mail.yahoo.com'],
};

// Most providers name their servers alike, and the user can correct the guess.
export function mailServers(email) {
  const domain = email.trim().toLowerCase().split('@')[1];
  if (!domain) return { imap: '', smtp: '' };
  const [imap, smtp] = HOSTS[domain] ?? [`imap.${domain}`, `smtp.${domain}`];
  return { imap, smtp };
}

function server(kind, address, secure) {
  const [host, port] = address.trim().split(':');
  const own = { [`MCP_EMAIL_SERVER_${kind}_HOST`]: host };
  if (port) own[`MCP_EMAIL_SERVER_${kind}_PORT`] = port;
  if (port && port !== secure) Object.assign(own, { [`MCP_EMAIL_SERVER_${kind}_SSL`]: 'false', [`MCP_EMAIL_SERVER_${kind}_START_SSL`]: 'true' });
  return own;
}

const READY = {
  mail: ({ email, imap, smtp, writeTo, key }) => ({
    command: 'uvx mcp-email-server@latest stdio',
    env: {
      MCP_EMAIL_SERVER_EMAIL_ADDRESS: email.trim(),
      MCP_EMAIL_SERVER_PASSWORD: key,
      MCP_EMAIL_SERVER_ALLOWED_RECIPIENTS: writeTo,
      // A file of the goose's own, so accounts somebody set up for another program stay out of it.
      MCP_EMAIL_SERVER_CONFIG_PATH: '.goose-mail.toml',
      ...server('IMAP', imap, '993'),
      ...server('SMTP', smtp, '465'),
    },
  }),
  browser: () => ({ command: 'npx -y @playwright/mcp@latest' }),
  github: ({ key }) => ({ address: 'https://api.githubcopilot.com/mcp/', key }),
};

// Where a secret a tool asks for lies in the safe, as each tool can have several.
export const secretId = (tool, name) => `${tool.id}:${name}`;

export async function unfold(tool, host) {
  const key = (await host.secret(tool.id)) ?? '';
  if (READY[tool.client]) return { env: {}, ...READY[tool.client]({ ...tool, key }) };
  const env = {};
  for (const { name, secret } of tool.asks ?? []) {
    const value = secret ? await host.secret(secretId(tool, name)) : tool.env[name];
    if (value) env[name] = value;
  }
  return { ...tool, key, env };
}
