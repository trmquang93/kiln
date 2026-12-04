# Writing and sharing a RustCanvas plugin

A plugin gives a RustCanvas app one platform feature (battery, a sensor, a payment SDK) through the same call / event envelope as the
built-in ones (see README "Plugins"). It is **one Rust crate, an optional Swift package and an optional Gradle module, all at
one version**. Everything below is done with the `rustcanvas plugin` commands; nothing needs hand-edited project files.

| You want to | Run |
| --- | --- |
| start a plugin | `rustcanvas plugin new battery` |
| start a plugin with a native view (map, video, web) | `rustcanvas plugin new maps --widget map` (see section 5) |
| use someone's plugin in your app | `rustcanvas plugin add <path \| crate \| git-url>` |
| see what an app uses | `rustcanvas plugin list` |
| find what is not wired | `rustcanvas plugin check` (exit 1 and a fix for each problem) |
| release your plugin | `rustcanvas plugin publish --dry-run`, then `rustcanvas plugin publish --bump patch` |

Every command prints one JSON object on stdout (`ok`, `command`, ...) and the human lines on stderr, like `rustcanvas build`.
A worked example is `examples/plugin-battery`.

## 1. Write a plugin

```bash
rustcanvas plugin new battery --owner <github-user> --group com.acme   # creates ./rustcanvas-plugin-battery
cd rustcanvas-plugin-battery
cargo test                                    # flow tests on the fake native half: no device needed
rustcanvas plugin check                             # manifest, Cargo.toml, Swift and Kotlin sources agree
```

`--owner` is required: it becomes the `repository` in `rustcanvas-plugin.toml` and `Cargo.toml`, which is where SwiftPM fetches the
Swift package from. There is no default, because a guessed URL looks real and 404s.

What you get:

| File | What it is |
| --- | --- |
| `rustcanvas-plugin.toml` | the one manifest: namespace `ns`, wire `api`, `version`, constructor, iOS class and Info.plist keys, Android group / artifact / class / permissions |
| `src/lib.rs` | the Rust half: a typed API for apps (`ping(cx, ..)`, `BatteryEvent::parse(&ev)`), the `Plugin` impl and its `fake` |
| `tests/flows.rs` | flow tests with a test-only app (same style as `rustcanvas/tests/plugin_flows.rs`) |
| `Package.swift`, `ios/Sources/<Pkg>/<Class>.swift` | the Swift half (delete with `--no-ios`) |
| `android/` | the Gradle module and Kotlin half, with a publishing setup (delete with `--no-android`) |
| `.github/workflows/` | CI (tests, check) and a manual release workflow that runs `rustcanvas plugin publish` |

**The three rules**

1. The namespace is equal in all halves and never one of the built-ins (`haptics`, `clipboard`, `a11y`, `open_url`, `share`, `lifecycle`).
2. The wire format is JSON per op. Name ops and fields once, in `src/lib.rs` (constants plus typed helpers), and keep the Swift and Kotlin strings equal to them: `rustcanvas plugin check` compares `ns` and `api` in all three languages.
3. Hide private values with `Plugin::redact`; apps' logs and `describe()` show the redacted form.

**The fake is the product for tests.** `Plugin::fake` is the native half in process: it answers calls the way the device would
and `Plugin::agent` lets a test or the reflex CLI play the platform (`plugin battery set {"percent":15,"charging":false}`).
Make it label itself (`source: "fake"`), so a screenshot of a fake value is never mistaken for a real one. A plugin that
works on a device only is a plugin whose apps cannot be tested.

**Mark a plugin optional** (`Plugin::requires` -> `required: false`) when the app works without it (a battery readout does):
without a native half its calls are dropped and logged instead of replacing the app with the setup-problem screen.

### Test it

- `cargo test` in the plugin: your own flows on the fake (`tests/flows.rs`; the battery example has six).
- In an app: `rustcanvas plugin add ../rustcanvas-plugin-battery`, then `cargo test` / `reflex` run the fake, `rustcanvas build ios|android` runs the real native half.
- Native events (the platform speaks first, like `changed`) are tested with `rt.deliver(..)` in Rust and, on a device, by changing the real state: on the Android emulator `adb shell dumpsys battery set level 15` (`dumpsys battery reset` afterwards); the iOS simulator has no battery, so the real iOS half reports "unknown".

## 2. Add a plugin to an app

```bash
cd my-app
rustcanvas plugin add ../rustcanvas-plugin-battery                     # a folder
rustcanvas plugin add rustcanvas-plugin-battery                        # crates.io (name or name@version)
rustcanvas plugin add https://github.com/acme/rustcanvas-plugin-battery.git --rev v0.2.0   # git: cloned into plugins/
rustcanvas plugin check
```

`add` makes every edit and prints each one:

| Where | Edit |
| --- | --- |
| `<crate>/Cargo.toml` | the dependency (`cargo add`) |
| `<crate>/src/lib.rs` | `.with(<constructor>)` above the `// rustcanvas:plugins` marker in `fn plugins()` (added to older projects if missing) |
| `ios/project.yml` | the Swift package (path, or URL plus exact version for a crates.io plugin) and the dependency of the app target |
| `android/settings.gradle.kts`, `app/build.gradle.kts`, `build.gradle.kts` | `include(..)` + `projectDir`, `implementation(..)`, and the kit substitution (below) |
| `rustcanvas-plugins.toml` | the registry entry |
| `ios/<App>/RustCanvasPlugins.swift`, `android/.../RustCanvasPlugins.kt` | regenerated (`rustcanvas build` regenerates them too; never hand-edit) |

Running it again changes nothing.

**Permissions.** If the manifest lists Info.plist keys or Android permissions, `add` prints them and asks before touching
`Info.plist` / `AndroidManifest.xml`. Without a terminal it merges nothing and reports `permissions.status: "pending"`
(`plugin check` then fails until they exist). `--yes` merges, `--no-permissions` skips on purpose.

**One copy of the kit.** The plugin's `Package.swift` and Gradle module depend on the kit (`RustCanvasPluginKit`,
`com.github.trmquang93:RustCanvasPluginKit-Android`) by URL / coordinates so they build on their own. In an app, the local copy of the kit in the
project replaces them (SwiftPM identity override; a Gradle dependency substitution that `add` writes), so there is exactly
one kit and no version to keep in step.

**Where the kit comes from.** Swift: `https://github.com/trmquang93/RustCanvasPluginKit.git` (tag `v0.1.0`; the URL must end in the app copy's folder name so SwiftPM lets the app's copy replace it). Kotlin: `com.github.trmquang93:RustCanvasPluginKit-Android:v0.1.0` from [JitPack](https://jitpack.io) (the version is the git tag; the plugin's `settings.gradle.kts` lists `maven { url = uri("https://jitpack.io") }`). Both repositories are mirrors of the monorepo, see [Publishing the kits](#publishing-the-kits). Everything is licensed `MIT OR Apache-2.0` (root `LICENSE-MIT`, `LICENSE-APACHE`); the mirrors and every scaffolded plugin carry both files, and `plugin new` sets `license = "MIT OR Apache-2.0"` in the plugin Cargo.toml.
Until the release tag is on both, a plugin built *outside* an app cannot resolve its Swift or Kotlin half. Inside an app this never matters: the app's own `ios/RustCanvasPluginKit` and `android/rustcanvas-plugin-kit` replace the coordinates.
`rustcanvas plugin new` and `rustcanvas plugin publish` check the tag on both mirrors (`git ls-remote --tags`; no JitPack request) and say what is missing; `publish` reports it as a missing prerequisite naming the maintainer action.

### Security

**A plugin's Swift and Kotlin code runs inside your app with the app's full rights** (files, network, every permission the app
has). Rust is no sandbox for it either. Read the native sources before you add a plugin, prefer one pinned to a version
or git revision, and read the permission list `add` prints before you answer yes. RustCanvas does not review plugins.

## 3. Versions

- One `version` in `rustcanvas-plugin.toml` is the crate version, the Swift package tag `v<version>` and the Maven version.
  `publish` changes all three files together and `check` fails if they differ.
- `api` is the **wire** version of this plugin (ops and JSON). Bump it when an op or field changes incompatibly, in Rust,
  Swift and Kotlin together. At startup an app compares the Rust `api` with the native half's and shows a plugin error screen
  that names the half to update. `requires_rustcanvas_api` is the lowest RustCanvas `PLUGIN_API` the plugin works with.
- Semver for the crate: a new `api` is a major (or, below 1.0, a minor) bump.

<a id="publish"></a>
## 4. Publish

```bash
rustcanvas plugin publish --dry-run                 # changes nothing: every step, every missing prerequisite
rustcanvas plugin publish --bump patch              # patch | minor | major | X.Y.Z (default: publish the current version)
rustcanvas plugin publish --bump minor --maven github
rustcanvas plugin publish --resume                  # finish an interrupted release at the same version
```

Steps, in order: **check** (`plugin check`), **tests** (`cargo test`), **git** (clean tree, a remote), **names** (the version is
not out and the tag is free), **credentials** (variables present), **bump** (three files and a `release vX` commit),
**cargo** (`cargo publish`), **maven** (`./gradlew publish`), **tag** (`vX`, pushed). The Swift half needs no upload: SwiftPM
fetches the git tag.

### One-time setup (the manual part)

| Need | Why it stays manual |
| --- | --- |
| a crates.io account and API token | `CARGO_REGISTRY_TOKEN` (or `cargo login`); create at crates.io/settings/tokens |
| a git remote you can push to, and a real `repository` URL in `rustcanvas-plugin.toml` | the Swift package is fetched from it |
| a Maven target: **Central** (`--maven central`), **GitHub Packages** (`--maven github`) or a local folder (`--maven local`, for trying it) | |
| for Central: a verified namespace (`io.github.<user>` or a domain you own), a Portal user token, a GPG key | proving you own a namespace and creating keys is done by you, on their sites |
| the kit published (maintainer only): `scripts/mirror-kits.sh --push --tag v0.1.0` (see [Publishing the kits](#publishing-the-kits)) | `rustcanvas plugin publish` refuses until the tag is on both mirrors; the plugin's own Swift and Kotlin halves resolve the kit by these coordinates |
| the `rustcanvas` crate on crates.io | `cargo publish` of a plugin needs `rustcanvas` published first; see [publishing.md](publishing.md) (the maintainer runs it) |

Credentials are read **only from environment variables**, checked for presence, and never printed or written to a file
(logs show the variable names):

| Target | Variables |
| --- | --- |
| crates.io | `CARGO_REGISTRY_TOKEN` |
| Maven Central | `MAVEN_USERNAME`, `MAVEN_PASSWORD` (Portal token), `ORG_GRADLE_PROJECT_signingInMemoryKey`, `ORG_GRADLE_PROJECT_signingInMemoryKeyPassword` |
| GitHub Packages | `GITHUB_ACTOR` (your GitHub user name) and `GITHUB_TOKEN` (`write:packages`); the manifest's repository must be a `github.com/<owner>/<repo>` URL (the upload goes to `maven.pkg.github.com/<owner>/<repo>`); also set `[android] repository` in the manifest so consumers get the repo line |

`[android] repository` is what consumers get as their Maven repo line; `plugin publish --maven github` uploads to `https://maven.pkg.github.com/<owner>/<repo>` taken from `[plugin] repository` and does **not** check the two against each other. Keep `[android] repository` equal to that URL by hand (the plugin template has it commented out: uncomment it when you publish to GitHub Packages).

The generated `release.yml` (run by hand from the Actions tab, with the bump and Maven target as inputs) passes them from repository secrets.

### When it fails

**There is no rollback**: crates.io and Maven versions cannot be deleted. A failure stops and reports exactly where things stand
(also in `.rustcanvas-publish.json`, git-ignored):

```json
{ "ok": false, "partial": true, "version": "0.2.0", "out": ["cargo"], "not_out": ["maven", "tag"],
  "resume": "rustcanvas plugin publish --resume", "yank": "cargo yank --version 0.2.0 rustcanvas-plugin-battery" }
```

- `rustcanvas plugin publish --resume` continues at the same version. Before trusting a step recorded as done it asks the registry
  (crates.io index, the Maven POM, `git ls-remote`), so a crate that did not really arrive is published again and one that
  did is never published twice. Maven Central can answer 404 for a while after an upload; that counts as done.
- Starting a new `--bump` while a release is unfinished is refused.
- A bad release is repaired by publishing the next version; `cargo yank` only stops new resolutions.
- A failure before **cargo** (checks, tests, credentials) has published nothing: fix it and run again.

## 5. Plugins with a native widget

### Start one: `plugin new --widget`

```bash
rustcanvas plugin new maps --widget map --owner <github-user> --group com.acme   # ./rustcanvas-plugin-maps
cd rustcanvas-plugin-maps && cargo test && rustcanvas plugin check
cd ../my-app && rustcanvas plugin add ../rustcanvas-plugin-maps && rustcanvas plugin check
```

`--widget <kind>` writes everything of a plain plugin (section 1) with a view kind on top: the kind is lower-case snake
(`map`, `video_player`) and names the Rust builder (`Map`, `VideoPlayer`; `plugin new video --widget video` makes it `VideoView`
so it does not collide with the `Video` plugin type).

| File | What `--widget` adds |
| --- | --- |
| `rustcanvas-plugin.toml` | a `[[widget]] kind = "map"` entry |
| `src/lib.rs` | `Map` (the `Widget` builder: id, props, label, touch), `MapEvent` + `parse`, `Maps::widgets()` and a `fake` for `native.props` / `native.cmd` / `native.destroy`, the reflex `plugin maps tapped {"id":".."}` |
| `tests/flows.rs` | the slot at three sizes, one `native.props` per change, a tap reaching app state (agent path and queue transport), events of other plugins ignored |
| `ios/.../MapsPlugin.swift` | a `RustCanvasWidgetProvider` whose `makeWidget(kind:id:emit:)` returns a `RustCanvasWidget` (a `UIButton` showing `text`, emitting `tapped`) |
| `android/.../MapsPlugin.kt` | the same in Kotlin (a `Button`) |

The scaffold is a working button view, so it builds and shows on a device straight away; replace the view and the props with
yours. `plugin check` then also compares the kinds in all four places (`widget.manifest`, `widget.<kind>.rust`, `.ios`,
`.android`), so a kind added to one half and forgotten in another is reported with its fix.
`rustcanvas plugin add` of a widget plugin is the same command as any plugin (a community widget such as `rustcanvas-webview` too);
it wires the Cargo dependency, the SwiftPM and Gradle dependencies, the `.with(..)` line and the generated registry, and
`rustcanvas-plugins.toml` needs no widget field: the host finds the kinds by asking each plugin's `makeWidget`.
`tools/rustcanvas-cli/tests/widget.rs` runs the whole path (scaffold two widget plugins, add both to a fresh app, check, `cargo test` in the plugin and the app).

### The protocol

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
ui.native("m", "maps", "map", rect, json!({ "center": [16.05, 108.2] }), "Da Nang", rustcanvas::Touch::Native);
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
outgoing one `live: false`, and the runtime reports RustCanvas drawn inside a live slot in
`describe()["native_warnings"]` (it only warns: the view is on top, but the app may have meant it). `Touch::Native` (the
default) means the view keeps touches, so a hit fully inside it is not listed as an action; use `Touch::Pass` for a region
the canvas should own. A slot whose plugin (or kind) is not registered is marked `"unknown"` rather than a call going
nowhere. Test it all headless: `rustcanvas/tests/native.rs` and `examples/native_widget/tests/flows.rs` are the models.

### The native half of a widget

The host mounts one `NativeLayer` above the canvas and hands it the frame's slots, so a view is placed in the same frame as
the placeholder under it. A widget plugin's native class implements the provider next to `RustCanvasPlugin` (the host creates the
widget on the first `native.props`, so the plugin's own `call` never sees the `native.*` ops):

```swift
public final class WebviewPlugin: RustCanvasWidgetProvider {              // Swift: RustCanvasPluginKit
    public let ns = "webview", api: UInt32 = 1
    public func call(_ call: RustCanvasCall) {}
    public func makeWidget(kind: String, id: String, emit: @escaping RustCanvasWidgetEmit) -> RustCanvasWidget? {
        kind == "web" ? WebWidget(emit: emit) : nil }                 // nil = unknown kind: Rust shows the placeholder + the error
}
// RustCanvasWidget: `view` (the UIView), `update(props)`, `command(name, args)`, `destroy()`; emit("message", json) -> native.event
```

```kotlin
class WebviewPlugin : RustCanvasPlugin, RustCanvasWidgetProvider {                // Kotlin: rustcanvas-plugin-kit
    override fun makeWidget(activity: Activity, kind: String, id: String, emit: RustCanvasWidgetEmit): RustCanvasWidget? = ...
}
// RustCanvasWidget: `view`, `update(props: JSONObject)`, `command(name, args)`, `destroy()`
```

What the layer does, so a widget does not: it sets the view's frame from the slot (a widget never positions itself), clips it to
the slot's visible part and rounds its corners, applies `alpha`, hides it when the slot is not `live` or fully scrolled out,
and gives it touches only while the slot is `interactive`. Empty space stays the canvas's. The layer reads the slots from
the very `scene()` the canvas paints (the `DrawCmd::Native` entries at its end), so scroll, a navigation slide, rotation and the
keyboard move the view in the same frame with no extra call into Rust. iOS: a `UIView` of wrappers (outer clips, inner
rounds) over the SwiftUI canvas, updated from the canvas draw pass. Android: a plain view group added over the Compose
content, moved by translation and `clipBounds`, updated from the canvas draw pass (no recomposition).

### Community widgets

**The framework ships no first-party widget.** A map, a video surface, a payment sheet or a web view is a community plugin: its own
repository, its own crate, its own Swift package and Maven artifact, added to an app with `rustcanvas plugin add`. `rustcanvas`
itself only provides the mechanism (`ui.widget`, the `native.*` channel, the `NativeLayer`, the headless fake).

Build one:

1. `rustcanvas plugin new <name> --widget <kind> --owner <github-user>`: a working button view in Rust, Swift and Kotlin, the
   `[[widget]]` entry, flow tests on the fake native half and a CI workflow (above, "Start one").
2. Replace the view and the props. Keep the Rust half honest: a typed builder (`Widget`), a typed event enum with a `parse`, a `fake`
   that plays the native half headless, and flow tests at three sizes. `rustcanvas plugin check` keeps the four halves agreeing.
3. Read the security rules of your own view: its native code runs with the app's rights, and an agent only sees its placeholder
   and its events. Give a page or a player no bridge it does not need.
4. Publish it (section 4): the crate (`cargo publish`), the Swift package (a `v<version>` git tag on the repository, `Package.swift` at
   its root) and the Gradle module (JitPack from the same tag, or Maven Central). `rustcanvas plugin publish` runs them in order
   and keeps all halves at one version.

The reference community widget is **`rustcanvas-webview`** ([trmquang93/rustcanvas-webview](https://github.com/trmquang93/rustcanvas-webview)):
a `WKWebView` / `android.webkit.WebView` for inline html or a url on an allow-listed origin. The page talks to the app with
`rustcanvas.postMessage(json)` (arrives as `WebEvent::Message`); a navigation to any other origin is refused and reported
(`WebEvent::Blocked`). There is no bridge to files, storage or app data; the view is created with no persistent data store.
Its layout is the one `plugin new --widget` makes (`src/lib.rs`, `tests/flows.rs`, `Package.swift` at the root, `ios/`, `android/`,
`rustcanvas-plugin.toml`, CI that runs `cargo test`, fmt, clippy, `swift build` and the Android assemble): copy it as a starting point.
Add it with `rustcanvas plugin add rustcanvas-webview`.

`examples/native` is the device app for the `NativeLayer` (a page, a text field, a pushed screen, a counter only the web view can
change). Its Rust half is the in-example module `webview` (a copy of the plugin's `src/lib.rs`, so the headless tests need nothing
outside this repository); `bench/scripts/make-rustcanvas-host.sh native` swaps it for the real plugin on a device build
(`RUSTCANVAS_WEBVIEW_DIR`: a checkout of the plugin).

## Quick reference: `rustcanvas-plugin.toml`

```toml
[plugin]
name = "rustcanvas-plugin-battery"    # crate
ns = "battery"                  # equal in every half
api = 1
version = "0.1.0"
requires_rustcanvas_api = 1
repository = "https://github.com/acme/rustcanvas-plugin-battery"
[rust]
constructor = "rustcanvas_plugin_battery::Battery::new()"
[ios]
package = "RustCanvasBattery"
class = "BatteryPlugin"
plist = { NSExampleUsageDescription = "Why" }       # optional
[android]
group = "com.acme"
artifact = "rustcanvas-battery"
module = "android"
class = "com.acme.battery.BatteryPlugin"
permissions = ["android.permission.EXAMPLE"]        # optional
```

The app side keeps `rustcanvas-plugins.toml` (written by `add`), the input of `skills/rustcanvas/scripts/gen-plugins.py`.

## Publishing the kits

Maintainer only. The monorepo is the source of truth; the two kits are mirrored, never edited in their own repositories.

| Kit | Monorepo folder | Mirror | Consumed as |
| --- | --- | --- | --- |
| Swift | `hosts/ios/RustCanvasPluginKit` | `github.com/trmquang93/RustCanvasPluginKit` | SwiftPM, `from: "0.1.0"` |
| Kotlin | `hosts/android/rustcanvas-plugin-kit` | `github.com/trmquang93/RustCanvasPluginKit-Android` | JitPack, `com.github.trmquang93:RustCanvasPluginKit-Android:v0.1.0` |

```bash
scripts/mirror-kits.sh --tag v0.1.0              # dry run (the default): splits locally, prints the exact `git push` commands
scripts/mirror-kits.sh --push --tag v0.1.0       # runs them
```

Or push the tag `kit-v0.1.0` and let `.github/workflows/mirror-kits.yml` run the script. Locally the script uses your own git credentials over https; `scripts/mirror-kits.sh --print-remotes` shows the URLs it resolves, and `scripts/test-mirror-kits.sh` checks them.

- **CI auth: one SSH deploy key per mirror.** GitHub allows a deploy key on one repository only, so there are two. Each is a *write* deploy key on its mirror (Settings > Deploy keys > "Allow write access"); its private half is a secret of the monorepo: `KIT_MIRROR_KEY_IOS` (on `RustCanvasPluginKit`) and `KIT_MIRROR_KEY_ANDROID` (on `RustCanvasPluginKit-Android`). The workflow writes them to a temp dir outside the checkout (mode 0600), pins github.com's published ed25519 host key, gives each key its own ssh `Host` alias with `IdentitiesOnly`, checks both authenticate, and pushes to `git@github-kit-ios:trmquang93/RustCanvasPluginKit.git` / `git@github-kit-android:trmquang93/RustCanvasPluginKit-Android.git` (the script reads the aliases from `MIRROR_IOS_SSH_HOST` / `MIRROR_ANDROID_SSH_HOST`). The directory is deleted at the end of the job, also on failure. Nothing is printed but the ssh greeting.
- **Rotate a key** (per mirror; do both for a full rotation):

  ```bash
  ssh-keygen -t ed25519 -N "" -C "kit-mirror-ios" -f /tmp/kit-ios            # use kit-android for the other mirror
  gh repo deploy-key list -R trmquang93/RustCanvasPluginKit                  # note the old key's id
  gh repo deploy-key add /tmp/kit-ios.pub -w -t "kit-mirror" -R trmquang93/RustCanvasPluginKit   # -w = write access
  gh secret set KIT_MIRROR_KEY_IOS -R trmquang93/rustcanvas < /tmp/kit-ios   # KIT_MIRROR_KEY_ANDROID for the Android one
  gh repo deploy-key delete <old id> -R trmquang93/RustCanvasPluginKit       # only after the add above
  shred -u /tmp/kit-ios /tmp/kit-ios.pub 2>/dev/null || rm -P /tmp/kit-ios /tmp/kit-ios.pub
  ```

  Then run the workflow by hand (Actions > mirror-kits > Run workflow, empty tag): the "Load the deploy keys" step fails with `deploy key for <alias> was not accepted` if a key is wrong, and the mirror step reports "nothing to push" when the mirrors are already current. A leaked key can push only to its own mirror; delete it in that repository's Deploy keys at once.

- **How.** `git subtree split --prefix=<folder>` per kit, then `scripts/kit-overlay/<kit>` is added to every split commit (same files, same dates and authors, so the result is deterministic and a re-run is a no-op). Swift: a README and `.gitignore`. Kotlin: the monorepo folder has no Gradle settings (an app includes it), so the mirror root gets `settings.gradle.kts`, the Gradle wrapper, `jitpack.yml` and a `maven-publish` block appended to `build.gradle.kts`. That makes it a standalone single-module project, which is what gives JitPack the short coordinate (artifact = repository name).
- **Tags.** `--tag vX.Y.Z` puts the same tag on both mirrors (SwiftPM and JitPack both take the version from it). An existing tag on a different commit is never moved. Keep the tag in step with `KIT_VERSION` in `tools/rustcanvas-cli/src/plugin/mod.rs` and with `rustcanvas/Cargo.toml`.
- **Non-fast-forward.** A mirror seeded by hand has history the split does not contain, so the first sync is refused. `--force-first-sync` replaces it with `--force-with-lease` pinned to the sha the dry run printed, and only if the mirror's tree equals the new one (nothing is lost); an existing tag with that same tree is moved onto the mirrored history. Changing an overlay file rewrites the Kotlin mirror's history, which needs the flag again.
- **JitPack.** Nothing to set up: the first request for a tag (`https://jitpack.io/#trmquang93/RustCanvasPluginKit-Android/v0.1.0`, or a Gradle resolve) builds it from the tag; the build log is at `https://jitpack.io/com/github/trmquang93/RustCanvasPluginKit-Android/v0.1.0/build.log`. Build with `./gradlew publishToMavenLocal` (see `jitpack.yml`), JDK 21.
- **Maven Central, later.** Needs a verified namespace (`io.github.trmquang93`), a Central Portal token and a GPG key (yours to create). Then the coordinate becomes `io.github.trmquang93:rustcanvas-plugin-kit`: change `KIT_MAVEN` in `mod.rs`, the tests that name it, and drop the JitPack repository line from the template's `settings.gradle.kts`.
