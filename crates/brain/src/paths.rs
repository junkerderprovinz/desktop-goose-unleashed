use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

// Paths come from agents on any system, so both kinds of slash count.
fn parts(path: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            part => out.push(part),
        }
    }
    out
}

fn has_drive(path: &str) -> bool {
    matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

pub fn resolve(dir: &str, path: &str) -> String {
    if let Some(rest) = path.strip_prefix('~').filter(|rest| rest.is_empty() || rest.starts_with(['/', '\\'])) {
        return format!("{}{rest}", std::env::home_dir().unwrap_or_default().display());
    }
    if path.starts_with(['/', '\\']) || has_drive(path) { path.into() } else { format!("{dir}/{path}") }
}

/// Whether a path stays in the folder, also once every link on the way is followed.
pub fn inside(dir: &str, path: &str) -> bool {
    // An agent may know another home, and what an address leads to as well.
    if path.starts_with('~') || path.contains("://") {
        return false;
    }
    let at = resolve(dir, path);
    // The disk is asked only about paths in the folder, so no share elsewhere is ever contacted.
    under(dir, &at) && real(&at).starts_with(real(dir))
}

fn under(dir: &str, at: &str) -> bool {
    let (home, at) = (parts(dir), parts(at));
    let same = |a: &str, b: &str| {
        if has_drive(dir) { a.to_lowercase() == b.to_lowercase() } else { a == b }
    };
    home.len() <= at.len() && home.iter().zip(&at).all(|(a, b)| same(a, b))
}

/// Where a path leads, as far as it exists.
fn real(path: &str) -> PathBuf {
    Path::new(path).ancestors().find_map(|p| p.canonicalize().ok()).unwrap_or_default()
}

/// Splits a command line the way a shell would, so far as quotes go.
pub fn words(line: &str) -> Vec<String> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:"[^"]*"|'[^']*'|[^\s"']+)+"#).unwrap());
    static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""([^"]*)"|'([^']*)'"#).unwrap());
    WORD.find_iter(line).map(|word| QUOTED.replace_all(word.as_str(), "$1$2").into_owned()).collect()
}

/// Puts a word in quotes where a shell would take it for two.
pub fn quoted(word: &str) -> String {
    if word.contains(char::is_whitespace) { format!("\"{word}\"") } else { word.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_only_when_they_really_do() {
        assert!(inside(r"D:\Goose", "d:/goose/a.txt"));
        assert!(inside("/work", "sub/../a"));
        assert!(!inside("/work", "../a"));
        assert!(!inside("/work", "/work-2/a"));
        assert!(!inside("/work", "/Work/a"));
    }

    #[test]
    fn a_tilde_is_the_home_of_the_user_and_an_address_is_no_file_of_the_folder() {
        let home = std::env::home_dir().unwrap();
        assert_eq!(Path::new(&resolve("/work", "~/list.txt")), home.join("list.txt"));
        assert_eq!(Path::new(&resolve("/work", "~")), home);
        assert_eq!(resolve("/work", "~list.txt"), "/work/~list.txt");
        for path in ["~/.ssh/id_rsa", "~root/x", "file:///etc/passwd"] {
            assert!(!inside("/work", path), "{path}");
        }
    }

    #[test]
    fn a_link_that_leaves_the_folder_leads_outside() {
        let around = tempfile::tempdir().unwrap();
        let work = around.path().join("work");
        let secrets = around.path().join("secrets");
        std::fs::create_dir_all(work.join("notes")).unwrap();
        std::fs::create_dir(&secrets).unwrap();
        link(&secrets, &work.join("link"));
        let dir = work.to_str().unwrap();
        assert!(inside(dir, "notes"));
        assert!(inside(dir, "not-there-yet.txt"));
        assert!(!inside(dir, "link"));
        assert!(!inside(dir, "link/not-there-yet.txt"));
    }

    #[cfg(unix)]
    fn link(to: &std::path::Path, at: &std::path::Path) {
        std::os::unix::fs::symlink(to, at).unwrap();
    }

    // Anybody may make a junction, a symbolic link takes an administrator.
    #[cfg(windows)]
    fn link(to: &std::path::Path, at: &std::path::Path) {
        let made = std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).args([at, to]).output().unwrap();
        assert!(made.status.success());
    }

    #[test]
    fn a_command_line_splits_like_in_a_shell() {
        assert_eq!(words(r#"node "my tool.js" --a='b c'"#), ["node", "my tool.js", "--a=b c"]);
    }
}
