//! `kiln plugin new|add|list|check|publish`: author, install and ship plugins (a Rust crate plus optional Swift and
//! Kotlin halves, one version). See `docs/plugins.md`.

mod add;
mod check;
mod edit;
mod list;
mod manifest;
mod new;
mod publish;

use crate::fail::{Done, Fail};
use crate::project::Project;
use std::io::IsTerminal;
use std::path::{Component, Path, PathBuf};

/// Where a plugin's Swift package finds the plugin kit. kiln does not publish the kit yet: these are the coordinates it
/// will have. Inside an app the app's own copy (`ios/KilnPluginKit`, `android/kiln-plugin-kit`) replaces them.
/// SwiftPM names a package by the last part of its URL, so this must end in `KilnPluginKit`: the app's own copy replaces it.
pub const KIT_SWIFT_URL: &str = "https://github.com/kiln-rs/KilnPluginKit.git";
pub const KIT_MAVEN: &str = "dev.kiln:kiln-plugin-kit";
pub const KIT_VERSION: &str = "0.1.0";

pub const USAGE: &str = "\
kiln plugin new <name> [--dest DIR] [--group com.acme] [--no-ios] [--no-android] [--kiln DIR]
kiln plugin add <path|crate[@version]|git-url> [--yes] [--no-permissions] [--rev REF] [--project DIR]
kiln plugin list [--project DIR]
kiln plugin check [--project DIR | --dir PLUGIN_DIR]
kiln plugin publish [--bump patch|minor|major|X.Y.Z] [--maven central|github|local] [--dry-run] [--resume] [--dir PLUGIN_DIR]

  A plugin is one Rust crate plus an optional Swift package and Gradle module that share one version. See docs/plugins.md.
  new      scaffold a plugin (kiln-plugin.toml, src/lib.rs with a fake native half, Package.swift + ios/, android/, CI, README)
  add      wire a plugin into the app: Cargo dependency, SwiftPM package, Gradle module, Info.plist keys and Android
           permissions (printed first; merged with --yes or after a y/N answer on a terminal), the `.with(..)` line under
           `// kiln:plugins`, kiln-plugins.toml, and the generated KilnPlugins.swift / .kt
  list     the plugins the app uses
  check    Cargo, project.yml, Gradle, lib.rs and the generated files agree (exit 1 and the fix for each problem if not);
           inside a plugin folder: manifest, Cargo.toml, Swift and Kotlin halves agree
  publish  from a plugin folder: check, test, bump, `cargo publish`, Maven, git tag. --dry-run changes nothing and lists
           every step and every missing prerequisite. A failure never rolls back: it stops with a report of what is out;
           --resume finishes the rest at the same version. Credentials only from environment variables (names in docs/plugins.md).
  Native code in a plugin runs with the app's full rights: read it before adding a plugin.";

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let Some((sub, rest)) = tokens.split_first() else {
        return Err(Fail::usage(
            "expected: kiln plugin new|add|list|check|publish (kiln plugin --help)",
        ));
    };
    match sub.as_str() {
        "new" => new::run(rest),
        "add" => add::run(rest),
        "list" => list::run(rest),
        "check" => check::run(rest),
        "publish" => publish::run(rest),
        other => Err(Fail::usage(format!(
            "unknown plugin command '{other}' (kiln plugin --help)"
        ))),
    }
}

/// `to` relative to the directory `from` (both absolute): `../../plugins/x`.
pub fn rel_path(from: &Path, to: &Path) -> String {
    let from: Vec<Component> = from.components().collect();
    let to: Vec<Component> = to.components().collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..from.len() {
        out.push("..");
    }
    for c in &to[common..] {
        out.push(c);
    }
    if out.as_os_str().is_empty() {
        ".".into()
    } else {
        out.to_string_lossy().into_owned()
    }
}

/// Writes `text` when it differs from the file; says whether it did.
pub fn write_if_changed(path: &Path, text: &str) -> Result<bool, Fail> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(false);
    }
    std::fs::write(path, text).map_err(|e| Fail::new(format!("{}: {e}", path.display())))?;
    Ok(true)
}

pub fn read(path: &Path) -> Result<String, Fail> {
    std::fs::read_to_string(path).map_err(|e| Fail::new(format!("{}: {e}", path.display())))
}

/// y/N on a terminal. `None` when nobody can answer (not a terminal): the caller must not assume yes.
pub fn ask(question: &str) -> Option<bool> {
    if !std::io::stdin().is_terminal() {
        return None;
    }
    eprint!("{question} [y/N] ");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).ok()?;
    Some(matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

/// Paths of the generated registry files of a project.
pub fn generated_files(p: &Project) -> (Option<PathBuf>, Option<PathBuf>) {
    let swift = p
        .app
        .as_ref()
        .filter(|_| p.ios)
        .map(|a| p.root.join(format!("ios/{a}/KilnPlugins.swift")));
    let kotlin = p.android.then(|| {
        p.root.join(format!(
            "android/app/src/main/kotlin/{}/KilnPlugins.kt",
            p.bundle_id.replace('.', "/")
        ))
    });
    (swift, kotlin)
}

/// Regenerates `KilnPlugins.swift` / `.kt` from `kiln-plugins.toml` (through the skill's generator). Files are only
/// rewritten when the content differs, so Xcode and Gradle do not rebuild for nothing. Returns the files it changed
/// (with `write` false: the files that are out of date, nothing is written).
pub fn regenerate(p: &Project, write: bool) -> Result<Vec<PathBuf>, Fail> {
    let toml = p.root.join(manifest::REGISTRY);
    if !toml.is_file() {
        return Ok(vec![]);
    }
    let root = crate::new::kiln_root(None)?;
    let script = root.join("skills/kiln/scripts/gen-plugins.py");
    let (swift, kotlin) = generated_files(p);
    let tmp = std::env::temp_dir().join(format!("kiln-gen-{}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let mut c = crate::proc::cmd("python3");
    c.arg(&script).args(["--toml"]).arg(&toml).args([
        "--crate",
        &p.crate_name,
        "--bundle",
        &p.bundle_id,
    ]);
    let (tmp_swift, tmp_kotlin) = (tmp.join("KilnPlugins.swift"), tmp.join("KilnPlugins.kt"));
    if swift.is_some() {
        c.arg("--swift").arg(&tmp_swift);
    }
    if kotlin.is_some() {
        c.arg("--kotlin").arg(&tmp_kotlin);
    }
    let r = crate::proc::capture(&mut c);
    let mut changed = vec![];
    if r.is_ok() {
        for (dest, src) in [(swift, tmp_swift), (kotlin, tmp_kotlin)] {
            if let Some(dest) = dest {
                let new = read(&src)?;
                if write {
                    if let Some(dir) = dest.parent() {
                        std::fs::create_dir_all(dir)?;
                    }
                    if write_if_changed(&dest, &new)? {
                        changed.push(dest);
                    }
                } else if std::fs::read_to_string(&dest).ok().as_deref() != Some(new.as_str()) {
                    changed.push(dest);
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    r.map_err(|e| Fail::new(format!("generating KilnPlugins: {}", e.msg)).step("generate"))?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths() {
        let r = |a: &str, b: &str| rel_path(Path::new(a), Path::new(b));
        assert_eq!(r("/p/app/ios", "/p/plugins/x"), "../../plugins/x");
        assert_eq!(r("/p/app", "/p/app/plugins/x"), "plugins/x");
        assert_eq!(r("/p/app", "/p/app"), ".");
        assert_eq!(r("/a/b", "/c"), "../../c");
    }
}
