//! Pictures from a service of their own, because many models that talk cannot paint.

use std::fs::OpenOptions;
use std::io::{self, Cursor, Write};
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use image::{DynamicImage, ImageFormat, ImageReader};
use regex::Regex;
use reqwest::Response;
use serde_json::{Value, json};
use tokio::time::timeout;
use url::Url;

use crate::catalog::cloud;
use crate::chat;
use crate::errand::Errand;
use crate::host::{Host, blocking};
use crate::job::{Action, Ui};
use crate::problem::Problem;
use crate::settings::Brain;

/// The tool, as a brain knows it.
pub const BRUSH: &str = "make_picture";
pub const PURPOSE: &str = "Make a picture from a description. It is saved in the work folder and the user sees it at once. \
    Most services charge for every picture, so make only what the user asked for.";

/// A large model on a machine at home takes its time.
const PATIENCE: Duration = Duration::from_mins(10);
const MEGABYTES: usize = 40;
const LARGEST: usize = MEGABYTES << 20;
/// The longest side of the picture in the bubble.
const SHOWN: u32 = 800;
/// What a service may not know, so it is left out once one complains about it.
const OPTIONAL: [&str; 3] = ["response_format", "size", "aspect_ratio"];

pub fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "prompt": { "type": "string", "description": "Everything the picture shall show, and in what style." },
            "shape": { "type": "string", "enum": ["square", "landscape", "portrait"], "description": "Leave it out if any will do." },
        },
        "required": ["prompt"],
    })
}

pub fn action(input: &Value) -> Action {
    Action::Tool { tool: "Picture".into(), input: json!({ "prompt": input["prompt"] }) }
}

/// Has the service make a picture, shows it and returns what the brain hears about it.
pub async fn paint(painter: &Brain, input: &Value, errand: &Errand, ui: &Ui) -> Result<String, Problem> {
    let host = &errand.host;
    let prompt = input["prompt"].as_str().filter(|prompt| !prompt.trim().is_empty());
    let prompt = prompt.ok_or_else(|| Problem::said("The argument prompt is missing."))?;
    let painter = Brain { key: host.key(&painter.id, &painter.key).await?, ..painter.clone() };
    let painted = timeout(PATIENCE, order(&painter, host, wanted(&painter, prompt, &input["shape"])));
    let late = |_| Problem::said(format!("The picture was not ready after {} minutes.", PATIENCE.as_secs() / 60));
    let bytes = painted.await.map_err(late)??;

    let (dir, name) = (errand.place.dir.clone(), title(prompt));
    let (file, url) = blocking(move || {
        let (ending, url) = look(&bytes)?;
        Ok((save(Path::new(&dir), &name, ending, &bytes)?, url))
    })
    .await?;
    ui.picture(&file, url);
    Ok(format!("Saved as {file} in the work folder. The user already sees the picture, so do not link it."))
}

/// The request, in the words each service has for the same thing.
fn wanted(painter: &Brain, prompt: &str, shape: &Value) -> Value {
    let mut body = json!({});
    if !painter.model.is_empty() {
        body["model"] = painter.model.as_str().into();
    }
    body["prompt"] = prompt.into();
    // OpenAI turns the field down and always sends the picture itself.
    if painter.client != "openai" {
        body["response_format"] = "b64_json".into();
    }
    let (size, ratio) = match shape.as_str() {
        Some("square") => ("1024x1024", "1:1"),
        Some("landscape") => ("1536x1024", "3:2"),
        Some("portrait") => ("1024x1536", "2:3"),
        _ => return body,
    };
    match painter.client.as_str() {
        "google" => body["prompt"] = format!("{prompt}\n\nAspect ratio: {ratio}").into(),
        "grok" | "openrouter" => body["aspect_ratio"] = ratio.into(),
        _ => body["size"] = size.into(),
    }
    body
}

async fn order(painter: &Brain, host: &Host, mut body: Value) -> Result<Vec<u8>, Problem> {
    let answer = loop {
        let problem = match submit(painter, host, &body).await {
            Ok(answer) => break answer,
            Err(problem) => problem,
        };
        let refused = matches!(chat::status(&problem), Some(400 | 422));
        let unknown = OPTIONAL.iter().find(|name| refused && !body[**name].is_null() && problem.text().contains(**name));
        let Some(name) = unknown else { return Err(problem) };
        body.as_object_mut().unwrap().remove(*name);
    };
    let made = |name: &str| answer["data"][0][name].as_str().filter(|made| !made.is_empty());
    let url = made("url");
    let packed = url.and_then(|url| url.strip_prefix("data:")?.split_once(";base64,")).map(|(_, data)| data);
    match (made("b64_json").or(packed), url) {
        (Some(data), _) => BASE64_STANDARD.decode(data).map_err(|_| broken()),
        (_, Some(url)) => fetch(painter, host, url).await,
        _ => Err(Problem::said("The picture service answered without a picture.")),
    }
}

async fn submit(painter: &Brain, host: &Host, body: &Value) -> Result<Value, Problem> {
    let response = chat::send(painter, host, "/images/generations", Some(body)).await.map_err(|_| silent())?;
    let status = response.status().as_u16();
    // Base64 makes four characters out of three bytes.
    let text = String::from_utf8_lossy(&gather(response, LARGEST / 3 * 4 + 4096).await?).into_owned();
    let answer: Value = serde_json::from_str(&text).unwrap_or_default();
    // Some pass on the failure of another server as a success.
    if status < 300 && answer["error"].is_null() {
        return Ok(answer);
    }
    if status == 401 {
        return Err(Problem::said("The picture service does not accept the key."));
    }
    let said: String = chat::complaint(&text).trim_matches(['"', ' ', '\n']).chars().take(500).collect();
    let said = if said.is_empty() || said.starts_with('<') { format!("error {status}") } else { said };
    Err(Problem::said(format!("The picture service refused: {said}")).with("status", status))
}

/// Gets a picture the service only links to. An answer must not send us, or the key, to anybody else.
async fn fetch(painter: &Brain, host: &Host, url: &str) -> Result<Vec<u8>, Problem> {
    let base = Url::parse(chat::base(painter))?;
    let url = base.join(url)?;
    if url.origin() != base.origin() {
        return Err(Problem::said("The picture service only sent a link to another server, and that is not followed."));
    }
    let mut request = host.web.get(url);
    if !painter.key.is_empty() {
        request = request.bearer_auth(&painter.key);
    }
    gather(request.send().await.map_err(|_| silent())?, LARGEST).await
}

async fn gather(mut response: Response, most: usize) -> Result<Vec<u8>, Problem> {
    let mut bytes = Vec::new();
    while let Some(piece) = response.chunk().await.map_err(|_| silent())? {
        bytes.extend_from_slice(&piece);
        if bytes.len() > most {
            return Err(Problem::said(format!("The picture is larger than {MEGABYTES} MB.")));
        }
    }
    Ok(bytes)
}

fn silent() -> Problem {
    Problem::said("The picture service does not answer.")
}

fn broken() -> Problem {
    Problem::said("The picture service sent a picture that cannot be opened.")
}

/// The ending a picture deserves, and a small one for the bubble that holds itself in its address.
fn look(bytes: &[u8]) -> Result<(&'static str, String), Problem> {
    let format = image::guess_format(bytes).ok();
    let (format, ending) = match format {
        Some(format @ ImageFormat::Png) => (format, "png"),
        Some(format @ ImageFormat::Jpeg) => (format, "jpg"),
        Some(format @ ImageFormat::WebP) => (format, "webp"),
        _ => return Err(Problem::said("The picture service sent something other than a PNG, JPEG or WebP picture.")),
    };
    let mut picture = ImageReader::with_format(Cursor::new(bytes), format).decode().map_err(|_| broken())?;
    if picture.width().max(picture.height()) > SHOWN {
        picture = picture.thumbnail(SHOWN, SHOWN);
    }
    let (picture, format, mime) = if picture.color().has_alpha() {
        (DynamicImage::from(picture.to_rgba8()), ImageFormat::Png, "image/png")
    } else {
        (DynamicImage::from(picture.to_rgb8()), ImageFormat::Jpeg, "image/jpeg")
    };
    let mut small = Cursor::new(Vec::new());
    picture.write_to(&mut small, format).map_err(Problem::said)?;
    Ok((ending, format!("data:{mime};base64,{}", BASE64_STANDARD.encode(small.into_inner()))))
}

/// The first words of what was asked for, as a name for the file.
fn title(prompt: &str) -> String {
    let words = prompt.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
    let name: String = words.take(6).collect::<Vec<_>>().join("-").to_lowercase().chars().take(48).collect();
    if name.is_empty() { "picture".into() } else { name }
}

/// Saves the picture next to whatever has its name already.
fn save(dir: &Path, name: &str, ending: &str, bytes: &[u8]) -> io::Result<String> {
    let mut file = format!("{name}.{ending}");
    let mut count = 1;
    let mut open = loop {
        match OpenOptions::new().write(true).create_new(true).open(dir.join(&file)) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                count += 1;
                file = format!("{name}-{count}.{ending}");
            }
            open => break open?,
        }
    };
    if let Err(e) = open.write_all(bytes) {
        drop(open);
        let _ = std::fs::remove_file(dir.join(&file));
        return Err(e);
    }
    Ok(file)
}

/// The models of a service that paint, as far as it tells. Nothing is painted for that.
pub async fn painters(painter: &Brain, host: &Host) -> Result<Vec<String>, Problem> {
    static PAINTS: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)image|dall-e").unwrap());
    let painter = Brain { key: host.key(&painter.id, &painter.key).await?, ..painter.clone() };
    let mut path = "/models";
    if painter.client == "openrouter" {
        // It shows its models to everybody, so the list says nothing about the key.
        chat::ask(&painter, host, "/key", None).await?;
        path = "/images/models";
    }
    let list = match chat::ask(&painter, host, path, None).await {
        Err(problem) if chat::has_no_list(&problem) => return Ok(Vec::new()),
        list => list?,
    };
    let sorted = path == "/models" && cloud(&painter.client).is_some();
    Ok(chat::names(&list).filter(|name| !sorted || PAINTS.is_match(name)).map(Into::into).collect())
}
