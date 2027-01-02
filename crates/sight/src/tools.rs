//! What a brain can do here, and how the answers read.

use std::time::{Duration, Instant};
use std::{io, thread};

use knightsight_protocol::{Delivered, Element, Reply};
use serde_json::{Map, Value, json};

/// A window the brain may pick.
pub struct Window {
    pub id: i64,
    pub title: String,
    pub program: String,
    pub width: i32,
    pub height: i32,
}

/// The computer as the tools reach it.
pub trait Computer {
    /// What is open, topmost first. Nothing where the person at the computer picks the window.
    fn windows(&mut self) -> Option<Vec<Window>> {
        None
    }

    /// Turns to a window from the list, or says why not.
    fn pick(&mut self, _id: i64) -> Result<(), String> {
        Ok(())
    }

    /// Carries out a request in KnightSight's line protocol.
    fn ask(&mut self, request: &Value) -> Reply;
}

fn schema(groups: &[&Value], required: &[&str]) -> Value {
    let all = groups.iter().filter_map(|group| group.as_object()).flatten();
    let properties: Map<String, Value> = all.map(|(name, about)| (name.clone(), about.clone())).collect();
    json!({ "type": "object", "properties": properties, "required": required })
}

/// The tools on offer. `picks` says whether the brain picks the window itself.
pub fn list(picks: bool) -> Vec<Value> {
    let tool = |name: &str, description: &str, schema: Value| json!({ "name": name, "description": description, "inputSchema": schema });
    let point = json!({
        "x": { "type": "number", "description": "Horizontal position in the picture from look" },
        "y": { "type": "number", "description": "Vertical position in the picture from look" },
        "ref": { "type": "string", "description": "A control from the last look, such as e12, instead of x and y" },
    });
    let how = json!({
        "right": { "type": "boolean" },
        "double": { "type": "boolean" },
        "foreground": {
            "type": "boolean",
            "description": "Click with the real pointer while the window comes forward for a moment. A browser opens a file picker only \
                for such a click, and type and key then go to the picker.",
        },
    });
    let after = json!({
        "look": { "type": "boolean", "description": "Also return a picture of the window taken after the action" },
        "wait": { "type": "number", "description": "Milliseconds to wait before that picture, default 300" },
    });
    let mut tools = Vec::new();
    let mut window = json!({});
    if picks {
        let description = "The id of a window from windows. Without it the window of the last look is taken.";
        window["window"] = json!({ "type": "integer", "description": description });
        tools.push(tool("windows", "Lists the open windows, topmost first, each with the id that look takes.", schema(&[], &[])));
    }
    tools.extend([
        tool(
            "look",
            "Takes a picture of a window and lists the controls in it, each with a ref such as e12, its role, name and place. The \
             window may lie covered. Every other tool works in the window of the last look, and refs and coordinates count in its \
             picture.",
            schema(&[&window], &[]),
        ),
        tool(
            "click",
            "Clicks a point or a control in the window. Where the system cannot click in the background, the window comes forward for \
             a moment, and the person gets their pointer and front window back afterwards.",
            schema(&[&point, &how, &after], &[]),
        ),
        tool(
            "scroll",
            "Scrolls at a point or a control in the window. Positive amounts scroll down, one unit is one notch of the wheel.",
            schema(&[&point, &json!({ "amount": { "type": "number" } }), &after], &["amount"]),
        ),
        tool("type", "Types text into the window.", schema(&[&json!({ "text": { "type": "string" } }), &after], &["text"])),
        tool(
            "key",
            "Presses a key or a combination such as enter, ctrl+l or shift+tab.",
            schema(&[&json!({ "keys": { "type": "string" } }), &after], &["keys"]),
        ),
        tool(
            "wait",
            "Waits until a control whose name holds the text shows up in the window, then returns a look. Text drawn into a picture or \
             a canvas is not found.",
            schema(
                &[&json!({
                    "text": { "type": "string" },
                    "seconds": { "type": "number", "description": "How long to wait, default 10, up to 120" },
                })],
                &["text"],
            ),
        ),
    ]);
    if !picks {
        let program = json!({
            "program": { "type": "string", "description": "A program such as firefox, or the full path to one" },
            "args": { "type": "array", "items": { "type": "string" }, "description": "Arguments for the program" },
            "url": { "type": "string", "description": "A page to open instead of a program, with its scheme such as https://" },
        });
        tools.push(tool(
            "start",
            "Starts a program or opens a page on the own desk, a second desktop the person opens in KnightSight, so that you work \
             there while they keep their screen. It works while that desk is open and nothing on their screen is shared. Look once \
             the window has had time to show. Takes a program or a url, not both.",
            schema(&[&program, &after], &[]),
        ));
    }
    tools
}

/// Uses a tool, or returns nothing if there is none by that name. `report` hears how many seconds of
/// a wait have passed and how many it may take.
pub fn call(
    computer: &mut impl Computer,
    name: &str,
    input: &Value,
    report: &mut dyn FnMut(f64, f64) -> io::Result<()>,
) -> io::Result<Option<Value>> {
    Ok(Some(match name {
        "windows" => match computer.windows() {
            Some(windows) => said(&overview(&windows)),
            None => return Ok(None),
        },
        "look" => look(computer, &input["window"]),
        "click" | "scroll" | "type" | "key" => act(computer, name, input),
        "start" if computer.windows().is_none() => act(computer, name, input),
        "wait" => return wait(computer, input, report).map(Some),
        _ => return Ok(None),
    }))
}

fn overview(windows: &[Window]) -> String {
    let line = |w: &Window| format!("{} \"{}\" of {}, {} x {}", w.id, w.title, w.program, w.width, w.height);
    let lines: Vec<String> = windows.iter().map(line).collect();
    if lines.is_empty() { "No window is open.".into() } else { lines.join("\n") }
}

fn look(computer: &mut impl Computer, window: &Value) -> Value {
    if !window.is_null() {
        let picked = window.as_i64().ok_or_else(|| "window takes an id from windows.".to_owned());
        if let Err(why) = picked.and_then(|id| computer.pick(id)) {
            return failed(&why);
        }
    }
    seen(&computer.ask(&json!({ "cmd": "look" })), None)
}

fn act(computer: &mut impl Computer, name: &str, input: &Value) -> Value {
    let mut request = input.as_object().cloned().unwrap_or_default();
    let look = request.remove("look");
    let wait = request.remove("wait").and_then(|w| w.as_f64()).unwrap_or(300.);
    request.insert("cmd".into(), name.into());
    let reply = computer.ask(&request.into());
    if !reply.ok {
        return failed(&refusal(&reply));
    }
    let done = reply.message.unwrap_or_default();
    if look != Some(true.into()) {
        return said(&done);
    }
    thread::sleep(Duration::from_millis(wait.clamp(0., 10_000.) as u64));
    seen(&computer.ask(&json!({ "cmd": "look" })), Some(done))
}

fn wait(computer: &mut impl Computer, input: &Value, report: &mut dyn FnMut(f64, f64) -> io::Result<()>) -> io::Result<Value> {
    let Some(text) = input["text"].as_str().filter(|t| !t.is_empty()) else {
        return Ok(failed("wait needs a text to look for."));
    };
    let wanted = text.to_lowercase();
    let seconds = input["seconds"].as_f64().unwrap_or(10.).clamp(1., 120.);
    let started = Instant::now();
    loop {
        let reply = computer.ask(&json!({ "cmd": "look" }));
        let found = reply.elements.iter().find(|e| e.name.to_lowercase().contains(&wanted));
        if !reply.ok || found.is_some() {
            return Ok(seen(&reply, found.map(|e| format!("Found {}.", control(e)))));
        }
        let passed = started.elapsed().as_secs_f64();
        if passed >= seconds {
            let unit = if seconds == 1. { "second" } else { "seconds" };
            return Ok(failed(&format!("No control named like \"{text}\" showed up within {seconds} {unit}.")));
        }
        report(passed, seconds)?;
        thread::sleep(Duration::from_millis(500));
    }
}

/// The picture of a look with what there is to say about it.
fn seen(reply: &Reply, done: Option<String>) -> Value {
    if !reply.ok {
        let lines: Vec<String> = done.into_iter().chain([refusal(reply)]).collect();
        return failed(&lines.join("\n"));
    }
    let title = reply.title.as_deref().unwrap_or_default();
    let size = format!("{title}, {} x {}", reply.width.unwrap_or_default(), reply.height.unwrap_or_default());
    let mut lines: Vec<String> = done.into_iter().chain([size]).chain(reply.note.clone()).collect();
    if !reply.elements.is_empty() {
        lines.push("Controls:".into());
        lines.extend(reply.elements.iter().map(control));
    }
    let mut result = said(&lines.join("\n"));
    if let (Some(image), Some(content)) = (&reply.image, result["content"].as_array_mut()) {
        content.push(json!({ "type": "image", "data": image, "mimeType": "image/png" }));
    }
    result
}

fn control(e: &Element) -> String {
    let name = if e.name.is_empty() { String::new() } else { format!(" \"{}\"", e.name) };
    format!("{} {}{name} at {}, {}, {} x {}", e.r#ref, e.role, e.x, e.y, e.width, e.height)
}

/// Says whether input may have reached the window, so a failed click is not simply sent again.
fn refusal(reply: &Reply) -> String {
    let after = match reply.delivered {
        Some(Delivered::Maybe) => "The input may have arrived. Look before trying again.",
        None => "Nothing reached the window, so it is safe to try again.",
    };
    format!("{} {after}", reply.error.as_deref().unwrap_or_default())
}

fn said(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn failed(text: &str) -> Value {
    let mut result = said(text);
    result["isError"] = true.into();
    result
}
