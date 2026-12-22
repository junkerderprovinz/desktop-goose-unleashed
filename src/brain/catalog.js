// How each agent is started and kept on the leash.
//
// asks says what the agent itself guarantees: 'all' of its changes come as a question,
// 'some' do, or 'never'. mode is the strictest mode it offers. The task does not start
// when the agent refuses to enter it.
export const AGENTS = {
  'claude-code': { protocol: 'claude', command: 'claude', asks: 'all' },
  codex: { command: 'npx -y @agentclientprotocol/codex-acp', env: { INITIAL_AGENT_MODE: 'read-only' }, mode: 'read-only', asks: 'some' },
  // Copilot approved everything by itself over ACP before 1.0.105 (github/copilot-cli#4537).
  'copilot-cli': { command: 'copilot --acp --stdio', atLeast: '1.0.105', asks: 'all' },
  gemini: { command: 'gemini --acp', mode: 'default', asks: 'all' },
  // Amp turns down what its own rules do not allow, without asking anybody.
  amp: { command: 'npx -y amp-acp', mode: 'default', asks: 'never' },
  antigravity: { command: 'agy acp', mode: 'default', asks: 'all' },
  cline: { command: 'cline --acp', asks: 'all', tools: false },
  cursor: { command: 'cursor-agent acp', asks: 'some' },
  goose: { command: 'goose acp', env: { GOOSE_MODE: 'approve' }, mode: 'approve', asks: 'all' },
  hermes: { command: 'hermes acp', mode: 'default', asks: 'some' },
  kilocode: { command: 'kilo acp', env: { KILO_CONFIG_CONTENT: '{"permission":{"*":"ask"}}' }, asks: 'all' },
  kimi: { command: 'kimi acp', mode: 'default', asks: 'all' },
  vibe: { command: 'vibe-acp', mode: 'ask', asks: 'all' },
  openclaw: { command: 'openclaw acp', asks: 'some', tools: false },
  opencode: { command: 'opencode acp', env: { OPENCODE_CONFIG_CONTENT: '{"permission":{"*":"ask"}}' }, asks: 'all' },
  openhands: { command: 'openhands acp', mode: 'always-ask', asks: 'all' },
  pi: { command: 'npx -y pi-acp', asks: 'never', tools: false },
  qwen: { command: 'qwen --acp', mode: 'default', asks: 'all' },
  own: { command: '', asks: 'some' },
};

// Cloud models that speak the OpenAI chat API, by the address before /chat/completions.
export const CLOUDS = {
  anthropic: { address: 'https://api.anthropic.com/v1', headers: (key) => ({ 'x-api-key': key, 'anthropic-version': '2023-06-01' }) },
  deepseek: { address: 'https://api.deepseek.com' },
  google: { address: 'https://generativelanguage.googleapis.com/v1beta/openai' },
  grok: { address: 'https://api.x.ai/v1' },
  groq: { address: 'https://api.groq.com/openai/v1' },
  moonshot: { address: 'https://api.moonshot.ai/v1' },
  mistral: { address: 'https://api.mistral.ai/v1' },
  openai: { address: 'https://api.openai.com/v1' },
  openrouter: { address: 'https://openrouter.ai/api/v1' },
  perplexity: { address: 'https://api.perplexity.ai' },
  alibaba: { address: 'https://dashscope-intl.aliyuncs.com/compatible-mode/v1' },
  zai: { address: 'https://api.z.ai/api/paas/v4' },
};

export const BRAIN_NAMES = {
  'claude-code': 'Claude Code', codex: 'Codex', 'copilot-cli': 'Copilot', gemini: 'Gemini', amp: 'Amp', antigravity: 'Antigravity',
  cline: 'Cline', cursor: 'Cursor', goose: 'Goose', hermes: 'Hermes', kilocode: 'Kilo Code', kimi: 'Kimi', vibe: 'Vibe', openclaw: 'OpenClaw',
  opencode: 'OpenCode', openhands: 'OpenHands', pi: 'Pi', qwen: 'Qwen', anthropic: 'Claude', deepseek: 'DeepSeek', google: 'Gemini',
  grok: 'Grok', groq: 'Groq', moonshot: 'Kimi', mistral: 'Mistral', openai: 'OpenAI', openrouter: 'OpenRouter', perplexity: 'Perplexity',
  alibaba: 'Qwen', zai: 'Z.ai', anythingllm: 'AnythingLLM', jan: 'Jan', lmstudio: 'LM Studio', localai: 'LocalAI', ollama: 'Ollama',
  openwebui: 'Open WebUI', vllm: 'vLLM',
};
