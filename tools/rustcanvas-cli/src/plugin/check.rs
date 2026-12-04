//! `rustcanvas plugin check`: in an app, that Cargo, ios/project.yml, Gradle, AndroidManifest, lib.rs and the generated
//! RustCanvasPlugins files all agree with rustcanvas-plugins.toml; in a plugin folder, that the manifest, Cargo.toml and the
//! Swift and Kotlin halves agree. Exit 1 with the fix for every problem.

use super::edit;
use super::manifest::{Entry, Manifest, Registry, Source, MANIFEST};
use super::{read, regenerate};
use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::project::Project;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Report {
    checks: Vec<(String, bool, String, String)>,
}

impl Report {
    fn add(
        &mut self,
        id: impl Into<String>,
        ok: bool,
        detail: impl Into<String>,
        fix: impl Into<String>,
    ) {
        self.checks.push((id.into(), ok, detail.into(), fix.into()));
    }
    pub fn problems(&self) -> usize {
        self.checks.iter().filter(|c| !c.1).count()
    }
    pub fn to_json(&self) -> Value {
        self.checks.iter().map(|(id, ok, detail, fix)| json!({ "id": id, "ok": ok, "detail": detail, "fix": (!ok).then_some(fix) })).collect()
    }
    fn lines(&self) -> Vec<String> {
        self.checks
            .iter()
            .filter(|c| !c.1)
            .map(|(id, _, d, f)| format!("  x {id}: {d}\n      fix: {f}"))
            .collect()
    }
}

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(tokens, &["project", "dir"], &[])?;
    if !a.pos.is_empty() {
        return Err(Fail::usage(
            "rustcanvas plugin check takes no arguments (--project DIR or --dir PLUGIN_DIR)",
        ));
    }
    let (mode, dir, report) = match (a.value("dir"), a.value("project")) {
        (Some(d), None) => (
            "plugin",
            PathBuf::from(d).canonicalize()?,
            check_plugin(Path::new(d).canonicalize()?.as_path()),
        ),
        _ if a.value("project").is_none() && std::path::Path::new(MANIFEST).is_file() => {
            let d = std::env::current_dir()?;
            ("plugin", d.clone(), check_plugin(&d))
        }
        _ => {
            let p = Project::find(a.value("project"))?;
            let r = check_project(&p)?;
            ("project", p.root.clone(), r)
        }
    };
    let n = report.problems();
    if n > 0 {
        return Err(Fail::new(format!(
            "plugin check found {n} problem{}",
            if n == 1 { "" } else { "s" }
        ))
        .step("check")
        .lines(report.lines())
        .extra(json!({ "mode": mode, "dir": dir, "problems": n, "checks": report.to_json() })));
    }
    Ok(Done {
        human: format!("plugin check ({mode}): {} checks ok", report.checks.len()),
        json: json!({ "mode": mode, "dir": dir, "problems": 0, "checks": report.to_json() }),
    })
}

fn cargo_dep(crate_dir: &Path, name: &str) -> Result<bool, Fail> {
    let t = read(&crate_dir.join("Cargo.toml"))?;
    let t: toml::Table = toml::from_str(&t)
        .map_err(|e| Fail::new(format!("{}/Cargo.toml: {e}", crate_dir.display())))?;
    Ok(t.get("dependencies").and_then(|d| d.get(name)).is_some())
}

fn package_field(cargo_toml: &Path, key: &str) -> Option<String> {
    let t: toml::Table = toml::from_str(&std::fs::read_to_string(cargo_toml).ok()?).ok()?;
    t.get("package")?.get(key)?.as_str().map(String::from)
}

pub fn check_project(p: &Project) -> Result<Report, Fail> {
    let mut r = Report::default();
    let crate_dir = p.root.join(&p.crate_name);
    let reg = Registry::load(&p.root)?;
    let lib = std::fs::read_to_string(crate_dir.join("src/lib.rs")).unwrap_or_default();
    let yml = std::fs::read_to_string(p.root.join("ios/project.yml")).unwrap_or_default();
    let settings =
        std::fs::read_to_string(p.root.join("android/settings.gradle.kts")).unwrap_or_default();
    let app_gradle =
        std::fs::read_to_string(p.root.join("android/app/build.gradle.kts")).unwrap_or_default();
    let root_gradle =
        std::fs::read_to_string(p.root.join("android/build.gradle.kts")).unwrap_or_default();
    let manifest_xml =
        std::fs::read_to_string(p.root.join("android/app/src/main/AndroidManifest.xml"))
            .unwrap_or_default();

    r.add(
        "registry.marker",
        lib.contains(edit::MARKER),
        format!(
            "{}/src/lib.rs has the `{}` marker",
            p.crate_name,
            edit::MARKER
        ),
        "rustcanvas plugin add <plugin> adds `fn plugins()` with the marker".to_string(),
    );
    if p.ios {
        let ok = p
            .root
            .join("ios/RustCanvasPluginKit/Package.swift")
            .is_file()
            && edit::yml_has_package(&yml, "RustCanvasPluginKit");
        r.add("ios.kit", ok, "ios/RustCanvasPluginKit is in the project", "copy hosts/ios/RustCanvasPluginKit into ios/ and add it to project.yml (skills/rustcanvas/scripts/add-plugin-kit.sh)");
    }
    if p.android {
        let ok = p
            .root
            .join("android/rustcanvas-plugin-kit/build.gradle.kts")
            .is_file()
            && edit::gradle_has_include(&settings, "rustcanvas-plugin-kit");
        r.add("android.kit", ok, "android/rustcanvas-plugin-kit is in the build", "copy hosts/android/rustcanvas-plugin-kit into android/ and include it (skills/rustcanvas/scripts/add-plugin-kit.sh)");
    }
    if !reg.entries.is_empty() {
        match regenerate(p, false) {
            Ok(stale) => r.add(
                "generated",
                stale.is_empty(),
                if stale.is_empty() {
                    "RustCanvasPlugins.swift / .kt match rustcanvas-plugins.toml".to_string()
                } else {
                    format!(
                        "out of date: {}",
                        stale
                            .iter()
                            .map(|s| s.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                },
                "rustcanvas build (or any rustcanvas plugin add) regenerates them",
            ),
            Err(e) => r.add(
                "generated",
                false,
                e.msg.clone(),
                "install python3 and run rustcanvas build",
            ),
        }
    }
    if reg.entries.iter().any(|e| e.kotlin_class.is_some()) && p.android {
        r.add(
            "android.kit_substitution",
            edit::gradle_has_kit_substitution(&root_gradle),
            "android/build.gradle.kts maps the kit's Maven coordinates to :rustcanvas-plugin-kit",
            "rustcanvas plugin add <plugin> adds it",
        );
    }

    for e in &reg.entries {
        entry(
            &mut r,
            p,
            e,
            &crate_dir,
            &lib,
            &yml,
            &settings,
            &app_gradle,
            &manifest_xml,
        );
    }
    Ok(r)
}

#[allow(clippy::too_many_arguments)]
fn entry(
    r: &mut Report,
    p: &Project,
    e: &Entry,
    crate_dir: &Path,
    lib: &str,
    yml: &str,
    settings: &str,
    app_gradle: &str,
    manifest_xml: &str,
) {
    let ns = &e.ns;
    let again = match (&e.source, &e.path) {
        (Source::Path, Some(path)) => format!(
            "rustcanvas plugin add {}",
            p.root
                .join(path)
                .canonicalize()
                .unwrap_or_else(|_| p.root.join(path))
                .display()
        ),
        _ => format!("rustcanvas plugin add {}", e.crate_name),
    };
    r.add(
        format!("{ns}.cargo"),
        cargo_dep(crate_dir, &e.crate_name).unwrap_or(false),
        format!("{}/Cargo.toml depends on {}", p.crate_name, e.crate_name),
        again.clone(),
    );
    r.add(
        format!("{ns}.registry"),
        edit::registry_has(lib, &e.constructor),
        format!("lib.rs registers .with({})", e.constructor),
        again.clone(),
    );

    if let (Source::Path, Some(path)) = (e.source, &e.path) {
        let dir = p.root.join(path);
        match Manifest::load(&dir) {
            Ok(m) => {
                let cargo_v = package_field(&dir.join("Cargo.toml"), "version").unwrap_or_default();
                let agree = m.version == e.version && cargo_v == e.version;
                r.add(
                    format!("{ns}.version"),
                    agree,
                    format!(
                        "plugin {} / Cargo.toml {} / rustcanvas-plugins.toml {}",
                        m.version, cargo_v, e.version
                    ),
                    again.clone(),
                );
                r.add(
                    format!("{ns}.api"),
                    m.api == e.api,
                    format!("api: plugin {} / rustcanvas-plugins.toml {}", m.api, e.api),
                    again.clone(),
                );
            }
            Err(f) => r.add(
                format!("{ns}.plugin_folder"),
                false,
                f.msg.clone(),
                "restore the folder or run `rustcanvas plugin add` with the new location"
                    .to_string(),
            ),
        }
    }

    if p.ios && e.swift_package.is_some() {
        let pkg = e.swift_package.as_deref().unwrap_or_default();
        r.add(
            format!("{ns}.ios.package"),
            edit::yml_has_package(yml, pkg),
            format!("ios/project.yml lists package {pkg}"),
            again.clone(),
        );
        r.add(
            format!("{ns}.ios.dependency"),
            edit::yml_has_dependency(yml, pkg),
            format!("the app target depends on {pkg}"),
            again.clone(),
        );
        for k in e.plist.keys() {
            r.add(
                format!("{ns}.ios.plist.{k}"),
                edit::yml_has_plist(yml, k),
                format!("Info.plist key {k}"),
                format!("{again} --yes"),
            );
        }
    }
    if p.android && e.kotlin_class.is_some() {
        match (e.source, &e.gradle_module, &e.maven) {
            (Source::Path, Some(module), _) => {
                r.add(
                    format!("{ns}.android.include"),
                    edit::gradle_has_include(settings, module),
                    format!("android/settings.gradle.kts includes :{module}"),
                    again.clone(),
                );
                let dir = edit::gradle_project_dir(settings, module);
                let resolves = dir.as_ref().is_some_and(|d| {
                    p.root
                        .join("android")
                        .join(d)
                        .join("build.gradle.kts")
                        .is_file()
                });
                r.add(
                    format!("{ns}.android.project_dir"),
                    resolves,
                    format!(
                        "settings.gradle.kts maps :{module} to a folder with build.gradle.kts ({})",
                        dir.unwrap_or_else(|| "no projectDir line".into())
                    ),
                    again.clone(),
                );
                r.add(
                    format!("{ns}.android.dependency"),
                    edit::gradle_has_dependency(app_gradle, &format!("project(\":{module}\")")),
                    format!(
                        "android/app/build.gradle.kts has implementation(project(\":{module}\"))"
                    ),
                    again.clone(),
                );
            }
            (_, _, Some(coords)) => {
                let dep = format!("\"{coords}:{}\"", e.version);
                r.add(
                    format!("{ns}.android.dependency"),
                    edit::gradle_has_dependency(app_gradle, &dep),
                    format!("android/app/build.gradle.kts has implementation({dep})"),
                    again.clone(),
                );
            }
            _ => r.add(
                format!("{ns}.android.dependency"),
                false,
                "rustcanvas-plugins.toml has neither gradle_module nor maven for this plugin",
                again.clone(),
            ),
        }
        for perm in &e.permissions {
            r.add(
                format!("{ns}.android.permission.{perm}"),
                edit::manifest_has_permission(manifest_xml, perm),
                format!("AndroidManifest.xml has {perm}"),
                format!("{again} --yes"),
            );
        }
    }
    // the generated files name this plugin's classes
    let (swift, kotlin) = super::generated_files(p);
    if let (Some(path), Some(class)) = (swift.filter(|_| p.ios), &e.swift_class) {
        let t = std::fs::read_to_string(&path).unwrap_or_default();
        r.add(
            format!("{ns}.generated.swift"),
            t.contains(&format!("{class}()")),
            format!("RustCanvasPlugins.swift links {class}"),
            "rustcanvas build",
        );
    }
    if let (Some(path), Some(class)) = (kotlin.filter(|_| p.android), &e.kotlin_class) {
        let t = std::fs::read_to_string(&path).unwrap_or_default();
        r.add(
            format!("{ns}.generated.kotlin"),
            t.contains(&format!("{class}()")),
            format!("RustCanvasPlugins.kt links {class}"),
            "rustcanvas build",
        );
    }
}

// ---- plugin folder ------------------------------------------------------------------------------------------

fn files_with(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !["build", ".build", "target", ".gradle", ".git", ".swiftpm"]
                .contains(&name.as_str())
            {
                files_with(&p, ext, out);
            }
        } else if name.ends_with(ext) {
            out.push(p);
        }
    }
}

/// The first integer on the first line that has all `needles` and then `=` or `{` (`api: UInt32 = 2`, `const API: u32 = 2`).
fn api_literal(text: &str, needles: &[&str]) -> Option<u32> {
    text.lines()
        .filter(|l| needles.iter().all(|n| l.contains(n)))
        .find_map(|l| {
            let after = &l[l.find(['=', '{'])? + 1..];
            let digits: String = after
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        })
}

pub fn check_plugin(dir: &Path) -> Report {
    let mut r = Report::default();
    let m = match Manifest::load(dir) {
        Ok(m) => {
            r.add("manifest", true, "rustcanvas-plugin.toml is valid", "");
            m
        }
        Err(e) => {
            r.add(
                "manifest",
                false,
                e.msg.clone(),
                "fix rustcanvas-plugin.toml (rustcanvas plugin new writes a complete one)",
            );
            return r;
        }
    };
    let cargo = dir.join("Cargo.toml");
    r.add(
        "cargo.name",
        package_field(&cargo, "name").as_deref() == Some(m.name.as_str()),
        format!("Cargo.toml name is {}", m.name),
        "make Cargo.toml `name` equal plugin.name",
    );
    let cv = package_field(&cargo, "version");
    r.add(
        "cargo.version",
        cv.as_deref() == Some(m.version.as_str()),
        format!(
            "Cargo.toml version {:?} equals plugin.version {}",
            cv.unwrap_or_default(),
            m.version
        ),
        "rustcanvas plugin publish --bump keeps them equal; or edit by hand",
    );

    let mut rs = vec![];
    files_with(&dir.join("src"), ".rs", &mut rs);
    let rust: String = rs
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect();
    if !m.ns.is_empty() {
        r.add(
            "rust.ns",
            rust.contains(&format!("\"{}\"", m.ns)),
            format!("src/ names the namespace \"{}\"", m.ns),
            "the Plugin's ns() must return the manifest's ns",
        );
        let api = api_literal(&rust, &["const API"]).unwrap_or(m.api);
        r.add(
            "rust.api",
            api == m.api,
            format!("Rust half api {api}, manifest {}", m.api),
            "keep `const API` and rustcanvas-plugin.toml `api` equal",
        );
    }
    let declares = rust.contains("fn widgets(");
    if declares || !m.widgets.is_empty() {
        r.add(
            "widget.manifest",
            declares == !m.widgets.is_empty(),
            match (declares, m.widgets.is_empty()) {
                (true, false) => format!("the manifest lists the widget kinds {:?}", m.widgets),
                (true, true) => "src/ declares widgets() but the manifest has no [[widget]]".to_string(),
                _ => format!("the manifest lists widget kinds {:?} but src/ has no widgets()", m.widgets),
            },
            "keep `[[widget]] kind` entries in rustcanvas-plugin.toml and `Plugin::widgets()` in step",
        );
        for kind in &m.widgets {
            r.add(
                format!("widget.{kind}.rust"),
                declares && rust.contains(&format!("\"{kind}\"")),
                format!("src/ provides the kind \"{kind}\" in widgets()"),
                "return the kind from `Plugin::widgets()` and use it as `Widget::KIND`",
            );
        }
    }
    if let Some(i) = &m.ios {
        let pkg = std::fs::read_to_string(dir.join("Package.swift")).unwrap_or_default();
        r.add(
            "ios.package",
            pkg.contains(&format!("name: \"{}\"", i.package)),
            format!("Package.swift (repo root) defines {}", i.package),
            "SwiftPM needs Package.swift at the repo root with the same name as ios.package",
        );
        let mut sw = vec![];
        files_with(&dir.join("ios"), ".swift", &mut sw);
        let hit = sw
            .iter()
            .filter_map(|f| std::fs::read_to_string(f).ok())
            .find(|t| t.contains(&format!("class {}", i.class)));
        r.add(
            "ios.class",
            hit.is_some(),
            format!("ios/ declares class {}", i.class),
            "declare the class named by ios.class in ios/Sources",
        );
        if let Some(t) = &hit {
            for kind in &m.widgets {
                r.add(
                    format!("widget.{kind}.ios"),
                    t.contains("RustCanvasWidgetProvider") && t.contains(&format!("\"{kind}\"")),
                    format!("{} is a RustCanvasWidgetProvider whose makeWidget answers \"{kind}\"", i.class),
                    "conform the Swift class to RustCanvasWidgetProvider and return a widget for the kind in makeWidget(kind:id:emit:)",
                );
            }
        }
        if let Some(t) = hit {
            r.add(
                "ios.ns",
                t.contains(&format!("\"{}\"", m.ns)),
                format!("{} uses ns \"{}\"", i.class, m.ns),
                "set `ns` in the Swift class to the manifest's ns",
            );
            let api = api_literal(&t, &["api", "UInt32"]).unwrap_or(1);
            r.add(
                "ios.api",
                api == m.api,
                format!("Swift half api {api}, manifest {}", m.api),
                "set `api` in the Swift class (the RustCanvasPlugin default is 1)",
            );
        }
    }
    if let Some(a) = &m.android {
        let module = dir.join(&a.module);
        let gradle = std::fs::read_to_string(module.join("build.gradle.kts")).unwrap_or_default();
        r.add(
            "android.module",
            !gradle.is_empty(),
            format!("{}/build.gradle.kts exists", a.module),
            "create the Gradle library module",
        );
        r.add(
            "android.version",
            gradle
                .lines()
                .any(|l| l.trim() == format!("version = \"{}\"", m.version)),
            format!(
                "{}/build.gradle.kts has version = \"{}\"",
                a.module, m.version
            ),
            "rustcanvas plugin publish --bump keeps them equal; or edit by hand",
        );
        r.add(
            "android.group",
            gradle
                .lines()
                .any(|l| l.trim() == format!("group = \"{}\"", a.group)),
            format!("build.gradle.kts has group = \"{}\"", a.group),
            "make the Gradle `group` equal android.group",
        );
        let simple = a.class.rsplit('.').next().unwrap_or_default();
        let mut kt = vec![];
        files_with(&module, ".kt", &mut kt);
        let hit = kt
            .iter()
            .filter_map(|f| std::fs::read_to_string(f).ok())
            .find(|t| t.contains(&format!("class {simple}")));
        r.add(
            "android.class",
            hit.is_some(),
            format!("{} declares class {simple}", a.module),
            "declare the class named by android.class",
        );
        if let Some(t) = &hit {
            for kind in &m.widgets {
                r.add(
                    format!("widget.{kind}.android"),
                    t.contains("RustCanvasWidgetProvider") && t.contains(&format!("\"{kind}\"")),
                    format!("{simple} is a RustCanvasWidgetProvider whose makeWidget answers \"{kind}\""),
                    "implement RustCanvasWidgetProvider on the Kotlin class and return a widget for the kind in makeWidget(..)",
                );
            }
        }
        if let Some(t) = hit {
            r.add(
                "android.ns",
                t.contains(&format!("\"{}\"", m.ns)),
                format!("{simple} uses ns \"{}\"", m.ns),
                "set `ns` in the Kotlin class to the manifest's ns",
            );
            let api = api_literal(&t, &["val api"]).unwrap_or(1);
            r.add(
                "android.api",
                api == m.api,
                format!("Kotlin half api {api}, manifest {}", m.api),
                "set `override val api` in the Kotlin class (the RustCanvasPlugin default is 1)",
            );
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_api_literals() {
        assert_eq!(
            api_literal("pub const API: u32 = 2;", &["const API"]),
            Some(2)
        );
        assert_eq!(
            api_literal("    public let api: UInt32 = 3", &["api", "UInt32"]),
            Some(3)
        );
        assert_eq!(
            api_literal("    public var api: UInt32 { 4 }", &["api", "UInt32"]),
            Some(4)
        );
        assert_eq!(
            api_literal("    override val api = 5", &["val api"]),
            Some(5)
        );
        assert_eq!(api_literal("nothing here", &["val api"]), None);
    }
}
