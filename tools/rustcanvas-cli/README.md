# rustcanvas-cli

The `rustcanvas` command: scaffold, build and run [RustCanvas](https://github.com/trmquang93/rustcanvas) apps for iOS and Android.
Scriptable by design: nothing prompts, `--json` prints exactly one JSON object on stdout, exit code 0 ok / 1 failed / 2 bad usage.

```bash
cargo install rustcanvas-cli          # installs the `rustcanvas` binary
rustcanvas --help
```

**No checkout needed.** The starter app, host views, plugin kit and generator scripts are embedded in the binary (about 0.9 MB).
`rustcanvas new`, `plugin new`, `plugin add`, `build` and `plugin check` extract them once into the cache directory
(`~/Library/Caches/rustcanvas/` on macOS, `$XDG_CACHE_HOME` or `~/.cache/rustcanvas/` elsewhere; override with
`RUSTCANVAS_CACHE=<dir>`) in a folder keyed by CLI version and content, and your project never gets a copy of it.
Apps and plugins scaffolded this way depend on the published `rustcanvas` crate at the version the CLI was released with. Needs `bash`, `python3` 3.11 or newer
(for `tomllib`) and `rsync` on the PATH.

To work against a checkout of the repository instead (framework or skill development), point the CLI at it; the checkout wins
over the embedded copy and the scaffolded app then depends on it by path:

```bash
git clone https://github.com/trmquang93/rustcanvas
export RUSTCANVAS=$PWD/rustcanvas                  # or pass --rustcanvas ./rustcanvas to `new` / `plugin new`
rustcanvas new myapp
```

A binary built inside the repository (`cargo run -p rustcanvas-cli`) uses that checkout automatically.

## Changes

- **0.1.2** fixes the Android Kotlin package of `RustCanvasPlugins.kt` (the `applicationId`, not the iOS bundle id's case) and scaffolds apps that depend on `rustcanvas` 0.1.2.
- 0.1.1 works without a repository checkout: the scaffold is embedded and scaffolded apps depend on the registry `rustcanvas`.
- 0.1.0 needed a checkout (`RUSTCANVAS=<path>`).

The framework crate is [`rustcanvas`](https://crates.io/crates/rustcanvas). Full documentation: the repository README and `docs/`.

Licensed under MIT OR Apache-2.0.
