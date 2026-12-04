# rustcanvas-webview

A web view as a native widget for [rustcanvas](https://github.com/trmquang93/rustcanvas) apps: a `WKWebView` on iOS and an `android.webkit.WebView` on Android, placed where the app's layout puts the slot.

```rust
ui.widget(&rustcanvas_webview::Web::new("page").html("<h1>hi</h1>"), rect);
```

- Content is inline HTML or a URL on an allow-listed origin; any other navigation is blocked and reported (`WebEvent::Blocked`).
- The page talks to the app only through `window.rustcanvas.postMessage(<json>)`; the app hears `WebEvent::Message` and decides what it means. There is no bridge to files, storage or app data.
- A headless fake plays the native half, so flow tests run without a simulator.

Add it to an app with `rustcanvas plugin add rustcanvas-webview` (it wires the Rust, Swift and Kotlin halves from `rustcanvas-plugin.toml`). Plugin authoring and the wire format: `docs/plugins.md` in the repository.

Licensed under MIT or Apache-2.0, at your option.
