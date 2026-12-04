//! `skills/rustcanvas/scripts/add-plugin-kit.sh` injects `fn plugins()` into an app's lib.rs only when the app does not
//! define one. Three inputs: no `plugins()`, `plugins()` with the `// rustcanvas:plugins` marker, `plugins()` without it.
//! A project folder with just `<crate>/src/lib.rs` is enough: the script skips a platform whose folder is missing.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn rustcanvas_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

const MARKER_LINE: &str = "// rustcanvas:plugins";

/// Runs the script on a project whose lib.rs is `lib`; returns the script's output and the lib.rs afterwards.
fn run_script(name: &str, lib: &str) -> (Output, String) {
    let dir =
        std::env::temp_dir().join(format!("rustcanvas-add-kit-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("app/src")).unwrap();
    std::fs::write(dir.join("app/src/lib.rs"), lib).unwrap();
    let out = Command::new("bash")
        .arg(rustcanvas_root().join("skills/rustcanvas/scripts/add-plugin-kit.sh"))
        .arg(rustcanvas_root())
        .arg(&dir)
        .args(["App", "com.example.app", "app"])
        .output()
        .unwrap();
    let after = std::fs::read_to_string(dir.join("app/src/lib.rs")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    (out, after)
}

fn text(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn no_plugins_fn_gets_one_with_the_marker() {
    let lib = "impl App for X {\n    fn action_id(&self) {}\n}\n";
    let (o, after) = run_script("none", lib);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(after.matches("fn plugins(").count(), 1, "{after}");
    assert_eq!(after.matches(MARKER_LINE).count(), 1, "{after}");
}

#[test]
fn plugins_fn_with_the_marker_is_left_alone() {
    let lib = "impl App for X {\n    fn plugins() -> rustcanvas::Plugins {\n        rustcanvas::Plugins::builtin()\n            // rustcanvas:plugins\n    }\n    fn action_id(&self) {}\n}\n";
    let (o, after) = run_script("marker", lib);
    assert!(o.status.success(), "{}", text(&o));
    assert_eq!(after, lib, "lib.rs must not change");
}

#[test]
fn plugins_fn_without_the_marker_is_not_duplicated_and_the_dev_is_told_what_to_add() {
    let lib = "impl App for X {\n    fn plugins() -> rustcanvas::Plugins { rustcanvas::Plugins::builtin() }\n    fn action_id(&self) {}\n}\n";
    let (o, after) = run_script("nomarker", lib);
    assert!(
        o.status.success(),
        "the rest of the setup still runs: {}",
        text(&o)
    );
    assert_eq!(
        after, lib,
        "lib.rs must not change (a second fn plugins() does not compile)"
    );
    let msg = text(&o);
    assert!(
        msg.contains("fn plugins(") && msg.contains(MARKER_LINE) && msg.contains("lib.rs"),
        "the message names the problem and the marker line to add: {msg}"
    );
}
