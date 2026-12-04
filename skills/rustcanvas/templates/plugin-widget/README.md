# __NAME__

__NS__ widget plugin for [RustCanvas](https://github.com/trmquang93/rustcanvas) apps: a native view of kind `__KIND__` placed by Rust, with a Rust half, a Swift package (iOS) and a Gradle module (Android), versioned together.

## Use it

In a RustCanvas app (`rustcanvas new` project):

```bash
rustcanvas plugin add __NAME__                 # from crates.io; or a path / git URL
rustcanvas plugin check                        # everything the plugin needs is wired
```

`rustcanvas plugin add` adds the crate, the Swift package and the Gradle module, merges the permissions listed below (after asking)
and registers the plugin. In your app:

```rust
use __CRATE_IDENT__::{__WIDGET__, __WIDGET__Event};

// in view(): place the view; Rust draws the placeholder and the host puts the real view at the rect
ui.widget(&__WIDGET__::new("v").text("Tap me"), layout["view"]);

// in on_host(): hear what the view did
if let Some(__WIDGET__Event::Tapped { count, .. }) = __WIDGET__::event(&ev) { /* ... */ }
```

Headless (`cargo test`, the `reflex` CLI) the plugin's `fake` plays the native half: `plugin __NS__ tapped {"id":"v"}` taps the view.

## Permissions

None. (Native code of a plugin runs with the app's full rights: read the Swift and Kotlin sources before adding a plugin.)

## Versions

One version for all halves (`rustcanvas-plugin.toml`): crate `__NAME__`, Swift package tag `v<version>`, Maven `__GROUP__:__ARTIFACT__:<version>`.
`api` (wire format) is checked at app startup: a mismatch shows an error screen that says which half to update.

## Develop and publish

```bash
cargo test                     # flow tests on the fake native half
rustcanvas plugin check              # manifest, Cargo.toml, Swift and Kotlin sources agree (and name the widget kind)
rustcanvas plugin publish --dry-run  # every publishing step and what is missing, no changes
rustcanvas plugin publish --bump patch
```

See the RustCanvas guide `docs/plugins.md` ("Publish", "Plugins with a native widget") for details.

## License

MIT OR Apache-2.0.
