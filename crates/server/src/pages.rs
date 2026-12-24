use std::io;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::StatusCode;
use axum::http::header::{CONTENT_SECURITY_POLICY, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use percent_encoding::percent_decode_str;

/// The page with everything it loads, and how it is handed out.
pub struct Pages {
    /// Where a file is looked for, in this order.
    folders: Vec<PathBuf>,
    /// Whether the page finds an agent behind it, or plays its demo.
    with_agent: bool,
    policy: String,
}

impl Pages {
    /// `sites` are the pages that may frame the goose besides her own.
    pub fn new(folders: &[PathBuf], with_agent: bool, sites: &str) -> io::Result<Self> {
        Ok(Pages {
            // On Windows this turns off the special meaning of names such as CON or NUL.
            folders: folders.iter().map(|folder| folder.canonicalize()).collect::<io::Result<_>>()?,
            with_agent,
            // A strange page that frames the goose could trick somebody into clicking "Go ahead".
            policy: format!("frame-ancestors 'self' {sites}"),
        })
    }

    pub async fn serve(&self, path: &str) -> Response {
        match self.read(path).await {
            Some((kind, body)) => {
                let headers = [(CONTENT_TYPE, kind), (CONTENT_SECURITY_POLICY, &self.policy)];
                (headers, Body::from(body)).into_response()
            }
            None => StatusCode::NOT_FOUND.into_response(),
        }
    }

    async fn read(&self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        let path = percent_decode_str(path).decode_utf8().ok()?;
        if path.ends_with('/') {
            let page = String::from_utf8(self.find(Path::new("index.html")).await?).ok()?;
            let body = if self.with_agent { page.replacen("<body>", "<body data-agent>", 1) } else { page };
            return Some(("text/html", body.into()));
        }
        let file = inside(&path)?;
        let kind = match file.extension().and_then(|e| e.to_str()) {
            Some("html") => "text/html",
            Some("js") => "text/javascript",
            Some("css") => "text/css",
            Some("svg") => "image/svg+xml",
            Some("webp") => "image/webp",
            // A browser compiles it while it loads only under its proper name.
            Some("wasm") => "application/wasm",
            _ => "application/octet-stream",
        };
        Some((kind, self.find(&file).await?))
    }

    async fn find(&self, file: &Path) -> Option<Vec<u8>> {
        for folder in &self.folders {
            if let Ok(body) = tokio::fs::read(folder.join(file)).await {
                return Some(body);
            }
        }
        None
    }
}

/// The path as one that cannot leave the folder it is joined to. A backslash would be a separator
/// on Windows, and a colon names a drive or a stream of a file.
fn inside(path: &str) -> Option<PathBuf> {
    if path.contains(['\\', ':', '\0']) {
        return None;
    }
    let mut inside = PathBuf::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                inside.pop();
            }
            part => inside.push(part),
        }
    }
    Some(inside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_never_leaves_the_folder() {
        for (path, wanted) in [
            ("/settings/app.js", "settings/app.js"),
            ("/../../etc/passwd", "etc/passwd"),
            ("/settings/../../x.js", "x.js"),
            ("//server/share/x", "server/share/x"),
            ("/./a//b", "a/b"),
        ] {
            assert_eq!(inside(path).as_deref(), Some(Path::new(wanted)), "{path}");
        }
        for path in [r"/..\..\Windows\win.ini", r"/\\server\share", "/C:/Windows/win.ini", "/web.js::$DATA", "/web.js\0.webp"] {
            assert_eq!(inside(path), None, "{path}");
        }
    }

    #[tokio::test]
    async fn device_names_are_only_names() {
        let root = tempfile::tempdir().unwrap();
        let pages = Pages::new(&[root.path().into()], false, "").unwrap();
        for path in ["/CON", "/NUL", "/aux.js"] {
            assert!(pages.read(path).await.is_none(), "{path}");
        }
    }

    #[tokio::test]
    async fn the_first_folder_that_has_a_file_hands_it_out() {
        let [first, second] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        std::fs::write(first.path().join("a.js"), "1").unwrap();
        std::fs::write(second.path().join("a.js"), "2").unwrap();
        std::fs::write(second.path().join("b.js"), "3").unwrap();
        let pages = Pages::new(&[first.path().into(), second.path().into()], false, "").unwrap();
        assert_eq!(pages.read("/a.js").await.unwrap().1, b"1");
        assert_eq!(pages.read("/b.js").await.unwrap().1, b"3");
        assert!(pages.read("/c.js").await.is_none());
    }

    #[tokio::test]
    async fn only_the_page_itself_learns_of_the_agent() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("index.html"), "<body><body>").unwrap();
        let read = async |with_agent, path| {
            let pages = Pages::new(&[root.path().into()], with_agent, "").unwrap();
            let (kind, body) = pages.read(path).await.unwrap();
            (kind, String::from_utf8(body).unwrap())
        };
        let plain = ("text/html", "<body><body>".to_string());
        let told = ("text/html", "<body data-agent><body>".to_string());
        assert_eq!(read(true, "/").await, told);
        assert_eq!(read(false, "/").await, plain);
        assert_eq!(read(true, "/index.html").await, plain);
    }
}
