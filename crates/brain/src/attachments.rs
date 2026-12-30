//! The files that come along with a task. A brain finds them in a folder beside its work.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use regex::Regex;

use crate::host::decode;
use crate::paths::inside;
use crate::problem::Problem;
use crate::settings::Parcel;

const FOLDER: &str = "attachments";
/// In bytes. Most systems allow 255, and a number may still follow.
const LONGEST: usize = 120;

pub struct Attachment {
    pub name: String,
    kind: String,
    /// Where it lies, unless the brain would look for it on another machine.
    pub path: Option<String>,
    /// What it says, if it is a text.
    pub text: Option<String>,
}

/// Unpacks what came along, and puts it into the work folder if there is one.
pub fn unpack(files: Vec<Parcel>, dir: Option<&str>) -> Result<Vec<Attachment>, Problem> {
    let unpacked = files.into_iter().map(|Parcel { name, kind, data }| {
        let lost = |why: String| Problem::new("notKept").with("file", &name[..]).with("text", why);
        let bytes = BASE64_STANDARD.decode(data).map_err(|e| lost(e.to_string()))?;
        let name = safe(&name);
        let path = dir.map(|dir| store(dir, &name, &bytes)).transpose().map_err(|e| lost(e.to_string()))?;
        let path = path.map(|path| path.display().to_string());
        let text = decode(bytes).filter(|text| !text.contains('\0'));
        Ok(Attachment { name, kind, path, text })
    });
    unpacked.collect()
}

fn store(dir: &str, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    let folder = Path::new(dir).join(FOLDER);
    if !inside(dir, FOLDER) {
        return Err(io::Error::other(format!("{} leads out of the work folder.", folder.display())));
    }
    fs::create_dir_all(&folder)?;
    let mut path = folder.join(name);
    let mut number = 1;
    while let Ok(there) = fs::symlink_metadata(&path) {
        if there.is_file() && there.len() == bytes.len() as u64 && fs::read(&path)? == bytes {
            return Ok(path);
        }
        number += 1;
        path = folder.join(numbered(name, number));
    }
    let written = File::create_new(&path)?.write_all(bytes);
    if written.is_err() {
        let _ = fs::remove_file(&path);
    }
    written.map(|()| path)
}

/// A name every system takes, whatever the file was called where it comes from.
fn safe(name: &str) -> String {
    static RESERVED: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(con|prn|aux|nul|conin\$|conout\$|(com|lpt)[0-9¹²³]) *(\.|$)").unwrap());
    // Some turn the direction of the text around, so that the ending looks like another one.
    let odd = |c: char| {
        c.is_control()
            || r#"<>:"|?*"#.contains(c)
            || matches!(c, '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim_start().replace(odd, "_");
    let (stem, ending) = halves(&name);
    let stem = &stem[..stem.floor_char_boundary(LONGEST - ending.len())];
    let name = format!("{stem}{ending}");
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    match name {
        "" => "file".into(),
        name if RESERVED.is_match(name) => format!("_{name}"),
        name => name.into(),
    }
}

/// The name without its ending, and the ending with its dot.
fn halves(name: &str) -> (&str, &str) {
    let dot = name.rfind('.').filter(|&at| at > 0 && name.len() - at <= 16);
    name.split_at(dot.unwrap_or(name.len()))
}

fn numbered(name: &str, number: usize) -> String {
    let (stem, ending) = halves(name);
    if number > 1 { format!("{stem}-{number}{ending}") } else { name.into() }
}

/// What a brain reads below its task.
pub fn listed(files: &[Attachment]) -> String {
    let line = |file: &Attachment| {
        let place = file.path.as_ref().unwrap_or(&file.name);
        let kind = if file.kind.is_empty() { String::new() } else { format!(" ({})", file.kind) };
        let sealed = if file.path.is_none() && file.text.is_none() { ", which cannot be passed on to you" } else { "" };
        format!("\n- {place}{kind}{sealed}")
    };
    format!("The user attached these files:{}", files.iter().map(line).collect::<String>())
}

/// The files of an earlier message. Only their names are kept, so of several with one name it could be any.
pub fn recalled(names: &[String], dir: Option<&str>) -> String {
    let place = |name: &String| {
        let name = safe(name);
        let there: Vec<PathBuf> = dir.map_or_else(Vec::new, |dir| {
            let folder = Path::new(dir).join(FOLDER);
            (1..).map(|number| folder.join(numbered(&name, number))).take_while(|path| path.is_file()).collect()
        });
        match &there[..] {
            [] => name,
            [path] => path.display().to_string(),
            [first, .., last] => format!("{} or a later one up to {}", first.display(), last.display()),
        }
    };
    format!("(Attached files: {})", names.iter().map(place).collect::<Vec<_>>().join(", "))
}
