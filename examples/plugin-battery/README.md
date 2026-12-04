# rustcanvas-plugin-battery

battery plugin for [RustCanvas](https://github.com/your-name/rustcanvas) apps: a Rust half, a Swift package (iOS) and a Gradle module (Android), versioned together.

## Use it

In a RustCanvas app (`rustcanvas new` project):

```bash
rustcanvas plugin add rustcanvas-plugin-battery                 # from crates.io; or a path / git URL
rustcanvas plugin check                        # everything the plugin needs is wired
```

`rustcanvas plugin add` adds the crate, the Swift package and the Gradle module, merges the permissions listed below (after asking)
and registers the plugin. In your app:

```rust
use rustcanvas_plugin_battery::{ping, BatteryEvent};

// in update(): ask the platform
self.waiting = Some(ping(cx, "hello"));

// in on_host(): hear back
if let Some(BatteryEvent::Pong { token, text, platform }) = BatteryEvent::parse(&ev) { /* ... */ }
```

Headless (`cargo test`, the `reflex` CLI) the plugin's `fake` answers with `platform: "fake"`, so nothing needs a device.

## Permissions

None. (Native code of a plugin runs with the app's full rights: read the Swift and Kotlin sources before adding a plugin.)

## Versions

One version for all halves (`rustcanvas-plugin.toml`): crate `rustcanvas-plugin-battery`, Swift package tag `v<version>`, Maven `io.github.trmquang93.rustcanvas.examples:rustcanvas-battery:<version>`.
`api` (wire format) is checked at app startup: a mismatch shows an error screen that says which half to update.

## Develop and publish

```bash
cargo test                     # flow tests on the fake native half
rustcanvas plugin check              # manifest, Cargo.toml, Swift and Kotlin sources agree
rustcanvas plugin publish --dry-run  # every publishing step and what is missing, no changes
rustcanvas plugin publish --bump patch
```

See the RustCanvas guide `docs/plugins.md` ("Publish") for the one-time setup (crates.io token, Maven Central or GitHub Packages).

## License

MIT OR Apache-2.0.
