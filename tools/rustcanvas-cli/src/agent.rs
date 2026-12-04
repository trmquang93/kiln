//! The agent inbox of a running app: write `agent-in.txt`, wait for `agent-out.txt` (see README "On a device").

use crate::args::Args;
use crate::build::Platform;
use crate::fail::{Done, Fail};
use crate::proc::{capture, cmd};
use crate::project::Project;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

pub const USAGE: &str = "\
rustcanvas agent ios|android \"<commands>\" [--device ID] [--timeout MS] [--project DIR] [--json]

  Sends reflex commands (`ls; do Increment; ls`) to the RUNNING debug app through its inbox and prints the replies
  (one JSON value per command that replies). Needs the app in the foreground; the host polls about every 250 ms.
  Default timeout 5000 ms. Without --device: the only booted simulator / the only attached Android device.";

/// A running app on one simulator or Android device.
pub enum Target {
    Ios { udid: String },
    Android { serial: String },
}

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(tokens, &["device", "timeout", "project"], &[])?;
    let [plat, commands] = a.pos.as_slice() else {
        return Err(Fail::usage(
            "expected: rustcanvas agent ios|android \"<commands>\"",
        ));
    };
    let platform = Platform::parse(plat)?;
    let p = Project::find(a.value("project"))?;
    let timeout = a
        .value("timeout")
        .map(|t| {
            t.parse::<u64>()
                .map_err(|_| Fail::usage("--timeout needs milliseconds"))
        })
        .transpose()?
        .unwrap_or(5000);
    let target = match platform {
        Platform::Ios => Target::Ios {
            udid: crate::dev::ios_device(a.value("device"))?,
        },
        Platform::Android => Target::Android {
            serial: crate::dev::android_device(a.value("device"))?,
        },
    };
    let replies = send(
        &target,
        match platform {
            Platform::Android => p.android_id(),
            Platform::Ios => &p.bundle_id,
        },
        commands,
        Duration::from_millis(timeout),
    )?;
    Ok(Done {
        human: replies
            .iter()
            .map(Value::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
        json: json!({ "platform": plat, "replies": replies }),
    })
}

/// Deliver `commands` and return the replies. Removes the stale reply first, writes the input atomically (tmp + rename).
pub fn send(
    target: &Target,
    bundle_id: &str,
    commands: &str,
    timeout: Duration,
) -> Result<Vec<Value>, Fail> {
    let text = match target {
        Target::Ios { udid } => send_ios(udid, bundle_id, commands, timeout)?,
        Target::Android { serial } => send_android(serial, bundle_id, commands, timeout)?,
    };
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap_or_else(|_| json!(l)))
        .collect())
}

fn timeout_err() -> Fail {
    Fail::new("no reply from the app: is it running in the foreground, a debug build with the agent inbox (host agentPump), and the data dir writable?").step("agent")
}

fn send_ios(udid: &str, bundle: &str, commands: &str, timeout: Duration) -> Result<String, Fail> {
    let data = capture(cmd("xcrun").args(["simctl", "get_app_container", udid, bundle, "data"]))
        .map_err(|e| {
            Fail::new(format!(
                "app {bundle} is not installed on simulator {udid}: {}",
                e.msg
            ))
            .step("agent")
        })?;
    let dir = PathBuf::from(data.trim()).join("Library/Application Support");
    let (inp, out, tmp) = (
        dir.join("agent-in.txt"),
        dir.join("agent-out.txt"),
        dir.join(".agent-in.tmp"),
    );
    let _ = std::fs::remove_file(&out);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(&tmp, commands)?;
    std::fs::rename(&tmp, &inp)?;
    let t = Instant::now();
    while t.elapsed() < timeout {
        // the app deletes the input before writing the output, so the output is complete once the input is gone
        if !inp.exists() {
            if let Ok(s) = std::fs::read_to_string(&out) {
                return Ok(s);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(timeout_err())
}

fn adb_shell(serial: &str, script: &str) -> std::process::Command {
    let mut c = cmd("adb");
    c.args(["-s", serial, "shell", script]);
    c
}

fn send_android(
    serial: &str,
    pkg: &str,
    commands: &str,
    timeout: Duration,
) -> Result<String, Fail> {
    let run_as = |sh: &str| format!("run-as {pkg} sh -c '{sh}'");
    capture(&mut adb_shell(serial, &run_as("rm -f files/agent-out.txt"))).map_err(|e| {
        Fail::new(format!(
            "cannot reach {pkg} on {serial} (installed, debuggable?): {}",
            e.msg
        ))
        .step("agent")
    })?;
    let mut w = adb_shell(
        serial,
        &run_as("cat > files/.agent-in.tmp && mv files/.agent-in.tmp files/agent-in.txt"),
    );
    let mut child = w
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    child
        .stdin
        .take()
        .expect("piped")
        .write_all(commands.as_bytes())?;
    if !child.wait()?.success() {
        return Err(Fail::new("could not write agent-in.txt on the device").step("agent"));
    }
    let t = Instant::now();
    while t.elapsed() < timeout {
        let gone = capture(&mut adb_shell(
            serial,
            &run_as("test ! -e files/agent-in.txt && echo gone"),
        ))
        .is_ok_and(|s| s.contains("gone"));
        if gone {
            if let Ok(s) = capture(&mut adb_shell(serial, &run_as("cat files/agent-out.txt"))) {
                return Ok(s);
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(timeout_err())
}
