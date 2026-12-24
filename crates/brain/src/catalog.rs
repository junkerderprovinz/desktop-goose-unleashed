/// What an agent speaks and how it is kept on the leash.
pub struct Agent {
    pub protocol: Protocol,
    pub env: Option<(&'static str, &'static str)>,
    /// The strictest mode it offers. No task starts when it refuses to enter it.
    pub mode: Option<&'static str>,
    pub at_least: Option<&'static str>,
    /// Whether it takes tool servers from its client.
    pub tools: bool,
}

pub enum Protocol {
    Claude,
    Acp,
    Chat,
}

const ACP: Agent = Agent { protocol: Protocol::Acp, env: None, mode: None, at_least: None, tools: true };

const fn acp(mode: &'static str) -> Agent {
    Agent { mode: Some(mode), ..ACP }
}

/// Everything unknown is a model behind the OpenAI chat API.
pub fn agent(client: &str) -> Agent {
    match client {
        "claude-code" => Agent { protocol: Protocol::Claude, ..ACP },
        "codex" => Agent { env: Some(("INITIAL_AGENT_MODE", "read-only")), ..acp("read-only") },
        // Copilot approved everything by itself over ACP before 1.0.105 (github/copilot-cli#4537).
        "copilot-cli" => Agent { at_least: Some("1.0.105"), ..ACP },
        "gemini" | "amp" | "antigravity" | "hermes" | "kimi" | "qwen" => acp("default"),
        "cline" | "openclaw" | "pi" => Agent { tools: false, ..ACP },
        "goose" => Agent { env: Some(("GOOSE_MODE", "approve")), ..acp("approve") },
        "kilocode" => Agent { env: Some(("KILO_CONFIG_CONTENT", r#"{"permission":{"*":"ask"}}"#)), ..ACP },
        "vibe" => acp("ask"),
        "opencode" => Agent { env: Some(("OPENCODE_CONFIG_CONTENT", r#"{"permission":{"*":"ask"}}"#)), ..ACP },
        "openhands" => acp("always-ask"),
        "cursor" | "own" => ACP,
        _ => Agent { protocol: Protocol::Chat, ..ACP },
    }
}

/// Where a cloud model answers, by the address before /chat/completions.
pub fn cloud(client: &str) -> Option<&'static str> {
    Some(match client {
        "anthropic" => "https://api.anthropic.com/v1",
        "deepseek" => "https://api.deepseek.com",
        "google" => "https://generativelanguage.googleapis.com/v1beta/openai",
        "grok" => "https://api.x.ai/v1",
        "groq" => "https://api.groq.com/openai/v1",
        "moonshot" => "https://api.moonshot.ai/v1",
        "mistral" => "https://api.mistral.ai/v1",
        "openai" => "https://api.openai.com/v1",
        "openrouter" => "https://openrouter.ai/api/v1",
        "perplexity" => "https://api.perplexity.ai",
        "alibaba" => "https://dashscope-intl.aliyuncs.com/compatible-mode/v1",
        "zai" => "https://api.z.ai/api/paas/v4",
        _ => return None,
    })
}
