//! Serves the page with the demo agent, or with a real one when started with --agent.

mod agent;
mod pages;

use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::http::header::{HOST, ORIGIN, UPGRADE};
use axum::response::{IntoResponse, Response};
use goose_brain::{Host, KeyFile};
use hyper_util::rt::TokioIo;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::handshake::server::create_response_with_body;
use url::{Position, Url};

use crate::pages::Pages;

struct Server {
    pages: Pages,
    with_agent: bool,
    url: Url,
    /// Whether the goose answers under every address she is opened at.
    any_address: bool,
    password: String,
    host: Host,
}

/// The agents start this program with it to make pictures.
const EASEL: &str = "--easel";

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

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().nth(1).is_some_and(|job| job == EASEL) {
        return Ok(goose_brain::relay()?);
    }
    serve()
}

#[tokio::main]
async fn serve() -> Result<(), Box<dyn Error>> {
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
    let program = std::env::current_exe()?;
    let data = variable("GOOSE_DATA").unwrap_or_else(|| ".".into());
    let server = Server {
        pages,
        with_agent,
        any_address: !password.is_empty() && own_url.is_none(),
        host: Host::server(KeyFile::new(data.into())).with_relay(program.display().to_string(), vec![EASEL.into()]),
        password,
        url,
    };

    let listener = TcpListener::bind((address, port)).await?;
    println!("{}", server.url);
    let app = Router::new().fallback(answer).with_state(Arc::new(server));
    axum::serve(listener, app).await?;
    Ok(())
}

async fn answer(State(server): State<Arc<Server>>, mut request: Request) -> Response {
    let path = server.own(request.uri().path());
    if !server.with_agent || !request.headers().contains_key(UPGRADE) {
        return server.pages.serve(path).await;
    }
    let answer = match create_response_with_body(&request, Body::empty) {
        Ok(answer) if path == "/agent" => answer,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let header = |name| request.headers().get(name).and_then(|v| v.to_str().ok());
    let origin = header(ORIGIN).unwrap_or_default();
    if !server.lets_in(origin, header(HOST).unwrap_or_default()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let upgrade = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        if let Ok(stream) = upgrade.await {
            agent::admit(TokioIo::new(stream), &server.password, &server.host).await;
        }
    });
    answer
}

impl Server {
    /// The path without the folder in GOOSE_URL, which some proxies take off and others leave on.
    fn own<'a>(&self, path: &'a str) -> &'a str {
        let folder = self.url.path().trim_end_matches('/');
        path.strip_prefix(folder).filter(|rest| rest.starts_with('/')).unwrap_or(path)
    }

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
