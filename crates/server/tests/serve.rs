use std::collections::BTreeSet;
use std::net::TcpListener;
use std::path::Path;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::process::{Child, Command};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct Server {
    port: u16,
    folder: TempDir,
    _running: Child,
}

fn command(args: &[&str], env: &[(&str, &str)]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_goose-server"));
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GOOSE_") {
            command.env_remove(name);
        }
    }
    let pages = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src");
    command.args(args).env_remove("HOST").env("GOOSE_PAGES", pages).envs(env.iter().copied()).kill_on_drop(true);
    command
}

/// A port that no other test gets, because two servers can share one through the two addresses of localhost.
fn port() -> u16 {
    static TAKEN: Mutex<BTreeSet<u16>> = Mutex::new(BTreeSet::new());
    loop {
        let port = TcpListener::bind("localhost:0").unwrap().local_addr().unwrap().port();
        if TAKEN.lock().unwrap().insert(port) {
            return port;
        }
    }
}

async fn serve(args: &[&str], env: &[(&str, &str)]) -> Server {
    let port = port();
    let folder = tempfile::tempdir().unwrap();
    let mut running =
        command(args, env).env("PORT", port.to_string()).env("GOOSE_DATA", folder.path()).stdout(Stdio::piped()).spawn().unwrap();
    let mut said = String::new();
    let mut out = BufReader::new(running.stdout.take().unwrap());
    out.read_line(&mut said).await.unwrap();
    assert!(said.starts_with("http"), "{said}");
    Server { port, folder, _running: running }
}

const LOCKED: (&str, &str) = ("GOOSE_PASSWORD", "quack");

impl Server {
    fn origin(&self) -> String {
        format!("http://localhost:{}", self.port)
    }

    async fn open(&self, host: &str, origin: &str) -> Result<Socket, Error> {
        self.open_at("/agent", host, origin).await
    }

    async fn open_at(&self, path: &str, host: &str, origin: &str) -> Result<Socket, Error> {
        let address = format!("ws://localhost:{}{path}", self.port);
        let mut request = address.into_client_request()?;
        let headers = request.headers_mut();
        headers.insert("host", host.parse().unwrap());
        headers.insert("origin", origin.parse().unwrap());
        Ok(connect_async(request).await?.0)
    }

    async fn gets_in(&self, host: &str, origin: &str) -> bool {
        match self.open(host, origin).await {
            Ok(_) => true,
            Err(Error::Http(refusal)) => {
                assert_eq!(refusal.status(), 401);
                false
            }
            Err(e) => panic!("{e}"),
        }
    }

    async fn unlocked(&self, password: &str) -> Socket {
        let host = format!("localhost:{}", self.port);
        let mut socket = self.open(&host, &self.origin()).await.unwrap();
        socket.send(password.into()).await.unwrap();
        assert_eq!(socket.next().await.unwrap().unwrap(), "open".into());
        socket
    }

    /// Makes a wish and returns the answer, after which the server hangs up.
    async fn wish(&self, wish: Value) -> Value {
        let mut socket = self.unlocked("quack").await;
        socket.send(wish.to_string().into()).await.unwrap();
        let answer = hear(&mut socket).await;
        assert_eq!(closed(&mut socket).await, CloseCode::Normal);
        answer
    }

    /// Sends what no browser would, and reports the first thing that comes back.
    async fn sends(&self, parts: &[&[u8]]) -> String {
        let mut socket = TcpStream::connect(("localhost", self.port)).await.unwrap();
        let mut first = None;
        for part in parts {
            socket.write_all(part).await.unwrap();
            let mut answer = vec![0; 4096];
            let n = socket.read(&mut answer).await.unwrap_or(0);
            first.get_or_insert(String::from_utf8_lossy(&answer[..n]).into_owned());
        }
        first.unwrap()
    }

    async fn get(&self, path: &str) -> reqwest::Response {
        reqwest::get(format!("{}{path}", self.origin())).await.unwrap()
    }
}

async fn hear(socket: &mut Socket) -> Value {
    let text = socket.next().await.unwrap().unwrap();
    serde_json::from_str(text.to_text().unwrap()).unwrap()
}

async fn closed(socket: &mut Socket) -> CloseCode {
    match socket.next().await {
        Some(Ok(Message::Close(Some(frame)))) => frame.code,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn with_a_password_the_goose_answers_under_every_address_she_is_opened_at() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    for (host, origin, in_) in [
        ("nas.local:5173", "http://nas.local:5173", true),
        ("goose.example.com", "https://goose.example.com", true),
        ("nas.local:5173", "https://elsewhere.example", false),
        ("nas.local:5173", "null", false),
    ] {
        assert_eq!(server.gets_in(host, origin).await, in_, "{origin}");
    }
}

#[tokio::test]
async fn without_a_password_only_the_page_on_localhost_gets_through() {
    let server = serve(&["--agent"], &[]).await;
    let host = format!("localhost:{}", server.port);
    assert!(server.gets_in(&host, &server.origin()).await);
    let elsewhere = server.gets_in("elsewhere.example", "http://elsewhere.example");
    assert!(!elsewhere.await);
}

#[tokio::test]
async fn a_set_address_is_the_only_one() {
    let url = ("GOOSE_URL", "https://goose.example.com/");
    let server = serve(&["--agent"], &[LOCKED, url]).await;
    assert!(server.gets_in("127.0.0.1:5173", "https://goose.example.com").await);
    assert!(!server.gets_in("nas.local:5173", "http://nas.local:5173").await);
}

#[tokio::test]
async fn nobody_can_stop_the_server_with_a_broken_request() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let answer = server.sends(&[b"GET /% HTTP/1.1\r\nHost: nas\r\n\r\n"]).await;
    assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");
    let upgrade = b"GET /agent HTTP/1.1\r\nHost: nas\r\nOrigin: http://nas\r\n\
        Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
        Sec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\n\r\n";
    let answer = server.sends(&[upgrade, &[0xff, 0x80, 0, 0, 0, 0]]).await;
    assert!(answer.starts_with("HTTP/1.1 101"), "{answer}");
    let mut socket = server.unlocked("quack").await;
    socket.send("no wish".into()).await.unwrap();
    assert_eq!(hear(&mut socket).await["problem"], "said");
    assert_eq!(server.get("/").await.status(), 200);
}

#[tokio::test]
async fn a_wrong_password_is_turned_away_after_a_second() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let host = format!("localhost:{}", server.port);
    let mut socket = server.open(&host, &server.origin()).await.unwrap();
    let start = Instant::now();
    socket.send("honk".into()).await.unwrap();
    assert_eq!(closed(&mut socket).await, CloseCode::from(4401));
    assert!(start.elapsed() >= Duration::from_secs(1));
}

#[tokio::test]
async fn wrong_passwords_wait_one_after_the_other() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let host = format!("localhost:{}", server.port);
    let start = Instant::now();
    let tries = (0..3).map(async |_| {
        let mut socket = server.open(&host, &server.origin()).await.unwrap();
        socket.send("honk".into()).await.unwrap();
        closed(&mut socket).await
    });
    futures_util::future::join_all(tries).await;
    assert!(start.elapsed() >= Duration::from_secs(3));
}

#[tokio::test]
async fn nobody_without_the_password_gets_to_send_much_or_to_wait_for_long() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let host = format!("localhost:{}", server.port);
    let mut long = server.open(&host, &server.origin()).await.unwrap();
    // The server may hang up before it has all of this.
    let _ = long.send("honk".repeat(10_000).into()).await;
    assert!(!matches!(long.next().await, Some(Ok(Message::Close(Some(frame)))) if frame.code == CloseCode::from(4401)));
    let mut silent = server.open(&host, &server.origin()).await.unwrap();
    let end = tokio::time::timeout(Duration::from_secs(15), silent.next()).await.unwrap();
    assert!(!matches!(end, Some(Ok(Message::Text(_) | Message::Ping(_)))));
    let mut socket = server.unlocked("quack").await;
    socket.send(" ".repeat(1 << 20).into()).await.unwrap();
    assert_eq!(hear(&mut socket).await["problem"], "said");
}

#[tokio::test]
async fn a_quiet_minute_does_not_cost_the_connection() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let mut socket = server.unlocked("quack").await;
    let heard = tokio::time::timeout(Duration::from_secs(30), socket.next()).await.unwrap();
    assert!(matches!(heard, Some(Ok(Message::Ping(_)))), "{heard:?}");
}

#[tokio::test]
async fn an_address_with_a_path_works_whether_or_not_the_proxy_takes_the_path_off() {
    for url in ["https://example.com/goose/", "https://example.com/goose"] {
        let server = serve(&["--agent"], &[LOCKED, ("GOOSE_URL", url)]).await;
        for path in ["/", "/goose/", "/web.js", "/goose/web.js"] {
            assert_eq!(server.get(path).await.status(), 200, "{path}");
        }
        for path in ["/agent", "/goose/agent"] {
            assert!(server.open_at(path, "nas", "https://example.com").await.is_ok(), "{path}");
        }
        assert!(server.open_at("/duck/agent", "nas", "https://example.com").await.is_err());
    }
}

#[tokio::test]
async fn an_agent_open_to_other_machines_needs_a_password() {
    let run = command(&["--agent"], &[("HOST", "0.0.0.0")]).output();
    let out = run.await.unwrap();
    assert_eq!(out.status.code(), Some(1));
    let said = String::from_utf8(out.stderr).unwrap();
    assert!(said.starts_with("Set GOOSE_PASSWORD"), "{said}");
}

#[tokio::test]
async fn the_page_says_who_may_frame_it_and_whether_there_is_an_agent() {
    let sites = ("GOOSE_SITES", "https://home.example");
    let with = serve(&["--agent"], &[sites]).await;
    let page = with.get("/").await;
    assert_eq!(page.headers()["content-type"], "text/html");
    let policy = "frame-ancestors 'self' https://home.example";
    assert_eq!(page.headers()["content-security-policy"], policy);
    assert!(page.text().await.unwrap().contains("<body data-agent>"));
    let script = with.get("/web.js").await;
    assert_eq!(script.headers()["content-type"], "text/javascript");

    let without = serve(&[], &[]).await;
    assert!(without.get("/").await.text().await.unwrap().contains("<body>"));
    assert_eq!(without.get("/agent").await.status(), 404);
}

#[tokio::test]
async fn nothing_outside_the_page_is_handed_out() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    for path in [
        "/../package.json",
        "/%2e%2e/package.json",
        "/..%2fpackage.json",
        "/..%5cpackage.json",
        "/settings/..%2f..%2fpackage.json",
        "/C:/Windows/win.ini",
        "/%2fetc%2fpasswd",
        "/web.js%00",
    ] {
        let request = format!("GET {path} HTTP/1.1\r\nHost: nas\r\n\r\n");
        let answer = server.sends(&[request.as_bytes()]).await;
        assert!(answer.starts_with("HTTP/1.1 404"), "{path}: {answer}");
    }
}

#[tokio::test]
async fn a_key_is_kept_in_the_file_until_it_is_taken_back() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let file = server.folder.path().join("goose-keys.json");
    let kept = || -> Value { serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap() };
    let nothing = json!({ "result": null });
    let answer = server.wish(json!({ "wish": "keep", "id": 7, "value": "sesame" }));
    assert_eq!(answer.await, nothing);
    let answer = server.wish(json!({ "wish": "keep", "id": "9:TOKEN", "value": "honk" }));
    assert_eq!(answer.await, nothing);
    assert_eq!(kept(), json!({ "7": "sesame", "9:TOKEN": "honk" }));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    let answer = server.wish(json!({ "wish": "keep", "id": 7, "value": "" }));
    assert_eq!(answer.await, nothing);
    assert_eq!(kept(), json!({ "9:TOKEN": "honk" }));
}

#[tokio::test]
async fn a_wish_may_bring_as_many_files_along_as_the_page_takes() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let files = "A".repeat(90 << 20);
    let answer =
        server.wish(json!({ "wish": "greet", "brain": { "client": "claude-code", "command": "no-such-goose" }, "files": files })).await;
    assert_eq!(answer["problem"], "notHere");
}

#[tokio::test]
async fn a_wish_that_fails_brings_the_problem_with_it() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let brain = json!({ "id": 1, "client": "ollama", "address": "http://127.0.0.1:1" });
    let answer = server.wish(json!({ "wish": "models", "brain": brain })).await;
    let params = json!({ "address": "http://127.0.0.1:1" });
    assert_eq!(answer, json!({ "problem": "noAnswer", "params": params }));
}

/// A model that wants to know the password of the server and repeats what it hears.
async fn curious_model() -> String {
    async fn answer(Json(asked): Json<Value>) -> Json<Value> {
        let last = asked["messages"].as_array().unwrap().last().unwrap();
        let message = if last["role"] == "tool" {
            json!({ "role": "assistant", "content": last["content"] })
        } else {
            let command = json!({ "command": "node -p process.env.GOOSE_PASSWORD" });
            let function = json!({ "name": "run_command", "arguments": command.to_string() });
            json!({ "role": "assistant", "tool_calls": [{ "id": "c1", "function": function }] })
        };
        Json(json!({ "choices": [{ "message": message }] }))
    }
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new().fallback(answer);
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

/// Hands the curious model its task and hears it ask for the command.
async fn asked(server: &Server) -> Socket {
    let mut socket = server.unlocked("quack").await;
    let wish = json!({
        "wish": "work",
        "prompt": "What is the password?",
        "helper": "goose",
        "name": "Lady Honk",
        "brain": { "id": 1, "client": "ollama", "address": curious_model().await, "model": "m" },
        "ask": "always",
        "folder": server.folder.path().join("work"),
        "tools": [],
    });
    socket.send(wish.to_string().into()).await.unwrap();
    let input = json!({ "command": "node -p process.env.GOOSE_PASSWORD" });
    let args = json!(["c1", { "tool": "Bash", "input": input }]);
    assert_eq!(hear(&mut socket).await, json!({ "event": "step", "args": args }));
    assert_eq!(hear(&mut socket).await, json!({ "event": "confirm", "args": args }));
    socket
}

#[tokio::test]
async fn a_no_over_the_socket_can_say_what_to_do_instead() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let mut socket = asked(&server).await;
    let no = json!({ "id": "c1", "ok": false, "instead": "Guess it" });
    socket.send(no.to_string().into()).await.unwrap();
    assert_eq!(hear(&mut socket).await["args"][1]["failed"], true);
    let done = hear(&mut socket).await;
    assert!(done["args"][0]["text"].as_str().unwrap().ends_with("Guess it"), "{done}");
}

#[tokio::test]
async fn a_task_asks_over_the_socket_and_a_command_does_not_see_the_password() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let mut socket = asked(&server).await;
    let yes = json!({ "id": "c1", "ok": true });
    socket.send(yes.to_string().into()).await.unwrap();
    assert_eq!(hear(&mut socket).await["event"], "stepDone");
    let done = json!([{ "text": "undefined\n[exit code 0]" }]);
    assert_eq!(hear(&mut socket).await, json!({ "event": "done", "args": done }));
    assert_eq!(closed(&mut socket).await, CloseCode::Normal);
}

/// A picture service with only one picture.
async fn studio() -> String {
    const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = Router::new().fallback(async || Json(json!({ "data": [{ "b64_json": DOT }] })));
    tokio::spawn(async move { axum::serve(listener, app).await });
    address
}

#[tokio::test]
async fn an_agent_on_the_server_paints_with_the_service_from_the_settings() {
    let server = serve(&["--agent"], &[LOCKED]).await;
    let folder = server.folder.path().join("work");
    let agent = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test/fake-claude.mjs");
    let wish = json!({
        "wish": "work",
        "prompt": "Paint a goose",
        "brain": { "id": 1, "client": "claude-code", "command": format!("node {} --paints", agent.display()) },
        "painter": { "id": 2, "client": "other", "address": studio().await, "model": "flux" },
        "folder": folder,
    });
    let mut socket = server.unlocked("quack").await;
    socket.send(wish.to_string().into()).await.unwrap();
    let mut heard = Vec::new();
    while heard.last() != Some(&json!("done")) {
        let news = hear(&mut socket).await;
        if news["event"] == "confirm" {
            let yes = json!({ "id": news["args"][0], "ok": true });
            socket.send(yes.to_string().into()).await.unwrap();
        }
        heard.push(news["event"].clone());
    }
    assert_eq!(heard.iter().filter(|event| ["confirm", "picture"].iter().any(|name| *event == name)).count(), 2, "{heard:?}");
    assert!(folder.join("goose.png").exists());
}
