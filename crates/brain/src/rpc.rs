//! JSON-RPC 2.0, one message per line, for agents and tool servers on stdin and stdout.

use serde_json::{Value, json};

use crate::problem::Problem;
use crate::program::Program;

pub struct Rpc {
    program: Program,
    calls: u64,
}

pub enum Message {
    Reply(u64, Result<Value, Fault>),
    Note { method: String, params: Value },
    Call { id: Value, method: String, params: Value },
}

/// Why a call failed.
#[derive(Debug)]
pub enum Fault {
    Refused { code: i64, message: String },
    Broken(Problem),
}

impl Fault {
    pub fn refused(error: &Value) -> Self {
        let said = error["data"]["details"].as_str();
        let message = said.or(error["message"].as_str()).unwrap_or_default();
        Fault::Refused { code: error["code"].as_i64().unwrap_or_default(), message: message.into() }
    }
}

impl From<Problem> for Fault {
    fn from(problem: Problem) -> Self {
        Fault::Broken(problem)
    }
}

impl From<Fault> for Problem {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Refused { message, .. } => Problem::said(message),
            Fault::Broken(problem) => problem,
        }
    }
}

impl Rpc {
    pub fn new(program: Program) -> Self {
        Rpc { program, calls: 0 }
    }

    fn write(&self, mut message: Value) {
        message["jsonrpc"] = "2.0".into();
        self.program.send(message.to_string());
    }

    /// Sends a call and returns the number its reply will carry.
    pub fn ask(&mut self, method: &str, params: Value) -> u64 {
        self.calls += 1;
        self.write(json!({ "id": self.calls, "method": method, "params": params }));
        self.calls
    }

    pub fn note(&self, method: &str, params: Value) {
        self.write(json!({ "method": method, "params": params }));
    }

    /// Notes this once the program is stopped in the middle of its work.
    pub fn note_on_stop(&mut self, method: &str, params: Value) {
        self.program.on_stop(json!({ "jsonrpc": "2.0", "method": method, "params": params }).to_string());
    }

    pub fn done(&mut self) {
        self.program.done();
    }

    pub fn answer(&self, id: Value, result: Value) {
        self.write(json!({ "id": id, "result": result }));
    }

    pub fn refuse(&self, id: Value, method: &str) {
        let message = format!("Method not found: {method}");
        self.write(json!({ "id": id, "error": { "code": -32601, "message": message } }));
    }

    /// The next message, or nothing once the program is over.
    pub async fn next(&mut self) -> Option<Message> {
        loop {
            // Some agents print a banner before they start talking.
            let Ok(Value::Object(mut m)) = serde_json::from_str(&self.program.next().await?) else {
                continue;
            };
            let id = m.remove("id");
            let mut take = |name| m.remove(name).unwrap_or_default();
            if let Value::String(method) = take("method") {
                let params = take("params");
                return Some(match id {
                    Some(id) => Message::Call { id, method, params },
                    None => Message::Note { method, params },
                });
            }
            if let Some(id) = id.as_ref().and_then(Value::as_u64) {
                let result = match take("error") {
                    Value::Null => Ok(take("result")),
                    error => Err(Fault::refused(&error)),
                };
                return Some(Message::Reply(id, result));
            }
        }
    }

    /// Calls a server that has nothing to ask in return.
    pub async fn call(&mut self, method: &str, params: Value) -> Option<Result<Value, Fault>> {
        let id = self.ask(method, params);
        loop {
            match self.next().await? {
                Message::Reply(reply, result) if reply == id => return Some(result),
                Message::Call { id, method, .. } => self.refuse(id, &method),
                Message::Reply(..) | Message::Note { .. } => {}
            }
        }
    }
}
