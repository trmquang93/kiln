//! `rustcanvas new`: scaffold through the skill's `scaffold.sh` (the one place that knows the templates).

use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::proc::{cmd, Steps};
use serde_json::json;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "\
rustcanvas new <name> [--bundle-id com.acme.app] [--crate my_core] [--dest DIR] [--no-ios] [--no-android] [--rustcanvas DIR] [--json]

  Scaffolds an iOS + Android project around a rustcanvas app (counter starter, flow tests, reflex CLI, host views).
  <name>       letters, digits, '-' or '_', starting with a letter; app = PascalCase(name), crate = snake_case(name)
  --bundle-id  default com.example.<name>; iOS bundle id = Android package
  --dest       default ./<name>; must be missing or empty
  --rustcanvas       rustcanvas checkout holding skills/ (default: $RUSTCANVAS, else the checkout this binary was built from)";

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(
        tokens,
        &["bundle-id", "crate", "dest", "rustcanvas"],
        &["no-ios", "no-android"],
    )?;
    let [name] = a.pos.as_slice() else {
        return Err(Fail::usage("expected exactly one <name>"));
    };
    let (app, crate_name) = names(name)?;
    let bundle = a
        .value("bundle-id")
        .map(String::from)
        .unwrap_or_else(|| format!("com.example.{}", crate_name.replace('_', "")));
    let crate_name = a.value("crate").map(String::from).unwrap_or(crate_name);
    let dest = PathBuf::from(a.value("dest").unwrap_or(name));
    let (ios, android) = (!a.flag("no-ios"), !a.flag("no-android"));
    if !ios && !android {
        return Err(Fail::usage(
            "nothing to generate (--no-ios and --no-android)",
        ));
    }
    let root = rustcanvas_root(a.value("rustcanvas"))?;

    let mut c = cmd("bash");
    c.arg(root.join("skills/rustcanvas/scripts/scaffold.sh"))
        .args([
            "--ui",
            "canvas",
            "--name",
            &app,
            "--bundle-id",
            &bundle,
            "--crate",
            &crate_name,
            "--dest",
        ])
        .arg(&dest)
        .env("RUSTCANVAS", &root);
    if !ios {
        c.arg("--no-ios");
    }
    if !android {
        c.arg("--no-android");
    }
    let mut steps = Steps::default();
    let out = steps.run("scaffold", c)?;
    let dir = dest.canonicalize()?;
    let gradle_wrapper = out.iter().any(|l| l.starts_with("gradle wrapper: created"));
    let mut platforms = vec![];
    if ios {
        platforms.push("ios");
    }
    if android {
        platforms.push("android");
    }
    Ok(Done {
        human: format!("created {} (app {app}, crate {crate_name}, bundle id {bundle}); next: cd {} && rustcanvas build {}", dir.display(), dir.display(), platforms[0]),
        json: json!({
            "dir": dir, "app": app, "crate": crate_name, "bundle_id": bundle, "platforms": platforms,
            "gradle_wrapper": gradle_wrapper && android, "rustcanvas": root, "steps": steps.to_json(),
        }),
    })
}

/// (PascalCase app name, snake_case crate name) from a user-facing name like `my-app`, `MyApp` or `my_app`.
pub fn names(name: &str) -> Result<(String, String), Fail> {
    let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(Fail::usage(format!(
            "invalid name '{name}': use letters, digits, '-' or '_', starting with a letter"
        )));
    }
    let mut words: Vec<String> = vec![];
    for part in name.split(['-', '_']).filter(|p| !p.is_empty()) {
        // split camelCase on lower -> upper boundaries
        let mut cur = String::new();
        let mut prev_lower = false;
        for ch in part.chars() {
            if ch.is_ascii_uppercase() && prev_lower {
                words.push(std::mem::take(&mut cur));
            }
            prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
            cur.push(ch);
        }
        words.push(cur);
    }
    let app: String = words
        .iter()
        .map(|w| w[..1].to_ascii_uppercase() + &w[1..])
        .collect();
    let krate = words
        .iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_");
    if [
        "rustcanvas",
        "core",
        "std",
        "alloc",
        "test",
        "uniffi",
        "serde_json",
        "reflex",
    ]
    .contains(&krate.as_str())
    {
        return Err(Fail::usage(format!("'{krate}' clashes with a crate or binary name the scaffold uses; pick another name or pass --crate")));
    }
    Ok((app, krate))
}

fn is_rustcanvas_root(p: &Path) -> bool {
    p.join("skills/rustcanvas/scripts/scaffold.sh").is_file() && p.join("rustcanvas/Cargo.toml").is_file()
}

/// rustcanvas checkout: --rustcanvas, $RUSTCANVAS, the checkout this binary was built from, or an ancestor of the binary.
pub fn rustcanvas_root(flag: Option<&str>) -> Result<PathBuf, Fail> {
    if let Some(p) = flag {
        let p = PathBuf::from(p);
        return if is_rustcanvas_root(&p) {
            Ok(p.canonicalize()?)
        } else {
            Err(Fail::new(format!(
                "--rustcanvas {}: not a rustcanvas checkout (no skills/rustcanvas/scripts/scaffold.sh)",
                p.display()
            )))
        };
    }
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(k) = std::env::var("RUSTCANVAS") {
        cands.push(k.into());
    }
    cands.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    if let Ok(exe) = std::env::current_exe() {
        cands.extend(exe.ancestors().skip(1).map(Path::to_path_buf));
    }
    cands
        .into_iter()
        .find(|p| is_rustcanvas_root(p))
        .and_then(|p| p.canonicalize().ok())
        .ok_or_else(|| Fail::new("rustcanvas checkout not found: this command copies the starter app, host views and skill from the repository (not shipped in the crate). Run `git clone https://github.com/trmquang93/rustcanvas`, then pass --rustcanvas <path> or set RUSTCANVAS=<path> (it must contain skills/rustcanvas)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_app_and_crate_names() {
        assert_eq!(names("demo").unwrap(), ("Demo".into(), "demo".into()));
        assert_eq!(names("my-app").unwrap(), ("MyApp".into(), "my_app".into()));
        assert_eq!(names("MyApp").unwrap(), ("MyApp".into(), "my_app".into()));
        assert_eq!(
            names("my_app2").unwrap(),
            ("MyApp2".into(), "my_app2".into())
        );
    }

    #[test]
    fn rejects_bad_names() {
        assert!(names("1app").is_err());
        assert!(names("a b").is_err());
        assert!(names("rustcanvas").is_err());
        assert!(names("").is_err());
    }

    #[test]
    fn finds_this_checkout() {
        assert!(rustcanvas_root(None).is_ok());
    }
}
