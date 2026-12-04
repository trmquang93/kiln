//! Text edits `rustcanvas plugin add` makes to a project's files. Pure functions on file contents: each returns the new
//! text, unchanged when the edit is already there, so adding a plugin twice never duplicates a line. The files are
//! the scaffold's own (`ios/project.yml`, Gradle Kotlin scripts, `AndroidManifest.xml`, the app crate's `lib.rs`), so
//! the edits look for their known shape instead of parsing YAML or Gradle.

use crate::fail::Fail;

/// The marker `rustcanvas plugin add` appends under. The scaffold writes it; `ensure_marker` adds it to older projects.
pub const MARKER: &str = "// rustcanvas:plugins";

/// `fn plugins()` as the scaffold writes it (the marker keeps its place after `.with(..)` lines are added above it).
const PLUGINS_FN: &str = "    /// The plugins this app uses. `rustcanvas plugin add` appends `.with(..)` lines above the marker.
    fn plugins() -> rustcanvas::Plugins {
        rustcanvas::Plugins::builtin()
            // rustcanvas:plugins
    }

";

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// Index just after the last line of the block that starts at `header` (lines indented deeper than it).
fn block_end(lines: &[String], header: usize) -> usize {
    let base = indent(&lines[header]);
    let mut end = header + 1;
    for (i, l) in lines.iter().enumerate().skip(header + 1) {
        if l.trim().is_empty() {
            continue;
        }
        if indent(l) <= base {
            break;
        }
        end = i + 1;
    }
    end
}

fn split(text: &str) -> Vec<String> {
    text.lines().map(String::from).collect()
}

fn join(lines: &[String], text: &str) -> String {
    let mut s = lines.join("\n");
    if text.ends_with('\n') || text.is_empty() {
        s.push('\n');
    }
    s
}

fn find(lines: &[String], pred: impl Fn(&str) -> bool) -> Option<usize> {
    lines.iter().position(|l| pred(l))
}

// ---- ios/project.yml ----------------------------------------------------------------------------------------

/// Adds `packages: <name>:` with `body` lines (already indented by 4 spaces). `body[0]` is `path: ..` or `url: ..`.
pub fn yml_add_package(text: &str, name: &str, body: &[String]) -> Result<String, Fail> {
    let mut lines = split(text);
    let key = format!("  {name}:");
    match find(&lines, |l| l == "packages:") {
        Some(h) => {
            let end = block_end(&lines, h);
            if let Some(i) = lines[h..end].iter().position(|l| l.trim_end() == key) {
                // Present: replace its body so a changed source (path -> url, new version) is picked up.
                let start = h + i;
                let stop = block_end(&lines, start);
                lines.splice(start + 1..stop, body.iter().map(|b| format!("    {b}")));
            } else {
                let mut add = vec![key];
                add.extend(body.iter().map(|b| format!("    {b}")));
                lines.splice(end..end, add);
            }
        }
        None => {
            let t = find(&lines, |l| l == "targets:")
                .ok_or_else(|| Fail::new("ios/project.yml has no `targets:` section"))?;
            let mut add = vec!["packages:".to_string(), key];
            add.extend(body.iter().map(|b| format!("    {b}")));
            lines.splice(t..t, add);
        }
    }
    Ok(join(&lines, text))
}

/// Adds `- package: <name>` to the app target's `dependencies:`.
pub fn yml_add_dependency(text: &str, name: &str) -> Result<String, Fail> {
    let mut lines = split(text);
    let item = format!("      - package: {name}");
    let t = find(&lines, |l| l == "targets:")
        .ok_or_else(|| Fail::new("ios/project.yml has no `targets:` section"))?;
    let h = (t..lines.len())
        .find(|&i| lines[i] == "    dependencies:")
        .ok_or_else(|| Fail::new("ios/project.yml: the app target has no `dependencies:` list"))?;
    let end = block_end(&lines, h);
    if lines[h..end].iter().any(|l| l.trim_end() == item) {
        return Ok(text.to_string());
    }
    lines.insert(end, item);
    Ok(join(&lines, text))
}

fn plist_line(key: &str, value: &str) -> String {
    format!("        {key}: {}", serde_json::to_string(value).unwrap())
}

/// Adds an Info.plist key under the app target's `info: properties:` (an existing key is left alone).
pub fn yml_add_plist(text: &str, key: &str, value: &str) -> Result<String, Fail> {
    let mut lines = split(text);
    let i = find(&lines, |l| l.trim_end() == "      properties:").ok_or_else(|| {
        Fail::new(
            "ios/project.yml has no `info: properties:` section to merge Info.plist keys into",
        )
    })?;
    let end = block_end(&lines, i);
    if lines[i..end]
        .iter()
        .any(|l| l.trim_start().starts_with(&format!("{key}:")))
    {
        return Ok(text.to_string());
    }
    lines.insert(end, plist_line(key, value));
    Ok(join(&lines, text))
}

pub fn yml_has_package(text: &str, name: &str) -> bool {
    let lines = split(text);
    find(&lines, |l| l == "packages:").is_some_and(|h| {
        lines[h..block_end(&lines, h)]
            .iter()
            .any(|l| l.trim_end() == format!("  {name}:"))
    })
}

pub fn yml_has_dependency(text: &str, name: &str) -> bool {
    text.lines()
        .any(|l| l.trim_end() == format!("      - package: {name}"))
}

pub fn yml_has_plist(text: &str, key: &str) -> bool {
    text.lines()
        .any(|l| l.trim_start().starts_with(&format!("{key}:")))
}

// ---- Gradle -------------------------------------------------------------------------------------------------

/// `include(":module")` and its `projectDir` in `android/settings.gradle.kts` (any earlier lines for the module are replaced).
pub fn gradle_add_include(text: &str, module: &str, dir: &str) -> String {
    let include = format!("include(\":{module}\")");
    let project = format!("project(\":{module}\").projectDir");
    let mut lines: Vec<String> = split(text)
        .into_iter()
        .filter(|l| l.trim() != include && !l.trim_start().starts_with(&project))
        .collect();
    lines.push(include);
    lines.push(format!(
        "{project} = file({})",
        serde_json::to_string(dir).unwrap()
    ));
    join(&lines, text)
}

/// The folder `settings.gradle.kts` maps `:module` to (relative to the settings file).
pub fn gradle_project_dir(text: &str, module: &str) -> Option<String> {
    let prefix = format!("project(\":{module}\").projectDir = file(\"");
    text.lines().find_map(|l| {
        l.trim()
            .strip_prefix(&prefix)
            .and_then(|r| r.split('"').next())
            .map(String::from)
    })
}

pub fn gradle_has_include(text: &str, module: &str) -> bool {
    text.lines()
        .any(|l| l.trim() == format!("include(\":{module}\")"))
}

/// A Maven repository for a plugin published to GitHub Packages (inside `dependencyResolutionManagement`).
pub fn gradle_add_repo(text: &str, url: &str) -> Result<String, Fail> {
    let line = format!(
        "        maven {{ url = uri({}) }}",
        serde_json::to_string(url).unwrap()
    );
    if text.contains(&line) {
        return Ok(text.to_string());
    }
    let mut lines = split(text);
    let d = find(&lines, |l| l.starts_with("dependencyResolutionManagement")).ok_or_else(|| {
        Fail::new("android/settings.gradle.kts has no dependencyResolutionManagement block")
    })?;
    let at = (d..lines.len())
        .find(|&i| lines[i].trim() == "mavenCentral()")
        .ok_or_else(|| Fail::new("android/settings.gradle.kts: no mavenCentral() under dependencyResolutionManagement"))?;
    lines.insert(at + 1, line);
    Ok(join(&lines, text))
}

const SUBST_MARK: &str = "// rustcanvas: plugin kit substitution";

/// Plugins depend on the kit by Maven coordinates (so they build and publish on their own); inside the app those
/// coordinates resolve to the app's own copy, `:rustcanvas-plugin-kit`.
pub fn gradle_ensure_kit_substitution(text: &str) -> String {
    if text.contains(SUBST_MARK) {
        return text.to_string();
    }
    let mut s = text.trim_end().to_string();
    s.push_str(&format!(
        "\n\n{SUBST_MARK}: plugins depend on the kit by coordinates, the app uses its own copy.\nsubprojects {{\n    configurations.configureEach {{\n        resolutionStrategy.dependencySubstitution {{\n            substitute(module(\"{}\")).using(project(\":rustcanvas-plugin-kit\"))\n        }}\n    }}\n}}\n",
        super::KIT_MAVEN
    ));
    s
}

pub fn gradle_has_kit_substitution(text: &str) -> bool {
    text.contains(SUBST_MARK)
}

/// `implementation(<dep>)` in the app module's `dependencies { }` (after the kit line when there is one).
pub fn gradle_add_dependency(text: &str, dep: &str) -> Result<String, Fail> {
    let line = format!("    implementation({dep})");
    let mut lines = split(text);
    if lines.iter().any(|l| l.trim_end() == line) {
        return Ok(text.to_string());
    }
    let at = find(&lines, |l| {
        l.trim() == "implementation(project(\":rustcanvas-plugin-kit\"))"
    })
    .or_else(|| find(&lines, |l| l.starts_with("dependencies {")))
    .ok_or_else(|| Fail::new("android/app/build.gradle.kts has no `dependencies {` block"))?;
    lines.insert(at + 1, line);
    Ok(join(&lines, text))
}

pub fn gradle_has_dependency(text: &str, dep: &str) -> bool {
    text.lines()
        .any(|l| l.trim() == format!("implementation({dep})"))
}

// ---- AndroidManifest.xml ------------------------------------------------------------------------------------

pub fn manifest_add_permission(text: &str, permission: &str) -> Result<String, Fail> {
    let line = format!("<uses-permission android:name=\"{permission}\" />");
    if manifest_has_permission(text, permission) {
        return Ok(text.to_string());
    }
    let at = text
        .find("<application")
        .ok_or_else(|| Fail::new("AndroidManifest.xml has no <application> element"))?;
    let line_start = text[..at].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let pad = &text[line_start..at];
    Ok(format!(
        "{}{pad}{line}\n{}",
        &text[..line_start],
        &text[line_start..]
    ))
}

pub fn manifest_has_permission(text: &str, permission: &str) -> bool {
    text.contains(&format!("android:name=\"{permission}\""))
}

// ---- the app crate's lib.rs ---------------------------------------------------------------------------------

/// Makes sure `fn plugins()` with the marker exists (projects scaffolded before `rustcanvas plugin` lack it).
pub fn ensure_marker(text: &str) -> Result<String, Fail> {
    if text.contains(MARKER) {
        return Ok(text.to_string());
    }
    if text.contains("fn plugins()") {
        return Err(Fail::new(format!(
            "the app already has its own `fn plugins()` without the `{MARKER}` marker: add the marker line after the last `.with(..)` (rustcanvas plugin add appends above it)"
        )));
    }
    let at = text
        .find("    fn action_id(")
        .ok_or_else(|| Fail::new("cannot place `fn plugins()` in lib.rs (no `fn action_id` to insert before): add it by hand with a marker line"))?;
    Ok(format!("{}{PLUGINS_FN}{}", &text[..at], &text[at..]))
}

/// Appends `.with(<ctor>)` above the marker (once).
pub fn registry_add(text: &str, ctor: &str) -> Result<String, Fail> {
    let text = ensure_marker(text)?;
    let with = format!(".with({ctor})");
    if text.lines().any(|l| l.trim() == with) {
        return Ok(text);
    }
    let mut lines = split(&text);
    let i = find(&lines, |l| l.trim() == MARKER).expect("marker ensured");
    let pad = " ".repeat(indent(&lines[i]));
    lines.insert(i, format!("{pad}{with}"));
    Ok(join(&lines, &text))
}

pub fn registry_has(text: &str, ctor: &str) -> bool {
    text.lines().any(|l| l.trim() == format!(".with({ctor})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const YML: &str = "name: Demo\npackages:\n  RustCanvasPluginKit:\n    path: RustCanvasPluginKit\n# Separate target\naggregateTargets:\n  RustCore: {}\ntargets:\n  Demo:\n    type: application\n    dependencies:\n      - target: RustCore\n      - package: RustCanvasPluginKit\n    info:\n      path: Demo/Info.plist\n      properties:\n        UILaunchScreen: {}\n    settings: {}\n";

    #[test]
    fn project_yml_edits_land_in_their_blocks_and_are_idempotent() {
        let a = yml_add_package(
            YML,
            "RustCanvasBattery",
            &["path: ../../rustcanvas-battery".into()],
        )
        .unwrap();
        let a = yml_add_dependency(&a, "RustCanvasBattery").unwrap();
        let a = yml_add_plist(&a, "NSMotionUsageDescription", "Counts \"steps\"").unwrap();
        assert!(a.contains("  RustCanvasPluginKit:\n    path: RustCanvasPluginKit\n  RustCanvasBattery:\n    path: ../../rustcanvas-battery\n# Separate"), "{a}");
        assert!(
            a.contains("      - package: RustCanvasPluginKit\n      - package: RustCanvasBattery\n    info:"),
            "{a}"
        );
        assert!(a.contains("        UILaunchScreen: {}\n        NSMotionUsageDescription: \"Counts \\\"steps\\\"\"\n    settings"), "{a}");
        let twice = yml_add_dependency(
            &yml_add_package(
                &a,
                "RustCanvasBattery",
                &["path: ../../rustcanvas-battery".into()],
            )
            .unwrap(),
            "RustCanvasBattery",
        )
        .unwrap();
        assert_eq!(twice, a);
        assert!(
            yml_has_package(&a, "RustCanvasBattery")
                && yml_has_dependency(&a, "RustCanvasBattery")
                && yml_has_plist(&a, "NSMotionUsageDescription")
        );
        assert!(!yml_has_package(YML, "RustCanvasBattery"));
    }

    #[test]
    fn a_package_changes_source_when_added_again() {
        let a = yml_add_package(YML, "RustCanvasBattery", &["path: ../x".into()]).unwrap();
        let b = yml_add_package(
            &a,
            "RustCanvasBattery",
            &["url: https://h/x".into(), "exactVersion: 1.2.3".into()],
        )
        .unwrap();
        assert!(
            b.contains(
                "  RustCanvasBattery:\n    url: https://h/x\n    exactVersion: 1.2.3\n# Separate"
            ),
            "{b}"
        );
        assert!(!b.contains("path: ../x"));
    }

    #[test]
    fn project_yml_without_packages_gets_the_section_before_targets() {
        let y = "name: D\ntargets:\n  D:\n    dependencies:\n      - target: R\n";
        let a = yml_add_package(y, "P", &["path: p".into()]).unwrap();
        assert!(a.contains("packages:\n  P:\n    path: p\ntargets:"), "{a}");
        assert!(yml_add_package("name: D\n", "P", &[]).is_err());
    }

    #[test]
    fn gradle_edits() {
        let s =
            "rootProject.name = \"Demo\"\ninclude(\":app\")\ninclude(\":rustcanvas-plugin-kit\")\n";
        let a = gradle_add_include(s, "rustcanvas-battery", "../../rustcanvas-battery/android");
        assert!(a.ends_with("include(\":rustcanvas-battery\")\nproject(\":rustcanvas-battery\").projectDir = file(\"../../rustcanvas-battery/android\")\n"));
        assert_eq!(
            gradle_project_dir(&a, "rustcanvas-battery").as_deref(),
            Some("../../rustcanvas-battery/android")
        );
        // an orphaned projectDir line (include deleted by hand) is replaced, not duplicated
        let orphan = a.replace("include(\":rustcanvas-battery\")\n", "");
        assert_eq!(
            gradle_add_include(
                &orphan,
                "rustcanvas-battery",
                "../../rustcanvas-battery/android"
            ),
            a
        );
        let b = gradle_add_include(&a, "rustcanvas-battery", "../elsewhere");
        assert_eq!(b.matches("include(\":rustcanvas-battery\")").count(), 1);
        assert!(b.contains("file(\"../elsewhere\")") && !b.contains("../../rustcanvas-battery"));
        assert!(
            gradle_has_include(&b, "rustcanvas-battery")
                && !gradle_has_include(s, "rustcanvas-battery")
        );

        let app = "dependencies {\n    implementation(project(\":rustcanvas-plugin-kit\"))\n    implementation(\"x:y\")\n}\n";
        let a = gradle_add_dependency(app, "project(\":rustcanvas-battery\")").unwrap();
        assert!(a.contains("rustcanvas-plugin-kit\"))\n    implementation(project(\":rustcanvas-battery\"))\n    implementation(\"x:y\")"), "{a}");
        assert_eq!(
            gradle_add_dependency(&a, "project(\":rustcanvas-battery\")").unwrap(),
            a
        );
        assert!(gradle_has_dependency(
            &a,
            "project(\":rustcanvas-battery\")"
        ));

        let root = "plugins { }\n";
        let r = gradle_ensure_kit_substitution(root);
        assert!(
            r.contains("subprojects {")
                && r.contains(
                    "substitute(module(\"com.github.trmquang93:RustCanvasPluginKit-Android\"))"
                )
        );
        assert_eq!(gradle_ensure_kit_substitution(&r), r);
    }

    #[test]
    fn a_maven_repo_goes_under_the_resolution_block() {
        let s = "pluginManagement { repositories { mavenCentral() } }\ndependencyResolutionManagement {\n    repositories {\n        google()\n        mavenCentral()\n    }\n}\n";
        let a = gradle_add_repo(s, "https://maven.pkg.github.com/u/p").unwrap();
        assert!(a.contains("        mavenCentral()\n        maven { url = uri(\"https://maven.pkg.github.com/u/p\") }\n    }"), "{a}");
        assert_eq!(
            gradle_add_repo(&a, "https://maven.pkg.github.com/u/p").unwrap(),
            a
        );
    }

    #[test]
    fn permissions_go_before_application() {
        let m = "<manifest>\n    <application android:label=\"A\" />\n</manifest>\n";
        let a = manifest_add_permission(m, "android.permission.CAMERA").unwrap();
        assert_eq!(a, "<manifest>\n    <uses-permission android:name=\"android.permission.CAMERA\" />\n    <application android:label=\"A\" />\n</manifest>\n");
        assert_eq!(
            manifest_add_permission(&a, "android.permission.CAMERA").unwrap(),
            a
        );
        assert!(
            manifest_has_permission(&a, "android.permission.CAMERA")
                && !manifest_has_permission(m, "android.permission.CAMERA")
        );
    }

    #[test]
    fn the_registry_line_goes_above_the_marker_and_old_projects_get_one() {
        let lib = "impl App for X {\n    fn view(&self) {}\n\n    fn action_id(a: &A) -> String { todo!() }\n}\n";
        let a = registry_add(lib, "rustcanvas_plugin_battery::Battery::new()").unwrap();
        assert!(a.contains("            .with(rustcanvas_plugin_battery::Battery::new())\n            // rustcanvas:plugins\n    }\n\n    fn action_id"), "{a}");
        let b = registry_add(&a, "other::Other::new()").unwrap();
        assert!(b.contains("Battery::new())\n            .with(other::Other::new())\n            // rustcanvas:plugins"), "{b}");
        assert_eq!(registry_add(&b, "other::Other::new()").unwrap(), b);
        assert!(
            registry_has(&b, "other::Other::new()") && !registry_has(lib, "other::Other::new()")
        );
        // an app with its own plugins() but no marker is not guessed at
        assert!(registry_add("fn plugins() -> Plugins { todo!() }\n", "x::X::new()").is_err());
    }
}
