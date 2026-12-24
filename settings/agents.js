// How each agent is started by default, and what somebody should know about its manners.
//
// asks says how many of its changes the agent puts to the user: 'all', 'some' or 'never', or
// 'own' for the user's own program, of which nobody can tell. tools is false where it takes none
// from outside.
export const AGENTS = {
  'claude-code': { command: 'claude', asks: 'all' },
  codex: { command: 'npx -y @agentclientprotocol/codex-acp', asks: 'some' },
  'copilot-cli': { command: 'copilot --acp --stdio', asks: 'all' },
  gemini: { command: 'gemini --acp', asks: 'all' },
  // Amp turns down what its own rules do not allow, without asking anybody.
  amp: { command: 'npx -y amp-acp', asks: 'never' },
  antigravity: { command: 'agy acp', asks: 'all' },
  cline: { command: 'cline --acp', asks: 'all', tools: false },
  cursor: { command: 'cursor-agent acp', asks: 'some' },
  goose: { command: 'goose acp', asks: 'all' },
  hermes: { command: 'hermes acp', asks: 'some' },
  kilocode: { command: 'kilo acp', asks: 'all' },
  kimi: { command: 'kimi acp', asks: 'all' },
  vibe: { command: 'vibe-acp', asks: 'all' },
  openclaw: { command: 'openclaw acp', asks: 'some', tools: false },
  opencode: { command: 'opencode acp', asks: 'all' },
  openhands: { command: 'openhands acp', asks: 'all' },
  pi: { command: 'npx -y pi-acp', asks: 'never', tools: false },
  qwen: { command: 'qwen --acp', asks: 'all' },
  own: { command: '', asks: 'own' },
};
