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
  --rustcanvas       rustcanvas checkout holding skills/ (default: $RUSTCANVAS, else the checkout this binary was built from, else the
                     scaffold embedded in this binary, extracted to the cache dir; the app then depends on the registry crate)";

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
    c.arg(root.path.join("skills/rustcanvas/scripts/scaffold.sh"))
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
        .env("RUSTCANVAS", &root.path);
    if !ios {
        c.arg("--no-ios");
    }
    if !android {
        c.arg("--no-android");
    }
    let mut steps = Steps::default();
    let out = steps.run("scaffold", c)?;
    let dir = dest.canonicalize()?;
    if root.embedded {
        // no checkout to point at: the app builds against the published framework crate
        let manifest = dir.join(&crate_name).join("Cargo.toml");
        let text = std::fs::read_to_string(&manifest)?;
        std::fs::write(&manifest, registry_dependency(&text, &root.version()))?;
    }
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
            "gradle_wrapper": gradle_wrapper && android, "rustcanvas": root.path, "source": root.source(), "steps": steps.to_json(),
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

/// Where the starter app, host views and skill scripts are read from.
pub struct Root {
    pub path: PathBuf,
    /// The tree embedded in this binary (extracted to the cache dir), not a repository checkout.
    pub embedded: bool,
}

impl Root {
    pub fn source(&self) -> &'static str {
        if self.embedded {
            "embedded"
        } else {
            "checkout"
        }
    }

    /// Version of the framework crate this root holds (`rustcanvas/Cargo.toml`).
    pub fn rustcanvas_version(&self) -> String {
        std::fs::read_to_string(self.path.join("rustcanvas/Cargo.toml"))
            .ok()
            .and_then(|t| {
                t.lines().find_map(|l| {
                    l.strip_prefix("version = ")
                        .map(|v| v.trim().trim_matches('"').to_string())
                })
            })
            .unwrap_or_else(|| "0.1.0".into())
    }

    /// Registry requirement for it: `0.1` for 0.1.x, `1` for 1.x.
    pub fn version(&self) -> String {
        let v = self.rustcanvas_version();
        let mut parts = v.split('.');
        let major = parts.next().unwrap_or("0");
        if major == "0" {
            format!("0.{}", parts.next().unwrap_or("0"))
        } else {
            major.to_string()
        }
    }
}

/// Turns the path dependency on the framework crate into a registry one: `rustcanvas = { path = ".." }` and
/// `rustcanvas = { version = "..", path = ".." }` become `rustcanvas = "<version>"`; other lines are untouched.
pub fn registry_dependency(manifest: &str, version: &str) -> String {
    let mut out: Vec<String> = manifest
        .lines()
        .map(|l| {
            if l.starts_with("rustcanvas = {") && l.contains("path =") && !l.contains("features") {
                format!("rustcanvas = \"{version}\"")
            } else {
                l.to_string()
            }
        })
        .collect();
    out.push(String::new());
    out.join("\n")
}

/// Where the scaffold files come from: --rustcanvas, $RUSTCANVAS, the checkout this binary was built from, an ancestor of the
/// binary (all repository checkouts, so repository development sees its own edits), else the copy embedded in the binary.
pub fn rustcanvas_root(flag: Option<&str>) -> Result<Root, Fail> {
    if let Some(p) = flag {
        let p = PathBuf::from(p);
        return if is_rustcanvas_root(&p) {
            Ok(Root { path: p.canonicalize()?, embedded: false })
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
    if let Some(p) = cands
        .into_iter()
        .find(|p| is_rustcanvas_root(p))
        .and_then(|p| p.canonicalize().ok())
    {
        return Ok(Root { path: p, embedded: false });
    }
    Ok(Root { path: crate::embedded::extract()?, embedded: true })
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
        let r = rustcanvas_root(None).unwrap();
        assert!(!r.embedded, "the repository this test runs in wins over the embedded copy");
    }

    #[test]
    fn registry_dependency_replaces_only_the_path_line() {
        let t = "[dependencies]\nrustcanvas = { path = \"/x/rustcanvas\" }\nserde_json = \"1\"\n";
        assert_eq!(registry_dependency(t, "0.1"), "[dependencies]\nrustcanvas = \"0.1\"\nserde_json = \"1\"\n");
        let t = "rustcanvas = { version = \"0.1.0\", path = \"../rustcanvas\" }\n";
        assert_eq!(registry_dependency(t, "0.1"), "rustcanvas = \"0.1\"\n");
        let keep = "rustcanvas = { path = \"..\", features = [\"render\"] }\n";
        assert_eq!(registry_dependency(keep, "0.1"), keep, "a line with features is left for a human");
    }
}
