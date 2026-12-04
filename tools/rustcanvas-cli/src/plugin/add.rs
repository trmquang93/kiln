//! `rustcanvas plugin add <path|crate|git>`: wires a plugin into the app (every edit is listed in the result).

use super::edit;
use super::manifest::{Entry, Manifest, Registry, Source, REGISTRY};
use super::{ask, read, regenerate, rel_path, write_if_changed};
use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::proc::{capture, cmd, Steps};
use crate::project::Project;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, PartialEq)]
pub enum Kind {
    Path(PathBuf),
    Git(String),
    Crate {
        name: String,
        version: Option<String>,
    },
}

pub fn classify(s: &str) -> Kind {
    let git = ["http://", "https://", "ssh://", "git@", "file://"]
        .iter()
        .any(|p| s.starts_with(p))
        || s.ends_with(".git");
    if git {
        return Kind::Git(s.to_string());
    }
    if s.contains('/')
        || s.starts_with('.')
        || s.starts_with('~')
        || Path::new(s).join(super::manifest::MANIFEST).is_file()
    {
        return Kind::Path(PathBuf::from(s));
    }
    match s.split_once('@') {
        Some((n, v)) => Kind::Crate {
            name: n.into(),
            version: Some(v.into()),
        },
        None => Kind::Crate {
            name: s.into(),
            version: None,
        },
    }
}

/// `https://host/u/rustcanvas-plugin-x.git` -> `rustcanvas-plugin-x`.
fn repo_name(url: &str) -> String {
    let last = url
        .trim_end_matches('/')
        .rsplit(['/', ':'])
        .next()
        .unwrap_or("plugin");
    last.strip_suffix(".git").unwrap_or(last).to_string()
}

struct Edits(Vec<Value>);

impl Edits {
    /// Reads `path`, applies `f`, writes the result when it differs and records the edit.
    fn file(
        &mut self,
        root: &Path,
        path: &Path,
        what: &str,
        f: impl FnOnce(&str) -> Result<String, Fail>,
    ) -> Result<(), Fail> {
        let old = read(path)?;
        let new = f(&old)?;
        let changed = write_if_changed(path, &new)?;
        self.0
            .push(json!({ "file": rel_path(root, path), "what": what, "changed": changed }));
        Ok(())
    }
}

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(tokens, &["project", "rev"], &["yes", "no-permissions"])?;
    let [src] = a.pos.as_slice() else {
        return Err(Fail::usage(
            "expected one source: rustcanvas plugin add <path | crate[@version] | git-url>",
        ));
    };
    if a.flag("yes") && a.flag("no-permissions") {
        return Err(Fail::usage(
            "--yes and --no-permissions contradict each other",
        ));
    }
    let p = Project::find(a.value("project"))?;
    let kind = classify(src);
    let mut steps = Steps::default();
    let mut edits = Edits(vec![]);
    let crate_dir = p.root.join(&p.crate_name);
    let cargo_toml = crate_dir.join("Cargo.toml");
    if !cargo_toml.is_file() {
        return Err(Fail::new(format!(
            "{} not found (the app crate is read from CRATE= in build-*.sh)",
            cargo_toml.display()
        )));
    }

    // 1) find the plugin and add the Cargo dependency (a crate source needs cargo to fetch it before its manifest can be read)
    let (dir, source, git) = match kind {
        Kind::Path(path) => {
            let dir = path
                .canonicalize()
                .map_err(|e| Fail::new(format!("{}: {e}", path.display())))?;
            (dir, Source::Path, None)
        }
        Kind::Git(url) => {
            let dest = p.root.join("plugins").join(repo_name(&url));
            if !dest.is_dir() {
                std::fs::create_dir_all(p.root.join("plugins"))?;
                let mut c = cmd("git");
                c.args(["clone", "--quiet"]);
                if let Some(r) = a.value("rev") {
                    c.args(["--branch", r]);
                }
                c.arg(&url).arg(&dest);
                steps.run("git clone", c)?;
            }
            (dest.canonicalize()?, Source::Path, Some(url))
        }
        Kind::Crate { name, version } => {
            let spec = version
                .map(|v| format!("{name}@{v}"))
                .unwrap_or(name.clone());
            let mut c = cmd("cargo");
            c.args(["add", &spec, "--manifest-path"]).arg(&cargo_toml);
            steps.run("cargo add", c)?;
            let meta = capture(
                cmd("cargo")
                    .args(["metadata", "--format-version", "1", "--manifest-path"])
                    .arg(&cargo_toml),
            )?;
            let meta: Value = serde_json::from_str(&meta)
                .map_err(|e| Fail::new(format!("cargo metadata: {e}")))?;
            let pkg = meta["packages"]
                .as_array()
                .and_then(|a| a.iter().find(|q| q["name"] == name.as_str()))
                .ok_or_else(|| Fail::new(format!("cargo did not resolve crate '{name}'")))?;
            let dir = Path::new(pkg["manifest_path"].as_str().unwrap_or_default())
                .parent()
                .map(Path::to_path_buf);
            (
                dir.ok_or_else(|| Fail::new("cargo metadata has no manifest path"))?,
                Source::Crate,
                None,
            )
        }
    };
    let m = Manifest::load(&dir)?;
    if source == Source::Path {
        let mut c = cmd("cargo");
        c.args(["add", "--path"])
            .arg(&dir)
            .arg("--manifest-path")
            .arg(&cargo_toml);
        steps.run("cargo add", c)?;
    }
    edits.0.push(json!({ "file": format!("{}/Cargo.toml", p.crate_name), "what": format!("dependency {}", m.name), "changed": true }));

    // 2) permissions: print, then merge only on a yes
    let ios = m.ios.as_ref().filter(|_| p.ios);
    let android = m.android.as_ref().filter(|_| p.android);
    let plist: Vec<(String, String)> = ios
        .map(|i| {
            i.plist
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        })
        .unwrap_or_default();
    let perms: Vec<String> = android.map(|a| a.permissions.clone()).unwrap_or_default();
    let permissions = if plist.is_empty() && perms.is_empty() {
        "none"
    } else {
        eprintln!("rustcanvas: plugin '{}' ({}) asks for:", m.ns, m.name);
        for (k, v) in &plist {
            eprintln!("  iOS Info.plist  {k} = {v:?}");
        }
        for q in &perms {
            eprintln!("  Android         {q}");
        }
        eprintln!("  Native code in a plugin runs with the app's full rights: read it before you ship it.");
        if a.flag("no-permissions") {
            "skipped"
        } else {
            let yes = a
                .flag("yes")
                .then_some(true)
                .or_else(|| ask("Merge these into the app?"));
            match yes {
                Some(true) => "merged",
                Some(false) => "declined",
                None => "pending",
            }
        }
    };
    let merge = permissions == "merged";

    // 3) iOS
    let mut swift_url = None;
    if let Some(i) = ios {
        let yml = p.root.join("ios/project.yml");
        let ios_dir = p.root.join("ios");
        let body = match source {
            Source::Path => vec![format!("path: {}", rel_path(&ios_dir, &dir))],
            Source::Crate => {
                let url = m.repository.clone().ok_or_else(|| {
                    Fail::new(format!("{} has no `repository` in rustcanvas-plugin.toml, so SwiftPM cannot fetch its Swift package", m.name))
                })?;
                swift_url = Some(url.clone());
                vec![
                    format!("url: {url}"),
                    format!("exactVersion: {}", m.version),
                ]
            }
        };
        edits.file(
            &p.root,
            &yml,
            &format!("SwiftPM package {}", i.package),
            |t| edit::yml_add_package(t, &i.package, &body),
        )?;
        edits.file(
            &p.root,
            &yml,
            &format!("target dependency {}", i.package),
            |t| edit::yml_add_dependency(t, &i.package),
        )?;
        if merge {
            for (k, v) in &plist {
                edits.file(&p.root, &yml, &format!("Info.plist {k}"), |t| {
                    edit::yml_add_plist(t, k, v)
                })?;
            }
        }
    }

    // 4) Android
    let mut gradle_module = None;
    let mut maven = None;
    if let Some(an) = android {
        let android_dir = p.root.join("android");
        let settings = android_dir.join("settings.gradle.kts");
        let app = android_dir.join("app/build.gradle.kts");
        match source {
            Source::Path => {
                let module = an.artifact.clone();
                let module_dir = dir.join(&an.module);
                edits.file(
                    &p.root,
                    &settings,
                    &format!("Gradle include :{module}"),
                    |t| {
                        Ok(edit::gradle_add_include(
                            t,
                            &module,
                            &rel_path(&android_dir, &module_dir),
                        ))
                    },
                )?;
                edits.file(
                    &p.root,
                    &app,
                    &format!("implementation(project(\":{module}\"))"),
                    |t| edit::gradle_add_dependency(t, &format!("project(\":{module}\")")),
                )?;
                gradle_module = Some(module);
            }
            Source::Crate => {
                let coords = format!("{}:{}", an.group, an.artifact);
                let dep = format!("\"{coords}:{}\"", m.version);
                if let Some(repo) = &an.repository {
                    edits.file(
                        &p.root,
                        &settings,
                        &format!("Maven repository {repo}"),
                        |t| edit::gradle_add_repo(t, repo),
                    )?;
                }
                edits.file(&p.root, &app, &format!("implementation({dep})"), |t| {
                    edit::gradle_add_dependency(t, &dep)
                })?;
                maven = Some(coords);
            }
        }
        edits.file(
            &p.root,
            &android_dir.join("build.gradle.kts"),
            "kit coordinates resolve to :rustcanvas-plugin-kit",
            |t| Ok(edit::gradle_ensure_kit_substitution(t)),
        )?;
        if merge {
            let manifest = android_dir.join("app/src/main/AndroidManifest.xml");
            for q in &perms {
                edits.file(&p.root, &manifest, &format!("uses-permission {q}"), |t| {
                    edit::manifest_add_permission(t, q)
                })?;
            }
        }
    }

    // 5) registry line, rustcanvas-plugins.toml, generated files
    edits.file(
        &p.root,
        &crate_dir.join("src/lib.rs"),
        &format!(".with({})", m.constructor),
        |t| edit::registry_add(t, &m.constructor),
    )?;
    let mut reg = Registry::load(&p.root)?;
    reg.put(Entry {
        ns: m.ns.clone(),
        crate_name: m.name.clone(),
        version: m.version.clone(),
        api: m.api,
        source,
        path: (source == Source::Path).then(|| rel_path(&p.root, &dir)),
        git,
        constructor: m.constructor.clone(),
        swift_package: ios.map(|i| i.package.clone()),
        swift_class: ios.map(|i| i.class.clone()),
        swift_url,
        kotlin_class: android.map(|a| a.class.clone()),
        gradle_module,
        maven,
        plist: m.ios.as_ref().map(|i| i.plist.clone()).unwrap_or_default(),
        permissions: m
            .android
            .as_ref()
            .map(|a| a.permissions.clone())
            .unwrap_or_default(),
    });
    reg.save(&p.root)?;
    edits
        .0
        .push(json!({ "file": REGISTRY, "what": format!("plugin {}", m.ns), "changed": true }));
    let generated = regenerate(&p, true)?;
    for g in &generated {
        edits
            .0
            .push(json!({ "file": rel_path(&p.root, g), "what": "generated", "changed": true }));
    }

    let missing_half: Vec<&str> = [
        (ios.is_none() && p.ios && m.ios.is_none(), "iOS"),
        (
            android.is_none() && p.android && m.android.is_none(),
            "Android",
        ),
    ]
    .iter()
    .filter(|(m, _)| *m)
    .map(|(_, n)| *n)
    .collect();
    let hint = match permissions {
        "pending" => {
            " Permissions were NOT merged (no terminal to ask on): re-run with --yes to merge them."
        }
        "declined" | "skipped" => {
            " Permissions were not merged: `rustcanvas plugin check` lists what is missing."
        }
        _ => "",
    };
    Ok(Done {
        human: format!(
            "added plugin '{}' {} ({}); {} edits; next: rustcanvas plugin check && rustcanvas build ios|android.{hint}",
            m.ns,
            m.version,
            source.name(),
            edits.0.iter().filter(|e| e["changed"] == true).count()
        ),
        json: json!({
            "plugin": m.ns, "crate": m.name, "version": m.version, "api": m.api, "source": source.name(),
            "ios": ios.map(|i| &i.package), "android": android.map(|a| format!("{}:{}", a.group, a.artifact)),
            "no_native_half_for": missing_half,
            "permissions": { "status": permissions, "ios": plist.iter().map(|(k, _)| k).collect::<Vec<_>>(), "android": perms },
            "edits": edits.0, "steps": steps.to_json(),
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_what_the_user_typed() {
        assert_eq!(
            classify("./rustcanvas-plugin-battery"),
            Kind::Path("./rustcanvas-plugin-battery".into())
        );
        assert_eq!(classify("../x/y"), Kind::Path("../x/y".into()));
        assert_eq!(
            classify("https://github.com/u/p"),
            Kind::Git("https://github.com/u/p".into())
        );
        assert_eq!(
            classify("git@github.com:u/p.git"),
            Kind::Git("git@github.com:u/p.git".into())
        );
        assert_eq!(classify("file:///tmp/p"), Kind::Git("file:///tmp/p".into()));
        assert_eq!(
            classify("rustcanvas-plugin-battery"),
            Kind::Crate {
                name: "rustcanvas-plugin-battery".into(),
                version: None
            }
        );
        assert_eq!(
            classify("rustcanvas-plugin-battery@0.2.1"),
            Kind::Crate {
                name: "rustcanvas-plugin-battery".into(),
                version: Some("0.2.1".into())
            }
        );
    }

    #[test]
    fn names_a_clone_after_its_repository() {
        assert_eq!(
            repo_name("https://github.com/u/rustcanvas-plugin-x.git"),
            "rustcanvas-plugin-x"
        );
        assert_eq!(
            repo_name("git@github.com:u/rustcanvas-plugin-x"),
            "rustcanvas-plugin-x"
        );
        assert_eq!(repo_name("file:///tmp/p/"), "p");
    }
}
