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
