//! `rustcanvas plugin list`: the plugins the app uses.

use super::manifest::Registry;
use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::project::Project;
use serde_json::json;

const BUILTIN: [&str; 6] = [
    "haptics",
    "clipboard",
    "a11y",
    "open_url",
    "share",
    "lifecycle",
];

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(tokens, &["project"], &[])?;
    if !a.pos.is_empty() {
        return Err(Fail::usage("rustcanvas plugin list takes no arguments"));
    }
    let p = Project::find(a.value("project"))?;
    let reg = Registry::load(&p.root)?;
    let mut human = vec![format!("built in: {}", BUILTIN.join(", "))];
    for e in &reg.entries {
        let halves = [
            e.swift_package.as_ref().map(|_| "ios"),
            e.kotlin_class.as_ref().map(|_| "android"),
        ];
        let halves: Vec<&str> = halves.into_iter().flatten().collect();
        human.push(format!(
            "{} {} ({} {}, api {}, native: {})",
            e.ns,
            e.version,
            e.crate_name,
            e.source.name(),
            e.api,
            if halves.is_empty() {
                "none".into()
            } else {
                halves.join("+")
            }
        ));
    }
    if reg.entries.is_empty() {
        human.push("no other plugins (rustcanvas plugin add <path|crate|git>)".into());
    }
    Ok(Done {
        human: human.join("\n"),
        json: json!({
            "project": p.root,
            "builtin": BUILTIN,
            "plugins": reg.entries.iter().map(|e| json!({
                "ns": e.ns, "crate": e.crate_name, "version": e.version, "api": e.api, "source": e.source.name(),
                "path": e.path, "git": e.git, "ios": e.swift_package, "android": e.kotlin_class,
                "permissions": e.permissions, "plist": e.plist.keys().collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
        }),
    })
}
