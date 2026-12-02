//! One error type for every command: a message, the step that failed and the tail of its output.

use serde_json::{json, Value};

#[derive(Debug)]
pub struct Fail {
    pub msg: String,
    pub step: Option<String>,
    pub log_tail: Vec<String>,
    /// 2 = bad usage, 1 = anything else.
    pub code: i32,
}

impl Fail {
    pub fn new(msg: impl Into<String>) -> Fail {
        Fail {
            msg: msg.into(),
            step: None,
            log_tail: vec![],
            code: 1,
        }
    }
    pub fn usage(msg: impl Into<String>) -> Fail {
        Fail {
            code: 2,
            ..Fail::new(msg)
        }
    }
    pub fn step(mut self, name: &str) -> Fail {
        self.step = Some(name.to_string());
        self
    }
    pub fn tail(mut self, lines: Vec<String>) -> Fail {
        self.log_tail = lines;
        self
    }
    pub fn to_json(&self, command: &str) -> Value {
        json!({
            "ok": false, "command": command, "error": self.msg, "step": self.step,
            "log_tail": self.log_tail, "exit_code": self.code,
        })
    }
}

impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Fail {
        Fail::new(e.to_string())
    }
}

/// What a command returns on success: the JSON fields (without `ok`/`command`/`duration_ms`) and one human line.
pub struct Done {
    pub json: Value,
    pub human: String,
}
