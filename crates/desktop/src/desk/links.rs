use std::thread;

use super::Outcome;

pub fn open(url: &str) -> Outcome<()> {
    if !["https://", "http://"].iter().any(|scheme| url.starts_with(scheme)) {
        return Err(format!("{url} is not a web page"));
    }
    // An opener that is there may still find no browser, and one that does may run as long as that.
    let openers = open::commands(url);
    thread::spawn(move || {
        let opened = openers.into_iter().any(|mut opener| {
            #[cfg(target_os = "linux")]
            super::package::leave_appimage(&mut opener);
            opener.status().is_ok_and(|end| end.success())
        });
        if !opened {
            eprintln!("nothing here opens a web page");
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_web_pages_are_opened() {
        assert!(super::open("file:///C:/Windows/notepad.exe").is_err());
        assert!(super::open("mailto:me@example.com").is_err());
    }
}
