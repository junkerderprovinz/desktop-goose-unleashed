//! Lets only one goose onto the desktop.

use std::io::{self, Read, Write};
use std::thread;
use std::time::Duration;

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{GenericNamespaced, Listener, ListenerOptions, Name, Stream};

const HERE: u8 = b'!';

/// Holds the place of the one goose for this user, or returns nothing after telling the one who has it.
pub fn claim(name: &str) -> Option<Listener> {
    // One on her way out does not answer, and her place is free in a moment.
    for _ in 0..100 {
        let place = place(name).ok()?;
        if let Ok(listener) = ListenerOptions::new().name(place.clone()).create_sync() {
            return Some(listener);
        }
        match ask(place) {
            Ok(HERE) => return None,
            // On a Mac the name is a file, which stays behind when its program ends.
            Err(e) if e.kind() == io::ErrorKind::ConnectionRefused => break,
            _ => {}
        }
        thread::sleep(Duration::from_millis(100));
    }
    ListenerOptions::new().name(place(name).ok()?).try_overwrite(true).create_sync().ok()
}

fn place(name: &str) -> io::Result<Name<'static>> {
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    format!("{name}-{user}").to_ns_name::<GenericNamespaced>()
}

fn ask(place: Name) -> io::Result<u8> {
    let mut answer = [0];
    Stream::connect(place)?.read_exact(&mut answer)?;
    Ok(answer[0])
}

/// Calls whenever somebody starts another one, and answers if that was heard.
pub fn listen(listener: Listener, again: impl Fn() -> bool + Send + 'static) {
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            if again() {
                let _ = stream.write_all(&[HERE]);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_second_one_calls_the_first() {
        let name = format!("goose-test-{}", std::process::id());
        let (calls, called) = channel();
        let first = claim(&name).unwrap();
        listen(first, move || calls.send(()).is_ok());
        assert!(claim(&name).is_none());
        called.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn one_on_her_way_out_does_not_answer() {
        let name = format!("goose-test-leaving-{}", std::process::id());
        listen(claim(&name).unwrap(), || false);
        assert!(ask(place(&name).unwrap()).is_err());
    }

    #[test]
    fn a_name_left_behind_is_free_at_once() {
        let name = format!("goose-test-left-{}", std::process::id());
        let mut gone = claim(&name).unwrap();
        gone.do_not_reclaim_name_on_drop();
        drop(gone);
        let start = Instant::now();
        assert!(claim(&name).is_some());
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
