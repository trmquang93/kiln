//! `embedded/` is a vendored copy of the repository files the CLI scaffolds from (a crate cannot reference `../../`).
//! The copy must equal its sources: after editing skills/, hosts/ or examples/counter run `tools/rustcanvas-cli/vendor.sh`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Same names `vendor.sh` excludes.
const SKIP: &[&str] = &[
    ".build",
    "build",
    ".gradle",
    ".idea",
    "xcuserdata",
    ".DS_Store",
    "local.properties",
];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn collect(base: &Path, rel: &str, out: &mut BTreeMap<String, Vec<u8>>) {
    let p = base.join(rel);
    if p.is_dir() {
        let mut names: Vec<_> = std::fs::read_dir(&p)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        for n in names {
            let n = n.to_string_lossy().into_owned();
            if !SKIP.contains(&n.as_str()) {
                collect(
                    base,
                    &if rel.is_empty() {
                        n
                    } else {
                        format!("{rel}/{n}")
                    },
                    out,
                );
            }
        }
    } else {
        // vendor.sh stores Cargo.toml as Cargo.toml.embed (cargo drops directories that hold a manifest from the package)
        let name = rel.strip_suffix(".embed").unwrap_or(rel);
        out.insert(name.to_string(), std::fs::read(&p).unwrap());
    }
}

#[test]
fn embedded_matches_the_repository() {
    let (mut want, mut have) = (BTreeMap::new(), BTreeMap::new());
    for part in [
        "skills",
        "hosts",
        "examples/counter/src",
        "examples/counter/tests",
        "examples/counter/assets",
        "rustcanvas/Cargo.toml",
    ] {
        collect(&repo(), part, &mut want);
    }
    collect(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("embedded"),
        "",
        &mut have,
    );
    let missing: Vec<_> = want.keys().filter(|k| !have.contains_key(*k)).collect();
    let extra: Vec<_> = have.keys().filter(|k| !want.contains_key(*k)).collect();
    let stale: Vec<_> = want
        .iter()
        .filter(|(k, v)| have.get(*k).is_some_and(|h| h != *v))
        .map(|(k, _)| k)
        .collect();
    assert!(
        missing.is_empty() && extra.is_empty() && stale.is_empty(),
        "tools/rustcanvas-cli/embedded is out of date: run tools/rustcanvas-cli/vendor.sh and commit.\nmissing: {missing:?}\nextra: {extra:?}\nstale: {stale:?}"
    );
}

#[test]
fn vendored_scripts_keep_their_shebang() {
    // build.rs marks a file executable from its shebang: the scripts the scaffold runs must have one
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("embedded/skills/rustcanvas/scripts");
    for s in [
        "scaffold.sh",
        "add-plugin-kit.sh",
        "gen-plugins.py",
        "fetch-icons.sh",
    ] {
        assert!(
            std::fs::read(dir.join(s)).unwrap().starts_with(b"#!"),
            "{s}"
        );
    }
}
