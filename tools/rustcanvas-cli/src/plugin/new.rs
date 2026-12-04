//! `rustcanvas plugin new <name>`: renders `skills/rustcanvas/templates/plugin/`.

use super::{
    kit_maven_version, placeholder_owner, rel_path, unpublished, KIT_ANDROID_URL, KIT_MAVEN,
    KIT_SWIFT_URL, KIT_VERSION,
};
use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::proc::{capture, cmd};
use serde_json::json;
use std::path::{Path, PathBuf};

/// Names derived from `battery` / `my-sensor` / `rustcanvas-plugin-battery`.
#[derive(Debug, PartialEq)]
pub struct Names {
    pub ns: String,
    pub crate_name: String,
    pub crate_ident: String,
    pub type_name: String,
    pub swift_pkg: String,
    pub swift_class: String,
    pub artifact: String,
}

pub fn names(input: &str) -> Result<Names, Fail> {
    let ok = input
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && input
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(Fail::usage(format!(
            "invalid plugin name '{input}': use letters, digits, '-' or '_', starting with a letter"
        )));
    }
    let base = input.strip_prefix("rustcanvas-plugin-").unwrap_or(input);
    let ns = snake(base);
    if ns.is_empty()
        || [
            "haptics",
            "clipboard",
            "a11y",
            "open_url",
            "share",
            "lifecycle",
            "permissions",
        ]
        .contains(&ns.as_str())
    {
        return Err(Fail::usage(format!(
            "'{ns}' is a built-in plugin namespace; pick another name"
        )));
    }
    let type_name: String = ns
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| w[..1].to_ascii_uppercase() + &w[1..])
        .collect();
    Ok(Names {
        crate_name: format!("rustcanvas-plugin-{}", ns.replace('_', "-")),
        crate_ident: format!("rustcanvas_plugin_{ns}"),
        swift_pkg: format!("RustCanvas{type_name}"),
        swift_class: format!("{type_name}Plugin"),
        artifact: format!("rustcanvas-{}", ns.replace('_', "-")),
        type_name,
        ns,
    })
}

/// `MySensor`, `my-sensor`, `my_sensor` -> `my_sensor`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in name.chars() {
        if ch == '-' || ch == '_' {
            if !out.ends_with('_') && !out.is_empty() {
                out.push('_');
            }
            prev_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && prev_lower {
            out.push('_');
        }
        prev_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        out.push(ch.to_ascii_lowercase());
    }
    out.trim_end_matches('_').to_string()
}

fn valid_group(g: &str) -> bool {
    !g.is_empty()
        && g.split('.').all(|p| {
            p.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
}

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(
        tokens,
        &["dest", "group", "rustcanvas", "owner", "widget"],
        &["no-ios", "no-android"],
    )?;
    let [name] = a.pos.as_slice() else {
        return Err(Fail::usage(
            "expected exactly one <name>: rustcanvas plugin new battery",
        ));
    };
    let n = names(name)?;
    let group = a.value("group").unwrap_or("com.example").to_string();
    if !valid_group(&group) {
        return Err(Fail::usage(format!(
            "--group '{group}' must be a lowercase dotted Maven group id, e.g. com.acme"
        )));
    }
    // The manifest and Cargo.toml name the repository the Swift package is fetched from. There is no default owner: a
    // guessed one (`your-name`) produces a URL that looks real and 404s, so the author is asked to name it instead.
    let owner = match a.value("owner") {
        Some(o) => o.to_string(),
        None => {
            return Err(Fail::usage(format!(
                "--owner <github-user-or-org> is required: it becomes the repository URL of {}, and only you know it.\n        e.g. rustcanvas plugin new {} --owner octocat --group com.acme",
                n.crate_name, name
            )))
        }
    };
    if let Some(bad) = placeholder_owner(&owner) {
        return Err(Fail::usage(format!(
            "--owner '{owner}' looks like a placeholder ({bad}); use your real GitHub user or organisation"
        )));
    }
    let widget = match a.value("widget") {
        Some(kind) => Some(widget_names(kind, &n)?),
        None => None,
    };
    let (ios, android) = (!a.flag("no-ios"), !a.flag("no-android"));
    if widget.is_some() && !ios && !android {
        return Err(Fail::usage(
            "--widget needs a native half to hold the view: drop --no-ios or --no-android",
        ));
    }
    let dest = PathBuf::from(
        a.value("dest")
            .map(String::from)
            .unwrap_or_else(|| n.crate_name.clone()),
    );
    if dest.exists() && std::fs::read_dir(&dest).is_ok_and(|mut d| d.next().is_some()) {
        return Err(Fail::new(format!(
            "destination is not empty: {}",
            dest.display()
        )));
    }
    let root = crate::new::rustcanvas_root(a.value("rustcanvas"))?;
    std::fs::create_dir_all(&dest)?;
    let dest = dest.canonicalize()?;
    let rustcanvas_crate = root.path.join("rustcanvas");
    let rustcanvas_version = root.rustcanvas_version();
    // inside the rustcanvas checkout (examples) a relative path keeps the crate relocatable with the checkout
    let rustcanvas_path = if dest.starts_with(&root.path) {
        rel_path(&dest, &rustcanvas_crate)
    } else {
        rustcanvas_crate.to_string_lossy().into_owned()
    };
    let kotlin_pkg = format!("{group}.{}", n.ns.replace('_', ""));
    let vars: Vec<(&str, String)> = vec![
        ("__NAME__", n.crate_name.clone()),
        ("__NS__", n.ns.clone()),
        ("__CRATE_IDENT__", n.crate_ident.clone()),
        ("__TYPE__", n.type_name.clone()),
        ("__SWIFT_PKG__", n.swift_pkg.clone()),
        ("__SWIFT_CLASS__", n.swift_class.clone()),
        ("__KOTLIN_PKG__", kotlin_pkg.clone()),
        ("__KOTLIN_PATH__", kotlin_pkg.replace('.', "/")),
        ("__KOTLIN_CLASS__", n.swift_class.clone()),
        ("__GROUP__", group.clone()),
        ("__ARTIFACT__", n.artifact.clone()),
        ("__RUSTCANVAS_PATH__", rustcanvas_path),
        ("__RUSTCANVAS_VERSION__", rustcanvas_version),
        ("__OWNER__", owner.clone()),
        ("__KIT_URL__", KIT_SWIFT_URL.to_string()),
        ("__KIT_MAVEN__", KIT_MAVEN.to_string()),
        ("__KIT_MAVEN_VERSION__", kit_maven_version()),
        ("__KIT_VERSION__", KIT_VERSION.to_string()),
    ];
    let mut vars = vars;
    if let Some(w) = &widget {
        vars.push(("__KIND__", w.kind.clone()));
        vars.push(("__WIDGET__", w.type_name.clone()));
    }
    let template = root.path.join("skills/rustcanvas/templates/plugin");
    let mut files = 0;
    render(&template, &dest, "", &vars, ios, android, &mut files)?;
    if widget.is_some() {
        // the widget template holds only what differs from a plain plugin: it is rendered over it
        let overlay = root.path.join("skills/rustcanvas/templates/plugin-widget");
        let mut extra = 0;
        render(&overlay, &dest, "", &vars, ios, android, &mut extra)?;
    }
    if root.embedded {
        // no checkout to point at: the plugin builds against the published framework crate
        let cargo = dest.join("Cargo.toml");
        std::fs::write(
            &cargo,
            crate::new::registry_dependency(
                &std::fs::read_to_string(&cargo)?,
                &root.rustcanvas_version(),
            ),
        )?;
    }
    let mut manifest = std::fs::read_to_string(dest.join("rustcanvas-plugin.toml"))?;
    if let Some(w) = &widget {
        manifest = add_widget(&manifest, &w.kind);
    }
    manifest = strip_section(&manifest, "[ios]", !ios);
    manifest = strip_section(&manifest, "[android]", !android);
    std::fs::write(dest.join("rustcanvas-plugin.toml"), manifest)?;

    let wrapper = android && gradle_wrapper(&dest.join("android"));
    // A plugin built inside an app resolves the kit from the app's own copy; on its own it needs the kit published.
    // Say which one this is, with the fact and who acts, rather than letting the first `swift build` fail on a URL.
    let kit = unpublished();
    let mut human = vec![format!(
        "created {} (plugin {}, ns {}, {files} files); next: cd {} && cargo test && rustcanvas plugin check, then `rustcanvas plugin add {}` in an app",
        dest.display(),
        n.crate_name,
        n.ns,
        dest.display(),
        dest.display()
    )];
    if let Some(kit) = &kit {
        human.push(format!("unpublished dependency: {kit}"));
    }
    Ok(Done {
        human: human.join("\n"),
        json: json!({
            "dir": dest, "name": n.crate_name, "ns": n.ns, "crate_ident": n.crate_ident, "version": "0.1.0",
            "widget": widget.as_ref().map(|w| json!({ "kind": w.kind, "type": w.type_name })),
            "ios": ios.then_some(&n.swift_pkg), "android": android.then(|| format!("{group}:{}", n.artifact)),
            "files": files, "gradle_wrapper": wrapper, "rustcanvas": root.path, "source": root.source(), "owner": owner,
            "repository": format!("https://github.com/{owner}/{}", n.crate_name),
            "kit": { "url": KIT_SWIFT_URL, "android_url": KIT_ANDROID_URL, "maven": KIT_MAVEN, "maven_version": kit_maven_version(), "version": KIT_VERSION, "unpublished": kit.clone() },
        }),
    })
}

/// The view kind of `--widget map` and the Rust type of its builder.
#[derive(Debug, PartialEq)]
pub struct WidgetNames {
    pub kind: String,
    pub type_name: String,
}

/// `map`, `video_player`, `VideoPlayer` -> kind `video_player`, builder `VideoPlayer`. The builder may not share the
/// plugin type's name (`rustcanvas plugin new video --widget video` would have two `Video`): it becomes `VideoView`.
pub fn widget_names(kind: &str, plugin: &Names) -> Result<WidgetNames, Fail> {
    let ok = kind.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && kind
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(Fail::usage(format!(
            "invalid --widget kind '{kind}': use letters, digits, '-' or '_', starting with a letter"
        )));
    }
    let kind = snake(kind);
    let mut type_name: String = kind
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| w[..1].to_ascii_uppercase() + &w[1..])
        .collect();
    if type_name == plugin.type_name {
        type_name.push_str("View");
    }
    Ok(WidgetNames { kind, type_name })
}

const WIDGET_ENTRY: &str = "[[widget]]\nkind = \"__KIND__\"                       # the view kind of the Rust builder; `makeWidget(kind, ..)` answers it in Swift and Kotlin\n";

/// Adds the `[[widget]]` entry above the `[ios]` / `[android]` tables (an array of tables may sit anywhere).
fn add_widget(manifest: &str, kind: &str) -> String {
    let entry = WIDGET_ENTRY.replace("__KIND__", kind);
    let at = ["\n[ios]", "\n[android]"]
        .iter()
        .filter_map(|h| manifest.find(h))
        .min();
    match at {
        Some(i) => format!(
            "{}\n\n{entry}\n{}",
            manifest[..i].trim_end(),
            manifest[i + 1..].trim_start_matches('\n')
        ),
        None => format!("{}\n\n{entry}", manifest.trim_end()),
    }
}

/// Copies the template tree into `dest`, replacing placeholders in names and text.
fn render(
    src: &Path,
    dest: &Path,
    rel: &str,
    vars: &[(&str, String)],
    ios: bool,
    android: bool,
    files: &mut usize,
) -> Result<(), Fail> {
    let sub = |s: &str| vars.iter().fold(s.to_string(), |s, (k, v)| s.replace(k, v));
    let mut entries: Vec<_> = std::fs::read_dir(src)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let raw = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() {
            raw.clone()
        } else {
            format!("{rel}/{raw}")
        };
        if (!ios && (r == "Package.swift" || r == "ios")) || (!android && r == "android") {
            continue;
        }
        let name = match raw.as_str() {
            "gitignore" | "github" => format!(".{raw}"),
            _ => sub(&raw),
        };
        let target = dest.join(name);
        if e.path().is_dir() {
            std::fs::create_dir_all(&target)?;
            render(&e.path(), &target, &r, vars, ios, android, files)?;
        } else {
            std::fs::write(&target, sub(&std::fs::read_to_string(e.path())?))?;
            *files += 1;
        }
    }
    Ok(())
}

/// Removes the `[section]` table (and its comment lines) from the manifest text.
fn strip_section(text: &str, header: &str, remove: bool) -> String {
    if !remove {
        return text.to_string();
    }
    let mut out = vec![];
    let mut skipping = false;
    for l in text.lines() {
        if l.starts_with('[') {
            skipping = l.starts_with(header);
        }
        if !skipping {
            out.push(l);
        }
    }
    out.join("\n") + "\n"
}

/// Best effort, like the app scaffold: needs any Gradle install or cached distribution.
fn gradle_wrapper(android_dir: &Path) -> bool {
    let home = std::env::var("HOME").unwrap_or_default();
    let cached = std::fs::read_dir(format!("{home}/.gradle/wrapper/dists/gradle-8.13-bin"))
        .ok()
        .and_then(|d| {
            d.filter_map(Result::ok)
                .map(|e| e.path())
                .find(|p| p.is_dir())
        })
        .and_then(|p| {
            std::fs::read_dir(p)
                .ok()?
                .filter_map(Result::ok)
                .map(|e| e.path().join("bin/gradle"))
                .find(|b| b.is_file())
        });
    let gradle = crate::proc::which("gradle").or(cached);
    let Some(gradle) = gradle else { return false };
    let mut c = cmd(&gradle.to_string_lossy());
    if let Ok(j) = capture(cmd("/usr/libexec/java_home").args(["-v", "21"])) {
        c.env("JAVA_HOME", j.trim());
    }
    c.args(["-p"])
        .arg(android_dir)
        .args(["wrapper", "--gradle-version", "8.13", "--quiet"]);
    capture(&mut c).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derives_the_names() {
        let n = names("battery").unwrap();
        assert_eq!(
            (
                n.ns.as_str(),
                n.crate_name.as_str(),
                n.crate_ident.as_str(),
                n.type_name.as_str(),
                n.swift_pkg.as_str(),
                n.swift_class.as_str(),
                n.artifact.as_str()
            ),
            (
                "battery",
                "rustcanvas-plugin-battery",
                "rustcanvas_plugin_battery",
                "Battery",
                "RustCanvasBattery",
                "BatteryPlugin",
                "rustcanvas-battery"
            )
        );
        let m = names("rustcanvas-plugin-my-sensor").unwrap();
        assert_eq!(
            (m.ns.as_str(), m.type_name.as_str(), m.crate_name.as_str()),
            ("my_sensor", "MySensor", "rustcanvas-plugin-my-sensor")
        );
        assert_eq!(names("MySensor").unwrap().ns, "my_sensor");
        assert!(names("clipboard").is_err() && names("1x").is_err() && names("a b").is_err());
    }

    #[test]
    fn derives_the_widget_names_and_avoids_the_plugin_type() {
        let p = names("maps").unwrap();
        let w = widget_names("map", &p).unwrap();
        assert_eq!((w.kind.as_str(), w.type_name.as_str()), ("map", "Map"));
        let w = widget_names("VideoPlayer", &p).unwrap();
        assert_eq!(
            (w.kind.as_str(), w.type_name.as_str()),
            ("video_player", "VideoPlayer")
        );
        let v = names("video").unwrap();
        assert_eq!(widget_names("video", &v).unwrap().type_name, "VideoView");
        assert!(widget_names("1x", &p).is_err() && widget_names("a b", &p).is_err());
    }

    #[test]
    fn puts_the_widget_entry_before_the_native_tables() {
        let t = "[plugin]\na = 1\n\n[rust]\nc = 1\n\n[ios]\nb = 2\n\n[android]\nd = 3\n";
        let heads = |m: String| {
            m.lines()
                .filter(|l| l.starts_with('['))
                .map(String::from)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            heads(add_widget(t, "map")),
            ["[plugin]", "[rust]", "[[widget]]", "[ios]", "[android]"]
        );
        let no_ios = "[plugin]\na = 1\n\n[android]\nd = 3\n";
        assert_eq!(
            heads(add_widget(no_ios, "map")),
            ["[plugin]", "[[widget]]", "[android]"]
        );
        assert!(add_widget("[plugin]\na = 1\n", "map").contains("kind = \"map\""));
    }

    #[test]
    fn removes_a_section_with_its_comments() {
        let t = "[plugin]\na = 1\n\n[ios]   # c\n# x\nb = 2\n\n[android]\nc = 3\n";
        assert_eq!(
            strip_section(t, "[ios]", true),
            "[plugin]\na = 1\n\n[android]\nc = 3\n"
        );
        assert_eq!(strip_section(t, "[ios]", false), t);
    }
}
