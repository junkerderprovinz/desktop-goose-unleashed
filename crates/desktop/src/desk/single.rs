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
        if ask(place).is_ok_and(|answer| answer == HERE) {
            return None;
        }
        thread::sleep(Duration::from_millis(100));
    }
    // The file of a socket stays behind when the computer goes down hard.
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

/// Calls whenever somebody starts another one.
pub fn listen(listener: Listener, again: impl Fn() + Send + 'static) {
    thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            if stream.write_all(&[HERE]).is_ok() {
                again();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;

    #[test]
    fn a_second_one_calls_the_first() {
        let name = format!("goose-test-{}", std::process::id());
        let (calls, called) = channel();
        let first = claim(&name).unwrap();
        listen(first, move || calls.send(()).unwrap());
        assert!(claim(&name).is_none());
        called.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
