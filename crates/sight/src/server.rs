//! The Model Context Protocol, as far as a server with nothing but tools needs it.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use crate::tools::{self, Computer};

const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Answers one message after the other until the brain hangs up.
pub fn run(computer: &mut impl Computer, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    for line in input.lines() {
        let Ok(message) = serde_json::from_str::<Value>(&line?) else {
            send(&mut output, &refused(&Value::Null, -32700, "This is no JSON."))?;
            continue;
        };
        // A message without an id is a notification, and one without a method an answer.
        if let (Some(id), Some(method)) = (message.get("id"), message["method"].as_str()) {
            let reply = answer(computer, id, method, &message["params"], &mut output)?;
            send(&mut output, &reply)?;
        }
    }
    Ok(())
}

fn answer(computer: &mut impl Computer, id: &Value, method: &str, params: &Value, output: &mut impl Write) -> io::Result<Value> {
    let result = match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str();
            let version = VERSIONS.into_iter().find(|v| asked == Some(v)).unwrap_or(VERSIONS[0]);
            let server = json!({ "name": "knightsight", "version": env!("CARGO_PKG_VERSION") });
            json!({ "protocolVersion": version, "capabilities": { "tools": {} }, "serverInfo": server })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools::list(computer.windows().is_some()) }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            // Brains that sent a token keep a long wait alive as long as they hear of it.
            let token = &params["_meta"]["progressToken"];
            let mut report = |passed: f64, total: f64| {
                if token.is_null() {
                    return Ok(());
                }
                let params = json!({ "progressToken": token, "progress": passed, "total": total });
                send(output, &json!({ "jsonrpc": "2.0", "method": "notifications/progress", "params": params }))
            };
            match tools::call(computer, name, &params["arguments"], &mut report)? {
                Some(result) => result,
                None => return Ok(refused(id, -32602, &format!("There is no tool called {name}."))),
            }
        }
        _ => return Ok(refused(id, -32601, &format!("There is no method called {method}."))),
    };
    Ok(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn refused(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn send(output: &mut impl Write, message: &Value) -> io::Result<()> {
    writeln!(output, "{message}")?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use knightsight_protocol::{Delivered, Element, Reply};

    use super::*;
    use crate::tools::Window;

    /// A computer with one window that has a button in it.
    #[derive(Default)]
    struct Fake {
        /// The person picks the window, as on macOS and Linux.
        shared: bool,
        looks: usize,
        /// The look the button first shows in.
        late: usize,
        stuck: Option<Delivered>,
        asked: Vec<Value>,
    }

    impl Computer for Fake {
        fn windows(&mut self) -> Option<Vec<Window>> {
            let notes = Window { id: 7, title: "Notes".into(), program: "notepad.exe".into(), width: 800, height: 600 };
            (!self.shared).then(|| vec![notes])
        }

        fn pick(&mut self, id: i64) -> Result<(), String> {
            if id == 7 { Ok(()) } else { Err(format!("no window {id}")) }
        }

        fn ask(&mut self, request: &Value) -> Reply {
            self.asked.push(request.clone());
            if request["cmd"] != "look" {
                let error = self.stuck.map(|_| "The window takes no input.".into());
                return Reply { ok: error.is_none(), error, delivered: self.stuck, message: Some("Done.".into()), ..Reply::default() };
            }
            self.looks += 1;
            let save = Element { r#ref: "e1".into(), role: "button".into(), name: "Save".into(), x: 10, y: 20, width: 30, height: 40 };
            Reply {
                ok: true,
                image: Some("cGljdHVyZQ==".into()),
                title: Some("Notes".into()),
                width: Some(400),
                height: Some(300),
                elements: if self.looks > self.late { vec![save] } else { vec![] },
                ..Reply::default()
            }
        }
    }

    impl Fake {
        fn hear(&mut self, messages: &[Value]) -> Vec<Value> {
            let input: Vec<String> = messages.iter().map(Value::to_string).collect();
            let mut output = Vec::new();
            run(self, input.join("\n").as_bytes(), &mut output).unwrap();
            output.lines().map(|line| serde_json::from_str(&line.unwrap()).unwrap()).collect()
        }

        fn call(&mut self, name: &str, input: Value) -> Value {
            let mut heard =
                self.hear(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": input } })]);
            heard.pop().unwrap()["result"].take()
        }

        fn offers(&mut self) -> Vec<String> {
            let heard = self.hear(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" })]);
            let tools = heard[0]["result"]["tools"].as_array().unwrap().iter();
            tools.map(|tool| tool["name"].as_str().unwrap().to_owned()).collect()
        }
    }

    fn text(result: &Value) -> &str {
        result["content"][0]["text"].as_str().unwrap()
    }

    #[test]
    fn a_brain_is_greeted_and_only_questions_get_an_answer() {
        let heard = Fake::default().hear(&[
            json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": { "protocolVersion": "2025-03-26" } }),
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            json!({ "jsonrpc": "2.0", "id": "a", "method": "ping" }),
            json!({ "jsonrpc": "2.0", "id": 2, "method": "resources/list" }),
        ]);
        assert_eq!(heard.len(), 3);
        assert_eq!(heard[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(heard[0]["result"]["capabilities"], json!({ "tools": {} }));
        assert_eq!(heard[1], json!({ "jsonrpc": "2.0", "id": "a", "result": {} }));
        assert_eq!((&heard[2]["id"], &heard[2]["error"]["code"]), (&json!(2), &json!(-32601)));
    }

    #[test]
    fn a_line_that_is_no_json_is_turned_down_and_the_next_one_still_heard() {
        let mut output = Vec::new();
        let input = "honk\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n";
        run(&mut Fake::default(), input.as_bytes(), &mut output).unwrap();
        let heard: Vec<Value> = output.lines().map(|line| serde_json::from_str(&line.unwrap()).unwrap()).collect();
        assert_eq!((&heard[0]["id"], &heard[0]["error"]["code"]), (&Value::Null, &json!(-32700)));
        assert_eq!(heard[1]["id"], 1);
    }

    #[test]
    fn the_list_of_windows_is_only_offered_where_the_brain_picks_one() {
        assert_eq!(Fake::default().offers(), ["windows", "look", "click", "scroll", "type", "key", "wait"]);
        let mut shared = Fake { shared: true, ..Fake::default() };
        assert_eq!(shared.offers(), ["look", "click", "scroll", "type", "key", "wait", "start"]);
        let heard = shared.hear(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "windows" } })]);
        assert_eq!(heard[0]["error"]["code"], -32602);
    }

    #[test]
    fn a_program_starts_only_where_knightsight_has_a_desk_for_it() {
        let input = json!({ "program": "gedit", "args": ["a.txt"] });
        let mut shared = Fake { shared: true, ..Fake::default() };
        assert_eq!(text(&shared.call("start", input.clone())), "Done.");
        assert_eq!(shared.asked, [json!({ "cmd": "start", "program": "gedit", "args": ["a.txt"] })]);
        let mut fake = Fake::default();
        assert!(fake.call("start", input).is_null());
        assert!(fake.asked.is_empty());
    }

    #[test]
    fn a_window_is_listed_with_the_id_that_look_takes() {
        assert_eq!(text(&Fake::default().call("windows", json!({}))), "7 \"Notes\" of notepad.exe, 800 x 600");
    }

    #[test]
    fn a_look_shows_the_picture_and_names_the_controls() {
        let seen = Fake::default().call("look", json!({ "window": 7 }));
        assert_eq!(text(&seen), "Notes, 400 x 300\nControls:\ne1 button \"Save\" at 10, 20, 30 x 40");
        assert_eq!(seen["content"][1], json!({ "type": "image", "data": "cGljdHVyZQ==", "mimeType": "image/png" }));
    }

    #[test]
    fn a_window_that_cannot_be_picked_is_not_looked_at() {
        let mut fake = Fake::default();
        let refused = fake.call("look", json!({ "window": 8 }));
        assert_eq!((text(&refused), &refused["isError"]), ("no window 8", &json!(true)));
        assert_eq!(fake.call("look", json!({ "window": "Notes" }))["isError"], true);
        assert!(fake.asked.is_empty());
    }

    #[test]
    fn an_action_reaches_the_window_without_what_is_meant_for_the_server() {
        let mut fake = Fake::default();
        let done = fake.call("click", json!({ "ref": "e1", "double": true, "look": true, "wait": 0 }));
        assert_eq!(fake.asked, [json!({ "cmd": "click", "ref": "e1", "double": true }), json!({ "cmd": "look" })]);
        assert!(text(&done).starts_with("Done.\nNotes, 400 x 300\n"));
        assert_eq!(done["content"][1]["type"], "image");
        assert_eq!(text(&fake.call("type", json!({ "text": "milk" }))), "Done.");
    }

    #[test]
    fn a_refusal_says_whether_trying_again_is_safe() {
        let mut fake = Fake { stuck: Some(Delivered::Maybe), ..Fake::default() };
        let refused = fake.call("key", json!({ "keys": "enter", "look": true }));
        assert_eq!(refused["isError"], true);
        assert_eq!(text(&refused), "The window takes no input. The input may have arrived. Look before trying again.");
        assert_eq!(fake.looks, 0);
    }

    #[test]
    fn a_wait_ends_with_the_look_that_shows_the_control() {
        let mut fake = Fake { late: 1, ..Fake::default() };
        let params = json!({ "name": "wait", "arguments": { "text": "save" }, "_meta": { "progressToken": "p" } });
        let heard = fake.hear(&[json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params })]);
        assert_eq!(heard[0]["method"], "notifications/progress");
        assert_eq!((&heard[0]["params"]["progressToken"], &heard[0]["params"]["total"]), (&json!("p"), &json!(10.0)));
        assert!(text(&heard[1]["result"]).starts_with("Found e1 button \"Save\""));
        assert_eq!(fake.looks, 2);
    }

    #[test]
    fn a_wait_gives_up_after_the_seconds_it_was_given() {
        let gone = Fake::default().call("wait", json!({ "text": "Print", "seconds": 1 }));
        assert_eq!((text(&gone), &gone["isError"]), ("No control named like \"Print\" showed up within 1 second.", &json!(true)));
        assert_eq!(Fake::default().call("wait", json!({}))["isError"], true);
    }
}
