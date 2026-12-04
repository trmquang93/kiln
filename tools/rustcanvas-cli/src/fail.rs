//! One error type for every command: a message, the step that failed and the tail of its output.

use serde_json::{json, Value};

use std::ops::{Deref, DerefMut};

/// Boxed so `Result<_, Fail>` stays small (clippy::result_large_err); the fields read through `Deref`.
#[derive(Debug)]
pub struct Fail(Box<FailInfo>);

impl Deref for Fail {
    type Target = FailInfo;
    fn deref(&self) -> &FailInfo {
        &self.0
    }
}

impl DerefMut for Fail {
    fn deref_mut(&mut self) -> &mut FailInfo {
        &mut self.0
    }
}

#[derive(Debug)]
pub struct FailInfo {
    pub msg: String,
    pub step: Option<String>,
    pub log_tail: Vec<String>,
    /// 2 = bad usage, 1 = anything else.
    pub code: i32,
    /// Lines for a person, printed after the error (not part of the JSON; the JSON has `extra`).
    pub lines: Vec<String>,
    /// More JSON fields for the failure object (a report that explains what happened, e.g. `plugin check`).
    pub extra: Option<Value>,
}

impl Fail {
    pub fn new(msg: impl Into<String>) -> Fail {
        Fail(Box::new(FailInfo {
            msg: msg.into(),
            step: None,
            log_tail: vec![],
            code: 1,
            lines: vec![],
            extra: None,
        }))
    }
    pub fn usage(msg: impl Into<String>) -> Fail {
        let mut f = Fail::new(msg);
        f.code = 2;
        f
    }
    pub fn step(mut self, name: &str) -> Fail {
        self.step = Some(name.to_string());
        self
    }
    pub fn tail(mut self, lines: Vec<String>) -> Fail {
        self.log_tail = lines;
        self
    }
    pub fn lines(mut self, lines: Vec<String>) -> Fail {
        self.lines = lines;
        self
    }
    pub fn extra(mut self, extra: Value) -> Fail {
        self.extra = Some(extra);
        self
    }
    pub fn to_json(&self, command: &str) -> Value {
        let mut v = json!({
            "ok": false, "command": command, "error": self.msg, "step": self.step,
            "log_tail": self.log_tail, "exit_code": self.code,
        });
        if let (Some(Value::Object(extra)), Some(obj)) = (&self.extra, v.as_object_mut()) {
            for (k, x) in extra {
                obj.insert(k.clone(), x.clone());
            }
        }
        v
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
