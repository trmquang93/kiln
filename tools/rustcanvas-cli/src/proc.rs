//! Running external tools: output streams to stderr (stdout stays clean for `--json`) and the tail is kept for errors.

use crate::fail::Fail;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Instant;

const TAIL_LINES: usize = 40;

/// A command with rustup / cargo on PATH (the skill's scripts do the same; Homebrew's rustup is not on PATH by default).
pub fn cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    c.env("PATH", path_with_rust());
    c
}

fn path_with_rust() -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    let old = std::env::var("PATH").unwrap_or_default();
    format!("/opt/homebrew/opt/rustup/bin:{home}/.cargo/bin:{old}")
}

/// First `name` found on PATH (including the rust dirs above).
pub fn which(name: &str) -> Option<PathBuf> {
    path_with_rust()
        .split(':')
        .map(|d| PathBuf::from(d).join(name))
        .find(|p| p.is_file())
}

#[derive(Default)]
pub struct Steps {
    pub done: Vec<(String, u128)>,
}

impl Steps {
    /// Run `c`, streaming stdout+stderr to our stderr. Returns every output line on success.
    pub fn run(&mut self, name: &str, c: Command) -> Result<Vec<String>, Fail> {
        let t = Instant::now();
        eprintln!("rustcanvas: {name}");
        let r = run_streaming(c);
        self.done.push((name.to_string(), t.elapsed().as_millis()));
        match r {
            Ok((true, lines)) => Ok(lines),
            Ok((false, lines)) => {
                let tail = lines[lines.len().saturating_sub(TAIL_LINES)..].to_vec();
                Err(Fail::new(format!("{name} failed")).step(name).tail(tail))
            }
            Err(e) => Err(Fail::new(format!("{name}: {e}")).step(name)),
        }
    }
    pub fn to_json(&self) -> serde_json::Value {
        self.done
            .iter()
            .map(|(n, ms)| serde_json::json!({ "name": n, "ms": ms }))
            .collect()
    }
}

fn run_streaming(mut c: Command) -> std::io::Result<(bool, Vec<String>)> {
    let (reader, writer) = std::io::pipe()?;
    c.stdin(Stdio::null())
        .stdout(writer.try_clone()?)
        .stderr(writer);
    let mut child = c.spawn()?;
    drop(c); // closes our copies of the write end, so the reader sees EOF when the child exits
    let mut lines = VecDeque::new();
    let mut r = BufReader::new(reader);
    let mut buf = Vec::new();
    while r.read_until(b'\n', &mut buf)? > 0 {
        let line = String::from_utf8_lossy(&buf).trim_end().to_string();
        eprintln!("{line}");
        lines.push_back(line);
        buf.clear();
    }
    let ok = child.wait()?.success();
    Ok((ok, lines.into()))
}

/// Run a short query quietly and return stdout; failure carries stderr.
pub fn capture(c: &mut Command) -> Result<String, Fail> {
    let out = c
        .stdin(Stdio::null())
        .output()
        .map_err(|e| Fail::new(format!("cannot run {:?}: {e}", c.get_program())))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(Fail::new(format!(
            "{:?} failed: {}",
            c.get_program(),
            err.trim()
        )))
    }
}
