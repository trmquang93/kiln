# __NAME__

__NS__ plugin for [RustCanvas](https://github.com/trmquang93/rustcanvas) apps: a Rust half, a Swift package (iOS) and a Gradle module (Android), versioned together.

## Use it

In a RustCanvas app (`rustcanvas new` project):

```bash
rustcanvas plugin add __NAME__                 # from crates.io; or a path / git URL
rustcanvas plugin check                        # everything the plugin needs is wired
```

`rustcanvas plugin add` adds the crate, the Swift package and the Gradle module, merges the permissions listed below (after asking)
and registers the plugin. In your app:

```rust
use __CRATE_IDENT__::{ping, __TYPE__Event};

// in update(): ask the platform
self.waiting = Some(ping(cx, "hello"));

// in on_host(): hear back
if let Some(__TYPE__Event::Pong { token, text, platform }) = __TYPE__Event::parse(&ev) { /* ... */ }
```

Headless (`cargo test`, the `reflex` CLI) the plugin's `fake` answers with `platform: "fake"`, so nothing needs a device.

## Permissions

None. (Native code of a plugin runs with the app's full rights: read the Swift and Kotlin sources before adding a plugin.)

## Versions

One version for all halves (`rustcanvas-plugin.toml`): crate `__NAME__`, Swift package tag `v<version>`, Maven `__GROUP__:__ARTIFACT__:<version>`.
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

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in this work, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
