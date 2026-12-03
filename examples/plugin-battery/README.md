# kiln-plugin-battery

battery plugin for [kiln](https://github.com/your-name/kiln) apps: a Rust half, a Swift package (iOS) and a Gradle module (Android), versioned together.

## Use it

In a kiln app (`kiln new` project):

```bash
kiln plugin add kiln-plugin-battery                 # from crates.io; or a path / git URL
kiln plugin check                        # everything the plugin needs is wired
```

`kiln plugin add` adds the crate, the Swift package and the Gradle module, merges the permissions listed below (after asking)
and registers the plugin. In your app:

```rust
use kiln_plugin_battery::{ping, BatteryEvent};

// in update(): ask the platform
self.waiting = Some(ping(cx, "hello"));

// in on_host(): hear back
if let Some(BatteryEvent::Pong { token, text, platform }) = BatteryEvent::parse(&ev) { /* ... */ }
```

Headless (`cargo test`, the `reflex` CLI) the plugin's `fake` answers with `platform: "fake"`, so nothing needs a device.

## Permissions

None. (Native code of a plugin runs with the app's full rights: read the Swift and Kotlin sources before adding a plugin.)

## Versions

One version for all halves (`kiln-plugin.toml`): crate `kiln-plugin-battery`, Swift package tag `v<version>`, Maven `dev.kiln.examples:kiln-battery:<version>`.
`api` (wire format) is checked at app startup: a mismatch shows an error screen that says which half to update.

## Develop and publish

```bash
cargo test                     # flow tests on the fake native half
kiln plugin check              # manifest, Cargo.toml, Swift and Kotlin sources agree
kiln plugin publish --dry-run  # every publishing step and what is missing, no changes
kiln plugin publish --bump patch
```

See the kiln guide `docs/plugins.md` ("Publish") for the one-time setup (crates.io token, Maven Central or GitHub Packages).

## License

MIT OR Apache-2.0.
