# Writing and sharing a kiln plugin

A plugin gives a kiln app one platform feature (battery, a sensor, a payment SDK) through the same call / event envelope as the
built-in ones (see README "Plugins"). It is **one Rust crate, an optional Swift package and an optional Gradle module, all at
one version**. Everything below is done with the `kiln plugin` commands; nothing needs hand-edited project files.

| You want to | Run |
| --- | --- |
| start a plugin | `kiln plugin new battery` |
| use someone's plugin in your app | `kiln plugin add <path \| crate \| git-url>` |
| see what an app uses | `kiln plugin list` |
| find what is not wired | `kiln plugin check` (exit 1 and a fix for each problem) |
| release your plugin | `kiln plugin publish --dry-run`, then `kiln plugin publish --bump patch` |

Every command prints one JSON object on stdout (`ok`, `command`, ...) and the human lines on stderr, like `kiln build`.
A worked example is `examples/plugin-battery`.

## 1. Write a plugin

```bash
kiln plugin new battery --owner <github-user> --group com.acme   # creates ./kiln-plugin-battery
cd kiln-plugin-battery
cargo test                                    # flow tests on the fake native half: no device needed
kiln plugin check                             # manifest, Cargo.toml, Swift and Kotlin sources agree
```

`--owner` is required: it becomes the `repository` in `kiln-plugin.toml` and `Cargo.toml`, which is where SwiftPM fetches the
Swift package from. There is no default, because a guessed URL looks real and 404s.

What you get:

| File | What it is |
| --- | --- |
| `kiln-plugin.toml` | the one manifest: namespace `ns`, wire `api`, `version`, constructor, iOS class and Info.plist keys, Android group / artifact / class / permissions |
| `src/lib.rs` | the Rust half: a typed API for apps (`ping(cx, ..)`, `BatteryEvent::parse(&ev)`), the `Plugin` impl and its `fake` |
| `tests/flows.rs` | flow tests with a test-only app (same style as `kiln/tests/plugin_flows.rs`) |
| `Package.swift`, `ios/Sources/<Pkg>/<Class>.swift` | the Swift half (delete with `--no-ios`) |
| `android/` | the Gradle module and Kotlin half, with a publishing setup (delete with `--no-android`) |
| `.github/workflows/` | CI (tests, check) and a manual release workflow that runs `kiln plugin publish` |

**The three rules**

1. The namespace is equal in all halves and never one of the built-ins (`haptics`, `clipboard`, `a11y`, `open_url`, `share`, `lifecycle`).
2. The wire format is JSON per op. Name ops and fields once, in `src/lib.rs` (constants plus typed helpers), and keep the Swift and Kotlin strings equal to them: `kiln plugin check` compares `ns` and `api` in all three languages.
3. Hide private values with `Plugin::redact`; apps' logs and `describe()` show the redacted form.

**The fake is the product for tests.** `Plugin::fake` is the native half in process: it answers calls the way the device would
and `Plugin::agent` lets a test or the reflex CLI play the platform (`plugin battery set {"percent":15,"charging":false}`).
Make it label itself (`source: "fake"`), so a screenshot of a fake value is never mistaken for a real one. A plugin that
works on a device only is a plugin whose apps cannot be tested.

**Mark a plugin optional** (`Plugin::requires` -> `required: false`) when the app works without it (a battery readout does):
without a native half its calls are dropped and logged instead of replacing the app with the setup-problem screen.

### Test it

- `cargo test` in the plugin: your own flows on the fake (`tests/flows.rs`; the battery example has six).
- In an app: `kiln plugin add ../kiln-plugin-battery`, then `cargo test` / `reflex` run the fake, `kiln build ios|android` runs the real native half.
- Native events (the platform speaks first, like `changed`) are tested with `rt.deliver(..)` in Rust and, on a device, by changing the real state: on the Android emulator `adb shell dumpsys battery set level 15` (`dumpsys battery reset` afterwards); the iOS simulator has no battery, so the real iOS half reports "unknown".

## 2. Add a plugin to an app

```bash
cd my-app
kiln plugin add ../kiln-plugin-battery                     # a folder
kiln plugin add kiln-plugin-battery                        # crates.io (name or name@version)
kiln plugin add https://github.com/acme/kiln-plugin-battery.git --rev v0.2.0   # git: cloned into plugins/
kiln plugin check
```

`add` makes every edit and prints each one:

| Where | Edit |
| --- | --- |
| `<crate>/Cargo.toml` | the dependency (`cargo add`) |
| `<crate>/src/lib.rs` | `.with(<constructor>)` above the `// kiln:plugins` marker in `fn plugins()` (added to older projects if missing) |
| `ios/project.yml` | the Swift package (path, or URL plus exact version for a crates.io plugin) and the dependency of the app target |
| `android/settings.gradle.kts`, `app/build.gradle.kts`, `build.gradle.kts` | `include(..)` + `projectDir`, `implementation(..)`, and the kit substitution (below) |
| `kiln-plugins.toml` | the registry entry |
| `ios/<App>/KilnPlugins.swift`, `android/.../KilnPlugins.kt` | regenerated (`kiln build` regenerates them too; never hand-edit) |

Running it again changes nothing.

**Permissions.** If the manifest lists Info.plist keys or Android permissions, `add` prints them and asks before touching
`Info.plist` / `AndroidManifest.xml`. Without a terminal it merges nothing and reports `permissions.status: "pending"`
(`plugin check` then fails until they exist). `--yes` merges, `--no-permissions` skips on purpose.

**One copy of the kit.** The plugin's `Package.swift` and Gradle module depend on the kit (`KilnPluginKit`,
`dev.kiln:kiln-plugin-kit`) by URL / coordinates so they build on their own. In an app, the local copy of the kit in the
project replaces them (SwiftPM identity override; a Gradle dependency substitution that `add` writes), so there is exactly
one kit and no version to keep in step.

**The kit is not published yet.** `KilnPluginKit` (`https://github.com/trmquang93/kiln.git`, the monorepo) and
`dev.kiln:kiln-plugin-kit` have no release, so a plugin built *outside* an app cannot resolve its Swift or Kotlin half yet.
Inside an app this never matters: the app's own `ios/KilnPluginKit` and `android/kiln-plugin-kit` replace the coordinates.
`kiln plugin new` and `kiln plugin publish` say so, and `publish` reports it as a missing prerequisite naming the maintainer
action in One-time setup.

### Security

**A plugin's Swift and Kotlin code runs inside your app with the app's full rights** (files, network, every permission the app
has). Rust is no sandbox for it either. Read the native sources before you add a plugin, prefer one pinned to a version
or git revision, and read the permission list `add` prints before you answer yes. kiln does not review plugins.

## 3. Versions

- One `version` in `kiln-plugin.toml` is the crate version, the Swift package tag `v<version>` and the Maven version.
  `publish` changes all three files together and `check` fails if they differ.
- `api` is the **wire** version of this plugin (ops and JSON). Bump it when an op or field changes incompatibly, in Rust,
  Swift and Kotlin together. At startup an app compares the Rust `api` with the native half's and shows a plugin error screen
  that names the half to update. `requires_kiln_api` is the lowest kiln `PLUGIN_API` the plugin works with.
- Semver for the crate: a new `api` is a major (or, below 1.0, a minor) bump.

<a id="publish"></a>
## 4. Publish

```bash
kiln plugin publish --dry-run                 # changes nothing: every step, every missing prerequisite
kiln plugin publish --bump patch              # patch | minor | major | X.Y.Z (default: publish the current version)
kiln plugin publish --bump minor --maven github
kiln plugin publish --resume                  # finish an interrupted release at the same version
```

Steps, in order: **check** (`plugin check`), **tests** (`cargo test`), **git** (clean tree, a remote), **names** (the version is
not out and the tag is free), **credentials** (variables present), **bump** (three files and a `release vX` commit),
**cargo** (`cargo publish`), **maven** (`./gradlew publish`), **tag** (`vX`, pushed). The Swift half needs no upload: SwiftPM
fetches the git tag.

### One-time setup (the manual part)

| Need | Why it stays manual |
| --- | --- |
| a crates.io account and API token | `CARGO_REGISTRY_TOKEN` (or `cargo login`); create at crates.io/settings/tokens |
| a git remote you can push to, and a real `repository` URL in `kiln-plugin.toml` | the Swift package is fetched from it |
| a Maven target: **Central** (`--maven central`), **GitHub Packages** (`--maven github`) or a local folder (`--maven local`, for trying it) | |
| for Central: a verified namespace (`io.github.<user>` or a domain you own), a Portal user token, a GPG key | proving you own a namespace and creating keys is done by you, on their sites |
| the kit published: tag `v0.1.0` at `https://github.com/trmquang93/kiln.git` with the kit's `Package.swift` resolvable, and `dev.kiln:kiln-plugin-kit:0.1.0` on Maven Central | `kiln plugin publish` refuses until it exists; the plugin's own Swift and Kotlin halves resolve the kit by these coordinates |
| the name `kiln` on crates.io | it belongs to an **unrelated 2019 crate** (a relational database), so `cargo publish` of the kiln framework — and therefore of any plugin that depends on it — fails under that name. A naming decision, not a yank to wait out |

Credentials are read **only from environment variables**, checked for presence, and never printed or written to a file
(logs show the variable names):

| Target | Variables |
| --- | --- |
| crates.io | `CARGO_REGISTRY_TOKEN` |
| Maven Central | `MAVEN_USERNAME`, `MAVEN_PASSWORD` (Portal token), `ORG_GRADLE_PROJECT_signingInMemoryKey`, `ORG_GRADLE_PROJECT_signingInMemoryKeyPassword` |
| GitHub Packages | `GITHUB_TOKEN` (`write:packages`); also set `[android] repository` in the manifest so consumers get the repo line |

The generated `release.yml` (run by hand from the Actions tab, with the bump and Maven target as inputs) passes them from repository secrets.

### When it fails

**There is no rollback**: crates.io and Maven versions cannot be deleted. A failure stops and reports exactly where things stand
(also in `.kiln-publish.json`, git-ignored):

```json
{ "ok": false, "partial": true, "version": "0.2.0", "out": ["cargo"], "not_out": ["maven", "tag"],
  "resume": "kiln plugin publish --resume", "yank": "cargo yank --version 0.2.0 kiln-plugin-battery" }
```

- `kiln plugin publish --resume` continues at the same version. Before trusting a step recorded as done it asks the registry
  (crates.io index, the Maven POM, `git ls-remote`), so a crate that did not really arrive is published again and one that
  did is never published twice. Maven Central can answer 404 for a while after an upload; that counts as done.
- Starting a new `--bump` while a release is unfinished is refused.
- A bad release is repaired by publishing the next version; `cargo yank` only stops new resolutions.
- A failure before **cargo** (checks, tests, credentials) has published nothing: fix it and run again.

## 5. Plugins with a native widget

A plugin may also provide a **view kind** (a map, a video surface). Same package, same `ns`, same `api`, same version: a
widget is a plugin that declares its kinds and answers three more ops.

```rust
impl Plugin for Maps {
    fn ns(&self) -> &'static str { "maps" }
    /// The one line that makes this a widget plugin: the kinds its native half provides.
    fn widgets(&self) -> &'static [&'static str] { &["map"] }
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            OP_PROPS => { let id = call.id();
                          fx.native_ready(call, json!({ "center": call.props()["center"] }));
                          fx.emit_native(&id, "moved", json!({ "lat": 16.06, "lon": 108.21 })); }
            OP_CMD => { /* call.cmd() == "fit" */ }
            OP_DESTROY => {}
            _ => {}
        }
    }
}
```

The app places it with one `Ui` call, which draws the placeholder, registers the slot the host fills with the real view, and
adds the accessibility node and the `describe()` entry:

```rust
ui.native("m", "maps", "map", rect, json!({ "center": [16.05, 108.2] }), "Da Nang", kiln::Touch::Native);
ui.widget(&Map::new("m").center(16.05, 108.2), rect);          // the crate's typed builder
```

| Op / event | Direction | When |
| --- | --- | --- |
| `native.props {id, kind, props}` | Rust -> native | the id first appears, then only when its props change (compared by value; unchanged props send nothing) |
| `native.cmd {id, name, ..}` | Rust -> native | imperative: `cx.plugin("maps").notify(OP_CMD, json!({ "id": "m", "name": "fit" }))` |
| `native.destroy {id}` | Rust -> native | 500 ms of Rust clock (`NATIVE_DESTROY_MS`) after the view stopped being drawn; drawing it again in the window cancels it |
| `native.event {id, event, data}` | native -> Rust | the view spoke (moved, tapped, ended); the crate parses it (`Widget::event`) into its own type |
| `native.error {id, error}` | native -> Rust | the view could not be created; the placeholder stays and `describe()["natives"][i]["error"]` says why |

Rules worth knowing: a view only exists while it is at least partly visible (a host hides one that is scrolled away), a slot
inside a scroll area is clipped like a hit, a navigation transition moves the incoming view with its screen and sets the
outgoing one `live: false`, and the runtime reports kiln drawn inside a live slot in
`describe()["native_warnings"]` (it only warns: the view is on top, but the app may have meant it). `Touch::Native` (the
default) means the view keeps touches, so a hit fully inside it is not listed as an action; use `Touch::Pass` for a region
the canvas should own. A slot whose plugin (or kind) is not registered is marked `"unknown"` rather than a call going
nowhere. Test it all headless: `kiln/tests/native.rs` and `examples/native_widget/tests/flows.rs` are the models.

### The native half of a widget

The host mounts one `NativeLayer` above the canvas and hands it the frame's slots, so a view is placed in the same frame as
the placeholder under it. A widget plugin's native class implements the provider next to `KilnPlugin` (the host creates the
widget on the first `native.props`, so the plugin's own `call` never sees the `native.*` ops):

```swift
public final class WebviewPlugin: KilnWidgetProvider {              // Swift: KilnPluginKit
    public let ns = "webview", api: UInt32 = 1
    public func call(_ call: KilnCall) {}
    public func makeWidget(kind: String, id: String, emit: @escaping KilnWidgetEmit) -> KilnWidget? {
        kind == "web" ? WebWidget(emit: emit) : nil }                 // nil = unknown kind: Rust shows the placeholder + the error
}
// KilnWidget: `view` (the UIView), `update(props)`, `command(name, args)`, `destroy()`; emit("message", json) -> native.event
```

```kotlin
class WebviewPlugin : KilnPlugin, KilnWidgetProvider {                // Kotlin: kiln-plugin-kit
    override fun makeWidget(activity: Activity, kind: String, id: String, emit: KilnWidgetEmit): KilnWidget? = ...
}
// KilnWidget: `view`, `update(props: JSONObject)`, `command(name, args)`, `destroy()`
```

What the layer does, so a widget does not: it sets the view's frame from the slot (a widget never positions itself), clips it to
the slot's visible part and rounds its corners, applies `alpha`, hides it when the slot is not `live` or fully scrolled out,
and gives it touches only while the slot is `interactive`. Empty space stays the canvas's. The layer reads the slots from
the very `scene()` the canvas paints (the `DrawCmd::Native` entries at its end), so scroll, a navigation slide, rotation and the
keyboard move the view in the same frame with no extra call into Rust. iOS: a `UIView` of wrappers (outer clips, inner
rounds) over the SwiftUI canvas, updated from the canvas draw pass. Android: a plain view group added over the Compose
content, moved by translation and `clipBounds`, updated from the canvas draw pass (no recomposition).

**`kiln-webview`** (`plugins/kiln-webview`) is the first real widget plugin: a `WKWebView` / `android.webkit.WebView` for inline
html or a url on an allow-listed origin. The page talks to the app with `kiln.postMessage(json)` (arrives as
`WebEvent::Message`); a navigation to any other origin is refused and reported (`WebEvent::Blocked`). There is no bridge to
files, storage or app data; the view is created with no persistent data store. Read the sources before shipping any widget
plugin: its native code runs with the app's rights and an agent can only see its placeholder and its events.
`examples/native` is the device app (a page, a text field, a pushed screen, a counter only the web view can change).

## Quick reference: `kiln-plugin.toml`

```toml
[plugin]
name = "kiln-plugin-battery"    # crate
ns = "battery"                  # equal in every half
api = 1
version = "0.1.0"
requires_kiln_api = 1
repository = "https://github.com/acme/kiln-plugin-battery"
[rust]
constructor = "kiln_plugin_battery::Battery::new()"
[ios]
package = "KilnBattery"
class = "BatteryPlugin"
plist = { NSExampleUsageDescription = "Why" }       # optional
[android]
group = "com.acme"
artifact = "kiln-battery"
module = "android"
class = "com.acme.battery.BatteryPlugin"
permissions = ["android.permission.EXAMPLE"]        # optional
```

The app side keeps `kiln-plugins.toml` (written by `add`), the input of `skills/kiln/scripts/gen-plugins.py`.
