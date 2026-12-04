# Publishing the crates to crates.io

Two crates are published from this repository. A published version can **never be deleted or overwritten**, only yanked.

| Crate | Directory | What users get |
| --- | --- | --- |
| `rustcanvas` | `rustcanvas/` | the framework (`App`, `Ui`, runtime, agent API, `host!`, plugin API) |
| `rustcanvas-cli` | `tools/rustcanvas-cli/` | `cargo install rustcanvas-cli` installs the `rustcanvas` binary |

There is **no** `rustcanvas-plugin-kit` crate. That name is the Android Gradle module (`hosts/android/rustcanvas-plugin-kit`, Maven artifact) and the Swift package is `RustCanvasPluginKit`; both are mirrored to git repositories by `scripts/mirror-kits.sh` (see [plugins.md](plugins.md#publishing-the-kits)). The Rust side of the plugin API is inside `rustcanvas`. Do not reserve that crate name.

## Order

Neither crate depends on a workspace crate by path (`rustcanvas` has only registry dependencies; `rustcanvas-cli` needs `serde_json` and `toml`, not `rustcanvas`), so either can go first and no wait is needed between them. Publish `rustcanvas` first anyway (the CLI's README links to it). Publish `rustcanvas-cli` 0.1.1 (not 0.1.0, already on the registry); `rustcanvas` stays at 0.1.0 unless it changed. Nothing else is published: the examples and `bench` are apps, `tools/uniffi-bindgen` is a local runner, and the web view widget `rustcanvas-webview` is a community plugin in its own repository (trmquang93/rustcanvas-webview), published from there after `rustcanvas` is on the registry (`rustcanvas plugin publish`, section 4 of `docs/plugins.md`).

## Commands

Run from a clean checkout of the release commit. `cargo login` is yours to do; never paste a token anywhere else.

```bash
cargo test --workspace
cargo publish --dry-run -p rustcanvas        # re-run the dry-runs on the release commit
cargo publish --dry-run -p rustcanvas-cli
cargo login                                  # paste a token from crates.io/settings/tokens when asked
cargo publish -p rustcanvas
cargo publish -p rustcanvas-cli
cargo install rustcanvas-cli --version 0.1.1 # smoke test from the registry (0.1.0 only works from a checkout: skip it)
```

If a publish prints `no matching package` or a dependency error, wait about a minute for the crates.io index and run it again. After a path dependency to a published crate exists (a future crate that depends on `rustcanvas`), publish in dependency order and wait for `cargo search <crate>` to show the new version before the next one.

## Version policy

- `0.1.0` is the first release. Below 1.0 a breaking change is a minor bump (`0.2.0`), a fix is a patch (`0.1.1`).
- `rustcanvas` and `rustcanvas-cli` are versioned independently. The plugin wire version is `PLUGIN_API` in `rustcanvas/src/plugin.rs`, not the crate version.
- Bump `version` in the crate's `Cargo.toml` (and `Cargo.lock` follows), commit, tag `v<version>`; only then publish.
- `rust-version` (MSRV) is **not set**: the dependencies need Rust 1.85 or newer (taffy, skrifa), but the code was only built with the current stable, so no lower claim has been tested. Set it once a build on that toolchain is proven.

## Releasing 0.1.x

`rustcanvas` 0.1.1 (the swipe-back release, see [CHANGELOG.md](../CHANGELOG.md)) goes **first**. `rustcanvas-cli` 0.1.1 embeds the scaffold and its scaffolded apps depend on `rustcanvas = "0.1.1"` from the registry, so the CLI is published only after `cargo search rustcanvas` shows 0.1.1 (the crates.io index can lag by about a minute). The framework version never depends on the CLI, so a CLI-only fix does not need a framework release.

On the release commit (clean tree, `Cargo.lock` committed):

```bash
cargo test --workspace
cargo publish --dry-run -p rustcanvas
cargo login                                   # only if you are not logged in; paste the token when asked
cargo publish -p rustcanvas
git tag v0.1.1 && git push origin v0.1.1      # the CHANGELOG compare link points at this tag
cargo search rustcanvas                       # repeat until it prints rustcanvas = "0.1.1"
cargo publish --dry-run -p rustcanvas-cli     # now resolves rustcanvas 0.1.1 from the registry
cargo publish -p rustcanvas-cli
cargo install rustcanvas-cli --version 0.1.1  # smoke test from the registry
```

The `rustcanvas-cli` bump to 0.1.1 is its own commit. Tag the CLI release `rustcanvas-cli-v0.1.1` (the `v<version>` tag is the framework's).

## The embedded scaffold (rustcanvas-cli 0.1.1)

`rustcanvas new`, `plugin new`, `plugin add` and `build` need `skills/`, `hosts/` and `examples/counter`, which live outside the crate (a published crate cannot reference `../../`). 0.1.0 therefore only worked from a repository checkout; 0.1.1 embeds them.

- **Design:** `tools/rustcanvas-cli/embedded/` is a committed copy of those files (about 0.9 MB, 62 files; the `.crate` is about 0.45 MB against the 10 MB limit). `build.rs` turns it into `include_bytes!` entries, the CLI extracts it on first use to `<user cache dir>/rustcanvas/scaffold-<cli version>-<content hash>/` (atomic rename, scripts keep their executable bit) and runs the same `scaffold.sh` / `add-plugin-kit.sh` / `gen-plugins.py` from there. Chosen over a `build.rs` that reads `../../` because that cannot work from the extracted `.crate` (and so not for `cargo install`), and over `include_dir` because the build script needs no dependency. The vendored copy is kept in git because `cargo package` only ships files inside the crate folder.
- **Checkout wins:** `--rustcanvas`, `$RUSTCANVAS`, the repository the binary was built from, and an ancestor of the binary are tried first; only when none is a checkout does the embedded copy get used. In that case the app (`rustcanvas new`) and plugin (`plugin new`) depend on the registry crate `rustcanvas = "<version>"` (the full version in the embedded `rustcanvas/Cargo.toml`: the embedded hosts and counter only match that release or newer, so it is the minimum); with a checkout they keep a path dependency.
- **Cache:** `~/Library/Caches/rustcanvas` (macOS), `$XDG_CACHE_HOME` or `~/.cache/rustcanvas` (elsewhere), `RUSTCANVAS_CACHE=<dir>` overrides. Old version folders are never deleted automatically.
- **After changing `skills/`, `hosts/` or `examples/counter`, run `tools/rustcanvas-cli/vendor.sh` and commit `embedded/`.** The test `embedded_matches_the_repository` (`tools/rustcanvas-cli/tests/embedded.rs`) fails with the list of stale files otherwise. `Cargo.toml` files are stored as `Cargo.toml.embed` because cargo drops any directory that holds a manifest from the package; `build.rs` restores the name.
- **Registry coupling:** the embedded counter app and hosts compile against the `rustcanvas` on crates.io at the version in the embedded manifest (swipe-back P6 needs a `rustcanvas` newer than 0.1.0). **Publish `rustcanvas` with that version before the CLI.** When `examples/counter`, `hosts/` or the skill start to need an API newer than the published `rustcanvas`, publish `rustcanvas` first and bump the CLI after it.
- **Check before publishing the CLI:** `cargo package -p rustcanvas-cli --list | grep -c '^embedded/'` prints 62 (all files, including the three `Cargo.toml.embed`), then install from the extracted `.crate` into an empty `--root` with `RUSTCANVAS` unset and run `rustcanvas new`, `plugin new` and `plugin check` from a directory outside the repository.

## What cannot be undone

- A version, once uploaded, stays. `cargo yank --version 0.1.0 <crate>` only stops new projects from resolving it; existing lockfiles keep working.
- A mistake in metadata (description, README, keywords) is fixed by publishing the next version; the page of the old version does not change.
- The crate name is yours as soon as the first version is uploaded.
