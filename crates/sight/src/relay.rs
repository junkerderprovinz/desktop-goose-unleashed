//! KnightSight in a program of its own. On macOS and Linux the person picks the window there and shares it.

use std::io::{self, BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};

use knightsight_protocol::{Delivered, Reply, decode, encode};
use serde_json::Value;

use crate::tools::Computer;

const STARTED: &str = "KnightSight has just opened on the person's screen. Ask them to choose a window there and to click Start \
    sharing, then go on.";
const NO_DESK: &str = "KnightSight has just opened on the person's screen. Ask them to open the own desk there, then go on.";

pub struct Relay<F> {
    pub address: SocketAddr,
    /// Starts KnightSight.
    pub start: F,
}

impl<F: FnMut() -> io::Result<()>> Computer for Relay<F> {
    fn ask(&mut self, request: &Value) -> Reply {
        let refused = |why: String, delivered| Reply { error: Some(why), delivered, ..Reply::default() };
        let Ok(stream) = TcpStream::connect(self.address) else {
            return match (self.start)() {
                Ok(()) => refused(if request["cmd"] == "start" { NO_DESK } else { STARTED }.into(), None),
                Err(e) => refused(format!("KnightSight does not start: {e}."), None),
            };
        };
        exchange(stream, request).unwrap_or_else(|e| refused(format!("KnightSight gave no answer: {e}."), Some(Delivered::Maybe)))
    }
}

fn exchange(mut stream: TcpStream, request: &Value) -> io::Result<Reply> {
    stream.write_all(encode(request).as_bytes())?;
    let mut line = String::new();
    BufReader::new(stream).read_line(&mut line)?;
    Ok(decode(&line)?)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use serde_json::json;

    use super::*;

    #[test]
    fn a_request_reaches_the_program_and_its_reply_comes_back() {
        let panel = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = panel.local_addr().unwrap();
        let heard = thread::spawn(move || {
            let (mut stream, _) = panel.accept().unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            stream.write_all(b"{\"ok\":true,\"message\":\"Pressed.\"}\n").unwrap();
            line
        });
        let start = || panic!("it is already there");
        let reply = Relay { address, start }.ask(&json!({ "cmd": "key", "keys": "enter" }));
        assert_eq!((reply.ok, reply.message.as_deref()), (true, Some("Pressed.")));
        assert_eq!(heard.join().unwrap(), "{\"cmd\":\"key\",\"keys\":\"enter\"}\n");
    }

    /// An address nobody listens at.
    fn nobody() -> SocketAddr {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap()
    }

    #[test]
    fn a_program_that_is_not_there_is_started_and_the_brain_hears_what_the_person_has_to_do() {
        let mut started = 0;
        let start = || {
            started += 1;
            Ok(())
        };
        let reply = Relay { address: nobody(), start }.ask(&json!({ "cmd": "look" }));
        assert!(!reply.ok && reply.error.unwrap().contains("Start sharing"));
        assert_eq!(started, 1);
        let reply = Relay { address: nobody(), start: || Ok(()) }.ask(&json!({ "cmd": "start", "program": "gedit" }));
        assert!(reply.error.unwrap().contains("own desk"));
    }

    #[test]
    fn a_program_that_does_not_start_says_why() {
        let start = || Err(io::Error::other("WebKitGTK is missing"));
        let reply = Relay { address: nobody(), start }.ask(&json!({ "cmd": "look" }));
        assert!(reply.error.unwrap().contains("WebKitGTK is missing"));
    }

    #[test]
    fn a_program_that_hangs_up_in_the_middle_may_have_acted() {
        let panel = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = panel.local_addr().unwrap();
        thread::spawn(move || {
            let (stream, _) = panel.accept().unwrap();
            BufReader::new(&stream).read_line(&mut String::new()).unwrap();
        });
        let reply = Relay { address, start: || Ok(()) }.ask(&json!({ "cmd": "key", "keys": "enter" }));
        assert!(!reply.ok && reply.delivered.is_some());
    }
}
