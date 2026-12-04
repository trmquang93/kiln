//! `rustcanvas-plugin.toml`: the one manifest of a plugin (written by the plugin's author, read by `plugin add|check|publish`),
//! and `rustcanvas-plugins.toml`: the list of plugins an app uses (written by `plugin add`, read by `check`, `list` and the
//! generator of `RustCanvasPlugins.swift` / `.kt`).

use crate::fail::Fail;
use std::collections::BTreeMap;
use std::path::Path;
use toml::{Table, Value};

pub const MANIFEST: &str = "rustcanvas-plugin.toml";
pub const REGISTRY: &str = "rustcanvas-plugins.toml";

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub name: String,
    pub ns: String,
    pub api: u32,
    pub version: String,
    pub requires_rustcanvas_api: u32,
    pub description: String,
    pub license: String,
    pub repository: Option<String>,
    /// Rust expression for `.with(..)`.
    pub constructor: String,
    pub ios: Option<Ios>,
    pub android: Option<Android>,
    /// `[[widget]] kind = ".."` entries: the view kinds of a native widget plugin. `plugin check` compares them with
    /// `Plugin::widgets()` and with the Swift and Kotlin `makeWidget`.
    pub widgets: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ios {
    pub package: String,
    pub class: String,
    pub plist: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Android {
    pub group: String,
    pub artifact: String,
    /// Folder of the Gradle library module, relative to the plugin.
    pub module: String,
    /// Full Kotlin class name.
    pub class: String,
    pub permissions: Vec<String>,
    pub repository: Option<String>,
}

fn string(t: &Table, key: &str) -> Option<String> {
    t.get(key).and_then(Value::as_str).map(String::from)
}

fn table<'a>(t: &'a Table, key: &str) -> Option<&'a Table> {
    t.get(key).and_then(Value::as_table)
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Manifest, Fail> {
        let path = dir.join(MANIFEST);
        let text = std::fs::read_to_string(&path).map_err(|e| {
            Fail::new(format!(
                "{}: {e} (not a rustcanvas plugin? `rustcanvas plugin new <name>` makes one)",
                path.display()
            ))
        })?;
        Manifest::parse(&text).map_err(|e| Fail::new(format!("{}: {e}", path.display())))
    }

    pub fn parse(text: &str) -> Result<Manifest, String> {
        let root: Table = toml::from_str(text).map_err(|e| e.to_string().replace('\n', " "))?;
        let p = table(&root, "plugin").ok_or("missing [plugin] section")?;
        let mut problems: Vec<String> = vec![];
        let mut need = |t: &Table, key: &str, what: &str| -> String {
            string(t, key).filter(|s| !s.is_empty()).unwrap_or_else(|| {
                problems.push(format!("{what}.{key} is missing"));
                String::new()
            })
        };
        let name = need(p, "name", "plugin");
        let version = need(p, "version", "plugin");
        let ns = string(p, "ns").unwrap_or_default();
        let constructor = need(
            table(&root, "rust").unwrap_or(&Table::new()),
            "constructor",
            "rust",
        );
        let int = |t: &Table, key: &str, default: i64| {
            t.get(key)
                .and_then(Value::as_integer)
                .unwrap_or(default)
                .max(0) as u32
        };
        let ios = table(&root, "ios").map(|t| Ios {
            package: need(t, "package", "ios"),
            class: need(t, "class", "ios"),
            plist: table(t, "plist")
                .map(|p| {
                    p.iter()
                        .map(|(k, v)| {
                            (
                                k.clone(),
                                v.as_str()
                                    .map(String::from)
                                    .unwrap_or_else(|| v.to_string()),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default(),
        });
        let android = table(&root, "android").map(|t| Android {
            group: need(t, "group", "android"),
            artifact: need(t, "artifact", "android"),
            module: string(t, "module").unwrap_or_else(|| "android".into()),
            class: need(t, "class", "android"),
            permissions: t
                .get("permissions")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            repository: string(t, "repository"),
        });
        if (ios.is_some() || android.is_some()) && ns.is_empty() {
            problems.push(
                "plugin.ns is missing (a plugin with a native half needs a namespace)".into(),
            );
        }
        if !ns.is_empty()
            && !ns
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        {
            problems.push(format!(
                "plugin.ns '{ns}' must be lowercase letters, digits or '_'"
            ));
        }
        if !version.is_empty() && !is_version(&version) {
            problems.push(format!("plugin.version '{version}' is not X.Y.Z"));
        }
        if !problems.is_empty() {
            return Err(problems.join("; "));
        }
        let widgets = root
            .get("widget")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|w| w.as_table().and_then(|t| string(t, "kind")))
                    .collect()
            })
            .unwrap_or_default();
        Ok(Manifest {
            name,
            ns,
            api: int(p, "api", 1),
            version,
            requires_rustcanvas_api: int(p, "requires_rustcanvas_api", 1),
            description: string(p, "description").unwrap_or_default(),
            license: string(p, "license").unwrap_or_default(),
            repository: string(p, "repository"),
            constructor,
            ios,
            android,
            widgets,
        })
    }
}

pub fn is_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// Where an app got a plugin from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A folder (also a git clone vendored into the project).
    Path,
    /// crates.io: the Swift half comes from the manifest's `repository` at tag `v<version>`, the Kotlin half from Maven.
    Crate,
}

impl Source {
    pub fn name(self) -> &'static str {
        match self {
            Source::Path => "path",
            Source::Crate => "crate",
        }
    }
}

/// One `[[plugin]]` of `rustcanvas-plugins.toml`. The generator reads `ns`, `swift_import`, `swift_class`, `kotlin_class`;
/// the rest is what `plugin check` compares the project's files against.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub ns: String,
    pub crate_name: String,
    pub version: String,
    pub api: u32,
    pub source: Source,
    /// For `Path`: the plugin folder relative to the project root.
    pub path: Option<String>,
    /// For a plugin cloned from git: where from.
    pub git: Option<String>,
    pub constructor: String,
    pub swift_package: Option<String>,
    pub swift_class: Option<String>,
    /// For `Crate`: the repository the Swift package is fetched from.
    pub swift_url: Option<String>,
    pub kotlin_class: Option<String>,
    pub gradle_module: Option<String>,
    /// `group:artifact` for `Crate` sources.
    pub maven: Option<String>,
    pub plist: BTreeMap<String, String>,
    pub permissions: Vec<String>,
}

fn q(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

const REGISTRY_HEADER: &str = "# Plugins this app uses besides the built-ins (haptics, clipboard, a11y, open_url, share, lifecycle).
# Written by `rustcanvas plugin add`; `rustcanvas plugin check` compares it with Cargo.toml, ios/project.yml, Gradle and lib.rs.
# RustCanvasPlugins.swift / RustCanvasPlugins.kt are generated from it (`rustcanvas build` does that): never edit those.
";

impl Entry {
    pub fn render(&self) -> String {
        let mut s = String::from("\n[[plugin]]\n");
        let mut kv = |k: &str, v: &str| s.push_str(&format!("{k} = {}\n", q(v)));
        kv("ns", &self.ns);
        kv("crate", &self.crate_name);
        kv("version", &self.version);
        kv("source", self.source.name());
        if let Some(v) = &self.path {
            kv("path", v);
        }
        if let Some(v) = &self.git {
            kv("git", v);
        }
        kv("constructor", &self.constructor);
        if let Some(v) = &self.swift_package {
            kv("swift_package", v);
            kv("swift_import", v);
        }
        if let Some(v) = &self.swift_class {
            kv("swift_class", v);
        }
        if let Some(v) = &self.swift_url {
            kv("swift_url", v);
        }
        if let Some(v) = &self.kotlin_class {
            kv("kotlin_class", v);
        }
        if let Some(v) = &self.gradle_module {
            kv("gradle_module", v);
        }
        if let Some(v) = &self.maven {
            kv("maven", v);
        }
        s.push_str(&format!("api = {}\n", self.api));
        if !self.permissions.is_empty() {
            let list: Vec<String> = self.permissions.iter().map(|p| q(p)).collect();
            s.push_str(&format!("permissions = [{}]\n", list.join(", ")));
        }
        if !self.plist.is_empty() {
            let list: Vec<String> = self
                .plist
                .iter()
                .map(|(k, v)| format!("{k} = {}", q(v)))
                .collect();
            s.push_str(&format!("plist = {{ {} }}\n", list.join(", ")));
        }
        s
    }

    fn parse(t: &Table) -> Result<Entry, String> {
        let get = |k: &str| string(t, k);
        let ns = get("ns").ok_or("a [[plugin]] has no ns")?;
        Ok(Entry {
            crate_name: get("crate").ok_or(format!("plugin '{ns}': missing crate"))?,
            version: get("version").unwrap_or_default(),
            api: t.get("api").and_then(Value::as_integer).unwrap_or(1) as u32,
            source: match get("source").as_deref() {
                Some("crate") => Source::Crate,
                _ => Source::Path,
            },
            path: get("path"),
            git: get("git"),
            constructor: get("constructor").ok_or(format!("plugin '{ns}': missing constructor"))?,
            swift_package: get("swift_package"),
            swift_class: get("swift_class"),
            swift_url: get("swift_url"),
            kotlin_class: get("kotlin_class"),
            gradle_module: get("gradle_module"),
            maven: get("maven"),
            plist: table(t, "plist")
                .map(|p| {
                    p.iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                        .collect()
                })
                .unwrap_or_default(),
            permissions: t
                .get("permissions")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default(),
            ns,
        })
    }
}

#[derive(Default)]
pub struct Registry {
    pub entries: Vec<Entry>,
}

impl Registry {
    pub fn load(root: &Path) -> Result<Registry, Fail> {
        let path = root.join(REGISTRY);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => return Ok(Registry::default()),
        };
        let t: Table = toml::from_str(&text).map_err(|e| {
            Fail::new(format!(
                "{}: {}",
                path.display(),
                e.to_string().replace('\n', " ")
            ))
        })?;
        let entries = t
            .get("plugin")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_table)
                    .map(Entry::parse)
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()
            .map_err(|e| Fail::new(format!("{}: {e}", path.display())))?
            .unwrap_or_default();
        Ok(Registry { entries })
    }

    pub fn save(&self, root: &Path) -> Result<(), Fail> {
        let mut s = String::from(REGISTRY_HEADER);
        for e in &self.entries {
            s.push_str(&e.render());
        }
        std::fs::write(root.join(REGISTRY), s)?;
        Ok(())
    }

    /// Adds or replaces the entry with the same namespace.
    pub fn put(&mut self, e: Entry) {
        match self.entries.iter_mut().find(|x| x.ns == e.ns) {
            Some(x) => *x = e,
            None => self.entries.push(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const SAMPLE: &str = r#"
[plugin]
name = "rustcanvas-plugin-battery"
ns = "battery"
api = 2
version = "0.3.1"
description = "d"
license = "MIT"
repository = "https://github.com/u/rustcanvas-plugin-battery"

[rust]
constructor = "rustcanvas_plugin_battery::Battery::new()"

[ios]
package = "RustCanvasBattery"
class = "BatteryPlugin"
plist = { NSMotionUsageDescription = "why" }

[android]
group = "io.github.trmquang93.rustcanvas.examples"
artifact = "rustcanvas-battery"
class = "io.github.trmquang93.rustcanvas.examples.battery.BatteryPlugin"
permissions = ["android.permission.BODY_SENSORS"]

[[widget]]
kind = "gauge"
"#;

    #[test]
    fn parses_the_manifest() {
        let m = Manifest::parse(SAMPLE).unwrap();
        assert_eq!(
            (
                m.ns.as_str(),
                m.api,
                m.version.as_str(),
                m.requires_rustcanvas_api
            ),
            ("battery", 2, "0.3.1", 1)
        );
        assert_eq!(
            m.ios.as_ref().unwrap().plist["NSMotionUsageDescription"],
            "why"
        );
        let a = m.android.unwrap();
        assert_eq!((a.module.as_str(), a.permissions.len()), ("android", 1));
        assert_eq!(m.widgets, ["gauge"]);
    }

    #[test]
    fn reports_every_problem_at_once() {
        let e =
            Manifest::parse("[plugin]\nversion = \"1.0\"\n[ios]\npackage = \"X\"\n").unwrap_err();
        for part in [
            "plugin.name is missing",
            "rust.constructor is missing",
            "ios.class is missing",
            "plugin.ns is missing",
            "not X.Y.Z",
        ] {
            assert!(e.contains(part), "{part} not in: {e}");
        }
        assert!(Manifest::parse("not toml = =").is_err());
    }

    #[test]
    fn an_entry_survives_a_write_and_a_read() {
        let dir =
            std::env::temp_dir().join(format!("rustcanvas-cli-registry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let e = Entry {
            ns: "battery".into(),
            crate_name: "rustcanvas-plugin-battery".into(),
            version: "0.3.1".into(),
            api: 2,
            source: Source::Path,
            path: Some("../plugins/battery".into()),
            git: None,
            constructor: "rustcanvas_plugin_battery::Battery::new()".into(),
            swift_package: Some("RustCanvasBattery".into()),
            swift_class: Some("BatteryPlugin".into()),
            swift_url: None,
            kotlin_class: Some(
                "io.github.trmquang93.rustcanvas.examples.battery.BatteryPlugin".into(),
            ),
            gradle_module: Some("rustcanvas-battery".into()),
            maven: None,
            plist: BTreeMap::from([("NSMotionUsageDescription".into(), "why \"quoted\"".into())]),
            permissions: vec!["android.permission.BODY_SENSORS".into()],
        };
        let mut r = Registry::default();
        r.put(e.clone());
        r.put(e.clone()); // same ns: replaced
        r.save(&dir).unwrap();
        let back = Registry::load(&dir).unwrap();
        assert_eq!(back.entries, [e]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
