//! The scaffold tree baked into the binary (`embedded/`, copied from the repository by `vendor.sh`): skills, host views, the
//! counter starter and the framework manifest. It is extracted once per build into the user's cache directory, so a CLI
//! installed from crates.io works without a repository checkout. A checkout (`--rustcanvas`, `$RUSTCANVAS`, the repository the
//! binary was built from) always wins over it.

use crate::fail::Fail;
use std::path::{Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

/// Cache directory holding the extractions: `$RUSTCANVAS_CACHE`, else the platform's user cache dir, else the temp dir.
pub fn cache_base() -> PathBuf {
    let var = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    if let Some(p) = var("RUSTCANVAS_CACHE") {
        return p;
    }
    let home = var("HOME");
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Caches"))
    } else {
        var("XDG_CACHE_HOME").or_else(|| home.map(|h| h.join(".cache")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("rustcanvas")
}

/// Version- and content-keyed directory of this build's extraction.
fn dir_in(base: &Path) -> PathBuf {
    base.join(format!(
        "scaffold-{}-{:016x}",
        env!("CARGO_PKG_VERSION"),
        HASH
    ))
}

/// Extracts the tree (once) and returns its root. Written to a sibling directory and renamed into place, so a concurrent
/// run or a crash never leaves a half-written tree under the final name.
pub fn extract() -> Result<PathBuf, Fail> {
    extract_into(&cache_base())
}

pub fn extract_into(base: &Path) -> Result<PathBuf, Fail> {
    let dir = dir_in(base);
    if complete(&dir) {
        return Ok(dir);
    }
    let fail = |e: std::io::Error| {
        Fail::new(format!("extracting the embedded scaffold to {}: {e} (set RUSTCANVAS_CACHE to a writable directory, or pass --rustcanvas <checkout>)", dir.display()))
    };
    std::fs::create_dir_all(base).map_err(fail)?;
    let tmp = base.join(format!(".tmp-{}-{}", std::process::id(), HASH));
    let _ = std::fs::remove_dir_all(&tmp);
    for (rel, bytes, exec) in FILES {
        let p = tmp.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).map_err(fail)?;
        std::fs::write(&p, bytes).map_err(fail)?;
        #[cfg(unix)]
        if *exec {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).map_err(fail)?;
        }
    }
    let _ = std::fs::remove_dir_all(&dir); // an incomplete or damaged earlier extraction
    if let Err(e) = std::fs::rename(&tmp, &dir) {
        let _ = std::fs::remove_dir_all(&tmp);
        // lost a race against another run that finished first: its tree is as good as ours
        if !complete(&dir) {
            return Err(fail(e));
        }
    }
    Ok(dir)
}

/// Every embedded file is there with its size (a cheap check that catches a deleted or truncated file in the cache).
fn complete(dir: &Path) -> bool {
    FILES.iter().all(|(rel, bytes, _)| {
        std::fs::metadata(dir.join(rel)).is_ok_and(|m| m.len() == bytes.len() as u64)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extraction_is_complete_executable_and_reused() {
        let base =
            std::env::temp_dir().join(format!("rustcanvas-embed-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = extract_into(&base).unwrap();
        for need in [
            "skills/rustcanvas/scripts/scaffold.sh",
            "rustcanvas/Cargo.toml",
            "examples/counter/src/lib.rs",
            "hosts/ios/ContentView.swift",
        ] {
            assert!(dir.join(need).is_file(), "missing {need}");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for s in ["scaffold.sh", "add-plugin-kit.sh", "gen-plugins.py"] {
                let m = std::fs::metadata(dir.join("skills/rustcanvas/scripts").join(s)).unwrap();
                assert_eq!(
                    m.permissions().mode() & 0o111,
                    0o111,
                    "{s} must stay executable"
                );
            }
        }
        let marker = dir.join("reused");
        std::fs::write(&marker, "x").unwrap();
        assert_eq!(extract_into(&base).unwrap(), dir);
        assert!(
            marker.exists(),
            "a complete extraction is reused, not rewritten"
        );
        std::fs::remove_file(dir.join("rustcanvas/Cargo.toml")).unwrap();
        extract_into(&base).unwrap();
        assert!(
            dir.join("rustcanvas/Cargo.toml").is_file(),
            "a damaged extraction is rebuilt"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
