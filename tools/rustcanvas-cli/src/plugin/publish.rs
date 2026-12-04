//! `rustcanvas plugin publish`: one command, one version, three places (crates.io, Maven, a git tag).
//!
//! Published versions cannot be rewritten, so nothing is rolled back: progress is written to `.rustcanvas-publish.json`
//! before and after each step, a failure stops with a report of what is out, and `--resume` finishes the rest at the
//! same version after checking the finished halves against their registries. `--dry-run` writes nothing.
//! Credentials stay in the environment: rustcanvas checks that a variable is set and never reads, prints or stores it.

use super::check::check_plugin;
use super::manifest::{is_version, Manifest, MANIFEST};
use super::read;
use crate::args::Args;
use crate::fail::{Done, Fail};
use crate::proc::{capture, cmd, Steps};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

const STATE: &str = ".rustcanvas-publish.json";
const DOC: &str = "docs/plugins.md#publish";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Maven {
    Central,
    Github,
    Local,
}

impl Maven {
    fn name(self) -> &'static str {
        match self {
            Maven::Central => "central",
            Maven::Github => "github",
            Maven::Local => "local",
        }
    }
    fn env(self) -> &'static [&'static str] {
        match self {
            Maven::Central => &[
                "MAVEN_USERNAME",
                "MAVEN_PASSWORD",
                "ORG_GRADLE_PROJECT_signingInMemoryKey",
                "ORG_GRADLE_PROJECT_signingInMemoryKeyPassword",
            ],
            Maven::Github => &["GITHUB_ACTOR", "GITHUB_TOKEN"],
            Maven::Local => &[],
        }
    }
}

/// Test hooks (documented in docs/plugins.md only for the tests of rustcanvas itself): use another `cargo` or `gradlew`
/// program, another crates.io index, another local Maven repository, or fail a step on purpose.
fn hook(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

// ---- versions -----------------------------------------------------------------------------------------------

pub fn bump_version(current: &str, spec: &str) -> Result<String, Fail> {
    let parts: Vec<u64> = current.split('.').filter_map(|p| p.parse().ok()).collect();
    let [major, minor, patch] = parts[..] else {
        return Err(Fail::new(format!(
            "the current version '{current}' is not X.Y.Z"
        )));
    };
    let next = match spec {
        "patch" => format!("{major}.{minor}.{}", patch + 1),
        "minor" => format!("{major}.{}.0", minor + 1),
        "major" => format!("{}.0.0", major + 1),
        exact if is_version(exact) => exact.to_string(),
        other => {
            return Err(Fail::usage(format!(
                "--bump must be patch, minor, major or X.Y.Z (got '{other}')"
            )))
        }
    };
    let key = |v: &str| {
        v.split('.')
            .filter_map(|p| p.parse::<u64>().ok())
            .collect::<Vec<_>>()
    };
    if key(&next) <= key(current) {
        return Err(Fail::usage(format!(
            "--bump {spec} gives {next}, which is not newer than {current}"
        )));
    }
    Ok(next)
}

/// Replaces the first `version = "..."` inside `[section]` (a trailing comment stays).
pub fn set_toml_version(text: &str, section: &str, new: &str) -> Option<String> {
    let mut in_section = false;
    let mut done = false;
    let mut out = vec![];
    for l in text.lines() {
        if l.starts_with('[') {
            in_section = l.trim_end().starts_with(&format!("[{section}]"));
        }
        if in_section
            && !done
            && l.trim_start().starts_with("version")
            && l.contains('=')
            && l.split('=').next().map(str::trim) == Some("version")
        {
            let comment = l
                .find('#')
                .map(|i| format!(" {}", &l[i..]))
                .unwrap_or_default();
            out.push(format!("version = \"{new}\"{comment}"));
            done = true;
        } else {
            out.push(l.to_string());
        }
    }
    done.then(|| out.join("\n") + "\n")
}

pub fn set_gradle_version(text: &str, new: &str) -> Option<String> {
    let mut done = false;
    let out: Vec<String> = text
        .lines()
        .map(|l| {
            if !done && l.starts_with("version = \"") {
                done = true;
                format!("version = \"{new}\"")
            } else {
                l.to_string()
            }
        })
        .collect();
    done.then(|| out.join("\n") + "\n")
}

// ---- registries -----------------------------------------------------------------------------------------------

#[derive(Debug, PartialEq)]
enum Seen {
    Yes,
    No,
    Unknown(String),
}

fn index_path(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    match n.len() {
        1 => format!("1/{n}"),
        2 => format!("2/{n}"),
        3 => format!("3/{}/{n}", &n[..1]),
        _ => format!("{}/{}/{n}", &n[..2], &n[2..4]),
    }
}

fn http_get(url: &str) -> Result<(u16, String), String> {
    let out = Command::new("curl")
        .args(["-sS", "-L", "--max-time", "20", "-w", "\n%{http_code}", url])
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", "0"));
    let code: u16 = code.trim().parse().unwrap_or(0);
    if url.starts_with("file://") {
        return Ok((
            if out.status.success() { 200 } else { 404 },
            body.to_string(),
        ));
    }
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok((code, body.to_string()))
}

fn crate_published(name: &str, version: &str) -> Seen {
    let base = hook("RUSTCANVAS_CRATES_INDEX").unwrap_or_else(|| "https://index.crates.io".into());
    match http_get(&format!("{base}/{}", index_path(name))) {
        Ok((200, body)) => {
            let needle = format!("\"vers\":\"{version}\"");
            if body.lines().any(|l| l.replace(' ', "").contains(&needle)) {
                Seen::Yes
            } else {
                Seen::No
            }
        }
        Ok((404, _)) => Seen::No,
        Ok((code, _)) => Seen::Unknown(format!("crates.io index answered {code}")),
        Err(e) => Seen::Unknown(e),
    }
}

fn pom_path(group: &str, artifact: &str, version: &str) -> String {
    format!(
        "{}/{artifact}/{version}/{artifact}-{version}.pom",
        group.replace('.', "/")
    )
}

fn maven_published(target: Maven, group: &str, artifact: &str, version: &str) -> Seen {
    let rel = pom_path(group, artifact, version);
    match target {
        Maven::Local => {
            let base = hook("RUSTCANVAS_MAVEN_LOCAL").unwrap_or_else(|| {
                format!(
                    "{}/.m2/repository",
                    std::env::var("HOME").unwrap_or_default()
                )
            });
            if Path::new(&base).join(&rel).is_file() {
                Seen::Yes
            } else {
                Seen::No
            }
        }
        Maven::Central => {
            let base = hook("RUSTCANVAS_MAVEN_CENTRAL_URL")
                .unwrap_or_else(|| "https://repo1.maven.org/maven2".into());
            match http_get(&format!("{base}/{rel}")) {
                Ok((200, _)) => Seen::Yes,
                Ok((404, _)) => Seen::No,
                Ok((c, _)) => Seen::Unknown(format!("Maven Central answered {c}")),
                Err(e) => Seen::Unknown(e),
            }
        }
        Maven::Github => Seen::Unknown("GitHub Packages needs a login to read; not checked".into()),
    }
}

fn git(dir: &Path, args: &[&str]) -> Result<String, Fail> {
    capture(cmd("git").current_dir(dir).args(args))
}

fn tag_on_remote(dir: &Path, remote: &str, tag: &str) -> Seen {
    match git(
        dir,
        &["ls-remote", "--tags", remote, &format!("refs/tags/{tag}")],
    ) {
        Ok(out) if out.trim().is_empty() => Seen::No,
        Ok(_) => Seen::Yes,
        Err(e) => Seen::Unknown(e.msg.clone()),
    }
}

fn env_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| !v.is_empty())
}

fn cargo_logged_in() -> bool {
    if env_set("CARGO_REGISTRY_TOKEN") {
        return true;
    }
    let home = std::env::var("CARGO_HOME")
        .unwrap_or_else(|_| format!("{}/.cargo", std::env::var("HOME").unwrap_or_default()));
    ["credentials.toml", "credentials"]
        .iter()
        .any(|f| Path::new(&home).join(f).is_file())
}

// ---- state --------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct State {
    version: String,
    previous: String,
    maven: String,
    steps: Map<String, Value>,
}

const RELEASE_STEPS: [&str; 4] = ["bump", "cargo", "maven", "tag"];

impl State {
    fn fresh(version: &str, previous: &str, maven: Maven, applicable: &[&str]) -> State {
        let steps = RELEASE_STEPS
            .iter()
            .filter(|s| applicable.contains(s))
            .map(|s| (s.to_string(), json!({ "status": "pending" })))
            .collect();
        State {
            version: version.into(),
            previous: previous.into(),
            maven: maven.name().into(),
            steps,
        }
    }
    fn load(dir: &Path) -> Option<State> {
        let v: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join(STATE)).ok()?).ok()?;
        Some(State {
            version: v["version"].as_str()?.into(),
            previous: v["previous"].as_str().unwrap_or_default().into(),
            maven: v["maven"].as_str().unwrap_or("central").into(),
            steps: v["steps"].as_object()?.clone(),
        })
    }
    fn json(&self) -> Value {
        json!({ "version": self.version, "previous": self.previous, "maven": self.maven, "steps": self.steps })
    }
    fn save(&self, dir: &Path) -> Result<(), Fail> {
        std::fs::write(
            dir.join(STATE),
            serde_json::to_string_pretty(&self.json()).unwrap() + "\n",
        )
        .map_err(|e| Fail::new(format!("{STATE}: {e}")))
    }
    fn status(&self, step: &str) -> &str {
        self.steps
            .get(step)
            .and_then(|s| s["status"].as_str())
            .unwrap_or("pending")
    }
    fn set(&mut self, step: &str, status: &str, extra: Value) {
        let mut v = json!({ "status": status });
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        self.steps.insert(step.into(), v);
    }
}

// ---- the plan -----------------------------------------------------------------------------------------------

struct Plan {
    dir: PathBuf,
    m: Manifest,
    version: String,
    bump: Option<String>,
    maven: Maven,
    remote: String,
}

impl Plan {
    fn has_maven(&self) -> bool {
        self.m.android.is_some()
    }
    /// `owner/repo` of the manifest's `repository` when it is a `github.com` URL.
    fn github_repo(&self) -> Option<String> {
        github_repo(self.m.repository.as_deref()?)
    }
    /// Where the Gradle build uploads to when the target is GitHub Packages.
    fn github_maven_url(&self) -> Option<String> {
        self.github_repo()
            .map(|r| format!("https://maven.pkg.github.com/{r}"))
    }
    fn tag(&self) -> String {
        format!("v{}", self.version)
    }
    fn applicable(&self) -> Vec<&'static str> {
        let mut v = vec!["cargo", "tag"];
        if self.bump.is_some() {
            v.insert(0, "bump");
        }
        if self.has_maven() {
            v.insert(v.len() - 1, "maven");
        }
        v
    }
    fn cargo_program(&self) -> String {
        hook("RUSTCANVAS_PUBLISH_CARGO").unwrap_or_else(|| "cargo".into())
    }
    fn gradle_dir(&self) -> PathBuf {
        self.dir.join(
            self.m
                .android
                .as_ref()
                .map(|a| a.module.as_str())
                .unwrap_or("android"),
        )
    }
    fn gradle_program(&self) -> String {
        hook("RUSTCANVAS_PUBLISH_GRADLE").unwrap_or_else(|| "./gradlew".into())
    }
    fn gradle_task(&self) -> &'static str {
        if self.maven == Maven::Local {
            "publishToMavenLocal"
        } else {
            "publish"
        }
    }
    fn files_to_bump(&self) -> Vec<(PathBuf, &'static str)> {
        let mut v = vec![
            (self.dir.join(MANIFEST), "plugin"),
            (self.dir.join("Cargo.toml"), "package"),
        ];
        if self.has_maven() {
            v.push((self.gradle_dir().join("build.gradle.kts"), "gradle"));
        }
        v
    }
    fn bumped(&self, path: &Path, kind: &str) -> Result<String, Fail> {
        let text = read(path)?;
        let new = match kind {
            "gradle" => set_gradle_version(&text, &self.version),
            section => set_toml_version(&text, section, &self.version),
        };
        new.ok_or_else(|| Fail::new(format!("{}: no version line to update", path.display())))
    }
    /// Every step with its exact command, as listed by `--dry-run`.
    fn listing(&self) -> Vec<Value> {
        let tag = self.tag();
        let mut v = vec![
            json!({ "id": "check", "what": "plugin check: manifest, Cargo.toml, Swift and Kotlin halves agree", "command": "rustcanvas plugin check" }),
            json!({ "id": "tests", "what": "run the flow tests", "command": "cargo test" }),
            json!({ "id": "git", "what": "clean git tree, remote reachable", "command": format!("git status --porcelain; git ls-remote {}", self.remote) }),
            json!({ "id": "names", "what": "this version is not published yet, the tag is free", "command": format!("GET {}/{}; git ls-remote --tags {} refs/tags/{tag}", hook("RUSTCANVAS_CRATES_INDEX").unwrap_or_else(|| "https://index.crates.io".into()), index_path(&self.m.name), self.remote) }),
            json!({ "id": "credentials", "what": "credentials are set (names only, values are never read)", "env": self.env_names() }),
            json!({ "id": "kit", "what": format!("the plugin kit the native halves depend on is published (tag v{} on {} and {}; Kotlin: {}:{} via JitPack)", super::KIT_VERSION, super::KIT_SWIFT_URL, super::KIT_ANDROID_URL, super::KIT_MAVEN, super::kit_maven_version()), "command": format!("git ls-remote --tags {} refs/tags/v{v}; git ls-remote --tags {} refs/tags/v{v}", super::KIT_SWIFT_URL, super::KIT_ANDROID_URL, v = super::KIT_VERSION) }),
        ];
        if self.bump.is_some() {
            v.push(json!({ "id": "bump", "what": format!("write {} into {} and commit", self.version, self.files_to_bump().iter().map(|(p, _)| p.strip_prefix(&self.dir).unwrap_or(p).display().to_string()).collect::<Vec<_>>().join(", ")), "command": format!("git commit -m \"release {tag}\"") }));
        }
        v.push(json!({ "id": "cargo", "what": "publish the crate to crates.io", "command": "cargo publish", "env": ["CARGO_REGISTRY_TOKEN"] }));
        if let Some(a) = &self.m.android {
            let task = self.gradle_task();
            let target = match (self.maven, self.github_maven_url()) {
                (Maven::Github, Some(url)) => format!("github: {url}"),
                _ => self.maven.name().to_string(),
            };
            v.push(json!({ "id": "maven", "what": format!("publish {}:{}:{} to Maven ({target})", a.group, a.artifact, self.version), "command": format!("(cd {} && ./gradlew {task} -PrustCanvasMaven={})", a.module, self.maven.name()), "env": self.maven.env() }));
        }
        v.push(json!({ "id": "tag", "what": "tag the release and push it: the tag is what SwiftPM resolves", "command": format!("git tag -a {tag} -m \"release {tag}\"; git push {} HEAD refs/tags/{tag}", self.remote) }));
        v
    }
    fn env_names(&self) -> Vec<&'static str> {
        let mut v = vec!["CARGO_REGISTRY_TOKEN"];
        if self.has_maven() {
            v.extend(self.maven.env());
        }
        v
    }
}

/// `owner/repo` of a `https://github.com/<owner>/<repo>[.git]` URL.
fn github_repo(url: &str) -> Option<String> {
    let r = url.trim_end_matches('/');
    let r = r.strip_suffix(".git").unwrap_or(r);
    let path = r
        .strip_prefix("https://github.com/")
        .or_else(|| r.strip_prefix("http://github.com/"))?;
    let mut parts = path.split('/');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(o), Some(n), None) if !o.is_empty() && !n.is_empty() => Some(format!("{o}/{n}")),
        _ => None,
    }
}

/// A missing prerequisite with where to read how to fix it.
struct Missing {
    step: &'static str,
    what: String,
    fix: String,
}

impl Missing {
    fn json(&self) -> Value {
        json!({ "step": self.step, "missing": self.what, "fix": self.fix, "doc": DOC })
    }
}

fn placeholder(s: &str) -> bool {
    super::placeholder_owner(s).is_some()
}

/// Read-only checks shared by `--dry-run` and the real run. Pushes one result per listed step into `results`.
fn preflight(plan: &Plan, results: &mut Vec<Value>, missing: &mut Vec<Missing>, resume: bool) {
    let step = |id: &str, ok: bool, note: String, results: &mut Vec<Value>| {
        results.push(json!({ "id": id, "status": if ok { "ok" } else { "missing" }, "note": note }))
    };
    let m = &plan.m;

    // check
    let report = check_plugin(&plan.dir);
    let problems = report.problems();
    step(
        "check",
        problems == 0,
        format!("{problems} problem(s)"),
        results,
    );
    if problems > 0 {
        missing.push(Missing {
            step: "check",
            what: format!("plugin check found {problems} problem(s)"),
            fix: "run `rustcanvas plugin check` and fix them".into(),
        });
    }
    // metadata that crates.io and Maven need
    let mut meta = vec![];
    if m.license.is_empty() {
        meta.push("plugin.license");
    }
    if m.description.is_empty() || placeholder(&m.description) && m.description.is_empty() {
        meta.push("plugin.description");
    }
    if m.repository.as_deref().map(placeholder).unwrap_or(true) {
        meta.push("plugin.repository (still the placeholder)");
    }
    if let Some(a) = &m.android {
        if plan.maven == Maven::Central && a.group == "com.example" {
            meta.push("android.group (Maven Central needs a namespace you own)");
        }
    }
    if !meta.is_empty() {
        missing.push(Missing {
            step: "check",
            what: format!("rustcanvas-plugin.toml: {} not filled in", meta.join(", ")),
            fix: "edit rustcanvas-plugin.toml (and Cargo.toml) with your details".into(),
        });
    }
    // tests
    results.push(
        json!({ "id": "tests", "status": "planned", "note": "cargo test runs in a real publish" }),
    );
    // git
    let git_ok = match git(&plan.dir, &["status", "--porcelain"]) {
        Err(_) => {
            missing.push(Missing {
                step: "git",
                what: "not a git repository".into(),
                fix: "git init, commit, and add a remote (the tag is the SwiftPM release)".into(),
            });
            false
        }
        Ok(s) if !s.trim().is_empty() && !resume => {
            missing.push(Missing {
                step: "git",
                what: "the git tree has uncommitted changes".into(),
                fix: "commit or stash them".into(),
            });
            false
        }
        Ok(_) => match git(&plan.dir, &["ls-remote", &plan.remote]) {
            Ok(_) => true,
            Err(e) => {
                missing.push(Missing {
                    step: "git",
                    what: format!("remote '{}' is not reachable: {}", plan.remote, e.msg),
                    fix: format!(
                        "git remote add {} <url>, and sign in to it as you normally do for git",
                        plan.remote
                    ),
                });
                false
            }
        },
    };
    step(
        "git",
        git_ok,
        if git_ok {
            "clean, remote reachable".into()
        } else {
            "see missing".into()
        },
        results,
    );
    // names
    let mut notes = vec![];
    let mut names_ok = true;
    if !resume {
        match crate_published(&m.name, &plan.version) {
            Seen::Yes => {
                names_ok = false;
                missing.push(Missing {
                    step: "names",
                    what: format!("{} {} is already on crates.io", m.name, plan.version),
                    fix: "--bump patch (a published version cannot be replaced)".into(),
                });
            }
            Seen::No => notes.push("crate version free".to_string()),
            Seen::Unknown(e) => notes.push(format!("crates.io not checked ({e})")),
        }
        if let Some(a) = &m.android {
            match maven_published(plan.maven, &a.group, &a.artifact, &plan.version) {
                Seen::Yes => {
                    names_ok = false;
                    missing.push(Missing {
                        step: "names",
                        what: format!(
                            "{}:{}:{} is already on Maven ({})",
                            a.group,
                            a.artifact,
                            plan.version,
                            plan.maven.name()
                        ),
                        fix: "--bump patch".into(),
                    });
                }
                Seen::No => notes.push("Maven version free".into()),
                Seen::Unknown(e) => notes.push(format!("Maven not checked ({e})")),
            }
        }
        if git_ok {
            match tag_on_remote(&plan.dir, &plan.remote, &plan.tag()) {
                Seen::Yes => {
                    names_ok = false;
                    missing.push(Missing {
                        step: "names",
                        what: format!("tag {} already exists on '{}'", plan.tag(), plan.remote),
                        fix: "--bump patch".into(),
                    });
                }
                Seen::No => notes.push("tag free".into()),
                Seen::Unknown(e) => notes.push(format!("tag not checked ({e})")),
            }
        }
    }
    step("names", names_ok, notes.join("; "), results);
    // credentials (presence only)
    let mut absent = vec![];
    if !cargo_logged_in() {
        absent.push("CARGO_REGISTRY_TOKEN");
    }
    if plan.has_maven() {
        absent.extend(plan.maven.env().iter().copied().filter(|n| !env_set(n)));
    }
    if plan.has_maven() && plan.maven == Maven::Github && plan.github_repo().is_none() {
        missing.push(Missing {
            step: "maven",
            what: format!(
                "plugin.repository ({}) is not a https://github.com/<owner>/<repo> URL, so the GitHub Packages URL cannot be formed",
                m.repository.as_deref().unwrap_or("not set")
            ),
            fix: "set repository in rustcanvas-plugin.toml to the GitHub repository the package belongs to".into(),
        });
    }
    for n in &absent {
        let fix = match *n {
            "CARGO_REGISTRY_TOKEN" => "create an API token at crates.io/settings/tokens and export it (or run `cargo login`)".to_string(),
            "GITHUB_TOKEN" => "export a GitHub token with the write:packages scope".to_string(),
            "GITHUB_ACTOR" => "export your GitHub user name (GitHub Actions sets it itself)".to_string(),
            _ => format!("export {n} (see {DOC})"),
        };
        missing.push(Missing {
            step: "credentials",
            what: format!("{n} is not set"),
            fix,
        });
    }
    step(
        "credentials",
        absent.is_empty(),
        if absent.is_empty() {
            "all set".into()
        } else {
            format!("not set: {}", absent.join(", "))
        },
        results,
    );
    // The kit the native halves depend on. This is a fact about the project, not about this plugin's owner: it is
    // reported like any other missing prerequisite, with what is missing and who acts, instead of letting
    // `cargo publish` succeed and the Swift / Kotlin halves fail later on a URL that does not resolve.
    match super::unpublished() {
        None => step("kit", true, "the plugin kit is published".into(), results),
        Some(what) => {
            step("kit", false, what.clone(), results);
            missing.push(Missing {
                step: "kit",
                what,
                fix: format!(
                    "the rustcanvas maintainer publishes the kit (scripts/mirror-kits.sh --tag v{}: {} and {}, Kotlin as {}): until then the Swift and Kotlin halves of this plugin resolve only inside an app",
                    super::KIT_VERSION,
                    super::KIT_SWIFT_URL,
                    super::KIT_ANDROID_URL,
                    super::KIT_MAVEN
                ),
            });
        }
    }
}

pub fn run(tokens: &[String]) -> Result<Done, Fail> {
    let a = Args::parse(
        tokens,
        &["bump", "maven", "dir", "remote"],
        &["dry-run", "resume"],
    )?;
    if !a.pos.is_empty() {
        return Err(Fail::usage("rustcanvas plugin publish takes no arguments (flags: --bump, --maven, --dry-run, --resume, --dir)"));
    }
    let dir = PathBuf::from(a.value("dir").unwrap_or(".")).canonicalize()?;
    let m = Manifest::load(&dir)?;
    let maven = match a.value("maven").unwrap_or("central") {
        "central" => Maven::Central,
        "github" => Maven::Github,
        "local" => Maven::Local,
        o => {
            return Err(Fail::usage(format!(
                "--maven must be central, github or local (got '{o}')"
            )))
        }
    };
    let (dry, resume) = (a.flag("dry-run"), a.flag("resume"));
    if dry && resume {
        return Err(Fail::usage(
            "--dry-run and --resume cannot be combined (a dry run never writes the progress file)",
        ));
    }
    let state = State::load(&dir);
    let unfinished = state
        .as_ref()
        .is_some_and(|s| s.steps.keys().any(|k| s.status(k) != "done"));

    // which version?
    let (version, bump, mut st) = if resume {
        let Some(s) = state else {
            return Err(Fail::new(format!(
                "nothing to resume: {STATE} not found (a first publish needs no --resume)"
            )));
        };
        let bumped = s.steps.contains_key("bump").then(|| "resume".to_string());
        (s.version.clone(), bumped, Some(s))
    } else {
        if unfinished && !dry {
            let s = state.as_ref().unwrap();
            return Err(Fail::new(format!("an earlier publish of {} did not finish; `rustcanvas plugin publish --resume` finishes it, or --bump starts a new version", s.version)).step("state"));
        }
        match a.value("bump") {
            Some(b) => (bump_version(&m.version, b)?, Some(b.to_string()), None),
            None => (m.version.clone(), None, None),
        }
    };
    let plan = Plan {
        dir: dir.clone(),
        m: m.clone(),
        version: version.clone(),
        bump,
        maven: st
            .as_ref()
            .map(|s| match s.maven.as_str() {
                "github" => Maven::Github,
                "local" => Maven::Local,
                _ => Maven::Central,
            })
            .unwrap_or(maven),
        remote: a.value("remote").unwrap_or("origin").to_string(),
    };
    // a version already in the manifest can be re-published only through --resume
    let current = if plan.bump.is_some() && !resume {
        m.version.clone()
    } else {
        version.clone()
    };

    let mut results = vec![];
    let mut missing = vec![];
    preflight(&plan, &mut results, &mut missing, resume);

    if dry {
        return dry_run(&plan, &current, results, missing);
    }
    if !missing.is_empty() {
        return Err(Fail::new(format!("not ready to publish: {} prerequisite(s) missing (rustcanvas plugin publish --dry-run lists them all)", missing.len()))
            .step("preflight")
            .lines(missing.iter().map(|x| format!("  x {}: {}\n      fix: {} ({DOC})", x.step, x.what, x.fix)).collect())
            .extra(json!({ "partial": false, "version": version, "missing": missing.iter().map(Missing::json).collect::<Vec<_>>() })));
    }
    let mut steps = Steps::default();
    // tests
    if !resume {
        let mut c = cmd(&plan.cargo_program());
        c.arg("test").current_dir(&dir);
        steps.run("cargo test", c)?;
    }

    let mut state = st
        .take()
        .unwrap_or_else(|| State::fresh(&version, &current, plan.maven, &plan.applicable()));
    if resume {
        verify_done(&plan, &mut state);
    }
    state.save(&dir)?;
    for id in RELEASE_STEPS {
        if !state.steps.contains_key(id) || state.status(id) == "done" {
            continue;
        }
        state.set(id, "running", json!({}));
        state.save(&dir)?;
        let r = if hook("RUSTCANVAS_PUBLISH_FAIL_AT").as_deref() == Some(id) {
            Err(Fail::new(format!(
                "injected failure at {id} (RUSTCANVAS_PUBLISH_FAIL_AT)"
            ))
            .step(id))
        } else {
            release_step(&plan, id, &mut steps)
        };
        match r {
            Ok(info) => {
                state.set(id, "done", info);
                state.save(&dir)?;
            }
            Err(f) => {
                let msg = f.msg.clone();
                state.set(
                    id,
                    "failed",
                    json!({ "error": msg, "log_tail": f.log_tail }),
                );
                state.save(&dir)?;
                return Err(failure(&plan, &state, f));
            }
        }
    }
    let out = out_list(&plan, &state);
    Ok(Done {
        human: format!("published {} {}: {}", m.name, version, out.join("; ")),
        json: json!({ "version": version, "previous": current, "partial": false, "out": out, "state_file": STATE, "steps": steps.to_json(), "halves": state.json()["steps"] }),
    })
}

fn out_list(plan: &Plan, s: &State) -> Vec<String> {
    let mut out = vec![];
    if s.status("cargo") == "done" {
        out.push(format!("crates.io: {} {}", plan.m.name, plan.version));
    }
    if s.status("maven") == "done" {
        if let Some(a) = &plan.m.android {
            out.push(format!(
                "Maven ({}): {}:{}:{}",
                plan.maven.name(),
                a.group,
                a.artifact,
                plan.version
            ));
        }
    }
    if s.status("tag") == "done" {
        out.push(format!("git tag {} on '{}'", plan.tag(), plan.remote));
    }
    out
}

/// What went wrong, what is already out and how to go on. Nothing is rolled back.
fn failure(plan: &Plan, s: &State, f: Fail) -> Fail {
    let out = out_list(plan, s);
    let not_out: Vec<&str> = ["cargo", "maven", "tag"]
        .into_iter()
        .filter(|k| s.steps.contains_key(*k) && s.status(k) != "done")
        .collect();
    let partial = !out.is_empty();
    let mut lines = vec![
        format!(
            "  published so far: {}",
            if out.is_empty() {
                "nothing".into()
            } else {
                out.join("; ")
            }
        ),
        format!(
            "  not published: {}",
            if not_out.is_empty() {
                "-".into()
            } else {
                not_out.join(", ")
            }
        ),
    ];
    lines.push("  nothing was rolled back (a published version cannot be replaced).".into());
    lines.push("  fix the cause, then: rustcanvas plugin publish --resume   (same version, only the unfinished halves)".into());
    lines.push(format!(
        "  or, if the content has to change: rustcanvas plugin publish --bump patch   (new version {})",
        "next"
    ));
    let mut extra = json!({
        "partial": partial, "version": plan.version, "out": out, "not_out": not_out, "halves": s.json()["steps"],
        "resume": "rustcanvas plugin publish --resume", "new_version": "rustcanvas plugin publish --bump patch",
    });
    if s.status("cargo") == "done" {
        let yank = format!("cargo yank --version {} {}", plan.version, plan.m.name);
        lines.push(format!(
            "  a bad crate release can be hidden from new users with: {yank}"
        ));
        extra["yank"] = json!(yank);
    }
    let mut f = f.lines(lines).extra(extra);
    f.msg = format!(
        "publish stopped at {}: {}",
        f.step.clone().unwrap_or_default(),
        f.msg
    );
    f
}

/// Resume: a half marked done is checked against its registry; one that is not there goes back to pending.
fn verify_done(plan: &Plan, s: &mut State) {
    let checks: Vec<(&str, Seen)> = vec![
        ("cargo", crate_published(&plan.m.name, &plan.version)),
        (
            "maven",
            plan.m
                .android
                .as_ref()
                .map(|a| maven_published(plan.maven, &a.group, &a.artifact, &plan.version))
                .unwrap_or(Seen::Yes),
        ),
        ("tag", tag_on_remote(&plan.dir, &plan.remote, &plan.tag())),
    ];
    for (id, seen) in checks {
        if s.status(id) != "done" {
            continue;
        }
        match seen {
            Seen::Yes => {}
            Seen::No if !(id == "maven" && plan.maven == Maven::Central) => {
                eprintln!("rustcanvas: {id} is marked done but the registry does not have it: publishing it again");
                s.set(id, "pending", json!({ "note": "was marked done, not found in the registry" }));
            }
            // Maven Central needs minutes to show a new release; an upload that was accepted must not be repeated.
            Seen::No => eprintln!("rustcanvas: maven is not visible on Central yet (it can take a while); keeping it as done"),
            Seen::Unknown(e) => eprintln!("rustcanvas: could not verify {id} ({e}); keeping it as done"),
        }
    }
}

fn release_step(plan: &Plan, id: &str, steps: &mut Steps) -> Result<Value, Fail> {
    let dir = &plan.dir;
    match id {
        "bump" => {
            for (path, kind) in plan.files_to_bump() {
                let new = plan.bumped(&path, kind)?;
                std::fs::write(&path, new)
                    .map_err(|e| Fail::new(format!("{}: {e}", path.display())).step("bump"))?;
            }
            let files: Vec<String> = plan
                .files_to_bump()
                .iter()
                .map(|(p, _)| p.strip_prefix(dir).unwrap_or(p).display().to_string())
                .collect();
            let mut add = cmd("git");
            add.current_dir(dir).arg("add").args(&files);
            steps.run("git add", add)?;
            let mut commit = cmd("git");
            commit
                .current_dir(dir)
                .args([
                    "commit",
                    "--quiet",
                    "-m",
                    &format!("release {}", plan.tag()),
                ])
                .args(["--"])
                .args(&files);
            steps.run("git commit", commit)?;
            Ok(json!({ "commit": git(dir, &["rev-parse", "--short", "HEAD"])?.trim() }))
        }
        "cargo" => {
            let mut c = cmd(&plan.cargo_program());
            c.arg("publish").current_dir(dir);
            steps.run("cargo publish", c)?;
            Ok(
                json!({ "url": format!("https://crates.io/crates/{}/{}", plan.m.name, plan.version) }),
            )
        }
        "maven" => {
            let Some(a) = &plan.m.android else {
                return Ok(json!({}));
            };
            let gdir = plan.gradle_dir();
            let program = plan.gradle_program();
            if hook("RUSTCANVAS_PUBLISH_GRADLE").is_none() && !gdir.join("gradlew").is_file() {
                return Err(Fail::new(format!(
                    "{}/gradlew is missing: run `gradle wrapper --gradle-version 8.13` in {}",
                    a.module, a.module
                ))
                .step("maven"));
            }
            let mut c = cmd(&program);
            c.current_dir(&gdir).args([
                plan.gradle_task(),
                &format!("-PrustCanvasMaven={}", plan.maven.name()),
                "--console=plain",
                "-q",
            ]);
            if let Some(j) = crate::build::java_home() {
                c.env("JAVA_HOME", j);
            }
            // The build uploads to https://maven.pkg.github.com/$GITHUB_REPOSITORY: pin it to the manifest's repository
            // so the upload goes where the dry run said (Actions sets it to the repository that runs the workflow).
            if let (Maven::Github, Some(r)) = (plan.maven, plan.github_repo()) {
                c.env("GITHUB_REPOSITORY", r);
            }
            steps.run("gradle publish", c)?;
            if plan.maven == Maven::Central {
                // The staging API takes the upload; this call hands it to the Portal for release. The shell reads the
                // credentials from the environment, so rustcanvas itself never sees them.
                let url = format!("https://ossrh-staging-api.central.sonatype.com/service/local/manual/upload/defaultRepository/{}?publishing_type=automatic", a.group);
                let script = format!(
                    "printf 'header = \"Authorization: Bearer %s\"\\n' \"$(printf '%s:%s' \"$MAVEN_USERNAME\" \"$MAVEN_PASSWORD\" | base64)\" | curl -sS --fail --config - -X POST '{url}'"
                );
                let mut c = cmd("sh");
                c.arg("-c").arg(script);
                steps.run("central: hand the upload to the Portal", c)?;
            }
            let url = match plan.maven {
                Maven::Central => format!(
                    "https://central.sonatype.com/artifact/{}/{}/{}",
                    a.group, a.artifact, plan.version
                ),
                Maven::Github => format!(
                    "https://github.com/{}/packages",
                    plan.github_repo().unwrap_or_default()
                ),
                Maven::Local => format!(
                    "~/.m2/repository/{}",
                    pom_path(&a.group, &a.artifact, &plan.version)
                ),
            };
            Ok(json!({ "url": url, "target": plan.maven.name() }))
        }
        "tag" => {
            let tag = plan.tag();
            if git(
                dir,
                &["rev-parse", "-q", "--verify", &format!("refs/tags/{tag}")],
            )
            .is_err()
            {
                let mut c = cmd("git");
                c.current_dir(dir)
                    .args(["tag", "-a", &tag, "-m", &format!("release {tag}")]);
                steps.run("git tag", c)?;
            }
            let mut c = cmd("git");
            c.current_dir(dir)
                .args(["push", &plan.remote, "HEAD", &format!("refs/tags/{tag}")]);
            steps.run("git push", c)?;
            Ok(json!({ "tag": tag, "remote": plan.remote }))
        }
        _ => unreachable!(),
    }
}

fn dry_run(
    plan: &Plan,
    current: &str,
    mut results: Vec<Value>,
    missing: Vec<Missing>,
) -> Result<Done, Fail> {
    let mut listing = plan.listing();
    // read-only probes that need the tools: what `cargo publish` and Gradle would say, without uploading
    let mut c = cmd(&plan.cargo_program());
    c.args(["publish", "--dry-run", "--allow-dirty"])
        .current_dir(&plan.dir);
    let cargo_probe = capture(&mut c)
        .map(|_| "cargo publish --dry-run: ok".to_string())
        .map_err(|e| e.msg.clone());
    let mut extra_missing: Vec<Value> = vec![];
    let mut probe = |id: &str, r: Result<String, String>, fix: &str| match r {
        Ok(note) => results.push(json!({ "id": id, "status": "ok", "note": note })),
        Err(e) => {
            results.push(json!({ "id": id, "status": "missing", "note": e }));
            extra_missing.push(json!({ "step": id, "missing": e, "fix": fix, "doc": DOC }));
        }
    };
    probe("cargo", cargo_probe, "fix what cargo reports; rustcanvas itself must be on crates.io before a plugin that depends on it can be published");
    if plan.has_maven() {
        let g = plan.gradle_dir();
        let r = if hook("RUSTCANVAS_PUBLISH_GRADLE").is_some() || g.join("gradlew").is_file() {
            let mut c = cmd(&plan.gradle_program());
            c.current_dir(&g)
                .args([plan.gradle_task(), "--dry-run", "--console=plain", "-q"]);
            if let Some(j) = crate::build::java_home() {
                c.env("JAVA_HOME", j);
            }
            capture(&mut c)
                .map(|_| "gradle --dry-run: ok".to_string())
                .map_err(|e| e.msg.clone())
        } else {
            Err(format!(
                "{}/gradlew is missing",
                plan.m
                    .android
                    .as_ref()
                    .map(|a| a.module.as_str())
                    .unwrap_or("android")
            ))
        };
        probe(
            "maven",
            r,
            "run `gradle wrapper --gradle-version 8.13` in the android folder",
        );
    }
    results.push(json!({ "id": "tag", "status": "planned", "note": "tag and push happen last" }));
    results.push(json!({ "id": "bump", "status": if plan.bump.is_some() { "planned" } else { "skipped" }, "note": if plan.bump.is_some() { "files are written in a real run only" } else { "no --bump: publishing the version in the manifest" } }));
    for l in &mut listing {
        if let Some(r) = results.iter().find(|r| r["id"] == l["id"]) {
            l["status"] = r["status"].clone();
            l["note"] = r["note"].clone();
        }
    }
    let diff: Vec<Value> = if plan.bump.is_some() {
        plan.files_to_bump().iter().map(|(p, _)| json!({ "file": p.strip_prefix(&plan.dir).unwrap_or(p), "from": current, "to": plan.version })).collect()
    } else {
        vec![]
    };
    let mut all_missing: Vec<Value> = missing.iter().map(Missing::json).collect();
    all_missing.extend(extra_missing);
    let ready = all_missing.is_empty();
    let mut human = vec![format!(
        "publish dry run: {} {} -> {} (nothing is written, committed, tagged or uploaded)",
        plan.m.name, current, plan.version
    )];
    for (i, l) in listing.iter().enumerate() {
        let status = l["status"].as_str().unwrap_or("planned");
        let cmdline = l["command"]
            .as_str()
            .map(|c| format!("  $ {c}"))
            .unwrap_or_default();
        let env = l["env"]
            .as_array()
            .filter(|e| !e.is_empty())
            .map(|e| {
                format!(
                    "  env: {}",
                    e.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .unwrap_or_default();
        human.push(format!(
            "{}. [{status}] {}{cmdline}{env}",
            i + 1,
            l["what"].as_str().unwrap_or_default()
        ));
    }
    for d in &diff {
        human.push(format!(
            "   version {}: {} -> {}",
            d["file"].as_str().unwrap_or_default(),
            d["from"].as_str().unwrap_or_default(),
            d["to"].as_str().unwrap_or_default()
        ));
    }
    for m in &all_missing {
        human.push(format!(
            "missing: {} -> {} ({DOC})",
            m["missing"].as_str().unwrap_or_default(),
            m["fix"].as_str().unwrap_or_default()
        ));
    }
    human.push(if ready {
        "ready to publish".into()
    } else {
        format!("not ready: {} thing(s) missing", all_missing.len())
    });
    Ok(Done {
        human: human.join("\n"),
        json: json!({ "dry_run": true, "ready": ready, "plugin": plan.m.name, "version": plan.version, "previous": current, "maven": plan.maven.name(), "steps": listing, "version_diff": diff, "missing": all_missing }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bumps() {
        assert_eq!(bump_version("0.1.9", "patch").unwrap(), "0.1.10");
        assert_eq!(bump_version("0.1.9", "minor").unwrap(), "0.2.0");
        assert_eq!(bump_version("0.1.9", "major").unwrap(), "1.0.0");
        assert_eq!(bump_version("0.1.9", "2.0.1").unwrap(), "2.0.1");
        assert!(bump_version("0.1.9", "0.1.9").is_err() && bump_version("1.0.0", "0.9.0").is_err());
        assert!(bump_version("0.1.9", "big").is_err());
    }

    #[test]
    fn rewrites_the_version_line_of_one_section() {
        let t = "[package]\nname = \"x\"\nversion = \"0.1.0\" # keep\n\n[dependencies]\nserde_json = { version = \"1\" }\nversion = \"9\"\n";
        let n = set_toml_version(t, "package", "0.2.0").unwrap();
        assert!(
            n.contains("version = \"0.2.0\" # keep")
                && n.contains("version = \"9\"")
                && !n.contains("0.1.0"),
            "{n}"
        );
        assert!(set_toml_version("[plugin]\nname = \"x\"\n", "plugin", "1.0.0").is_none());
        let g = "group = \"a\"\nversion = \"0.1.0\"\n    version = \"x\"\n";
        assert_eq!(
            set_gradle_version(g, "0.2.0").unwrap(),
            "group = \"a\"\nversion = \"0.2.0\"\n    version = \"x\"\n"
        );
    }

    #[test]
    fn github_repo_is_owner_slash_name_or_nothing() {
        for ok in [
            "https://github.com/acme/rustcanvas-plugin-x",
            "https://github.com/acme/rustcanvas-plugin-x.git",
            "https://github.com/acme/rustcanvas-plugin-x/",
        ] {
            assert_eq!(
                github_repo(ok).as_deref(),
                Some("acme/rustcanvas-plugin-x"),
                "{ok}"
            );
        }
        for bad in [
            "https://gitlab.com/acme/x",
            "https://github.com/acme",
            "https://github.com/acme/x/tree/main",
            "https://maven.pkg.github.com/acme/x",
            "",
        ] {
            assert_eq!(github_repo(bad), None, "{bad}");
        }
    }

    #[test]
    fn crates_index_paths() {
        assert_eq!(index_path("a"), "1/a");
        assert_eq!(index_path("ab"), "2/ab");
        assert_eq!(index_path("abc"), "3/a/abc");
        assert_eq!(
            index_path("rustcanvas-plugin-battery"),
            "ru/st/rustcanvas-plugin-battery"
        );
        assert_eq!(
            pom_path("io.github.trmquang93.rustcanvas.examples", "rustcanvas-battery", "0.1.0"),
            "io/github/trmquang93/rustcanvas/examples/rustcanvas-battery/0.1.0/rustcanvas-battery-0.1.0.pom"
        );
    }
}
