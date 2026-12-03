# Codebase map

Where things live and which test guards them. Code and tests are the source of truth; fix this page if it disagrees.

## kiln/src
| Path | Role |
| --- | --- |
| `app.rs` | `App` trait (incl. `back`, the system-back action, the `plugins()` and `on_host` plugin hooks), `Cx` (animation requests, plugin calls), `Env` |
| `a11y.rs` | accessibility tree: `Role`, `Node` (registered by widgets), `A11yNode`, `Live`; `Runtime::accessibility()` merges a paragraph's lines into one node, drops it inside buttons / switches / fields, leaves the rest as text nodes |
| `native/mod.rs` | native widgets: `NativeSlot` (the layout rect a host puts a real view at, its visible sub-rect, `radius` / `alpha` / `live` / `interactive`), `NativeInfo` (what a `ui.native` call reports per frame), `Touch` (`Native` / `Pass`) and the typed `Widget` trait (`NS`, `KIND`, `id`, `props`, `label`, `touch`, `event`). The slots reach hosts as `DrawCmd::Native` entries at the end of `scene()` (`Runtime::scene`, `host!`) |
| `hosts/*/KilnPluginKit` `Widgets.swift`, `kiln-plugin-kit` `Widgets.kt` | the host half of native widgets: `KilnWidget` / `KilnWidgetProvider`, the `KilnNativeLayer` that places each view at its slot (clip, radius, alpha, hidden, touches), and the `native.*` dispatch in `KilnPluginHost`; guarded by `KilnGeometryTests` (`swift test`) and the device runs |
| `plugins/kiln-webview` | the first real widget plugin: Rust half (`Web` builder, `WebEvent`, fake), `ios/` (`WKWebView`), `android/` (`WebView`), `kiln-plugin.toml` with `[[widget]]`; `tests/flows.rs` |
| `examples/native` | the phase-3 device app (crate `native_app`): a web view in a scrolling page, a text field, a pushed screen, a counter only the page can change; `tests/flows.rs` drives the `UiApp` surface (slots in `scene()`, scroll, message -> state, push/pop) |
| `plugin.rs` | plugins: `Plugin` trait, `Plugins` registry, `PluginCall` / `PluginEvent` envelope, `Cx` sugar (`haptic`, `copy`, `paste`, `announce`, `announce_assertive`, ...), polite announcement queue (max 3), `describe()["announcements"]`, headless and queue transports, `register_native` handshake + error screen, host log, built-ins (`haptics`, `clipboard`, `a11y`, `open_url`, `share`, `lifecycle`), reflex `host` / `plugin`, `describe()["plugins"]`; the widget channel: `Plugin::widgets()`, the `native.props` / `native.cmd` / `native.destroy` calls and the `native.event` / `native.error` events, the `Fake` widget helpers (`native_ready`, `emit_native`, `native_failed`), `NATIVE_DESTROY_MS` |
| `select.rs` | selection: `Selection` (id, text, anchor, focus; byte offsets), `SelectableInfo` (what a selectable widget reports per frame: lines, line boxes, highlight rects, bubble, handles; `point_index` / `caret_point` turn points into offsets), the `kiln.sel.*` region ids the runtime handles itself, `SelOp` (`Selection:Copy` / `SelectAll` / `Cut` / `Paste`), `Caret` (the focused field's range, `App::caret_editing`); `Runtime` owns the one selection and the one caret, `select` / `deselect` / `selection_op` / `field_op` / `paste`, both validated every frame (`check_caret`); a field reports its geometry as `FieldInfo::view` (a `SelectableInfo`), its edits go to `App::on_edit` (`draw.rs` `Edit`), its paste reply is consumed in `plugin.rs` `deliver_events`; tests `kiln/tests/field_caret.rs` |
| `gesture.rs` | gesture vocabulary: `Kinds` (`LONG_PRESS`, `DRAG`, `GRAB`), `GestureEvent` (`LongPress`, `HoldMove`, `HoldEnd`, `DragStart/Move/End`), `GestureInfo`, `LONG_PRESS_MS` |
| `nav.rs` | `Nav<S>` navigation stack: push / pop / replace, slide and fade transitions from the Rust clock, `Nav::show` |
| `ui.rs` | immediate-mode `Ui`: draw commands + hit regions (`hit_long`, `gesture` regions), widgets (`selectable_paragraph` / `selectable_label` draw highlight + bubble), scroll areas, lists (fixed `list` and variable-height `list_var` with its `ListMeasure` row-height cache), safe-area helpers, `native` / `widget` (placeholder + `NativeSlot` + `Role::Native` node), `snapshot` / `shift_since` / `inert_since` (used by `Nav`) |
| `runtime.rs` | `Runtime<A>`: frame build (`Frame::natives`, `Runtime::slots()`), the gesture arena (`Drag`/`Claim`/`Rival`: long press, tap, scroll, drag region, swipe; `poll` fires a due long press), scroll motion (fling, bounce), `list_var` offset corrections, keyboard, system `back`, clock, `describe`/`perform`; native views: slot clipping / shifting / inerting, the props diff that emits `native.props`, the 500 ms `native.destroy` timer, dropped hits under a live slot and the overdraw warnings |
| `agent.rs` | agent command parser, JSON replies, inbox-file pump (`agent-in.txt` / `agent-out.txt`) |
| `text.rs` | text engine: shaped measure, wrap (UAX #14) and `wrap_ranges`, bidi, glyph placement, selection geometry (`spans`, `caret_x`, `index_at`, `boundaries`, `word_at`); `FontSource`, `TextEngine`, `measure` / `wrap` for the current app (cargo feature `shaping` = `swash` + `unicode-bidi`, else approximate); `App::fonts()`, `Runtime::set_fonts` |
| `render.rs` | headless PNG renderer (`render` cargo feature: `tiny-skia` + `fontdue`; draws the glyphs `text.rs` shaped; fonts come from `App::fonts()` or the project's `assets/fonts/`, test font in `kiln/testdata/fonts/`); `Runtime::screenshot`, the `screenshot` agent command |
| `cli.rs` | headless `reflex` driver, `cli::run::<App>()` |
| `draw.rs`, `geom.rs`, `anim.rs`, `theme.rs` | draw commands and input types; rects, insets, edges; easing; colours |
| `lib.rs` | re-exports and the `host!` macro that generates the UniFFI `UiApp` surface (`back`, `status` incl. `calls`, plugin channel: `register_native`, `take_calls`, `deliver`, ...) |

## Elsewhere
| Path | Role |
| --- | --- |
| `examples/counter`, `todo`, `game2048` | sample apps; `game2048/src/game.rs` holds the rules separately from the UI |
| `examples/plugin_demo` | notes app (text field) that uses the built-in plugins: the app under test in `kiln/tests/plugin_flows.rs`, the device app for the plugin channel (`make-kiln-host.sh plugin_demo`), `tests/flows.rs` drives the `UiApp` surface |
| `examples/native_widget` | the native-widget proof and device app: the `Maps` widget plugin (Rust half + fake) and a screen that places the view with `ui.native`; `tests/flows.rs` drives the `UiApp` surface (create, props, event, `native.cmd`, destroy, error screen) |
| `examples/plugin-battery` | the model third-party plugin: Rust half + fake, `Package.swift` + `ios/` (UIKit battery), `android/` Gradle module (BroadcastReceiver), own `tests/flows.rs` with a test-only app; what `kiln plugin add` is tested with |
| `skills/kiln/templates/plugin/` | template of `kiln plugin new` (`kiln-plugin.toml`, crate, Swift package, Gradle module with publishing setup, CI and release workflows); `__PLACEHOLDER__` names are substituted |
| `tools/kiln-cli/src/plugin/` | `kiln plugin`: `new.rs`, `add.rs` (source kinds, permissions, registry), `edit.rs` (pure text editors for project.yml, Gradle, lib.rs marker, registry; unit tests), `manifest.rs` (`kiln-plugin.toml`, `kiln-plugins.toml`), `check.rs`, `list.rs`, `publish.rs` (steps, `.kiln-publish.json`, resume, dry run) |
| `docs/plugins.md` | author guide: write, test with the fake, add, versions, publish, security |
| `hosts/ios/KilnPluginKit`, `hosts/android/kiln-plugin-kit` | native side of the plugin channel: `KilnPlugin` protocol / interface, `KilnPluginHost` (pump calls, batch events), native halves of the built-ins; the Swift package has `swift test` tests |
| `hosts/ios/ContentView.swift`, `hosts/android/MainActivity.kt` | canvas host views (paint with the bundled project font, pointer, wheel, keyboard, `set_density`, system back: iOS edge swipe, Android `BackHandler`) |
| `skills/kiln/` | the one agent skill: `SKILL.md` (write/test an app), `scaffold.md`, `scripts/` + `templates/` (iOS+Android scaffold; canvas mode copies from `examples/counter` and `hosts/`; `add-plugin-kit.sh` + `gen-plugins.py` wire the plugin kit and generate `KilnPlugins.*`) |
| `bench/src/main.rs` | headless frame-cost benchmark; `bench/ios-perf`, `native-*`, `scripts/` are device harnesses |
| `tools/kiln-cli` | the `kiln` binary: `new` (shells out to `skills/.../scaffold.sh`), `build` (regenerates `KilnPlugins.*` first), `dev`, `agent`, `plugin` (`src/plugin/`); `project.rs` reads a scaffolded project, `proc.rs` runs tools, `agent.rs` is the inbox client |
| `tools/uniffi-bindgen` | bindgen runner for generated Swift/Kotlin |

## Which test guards what
| Area | Test |
| --- | --- |
| widgets, approximate wrap | `#[cfg(test)]` in `kiln/src/ui.rs` |
| text engine: kerning, wrap, bidi order, fallback glyphs, font hand-over | `#[cfg(test)]` in `kiln/src/text.rs`, flows in `kiln/tests/text_flows.rs` (describe/perform, pixels, small and landscape) |
| pointer, gesture arena (slop, claims, nested axes, swipes, long press, drag regions), scroll, runtime | `#[cfg(test)]` in `kiln/src/runtime.rs` |
| long press and drag regions end to end (fires once at 500 ms, tap cancelled, past-slop scroll wins, nested chip strip, caught fling, HoldMove/End, agent `longpress` / `hold`; three sizes) | `kiln/tests/longpress.rs` (`longpress_*`, `drag_*`); `todo` Pin: `longpress_*` in `examples/todo/tests/flows.rs` |
| paragraph = one a11y node (full label, `lines`, dropped inside buttons / scrolled out), live regions and announcements (once per change, priority, Rust clock, queue cap 3, last 20), three sizes | `kiln/tests/selection.rs` (`a_paragraph_*`, `*live*`, `*announce*`); `kiln/src/a11y.rs` has the node rules |
| long press selects a word, hold extends, handles move one end, tap elsewhere ends it, long press in a tappable row does not fire the tap, handle wins over a list, own regions never reach the app; three sizes | `kiln/tests/selection_gestures.rs` (test-only app `Pad`); `word_at_*` in `kiln/src/text.rs` |
| selectable text: highlight = `describe()["selection"]["rects"]` = pixels, bubble, Copy to the clipboard plugin (RTL, emoji clusters), tap elsewhere / changed text clears, selection in a scroll area, rotation; three sizes | `kiln/tests/selectable.rs` (test-only app `Pad`); engine units in `kiln/src/text.rs` (`wrap_ranges_*`, `a_range_is_drawn_*`, `boundaries_*`) |
| variable-height lists: measuring, offset stability, rotation, describe/a11y/hit-test agreement at small and landscape sizes | `kiln/tests/var_list.rs`; unit checks in `kiln/src/ui.rs` |
| renderer: pixels of round rects, clips, text, tinted images | `#[cfg(test)]` in `kiln/src/render.rs` |
| `screenshot` against `describe()`, small/landscape sizes | `screenshot_*` tests in `examples/<app>/tests/flows.rs` |
| navigation stack, transitions, hit-tests mid-transition | `#[cfg(test)]` in `kiln/src/nav.rs`; the `examples/counter/tests/flows.rs` navigation tests (Settings > Details, three sizes) |
| plugins: calls, replies at the next frame, native events, redaction, hold/reply/fail, queue vs headless transport, missing plugin, third-party registration, `register_native` problems and the error screen, optional plugins (three sizes) | `kiln/tests/plugin_flows.rs` (`plugin_*`) |
| plugin channel as a host sees it: `status().calls`, one `take_calls` per burst, `deliver` (any thread), handshake problems | `examples/plugin_demo/tests/flows.rs` (`host_*`) |
| native side: one take per burst, zero calls into Rust when idle, batching of events, omit | `hosts/ios/KilnPluginKit/Tests` (`swift test`, no simulator) |
| `kiln plugin` end to end (add into a scaffolded app, check green then red, permissions, git source, `new`, publish dry run / run / failure at each half / resume, secret never printed) | `tools/kiln-cli/tests/plugin.rs` |
| a plugin's own flows on its fake (battery: label, native `changed` event, unknown is not 0) | `examples/plugin-battery/tests/flows.rs` (`battery_*`) |
| native widgets headless: slot == layout rect == `describe`, `Role::Native` node, scroll clipping, push/pop `live`, overdraw warning, dropped covered hit, placeholder PNG | `kiln/tests/native.rs` (three sizes) |
| the widget channel on the runtime: create once, changed props, `native.cmd`, the 500 ms destroy and its cancellation, `native.error`, unknown kind | `kiln/tests/native.rs` (test-only app `Widgets`) |
| the widget channel as a host sees it: `register_native`, one `take_calls` per burst, the event reaching the app, the missing-half error screen | `examples/native_widget/tests/flows.rs` |
| agent command parsing | `#[cfg(test)]` in `kiln/src/agent.rs` |
| `kiln` CLI arg parsing, name derivation, project detection | `#[cfg(test)]` in `tools/kiln-cli/src/*.rs` (the build/dev/agent steps need Xcode/Gradle: see testing-guide §7) |
| each app's flows, small/landscape layout, inbox file | `examples/<app>/tests/flows.rs` |
