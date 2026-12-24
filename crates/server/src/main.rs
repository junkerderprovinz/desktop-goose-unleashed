//! Serves the page with the demo agent, or with a real one when started with --agent.

mod agent;
mod keys;
mod pages;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{FromRequestParts, Request, State};
use axum::http::StatusCode;
use axum::http::header::{HOST, ORIGIN, UPGRADE};
use axum::response::{IntoResponse, Response};
use goose_brain::Host;
use tokio::net::TcpListener;
use url::{Position, Url};

use crate::keys::KeyFile;
use crate::pages::Pages;

const LARGEST_MESSAGE: usize = 100 << 20;

struct Server {
    pages: Pages,
    with_agent: bool,
    url: Url,
    /// Whether the goose answers under every address she is opened at.
    any_address: bool,
    password: String,
    host: Host,
}

fn variable(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The folders after --pages or in GOOSE_PAGES, written like a PATH. In the repository the goose
/// herself lies beside the page, because the desktop takes all of `src/` along and has no use for her.
fn pages_folders() -> Vec<PathBuf> {
    let mut args = std::env::args_os().skip_while(|a| a != "--pages");
    match args.nth(1).or_else(|| std::env::var_os("GOOSE_PAGES")) {
        Some(folders) => std::env::split_paths(&folders).collect(),
        None => vec!["src".into(), "target/pages".into()],
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let port = variable("PORT").and_then(|p| p.parse().ok());
    let port: u16 = port.filter(|p| *p != 0).unwrap_or(5173);
    let own_url = variable("GOOSE_URL");
    let here = format!("http://localhost:{port}/");
    let url = Url::parse(own_url.as_deref().unwrap_or(&here))?;
    let with_agent = std::env::args().any(|a| a == "--agent");
    let password = variable("GOOSE_PASSWORD").unwrap_or_default();
    let address = variable("HOST").unwrap_or_else(|| "localhost".into());
    if with_agent && address != "localhost" && password.is_empty() {
        eprintln!("Set GOOSE_PASSWORD before opening the agent to other machines.");
        std::process::exit(1);
    }

    let folders = pages_folders();
    let sites = variable("GOOSE_SITES").unwrap_or_default();
    let pages = Pages::new(&folders, with_agent, &sites).map_err(|e| format!("The pages are not in {folders:?}: {e}"))?;
    let data = variable("GOOSE_DATA").unwrap_or_else(|| ".".into());
    let server = Server {
        pages,
        with_agent,
        any_address: !password.is_empty() && own_url.is_none(),
        host: Host::server(KeyFile::new(data.into())),
        password,
        url,
    };

    let listener = TcpListener::bind((address, port)).await?;
    println!("{}", server.url);
    let app = Router::new().fallback(answer).with_state(Arc::new(server));
    axum::serve(listener, app).await?;
    Ok(())
}

async fn answer(State(server): State<Arc<Server>>, request: Request) -> Response {
    if !server.with_agent || !request.headers().contains_key(UPGRADE) {
        return server.pages.serve(request.uri().path()).await;
    }
    let (mut parts, _) = request.into_parts();
    let upgrade = match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
        Ok(upgrade) => upgrade,
        Err(refusal) => return refusal.into_response(),
    };
    if parts.uri.path() != format!("{}agent", server.url.path()) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let header = |name| parts.headers.get(name).and_then(|v| v.to_str().ok());
    let origin = header(ORIGIN).unwrap_or_default();
    if !server.lets_in(origin, header(HOST).unwrap_or_default()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    upgrade.max_message_size(LARGEST_MESSAGE).max_frame_size(LARGEST_MESSAGE).on_upgrade(async move |socket| {
        agent::admit(socket, &server.password, &server.host).await;
    })
}

impl Server {
    // Any website can open a socket to localhost, so only the goose's own page gets through.
    // A page may point its own name at this machine too, and then only the password keeps it out.
    fn lets_in(&self, origin: &str, host: &str) -> bool {
        if self.any_address {
            let origin = Url::parse(origin);
            origin.is_ok_and(|o| &o[Position::BeforeHost..Position::AfterPort] == host)
        } else {
            origin == self.url.origin().ascii_serialization()
        }
    }
}
