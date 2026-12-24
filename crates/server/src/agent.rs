//! The socket between the page and the brain. Every wish opens one of its own.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use goose_brain::{Event, Host, Job, Problem, grant, work};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const NORMAL: u16 = 1000;
const LOCKED: u16 = 4401;

/// The first message on a socket is the password, the second says what is wanted.
pub async fn admit(mut socket: WebSocket, password: &str, host: &Host) {
    let Some(given) = hear(&mut socket).await else {
        return;
    };
    if !same(&given, password.as_bytes()) {
        tokio::time::sleep(Duration::from_secs(1)).await;
        return close(socket, LOCKED).await;
    }
    if tell(&mut socket, "open".into()).await.is_err() {
        return;
    }
    let Some(wish) = hear(&mut socket).await else {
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
async fn follow(socket: &mut WebSocket, mut job: Job) {
    #[derive(Deserialize)]
    struct Answer {
        id: String,
        ok: bool,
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
            answer = hear(socket) => {
                let Some(answer) = answer else { return };
                if let Ok(Answer { id, ok }) = serde_json::from_slice(&answer) {
                    job.answer(&id, ok);
                }
            }
        }
    }
}

/// The next message, or nothing once the socket is closed or broken.
async fn hear(socket: &mut WebSocket) -> Option<Bytes> {
    loop {
        match socket.recv().await?.ok()? {
            Message::Text(text) => return Some(text.into()),
            Message::Binary(bytes) => return Some(bytes),
            Message::Close(_) => return None,
            Message::Ping(_) | Message::Pong(_) => {}
        }
    }
}

async fn gone(socket: &mut WebSocket) {
    while hear(socket).await.is_some() {}
}

async fn tell(socket: &mut WebSocket, text: String) -> Result<(), axum::Error> {
    socket.send(Message::Text(text.into())).await
}

async fn close(mut socket: WebSocket, code: u16) {
    let frame = CloseFrame { code, reason: "".into() };
    if socket.send(Message::Close(Some(frame))).await.is_ok() {
        // Hanging up before the page has answered could cut off what it has not read yet.
        let _ = tokio::time::timeout(Duration::from_secs(30), gone(&mut socket)).await;
    }
}
