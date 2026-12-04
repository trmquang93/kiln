//! `rustcanvas`: scaffold, build and run rustcanvas apps. Scriptable by design: no prompts, `--json` gives exactly one JSON
//! object on stdout (tool output goes to stderr), exit code 0 ok / 1 failed / 2 bad usage.

mod agent;
mod args;
mod build;
mod dev;
mod embedded;
mod fail;
mod new;
mod plugin;
mod proc;
mod project;

use fail::{Done, Fail};
use serde_json::Value;
use std::time::Instant;

const HELP: &str = "\
rustcanvas: scaffold, build and run rustcanvas apps (the whole UI in Rust, one canvas view per host).

USAGE
  rustcanvas new <name> [--bundle-id ID] [--crate NAME] [--dest DIR] [--no-ios] [--no-android]
  rustcanvas build ios|android [--release] [--device --team ID]
  rustcanvas dev [ios|android] [--device ID] [--then \"<commands>\"]
  rustcanvas agent ios|android \"<commands>\" [--device ID]
  rustcanvas plugin new|add|list|check|publish ...      (rustcanvas plugin --help)

Run `rustcanvas <command> --help` for details. Every command accepts --json (one JSON object on stdout; tool output goes to
stderr) and --project DIR (default: the nearest parent directory that holds build-ios.sh / build-android.sh).
Exit code: 0 ok, 1 failed, 2 bad usage. Nothing prompts.";

fn main() {
    let mut tokens: Vec<String> = std::env::args().skip(1).collect();
    let json = tokens.iter().any(|t| t == "--json");
    tokens.retain(|t| t != "--json");
    let t0 = Instant::now();
    let mut command = tokens.first().cloned().unwrap_or_default();
    if command == "plugin" {
        if let Some(sub) = tokens.get(1).filter(|t| !t.starts_with('-')) {
            command = format!("plugin {sub}");
        }
    }
    let result = dispatch(&tokens);
    let ms = t0.elapsed().as_millis() as u64;
    let code = match result {
        Ok(Some(done)) => {
            if json {
                println!("{}", with_header(done.json, &command, ms));
            } else {
                println!("{}", done.human);
            }
            0
        }
        Ok(None) => 0, // help text already printed
        Err(f) => {
            if json {
                let mut v = f.to_json(&command);
                v["duration_ms"] = ms.into();
                println!("{v}");
            } else {
                eprintln!("error: {}", f.msg);
                for l in &f.lines {
                    eprintln!("{l}");
                }
            }
            f.code
        }
    };
    std::process::exit(code);
}

fn with_header(mut v: Value, command: &str, ms: u64) -> Value {
    let obj = v.as_object_mut().expect("command results are objects");
    let mut out = serde_json::Map::new();
    out.insert("ok".into(), true.into());
    out.insert("command".into(), command.into());
    out.append(obj);
    out.insert("duration_ms".into(), ms.into());
    Value::Object(out)
}

type Run = fn(&[String]) -> Result<Done, Fail>;

fn dispatch(tokens: &[String]) -> Result<Option<Done>, Fail> {
    let Some((cmd, rest)) = tokens.split_first() else {
        println!("{HELP}");
        return Err(Fail::usage("no command given"));
    };
    let wants_help = rest.iter().any(|t| t == "--help" || t == "-h");
    let (usage, run): (&str, Run) = match cmd.as_str() {
        "new" => (new::USAGE, new::run),
        "build" => (build::USAGE, build::run),
        "dev" => (dev::USAGE, dev::run),
        "agent" => (agent::USAGE, agent::run),
        "plugin" => (plugin::USAGE, plugin::run),
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            return Ok(None);
        }
        other => {
            return Err(Fail::usage(format!(
                "unknown command '{other}' (rustcanvas --help)"
            )))
        }
    };
    if wants_help {
        println!("{usage}");
        return Ok(None);
    }
    run(rest).map(Some)
}
