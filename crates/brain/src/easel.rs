//! A tool server for the agents with nothing but the brush on it.
//!
//! An agent starts its tool servers itself, so what it starts is only a [`relay`] to the task it works on.

use std::convert::Infallible;
use std::io::{self, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{self, TcpListener};
use tokio::time::{interval, sleep};

use crate::errand::Errand;
use crate::host::Relay;
use crate::job::Ui;
use crate::mcp::{Server, VERSION, Way};
use crate::painter::{self, BRUSH, PURPOSE};
use crate::problem::Problem;
use crate::settings::Brain;

/// How the agents know the server.
pub const NAME: &str = "goose";
const PLACE: &str = "GOOSE_EASEL";
/// Many agents give up on a tool that keeps silent for a minute.
const SIGN_OF_LIFE: Duration = Duration::from_secs(15);

pub struct Easel {
    listener: TcpListener,
    /// Other programs on this computer find the port too, but do not know this.
    token: String,
    calls: AtomicU64,
}

impl Easel {
    pub async fn set_up() -> Result<Self, Problem> {
        let mut secret = [0; 32];
        getrandom::fill(&mut secret).map_err(Problem::said)?;
        let token = secret.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(Easel { listener: TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?, token, calls: AtomicU64::new(1) })
    }

    pub fn server(&self, relay: &Relay) -> Result<Server, Problem> {
        let place = format!("{} {}", self.listener.local_addr()?.port(), self.token);
        let Relay { command, args } = relay.clone();
        Ok(Server { name: NAME.into(), way: Way::Program { command, args, env: vec![(PLACE.into(), place)] } })
    }

    pub async fn serve(&self, painter: &Brain, errand: &Errand, ui: &Ui) -> Infallible {
        let mut guests = FuturesUnordered::new();
        loop {
            tokio::select! {
                guest = self.listener.accept() => match guest {
                    Ok((guest, _)) => guests.push(self.attend(guest, painter, errand, ui)),
                    // Out of sockets for the moment.
                    Err(_) => sleep(Duration::from_millis(100)).await,
                },
                Some(_) = guests.next() => {}
            }
        }
    }

    async fn attend(&self, guest: net::TcpStream, painter: &Brain, errand: &Errand, ui: &Ui) -> io::Result<()> {
        let (heard, mut back) = guest.into_split();
        let mut heard = BufReader::new(heard);
        let mut token = vec![0; self.token.len() + 1];
        heard.read_exact(&mut token).await?;
        if token != format!("{}\n", self.token).as_bytes() {
            return Ok(());
        }
        let mut lines = heard.lines();
        let mut answers = FuturesUnordered::new();
        let mut waiting: Vec<(Value, Value)> = Vec::new();
        let mut clock = interval(SIGN_OF_LIFE);
        let mut signs = 0;
        loop {
            let message = tokio::select! {
                line = lines.next_line() => {
                    let Some(line) = line? else { return Ok(()) };
                    let call: Value = serde_json::from_str(&line).unwrap_or_default();
                    if !call["id"].is_null() {
                        let sign = &call["params"]["_meta"]["progressToken"];
                        if !sign.is_null() {
                            waiting.push((call["id"].clone(), sign.clone()));
                        }
                        answers.push(self.answer(call, painter, errand, ui));
                    }
                    continue;
                }
                Some(answer) = answers.next() => {
                    waiting.retain(|(id, _)| *id != answer["id"]);
                    format!("{answer}\n")
                }
                _ = clock.tick() => {
                    signs += 1;
                    let sign = |(_, token): &(Value, Value)| {
                        let params = json!({ "progressToken": token, "progress": signs });
                        format!("{}\n", json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": params }))
                    };
                    waiting.iter().map(sign).collect()
                }
            };
            back.write_all(message.as_bytes()).await?;
        }
    }

    async fn answer(&self, call: Value, painter: &Brain, errand: &Errand, ui: &Ui) -> Value {
        let params = &call["params"];
        let result = match call["method"].as_str().unwrap_or_default() {
            "initialize" => {
                let version = params["protocolVersion"].as_str().unwrap_or(VERSION);
                let server = json!({ "name": NAME, "version": env!("CARGO_PKG_VERSION") });
                json!({ "protocolVersion": version, "capabilities": { "tools": {} }, "serverInfo": server })
            }
            "ping" => json!({}),
            "tools/list" => {
                json!({ "tools": [{ "name": BRUSH, "description": PURPOSE, "inputSchema": painter::parameters() }] })
            }
            "tools/call" if params["name"] == BRUSH => {
                let made = self.paint(&params["arguments"], painter, errand, ui).await;
                let failed = made.is_err();
                json!({ "content": [{ "type": "text", "text": made.unwrap_or_else(|why| why) }], "isError": failed })
            }
            method => {
                let error = json!({ "code": -32601, "message": format!("Method not found: {method}") });
                return json!({ "jsonrpc": "2.0", "id": call["id"], "error": error });
            }
        };
        json!({ "jsonrpc": "2.0", "id": call["id"], "result": result })
    }

    /// Asks here and not when the agent does, because not every agent asks about its tools.
    async fn paint(&self, input: &Value, painter: &Brain, errand: &Errand, ui: &Ui) -> Result<String, String> {
        let question = format!("picture-{}", self.calls.fetch_add(1, Ordering::Relaxed));
        if let Some(refusal) = ui.confirm(question, painter::action(input)).await.refusal() {
            return Err(refusal);
        }
        painter::paint(painter, input, errand, ui).await.map_err(|problem| problem.text().into())
    }
}

/// Connects the agent that started this program with the task it works on, until one of them is done.
pub fn relay() -> io::Result<()> {
    let place = std::env::var(PLACE).map_err(io::Error::other)?;
    let (port, token) = place.split_once(' ').unwrap_or_default();
    let mut easel = TcpStream::connect((Ipv4Addr::LOCALHOST, port.parse().map_err(io::Error::other)?))?;
    writeln!(easel, "{token}")?;
    let mut back = easel.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin(), &mut easel);
        let _ = easel.shutdown(Shutdown::Write);
    });
    io::copy(&mut back, &mut io::stdout())?;
    Ok(())
}
