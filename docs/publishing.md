# Publishing the crates to crates.io

Two crates are published from this repository. A published version can **never be deleted or overwritten**, only yanked.

| Crate | Directory | What users get |
| --- | --- | --- |
| `rustcanvas` | `rustcanvas/` | the framework (`App`, `Ui`, runtime, agent API, `host!`, plugin API) |
| `rustcanvas-cli` | `tools/rustcanvas-cli/` | `cargo install rustcanvas-cli` installs the `rustcanvas` binary |

There is **no** `rustcanvas-plugin-kit` crate. That name is the Android Gradle module (`hosts/android/rustcanvas-plugin-kit`, Maven artifact) and the Swift package is `RustCanvasPluginKit`; both are mirrored to git repositories by `scripts/mirror-kits.sh` (see [plugins.md](plugins.md#publishing-the-kits)). The Rust side of the plugin API is inside `rustcanvas`. Do not reserve that crate name.

## Order

Neither crate depends on a workspace crate by path (`rustcanvas` has only registry dependencies; `rustcanvas-cli` needs `serde_json` and `toml`, not `rustcanvas`), so either can go first and no wait is needed between them. Publish `rustcanvas` first anyway (the CLI's README links to it). Nothing else is published in 0.1.0: the examples and `bench` are apps, `tools/uniffi-bindgen` is a local runner, and `plugins/rustcanvas-webview` (which depends on `rustcanvas` with `version` + `path`) can be published after `rustcanvas` is on the registry, once its `repository` URL is real.

## Commands

Run from a clean checkout of the release commit. `cargo login` is yours to do; never paste a token anywhere else.

```bash
cargo test --workspace
cargo publish --dry-run -p rustcanvas        # re-run the dry-runs on the release commit
cargo publish --dry-run -p rustcanvas-cli
cargo login                                  # paste a token from crates.io/settings/tokens when asked
cargo publish -p rustcanvas
cargo publish -p rustcanvas-cli
cargo install rustcanvas-cli --version 0.1.0 # smoke test from the registry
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

## Known limit of 0.1.0

`rustcanvas new`, `plugin new`, `plugin add`, and `build` in a scaffolded app copy the starter app, host views, plugin kit and generator scripts from a **repository checkout**; they are not in the crate. A registry-installed CLI says so and how to fix it (`git clone`, then `RUSTCANVAS=<path>` or `--rustcanvas <path>`). Scaffolded apps depend on `rustcanvas` by path into that checkout, not on the registry crate. Embedding the scaffold (skills, hosts, `examples/counter`, about 0.5 MB) and depending on the registry crate is the follow-up.

## What cannot be undone

- A version, once uploaded, stays. `cargo yank --version 0.1.0 <crate>` only stops new projects from resolving it; existing lockfiles keep working.
- A mistake in metadata (description, README, keywords) is fixed by publishing the next version; the page of the old version does not change.
- The crate name is yours as soon as the first version is uploaded.
