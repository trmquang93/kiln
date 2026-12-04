//! Bakes `embedded/` (see `vendor.sh`) into the binary: writes `$OUT_DIR/embedded.rs` with one `include_bytes!` per file and a
//! content hash that keys the cache directory, so two builds with different files never share an extraction.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| {
            panic!(
                "{}: {e} (run tools/rustcanvas-cli/vendor.sh)",
                dir.display()
            )
        })
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

fn main() {
    let root = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("embedded");
    println!("cargo:rerun-if-changed=embedded");
    println!("cargo:rerun-if-changed=build.rs");
    let mut files = vec![];
    walk(&root, &mut files);
    assert!(
        !files.is_empty(),
        "embedded/ is empty: run tools/rustcanvas-cli/vendor.sh"
    );
    let mut src = String::from("pub const FILES: &[(&str, &[u8], bool)] = &[\n");
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a over path and bytes
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for f in &files {
        // vendor.sh stores Cargo.toml as Cargo.toml.embed (cargo drops directories that hold a manifest from the package)
        let rel = f
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let rel = rel.strip_suffix(".embed").map(String::from).unwrap_or(rel);
        let bytes = std::fs::read(f).unwrap();
        // a script keeps its executable bit through the crate package only if the tar carries it: decide from the shebang instead
        let exec = bytes.starts_with(b"#!");
        feed(rel.as_bytes());
        feed(&bytes);
        writeln!(
            src,
            "    ({rel:?}, include_bytes!({:?}), {exec}),",
            f.to_string_lossy()
        )
        .unwrap();
    }
    src.push_str("];\n");
    writeln!(src, "pub const HASH: u64 = {hash};").unwrap();
    std::fs::write(
        Path::new(&std::env::var("OUT_DIR").unwrap()).join("embedded.rs"),
        src,
    )
    .unwrap();
}
