//! The tools the settings offer ready to use, and what starts them.

use std::sync::LazyLock;

use regex::Regex;

use crate::host::Host;
use crate::mcp::{Server, Way};
use crate::paths::words;
use crate::problem::Problem;
use crate::program::Env;
use crate::settings::Tool;

fn mail_server(env: &mut Env, kind: &str, address: &str, secure: &str) {
    let mut put = |name: &str, value: &str| {
        env.push((format!("MCP_EMAIL_SERVER_{kind}_{name}"), value.into()));
    };
    let mut parts = address.trim().split(':');
    put("HOST", parts.next().unwrap_or_default());
    if let Some(port) = parts.next().filter(|p| !p.is_empty()) {
        put("PORT", port);
        if port != secure {
            put("SSL", "false");
            put("START_SSL", "true");
        }
    }
}

fn mail(tool: &Tool, key: String) -> Env {
    let mut env: Env = [
        ("EMAIL_ADDRESS", tool.email.trim()),
        ("PASSWORD", &key),
        ("ALLOWED_RECIPIENTS", &tool.write_to),
        // A file of the goose's own, so accounts somebody set up for another program stay out of it.
        ("CONFIG_PATH", ".goose-mail.toml"),
    ]
    .map(|(name, value)| (format!("MCP_EMAIL_SERVER_{name}"), value.into()))
    .into();
    mail_server(&mut env, "IMAP", &tool.imap, "993");
    mail_server(&mut env, "SMTP", &tool.smtp, "465");
    env
}

/// Turns a tool of the settings into the server behind it, with its keys.
pub async fn unfold(tool: &Tool, host: &Host) -> Result<Server, Problem> {
    let key = || host.key(&tool.id, &tool.key);
    let way = match tool.client.as_str() {
        "mail" => program("uvx mcp-email-server@latest stdio", mail(tool, key().await?)),
        "browser" => program("npx -y @playwright/mcp@latest", Env::new()),
        "github" => Way::Address { address: "https://api.githubcopilot.com/mcp/".into(), key: key().await? },
        _ if tool.command.is_empty() => Way::Address { address: tool.address.clone(), key: key().await? },
        _ => program(&tool.command, asked(tool, host).await?),
    };
    let name = if tool.name.is_empty() { &tool.client } else { &tool.name };
    Ok(Server { name: plain(name), way })
}

async fn asked(tool: &Tool, host: &Host) -> Result<Env, Problem> {
    let mut env = Env::new();
    for ask in &tool.asks {
        let value = if ask.secret {
            // Each tool can have several, so the name is part of where one lies.
            host.secret(format!("{}:{}", tool.id, ask.name)).await?
        } else {
            tool.env.get(&ask.name).cloned()
        };
        if let Some(value) = value.filter(|v| !v.is_empty()) {
            env.push((ask.name.clone(), value));
        }
    }
    Ok(env)
}

fn program(line: &str, env: Env) -> Way {
    let mut words = words(line);
    // Windows starts npx and its kind only through its shell.
    if cfg!(windows) {
        words.splice(0..0, ["cmd".into(), "/c".into()]);
    }
    let args = words.split_off(1.min(words.len()));
    Way::Program { command: words.pop().unwrap_or_default(), args, env }
}

// Agents take only simple names for a server.
fn plain(name: &str) -> String {
    static OTHER: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^A-Za-z0-9_-]+").unwrap());
    OTHER.replace_all(name, "-").into_owned()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::{Value, json};

    use super::*;
    use crate::tests::Keys;

    async fn way<const N: usize>(tool: Value, keys: [(&str, &str); N]) -> Way {
        let tool = serde_json::from_value(tool).unwrap();
        let host = Host::server(Keys::with(keys));
        unfold(&tool, &host).await.unwrap().way
    }

    async fn program_of<const N: usize>(tool: Value, keys: [(&str, &str); N]) -> (String, HashMap<String, String>) {
        let Way::Program { command, args, env } = way(tool, keys).await else {
            panic!("not a program");
        };
        let line = [vec![command], args].concat().join(" ");
        (line, env.into_iter().collect())
    }

    #[tokio::test]
    async fn a_mailbox_becomes_a_mail_server_with_the_password_in_its_environment() {
        let mail = json!({
            "id": 7,
            "client": "mail",
            "email": "lady@honk.example",
            "imap": "imap.honk.example",
            "smtp": "smtp.honk.example",
            "writeTo": "booh@honk.example, *@pond.example",
        });
        let (line, env) = program_of(mail, [("7", "sesame")]).await;
        assert!(line.ends_with("uvx mcp-email-server@latest stdio"));
        for (name, value) in [
            ("EMAIL_ADDRESS", "lady@honk.example"),
            ("PASSWORD", "sesame"),
            ("IMAP_HOST", "imap.honk.example"),
            ("SMTP_HOST", "smtp.honk.example"),
            ("ALLOWED_RECIPIENTS", "booh@honk.example, *@pond.example"),
        ] {
            assert_eq!(env[&format!("MCP_EMAIL_SERVER_{name}")], value);
        }
        assert!(!env.contains_key("MCP_EMAIL_SERVER_SMTP_PORT"));
    }

    #[tokio::test]
    async fn a_port_behind_the_outgoing_server_means_starttls_on_that_port() {
        let mail = json!({
            "id": 7,
            "client": "mail",
            "email": "a@b.example",
            "imap": "i",
            "smtp": "smtp.b.example:587",
        });
        let (_, env) = program_of(mail, []).await;
        for (name, value) in [
            ("SMTP_HOST", "smtp.b.example"),
            ("SMTP_PORT", "587"),
            ("SMTP_SSL", "false"),
            ("SMTP_START_SSL", "true"),
            ("ALLOWED_RECIPIENTS", ""),
        ] {
            assert_eq!(env[&format!("MCP_EMAIL_SERVER_{name}")], value);
        }
    }

    #[tokio::test]
    async fn what_a_found_tool_asks_for_reaches_its_environment_secrets_from_the_safe() {
        let found = json!({
            "id": 9,
            "client": "found",
            "command": "npx -y notes@1",
            "env": { "VAULT": "/notes", "EMPTY": "" },
            "asks": [{ "name": "VAULT" }, { "name": "EMPTY" }, { "name": "TOKEN", "secret": true }],
        });
        let (_, env) = program_of(found, [("9:TOKEN", "sesame")]).await;
        let wanted = [("VAULT", "/notes"), ("TOKEN", "sesame")];
        assert_eq!(env, wanted.map(|(n, v)| (n.into(), v.into())).into());
    }

    #[tokio::test]
    async fn github_is_reached_at_its_own_address_with_the_key() {
        let github = json!({ "id": 3, "client": "github" });
        let Way::Address { address, key } = way(github, [("3", "sesame")]).await else {
            panic!("not an address");
        };
        assert_eq!(address, "https://api.githubcopilot.com/mcp/");
        assert_eq!(key, "sesame");
    }
}
