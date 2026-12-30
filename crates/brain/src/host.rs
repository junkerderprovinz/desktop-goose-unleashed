use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use reqwest::header::HeaderMap;
use reqwest::{Client, ClientBuilder, RequestBuilder, Response, redirect};

use crate::mcp::{Server, Way};
use crate::problem::Problem;
use crate::settings::Id;
use crate::system;

const WORK: &str = "goose-work";

/// Where the keys of the connections lie.
pub trait Secrets: Send + Sync + 'static {
    fn get(&self, id: &str) -> io::Result<Option<String>>;

    /// An empty value forgets the key.
    fn keep(&self, id: &str, value: &str) -> io::Result<()>;
}

/// The machine the work happens on, with the keys to everything it connects to.
#[derive(Clone)]
pub struct Host {
    pub(crate) seat: Seat,
    pub(crate) web: Client,
    /// The same without an end to the waiting.
    pub(crate) patient: Client,
    /// The PATH of the programs, where it is not the one of this process.
    pub(crate) path: Option<OsString>,
    /// What shows the windows of the desk.
    pub(crate) sight: Option<Server>,
    pub(crate) relay: Option<Relay>,
    secrets: Arc<dyn Secrets>,
}

/// How an agent starts the program that calls [`crate::relay`].
#[derive(Clone)]
pub(crate) struct Relay {
    pub command: String,
    pub args: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Seat {
    Server,
    Desk,
}

/// A folder to work in and what the agent hears about the machine.
pub(crate) struct Place {
    pub dir: String,
    pub about: String,
}

/// What a web server answered.
pub(crate) struct Reply {
    pub status: u16,
    pub headers: HeaderMap,
    pub bytes: Vec<u8>,
    pub text: String,
}

impl Host {
    /// A server that takes its tasks from a web page. Work folders lie below the current one.
    pub fn server(secrets: impl Secrets) -> Self {
        let (web, patient) = (built(client().no_proxy().read_timeout(SILENCE)), built(client().no_proxy()));
        Host { seat: Seat::Server, web, patient, path: None, sight: None, relay: None, secrets: Arc::new(secrets) }
    }

    /// The computer the user is sitting at. Work folders lie in the user's home.
    ///
    /// This waits for the login shell to say where the user's programs are.
    pub fn desk(secrets: impl Secrets) -> Self {
        let (web, patient) = (built(client().read_timeout(SILENCE)), built(client()));
        Host { seat: Seat::Desk, web, patient, path: system::login_path(), sight: None, relay: None, secrets: Arc::new(secrets) }
    }

    /// Lets the brains see the windows of this computer through a program that speaks MCP.
    pub fn with_sight(self, command: String, args: Vec<String>, env: Vec<(String, String)>) -> Self {
        let sight = Server { name: "knightsight".into(), way: Way::Program { command, args, env } };
        Host { sight: Some(sight), ..self }
    }

    /// Lets the agents make pictures through a program that calls [`crate::relay`].
    pub fn with_relay(self, command: String, args: Vec<String>) -> Self {
        Host { relay: Some(Relay { command, args }), ..self }
    }

    /// The key typed in, or else the one kept, or else nothing.
    pub(crate) async fn key(&self, id: &Id, typed: &str) -> Result<String, Problem> {
        let id = id.to_string();
        // A connection that was never saved has no id, and the key ring of macOS refuses to look for that.
        if !typed.is_empty() || id.is_empty() {
            return Ok(typed.into());
        }
        Ok(self.secret(id).await?.unwrap_or_default())
    }

    pub(crate) async fn secret(&self, id: String) -> Result<Option<String>, Problem> {
        let secrets = self.secrets.clone();
        blocking(move || Ok(secrets.get(&id)?)).await
    }

    pub(crate) async fn keep(&self, id: String, value: String) -> Result<(), Problem> {
        let secrets = self.secrets.clone();
        blocking(move || Ok(secrets.keep(&id, &value)?)).await
    }

    pub(crate) async fn prepare(&self, folder: &str, far: bool) -> Result<Place, Problem> {
        let host = self.clone();
        let folder = match folder.trim() {
            "" => WORK,
            folder => folder,
        };
        let folder = PathBuf::from(folder);
        blocking(move || {
            let home = std::env::home_dir().unwrap_or_default();
            let dir = match (folder.strip_prefix("~"), host.seat) {
                // No shell sees this folder, so nobody else expands the tilde.
                (Ok(rest), _) => home.join(rest),
                (_, Seat::Server) => std::path::absolute(folder)?,
                (_, Seat::Desk) => home.join(folder),
            };
            std::fs::create_dir_all(&dir)?;
            Ok(Place { about: system::describe(&host, &dir, far), dir: dir.display().to_string() })
        })
        .await
    }
}

pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, Problem> + Send + 'static) -> Result<T, Problem> {
    tokio::task::spawn_blocking(work).await.map_err(Problem::said)?
}

/// How long a server may keep silent.
const SILENCE: Duration = Duration::from_secs(300);

fn client() -> ClientBuilder {
    // Whoever sends a key along decides about every redirect.
    Client::builder()
        .redirect(redirect::Policy::none())
        .user_agent(concat!("desktop-goose-unleashed/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(20))
}

fn built(client: ClientBuilder) -> Client {
    client.build().expect("the HTTP client takes these settings")
}

pub(crate) async fn fetch(request: RequestBuilder) -> reqwest::Result<Reply> {
    whole(request.send().await?).await
}

pub(crate) async fn whole(response: Response) -> reqwest::Result<Reply> {
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let bytes: Vec<u8> = response.bytes().await?.into();
    let text = String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').into();
    Ok(Reply { status, headers, bytes, text })
}

/// The text of a file. One that would only come with holes is refused, or a model would write the holes back.
pub(crate) async fn read(path: &str) -> io::Result<String> {
    let text = decode(tokio::fs::read(path).await?);
    text.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "This file is not UTF-8."))
}

pub(crate) fn decode(bytes: Vec<u8>) -> Option<String> {
    let wide = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = rest.as_chunks().0.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16(&units).ok()
    };
    match &bytes[..] {
        [0xff, 0xfe, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => wide(rest, u16::from_be_bytes),
        _ => String::from_utf8(bytes).ok(),
    }
}

pub(crate) async fn write(path: &str, text: &str) -> io::Result<()> {
    if let Some(folder) = Path::new(path).parent() {
        tokio::fs::create_dir_all(folder).await?;
    }
    tokio::fs::write(path, text).await
}

pub(crate) async fn list(path: &str) -> io::Result<Vec<String>> {
    let mut files = tokio::fs::read_dir(path).await?;
    let mut names = Vec::new();
    while let Some(file) = files.next_entry().await? {
        let mut name = file.file_name().to_string_lossy().into_owned();
        if file.file_type().await?.is_dir() {
            name.push('/');
        }
        names.push(name);
    }
    Ok(names)
}
