use super::{Outcome, text};

pub fn open(url: &str) -> Outcome<()> {
    if !["https://", "http://"].iter().any(|scheme| url.starts_with(scheme)) {
        return Err(format!("{url} is not a web page"));
    }
    let mut why = String::new();
    for mut opener in open::commands(url) {
        #[cfg(target_os = "linux")]
        super::package::leave_appimage(&mut opener);
        match opener.spawn() {
            Ok(_) => return Ok(()),
            Err(e) => why = text(e),
        }
    }
    Err(why)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_web_pages_are_opened() {
        assert!(super::open("file:///C:/Windows/notepad.exe").is_err());
        assert!(super::open("mailto:me@example.com").is_err());
    }
}
