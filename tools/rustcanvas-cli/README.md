# rustcanvas-cli

The `rustcanvas` command: scaffold, build and run [RustCanvas](https://github.com/trmquang93/rustcanvas) apps for iOS and Android.
Scriptable by design: nothing prompts, `--json` prints exactly one JSON object on stdout, exit code 0 ok / 1 failed / 2 bad usage.

```bash
cargo install rustcanvas-cli          # installs the `rustcanvas` binary
rustcanvas --help
```

**Needs a checkout of the repository.** `rustcanvas new`, `plugin new`, `plugin add`, and `build` / `plugin check` in an app that
has a `rustcanvas-plugins.toml` (every scaffolded app does) read the starter app, host views, plugin kit and generator scripts from
the repository, which is not part of this crate. Clone it once and point the CLI at it:

```bash
git clone https://github.com/trmquang93/rustcanvas
export RUSTCANVAS=$PWD/rustcanvas                  # or pass --rustcanvas ./rustcanvas to `new` / `plugin new`
rustcanvas new myapp
```

The framework crate is [`rustcanvas`](https://crates.io/crates/rustcanvas). Full documentation: the repository README and `docs/`.

Licensed under MIT OR Apache-2.0.
