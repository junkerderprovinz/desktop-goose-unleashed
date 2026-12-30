//! The socket between the page and the brain. Every wish opens one of its own.

use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use goose_brain::{Event, Host, Job, Problem, Verdict, grant, work};
use hyper::upgrade::Upgraded;
use hyper_util::rt::TokioIo;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Bytes, Error, Message};

type Stream = TokioIo<Upgraded>;
type Socket = WebSocketStream<Stream>;

const NORMAL: u16 = 1000;
const LOCKED: u16 = 4401;

const LARGEST_PASSWORD: usize = 4 << 10;
const LARGEST_MESSAGE: usize = 100 << 20;
/// How long somebody may take to send the password.
const DOORSTEP: Duration = Duration::from_secs(10);

/// Proxies hang up on a socket where nothing moves for a minute.
const PULSE: Duration = Duration::from_secs(20);
/// How many pings in a row may stay without an answer.
const MISSED: u32 = 5;
/// The same while a task comes in. Nobody answers in the middle of a message, and files take a while on a slow line.
const LOADING: u32 = 30;

async fn open(stream: Stream, largest: usize) -> Socket {
    let config = WebSocketConfig::default().max_message_size(Some(largest)).max_frame_size(Some(largest));
    WebSocketStream::from_raw_socket(stream, Role::Server, Some(config)).await
}

/// The first message on a socket is the password, the second says what is wanted.
pub async fn admit(stream: Stream, password: &str, host: &Host) {
    /// Passwords are looked at one after the other, or many could be tried side by side.
    static DOOR: Mutex<()> = Mutex::const_new(());
    let mut socket = open(stream, LARGEST_PASSWORD).await;
    let Ok(Some(given)) = timeout(DOORSTEP, hear(&mut socket, MISSED)).await else {
        return;
    };
    let turn = tokio::select! {
        turn = DOOR.lock() => turn,
        () = gone(&mut socket) => return,
    };
    if !same(&given, password.as_bytes()) {
        sleep(Duration::from_secs(1)).await;
        drop(turn);
        return close(socket, LOCKED).await;
    }
    drop(turn);
    if tell(&mut socket, "open".into()).await.is_err() {
        return;
    }
    // The page says nothing more before it has read this, so nothing is lost on the way.
    let mut socket = open(socket.into_inner(), LARGEST_MESSAGE).await;
    let Some(wish) = hear(&mut socket, LOADING).await else {
        return;
    };
    let answer = match serde_json::from_slice::<Value>(&wish) {
        Ok(wish) if wish["wish"] == "work" => match serde_json::from_value(wish) {
            Ok(task) => {
                follow(&mut socket, work(task, host)).await;
                return close(socket, NORMAL).await;
            }
            Err(e) => json!(Problem::said(e)),
        },
        Ok(wish) => tokio::select! {
            answer = grant(wish, host) => answer,
            () = gone(&mut socket) => return,
        },
        Err(e) => json!(Problem::said(e)),
    };
    let _ = tell(&mut socket, answer.to_string()).await;
    close(socket, NORMAL).await;
}

fn same(given: &[u8], password: &[u8]) -> bool {
    Sha256::digest(given).ct_eq(&Sha256::digest(password)).into()
}

/// The page hears every step as it happens, and answers the questions.
async fn follow(socket: &mut Socket, mut job: Job) {
    #[derive(Deserialize)]
    struct Answer {
        id: String,
        ok: bool,
        instead: Option<String>,
    }
    loop {
        tokio::select! {
            event = job.next() => {
                let Some(event) = event else { return };
                let over = matches!(event, Event::Done(_));
                if tell(socket, json!(event).to_string()).await.is_err() || over {
                    return;
                }
            }
            answer = hear(socket, MISSED) => {
                let Some(answer) = answer else { return };
                if let Ok(Answer { id, ok, instead }) = serde_json::from_slice(&answer) {
                    job.answer(&id, Verdict::of(ok, instead));
                }
            }
        }
    }
}

/// The next message, or nothing once the socket is closed or broken or that many pings stayed without an answer.
async fn hear(socket: &mut Socket, most: u32) -> Option<Bytes> {
    let mut missed = 0;
    loop {
        let Ok(message) = timeout(PULSE, socket.next()).await else {
            if missed == most {
                return None;
            }
            missed += 1;
            socket.send(Message::Ping(Bytes::new())).await.ok()?;
            continue;
        };
        missed = 0;
        match message?.ok()? {
            Message::Text(text) => return Some(text.into()),
            Message::Binary(bytes) => return Some(bytes),
            Message::Close(_) => return None,
            _ => {}
        }
    }
}

async fn gone(socket: &mut Socket) {
    while hear(socket, MISSED).await.is_some() {}
}

async fn tell(socket: &mut Socket, text: String) -> Result<(), Error> {
    socket.send(Message::Text(text.into())).await
}

async fn close(mut socket: Socket, code: u16) {
    let frame = CloseFrame { code: code.into(), reason: "".into() };
    if socket.send(Message::Close(Some(frame))).await.is_ok() {
        // Hanging up before the page has answered could cut off what it has not read yet.
        let _ = timeout(Duration::from_secs(30), gone(&mut socket)).await;
    }
}
