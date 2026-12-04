//! `rustcanvas plugin new|add|list|check|publish`: author, install and ship plugins (a Rust crate plus optional Swift and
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

// ---- the plugin kit's published coordinates (decision, 2025-12-03) ----------------------------------------------
//
// The kit is the Swift package `RustCanvasPluginKit` (hosts/ios/RustCanvasPluginKit) and the Gradle module `rustcanvas-plugin-kit`
// (hosts/android/rustcanvas-plugin-kit). Each is mirrored to its own public repository by `scripts/mirror-kits.sh` (git
// subtree split, tagged v<KIT_VERSION>); Android is served from there by JitPack. Until a tag is on both, a plugin scaffolded
// today cannot resolve the kit; `unpublished()` keeps that failure honest instead of handing an author a URL that looks real and 404s. Nothing here is reachable until the release below is made, and no
// placeholder is ever written into a scaffolded plugin: `plugin new` refuses until the author names their repository.

/// The owner of the old placeholder coordinates. `github.com/rustcanvas-rs/rustcanvas` now redirects to an unrelated repository
/// (`CodeTether/TetherScript`) and `rustcanvas-rs/RustCanvasPluginKit` is free, so the placeholder did not merely 404: it handed a
/// plugin author someone else's repository. The tests assert no coordinate comes back to it.
#[cfg(test)]
pub const OLD_PLACEHOLDER_OWNER: &str = "rustcanvas-rs";

/// Owner of every rustcanvas repository and namespace (`github.com/trmquang93/rustcanvas`). Used by the tests; the coordinates
/// below carry it literally so that a wrong owner is visible in the constant itself.
#[cfg(test)]
pub const RUSTCANVAS_OWNER: &str = "trmquang93";

/// The Swift half takes RustCanvasPluginKit from here: a split repository holding the kit (`hosts/ios/RustCanvasPluginKit` of
/// the monorepo, with its `Package.swift` at the root), tagged with the kit's version. SwiftPM names a package by the last
/// part of the URL, and a local package by its folder name, so the URL must end in `RustCanvasPluginKit`: only then does the
/// app's own copy (`ios/RustCanvasPluginKit`) replace it, and the plugin's `Package.swift` depends on the product
/// `RustCanvasPluginKit` by that package name. (The monorepo URL `.../rustcanvas.git` has identity `rustcanvas`, so an app's
/// copy could not override it: `xcodebuild` failed with "unknown package 'RustCanvasPluginKit'".) The repository has to be
/// created and kept in step by the maintainer. Inside an app the app's own copy (`ios/RustCanvasPluginKit`,
/// `android/rustcanvas-plugin-kit`) replaces both coordinates, so this URL never has to be reached there.
pub const KIT_SWIFT_URL: &str = "https://github.com/trmquang93/RustCanvasPluginKit.git";

/// The Android half's repository: a mirror (`git subtree split` of `hosts/android/rustcanvas-plugin-kit` plus the build files a
/// standalone Gradle project needs, `scripts/mirror-kits.sh`), tagged with the kit's version like the Swift one.
pub const KIT_ANDROID_URL: &str = "https://github.com/trmquang93/RustCanvasPluginKit-Android.git";

/// The Maven coordinate of the Android half, served by JitPack (https://jitpack.io builds the mirror's tag on demand, no account and
/// no token): group `com.github.<owner>`, artifact = the repository name (a single-module root project), version = the git tag
/// (`KIT_MAVEN_VERSION`). Maven Central (`io.github.trmquang93:rustcanvas-plugin-kit`) is a later step; changing it is changing
/// this constant, the tests and `docs/plugins.md`. The kit's Kotlin package, `io.github.trmquang93.rustcanvas.plugin`, is
/// unrelated to the coordinate and does not change.
pub const KIT_MAVEN: &str = "com.github.trmquang93:RustCanvasPluginKit-Android";

/// The kit's first published version. Kept in step with `rustcanvas/Cargo.toml`: the kit speaks a plugin API version, so the
/// two are released together.
pub const KIT_VERSION: &str = "0.1.0";

/// The version part of the Maven coordinate: JitPack's version is the git tag, which is `v` + `KIT_VERSION` (SwiftPM's is the
/// same tag, matched by `from: "0.1.0"`).
pub fn kit_maven_version() -> String {
    format!("v{KIT_VERSION}")
}

/// What is missing before a plugin can resolve the kit, or `None` once it is published. A plugin's `Package.swift` /
/// `build.gradle.kts` cannot fetch a kit that has no release tag: `plugin new` and `plugin publish` say so.
///
/// One check covers both halves, a read-only `git ls-remote --tags` of each mirror (`KIT_SWIFT_URL`, `KIT_ANDROID_URL`) for the
/// release tag `v{KIT_VERSION}`: JitPack builds the Android artifact from that very tag on the first request, so the tag *is* the
/// release, and probing jitpack.io itself would trigger a build from inside a CLI. Both mirrors are pushed by one script
/// (`scripts/mirror-kits.sh`), so a missing one is named in the message.
pub fn unpublished() -> Option<String> {
    // Test hook (documented in docs/plugins.md for the tests of rustcanvas itself): play the released tag in an offline test.
    let tag = format!("refs/tags/v{KIT_VERSION}");
    let hook = std::env::var("RUSTCANVAS_KIT_TAGS")
        .ok()
        .filter(|t| !t.is_empty());
    unpublished_where(|url| match &hook {
        Some(tags) => tags.contains(&tag),
        None => kit_tag_exists(url),
    })
}

/// `unpublished` with the "is the release tag on this remote" question answered by the caller (the unit tests answer it
/// without a network).
fn unpublished_where(released: impl Fn(&str) -> bool) -> Option<String> {
    let missing: Vec<&str> = [KIT_SWIFT_URL, KIT_ANDROID_URL]
        .into_iter()
        .filter(|u| !released(u))
        .collect();
    if missing.is_empty() {
        return None;
    }
    Some(format!(
        "the plugin kit is not published: {} not tagged v{KIT_VERSION} (RustCanvasPluginKit for Swift, {KIT_MAVEN}:{} from JitPack for Kotlin). Until then this plugin does not resolve the kit outside an app (inside an app the app's own ios/RustCanvasPluginKit and android/rustcanvas-plugin-kit replace it). Who publishes it: the rustcanvas maintainer, with scripts/mirror-kits.sh --tag v{KIT_VERSION}",
        missing.join(" and "),
        kit_maven_version()
    ))
}

/// Whether the kit's release tag is on the remote, read-only: `git ls-remote --tags` prints nothing when it is not.
/// An unreachable remote (offline, no git) counts as unpublished, so the honest message is what a plugin author sees.
fn kit_tag_exists(url: &str) -> bool {
    std::process::Command::new("git")
        .args([
            "ls-remote",
            "--tags",
            url,
            &format!("refs/tags/v{KIT_VERSION}"),
        ])
        .output()
        .is_ok_and(|o| o.status.success() && !o.stdout.is_empty())
}

/// The owner of a repository or Maven coordinate still left at a placeholder, or `None` when it names someone real.
/// `your-name` is what the template ships with: it must never become the silent default of a published artifact, since
/// the URL it produces looks plausible and 404s. `plugin new` uses this to refuse an unedited owner, and
/// `plugin publish` to refuse to publish one.
pub fn placeholder_owner(s: &str) -> Option<&'static str> {
    let low = s.to_ascii_lowercase();
    if low.contains("your-name") || low.contains("your name") || low.contains("yourname") {
        return Some("your-name");
    }
    if s.contains("__") {
        return Some("an unreplaced __PLACEHOLDER__");
    }
    if s.trim().is_empty() || s.trim() == "/" {
        return Some("an empty owner");
    }
    None
}

pub const USAGE: &str = "\
rustcanvas plugin new <name> --owner USER [--widget KIND] [--dest DIR] [--group com.acme] [--no-ios] [--no-android] [--rustcanvas DIR]
rustcanvas plugin add <path|crate[@version]|git-url> [--yes] [--no-permissions] [--rev REF] [--project DIR]
rustcanvas plugin list [--project DIR]
rustcanvas plugin check [--project DIR | --dir PLUGIN_DIR]
rustcanvas plugin publish [--bump patch|minor|major|X.Y.Z] [--maven central|github|local] [--dry-run] [--resume] [--dir PLUGIN_DIR]

  A plugin is one Rust crate plus an optional Swift package and Gradle module that share one version. See docs/plugins.md.
  new      scaffold a plugin (rustcanvas-plugin.toml, src/lib.rs with a fake native half, Package.swift + ios/, android/, CI, README).
           --widget <kind> makes it a native-widget plugin: a Rust builder + event parse + `Plugin::widgets()`, a `[[widget]]` entry,
           and a view in Swift and Kotlin behind `makeWidget(kind, id, emit)`
           --owner <github user or org> is required: it is the repository the Swift package is fetched from by tag
  add      wire a plugin into the app: Cargo dependency, SwiftPM package, Gradle module, Info.plist keys and Android
           permissions (printed first; merged with --yes or after a y/N answer on a terminal), the `.with(..)` line under
           `// rustcanvas:plugins`, rustcanvas-plugins.toml, and the generated RustCanvasPlugins.swift / .kt
  list     the plugins the app uses
  check    Cargo, project.yml, Gradle, lib.rs and the generated files agree (exit 1 and the fix for each problem if not);
           inside a plugin folder: manifest, Cargo.toml, Swift and Kotlin halves agree
  publish  from a plugin folder: check, test, bump, `cargo publish`, Maven, git tag. --dry-run changes nothing and lists
           every step and every missing prerequisite. A failure never rolls back: it stops with a report of what is out;
           --resume finishes the rest at the same version. Credentials only from environment variables (names in docs/plugins.md).
  Native code in a plugin runs with the app's full rights: read it before adding a plugin.
  The plugin kit (RustCanvasPluginKit for Swift, com.github.trmquang93:RustCanvasPluginKit-Android from JitPack for Kotlin) resolves outside an app only once its v0.1.0 tag is on both mirrors (scripts/mirror-kits.sh): until then a plugin resolves it only inside an app,
  where the app's own ios/RustCanvasPluginKit and android/rustcanvas-plugin-kit replace it. `new` and `publish` say so; nothing pretends
  a URL exists.";

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let Some((sub, rest)) = tokens.split_first() else {
        return Err(Fail::usage(
            "expected: rustcanvas plugin new|add|list|check|publish (rustcanvas plugin --help)",
        ));
    };
    match sub.as_str() {
        "new" => new::run(rest),
        "add" => add::run(rest),
        "list" => list::run(rest),
        "check" => check::run(rest),
        "publish" => publish::run(rest),
        other => Err(Fail::usage(format!(
            "unknown plugin command '{other}' (rustcanvas plugin --help)"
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
        .map(|a| p.root.join(format!("ios/{a}/RustCanvasPlugins.swift")));
    let kotlin = p.android.then(|| {
        p.root.join(format!(
            "android/app/src/main/kotlin/{}/RustCanvasPlugins.kt",
            p.android_id().replace('.', "/")
        ))
    });
    (swift, kotlin)
}

/// Regenerates `RustCanvasPlugins.swift` / `.kt` from `rustcanvas-plugins.toml` (through the skill's generator). Files are only
/// rewritten when the content differs, so Xcode and Gradle do not rebuild for nothing. Returns the files it changed
/// (with `write` false: the files that are out of date, nothing is written).
pub fn regenerate(p: &Project, write: bool) -> Result<Vec<PathBuf>, Fail> {
    let toml = p.root.join(manifest::REGISTRY);
    if !toml.is_file() {
        return Ok(vec![]);
    }
    let root = crate::new::rustcanvas_root(None)?;
    let script = root.path.join("skills/rustcanvas/scripts/gen-plugins.py");
    let (swift, kotlin) = generated_files(p);
    let tmp = std::env::temp_dir().join(format!("rustcanvas-gen-{}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let mut c = crate::proc::cmd("python3");
    c.arg(&script).args(["--toml"]).arg(&toml).args([
        "--crate",
        &p.crate_name,
        "--bundle",
        // Only the Kotlin `package` line uses it: that is the Android id, which may differ in case from the iOS one.
        p.android_id(),
    ]);
    let (tmp_swift, tmp_kotlin) = (
        tmp.join("RustCanvasPlugins.swift"),
        tmp.join("RustCanvasPlugins.kt"),
    );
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
    r.map_err(|e| Fail::new(format!("generating RustCanvasPlugins: {}", e.msg)).step("generate"))?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project whose iOS bundle id and Android applicationId differ in case (iOS ids are often mixed case, Android
    /// packages must be lower case): the Kotlin registry belongs to the Android id, in its package line and its folder.
    #[test]
    fn the_kotlin_registry_uses_the_android_application_id_not_the_ios_bundle_id() {
        let dir =
            std::env::temp_dir().join(format!("rustcanvas-cli-pkgcase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let w = |rel: &str, text: &str| {
            let f = dir.join(rel);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, text).unwrap();
        };
        w("build-ios.sh", "CRATE=demo\nAPP=Demo\n");
        w("build-android.sh", "CRATE=demo\n");
        w(
            "ios/project.yml",
            "settings:\n  base:\n    PRODUCT_BUNDLE_IDENTIFIER: com.acme.Demo\n",
        );
        w(
            "android/app/build.gradle.kts",
            "android {\n    namespace = \"com.acme.demo\"\n    defaultConfig {\n        applicationId = \"com.acme.demo\"\n    }\n}\n",
        );
        w(manifest::REGISTRY, "");
        let p = Project::load(&dir).unwrap();
        assert_eq!(
            p.bundle_id, "com.acme.Demo",
            "the iOS id stays what Xcode has"
        );
        assert_eq!(p.android_id(), "com.acme.demo");
        let (swift, kotlin) = generated_files(&p);
        assert!(
            swift.unwrap().ends_with("ios/Demo/RustCanvasPlugins.swift"),
            "iOS files keep the Xcode target folder"
        );
        assert!(
            kotlin
                .unwrap()
                .ends_with("android/app/src/main/kotlin/com/acme/demo/RustCanvasPlugins.kt"),
            "the Kotlin file sits in the applicationId's folder"
        );
        let changed = regenerate(&p, true).unwrap();
        let kt = changed
            .iter()
            .find(|f| f.extension().is_some_and(|e| e == "kt"))
            .expect("a Kotlin registry was written");
        let text = std::fs::read_to_string(kt).unwrap();
        assert!(
            text.contains("\npackage com.acme.demo\n"),
            "package is the applicationId, not com.acme.Demo:\n{text}"
        );
        assert!(!text.contains("com.acme.Demo"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn relative_paths() {
        let r = |a: &str, b: &str| rel_path(Path::new(a), Path::new(b));
        assert_eq!(r("/p/app/ios", "/p/plugins/x"), "../../plugins/x");
        assert_eq!(r("/p/app", "/p/app/plugins/x"), "plugins/x");
        assert_eq!(r("/p/app", "/p/app"), ".");
        assert_eq!(r("/a/b", "/c"), "../../c");
    }

    /// A regression guard for the thing this module exists to get right: if someone puts a placeholder back into a
    /// coordinate, every plugin authored afterwards points at a repository that does not exist, and nothing says so.
    #[test]
    fn kit_coordinates_are_real_and_the_kit_is_honestly_reported_as_unpublished() {
        for (what, value) in [
            ("KIT_SWIFT_URL", KIT_SWIFT_URL),
            ("KIT_ANDROID_URL", KIT_ANDROID_URL),
            ("KIT_MAVEN", KIT_MAVEN),
            ("KIT_VERSION", KIT_VERSION),
        ] {
            assert_eq!(placeholder_owner(value), None, "{what} = {value:?}");
            assert!(
                !value.contains("rustcanvas-rs") && !value.contains("example.com"),
                "{what} = {value:?} is not a real rustcanvas coordinate"
            );
        }
        for value in [KIT_SWIFT_URL, KIT_ANDROID_URL, KIT_MAVEN, KIT_VERSION] {
            assert!(
                !value.contains(OLD_PLACEHOLDER_OWNER),
                "{value:?} is back on the old placeholder owner {OLD_PLACEHOLDER_OWNER}"
            );
        }
        assert_eq!(
            KIT_SWIFT_URL,
            format!("https://github.com/{RUSTCANVAS_OWNER}/RustCanvasPluginKit.git"),
            "the kit's Swift package is fetched from the RustCanvasPluginKit repository"
        );
        assert!(
            KIT_SWIFT_URL.ends_with("/RustCanvasPluginKit.git"),
            "SwiftPM names the package after the URL: an app-side identity override has to match it"
        );
        assert_eq!(
            KIT_MAVEN,
            "com.github.trmquang93:RustCanvasPluginKit-Android"
        );
        assert_eq!(
            KIT_ANDROID_URL,
            format!("https://github.com/{RUSTCANVAS_OWNER}/RustCanvasPluginKit-Android.git"),
            "JitPack's artifact is the repository name: group com.github.<owner>, artifact <repo>"
        );
        assert_eq!(
            KIT_MAVEN,
            format!("com.github.{RUSTCANVAS_OWNER}:RustCanvasPluginKit-Android")
        );
        assert_eq!(
            kit_maven_version(),
            format!("v{KIT_VERSION}"),
            "JitPack's version is the git tag"
        );
        assert!(KIT_VERSION.starts_with(char::is_numeric), "{KIT_VERSION}");
        // Honest while it is unpublished, and the message says what is missing and who has to do it.
        let missing = unpublished_where(|_| false).expect("no tag on either mirror: not published");
        for needle in [
            KIT_SWIFT_URL,
            KIT_ANDROID_URL,
            KIT_MAVEN,
            KIT_VERSION,
            "not published",
            "rustcanvas maintainer",
        ] {
            assert!(
                missing.contains(needle),
                "{missing:?} does not name {needle}"
            );
        }
    }

    /// One mirror tagged and the other not is still "not published", and the message names only the one that is missing.
    #[test]
    fn the_kit_counts_as_published_only_when_both_mirrors_carry_the_tag() {
        assert_eq!(unpublished_where(|_| true), None);
        let only_swift = unpublished_where(|u| u == KIT_SWIFT_URL).expect("android half missing");
        assert!(
            only_swift.contains("RustCanvasPluginKit-Android.git not tagged"),
            "{only_swift}"
        );
        assert!(
            !only_swift.contains(&format!("{KIT_SWIFT_URL} ")),
            "{only_swift}"
        );
        let only_android = unpublished_where(|u| u == KIT_ANDROID_URL).expect("swift half missing");
        assert!(
            only_android.starts_with(&format!(
                "the plugin kit is not published: {KIT_SWIFT_URL} not tagged"
            )),
            "{only_android}"
        );
    }

    #[test]
    fn a_placeholder_owner_is_recognised_in_a_repository_or_a_maven_group() {
        assert_eq!(
            placeholder_owner("https://github.com/your-name/rustcanvas-plugin-battery"),
            Some("your-name")
        );
        assert_eq!(
            placeholder_owner("your name/rustcanvas-thing"),
            Some("your-name")
        );
        assert_eq!(
            placeholder_owner("__NAME__"),
            Some("an unreplaced __PLACEHOLDER__")
        );
        assert_eq!(placeholder_owner(""), Some("an empty owner"));
        for real in [
            "https://github.com/trmquang93/rustcanvas-plugin-battery",
            "com.github.trmquang93:RustCanvasPluginKit-Android",
            "io.github.trmquang93:rustcanvas-battery",
        ] {
            assert_eq!(placeholder_owner(real), None, "{real}");
        }
    }
}
