# Testing guide

How to run and test kiln apps without getting stuck. Code and tests are the source of truth; fix this page if it disagrees. Items marked "not exercised" were not run when this page was written.

## 1. Set up
- Rust toolchain on `PATH` (on this Mac: `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"`). Headless work needs nothing else: no simulator, no Xcode.
- Device runs need a project scaffolded by `skills/kiln/scripts/scaffold.sh --ui canvas` (see `skills/kiln/scaffold.md` for prerequisites). Scaffold plus `cargo test` in the new crate, and the iOS/Android builds through `kiln` (section 7), were run.

## 2. Drive an app headless (the default way)
`cargo run -q -p <app> --bin <app>-reflex -- -c "cmd; cmd"` where `<app>` is `counter`, `todo` or `game2048`.
- Commands: `reflex --help` (source: `HELP` in `kiln/src/agent.rs`). `;` or newline separates commands; `\;` is a literal `;` in `type`.
- Options: `--size WxH` (default 393x852), `--insets T,L,B,R` (default 59,0,34,0), `--data-dir DIR`, `-f file`, or stdin.
- `ls` returns JSON: `screen`, `texts`, `actions` (id, label, rect), `fields`, `scrolls`, `keyboard`, `dark`, `state`. Assert on it, not on pictures.
- `back` is the system back press (Android back, iOS edge swipe): `ok:false` at the root. `do Back` is the on-screen button, and is also allowed without one when `ls` shows `"back"`.
- Pick tap points from an action's `rect` in `ls`; `do <id>` is the same action without hit-testing, `tap x y` exercises hit-testing.
- Text: `focus <field>`, `type <text>`, `key Enter|Backspace`. Scroll: `scroll <area> top|bottom|by dy|<offset>` (area ids are in `scrolls`; `bottom` on a variable-height list repeats until the real end is known).
- Picture: `screenshot <out.png> [scale]` writes a PNG of the settled frame (scale = pixels per point, default 2; size follows `--size`) and replies `{ok, path, width_px, height_px}`. View it with the Read tool (it shows images) or attach it to a PR. e.g. `cargo run -q -p todo --bin todo-reflex -- -c "do Toggle:1; screenshot /tmp/todo.png"`.
- Landscape / small check: `--size 852x393 --insets 0,59,21,59` or `--size 320x568 --insets 20,0,0,0`.

## 3. Automated tests
- `cargo test` runs everything; `cargo test -p todo` one app; add a test name to run one.
- Flow tests use only `describe` / `perform` / pointer events (`examples/*/tests/flows.rs`); copy their `app()`, `ls()`, `ok()` helpers. `kiln/tests/var_list.rs` is the model for a variable-height list (`ui.list_var`): a chat app whose rows are as tall as their text, tested at portrait, small and landscape sizes.
- Plugins (`kiln/tests/plugin_flows.rs`, the `plugin_*` tests; app under test: `examples/plugin_demo/src/app.rs`): a call made in `update` runs the plugin's `fake` at once, but its reply reaches `App::on_host` at the **next `frame()`** (`describe()` does that for you; after a raw `perform`/`pointer` call `rt.frame()` before asserting on the reply). Raw plugin state: `rt.plugin::<Clipboard>().unwrap().text`; logs and `describe()` are redacted. Queue transport: `rt.set_transport(Transport::Queue)`, `rt.take_calls()`, `rt.deliver(vec![PluginEvent::reply(..)])`. Reflex: `host`, `plugin <ns> <op> [json]`, `host hold on|off`, `host reply|fail <token>`, e.g. `cargo run -q -p plugin_demo --bin plugin_demo-reflex -- -c "do Copy; do Paste; host"`.
- Plugin channel on a device (`bench/scripts/make-kiln-host.sh plugin_demo /tmp/x`, then Debug builds: `xcodegen generate` + `xcodebuild -configuration Debug -sdk iphonesimulator ...`, `./gradlew :app:assembleDebug --offline`; bundle id `dev.kiln.bench.plugindemo`). The hosts log every take, call and deliver: iOS `xcrun simctl spawn <udid> log stream --level info --predicate 'subsystem == "dev.kiln"'`, Android `adb -s <serial> logcat -s kiln.plugin`; an idle app prints nothing. See the error screen with `xcrun simctl launch --terminate-running-process <udid> <bundle> -kilnOmit clipboard` / `adb shell am start -n <pkg>/.MainActivity --es kilnOmit clipboard`. Canvas apps expose no labels to UI automation unless VoiceOver/TalkBack is on: tap by coordinates from `describe()` rects (iOS points; Android pixels = dp x density). `xcrun simctl pbcopy` did not change the pasteboard of a pool-cloned simulator: type text in the app, Copy, Clear, Paste instead. `xcrun simctl io ... screenshot` cannot write into some project folders (`Operation not permitted`): write to /tmp and copy. `swift test` in `hosts/ios/KilnPluginKit` runs the kit's host tests on macOS.
- Gestures: drive them with `rt.pointer(Phase::Down/Move/Up, x, y)` and pin the clock with `rt.clock.set(ms)` between events; a fling's speed is distance / elapsed ms between the first and last move. Pick the start point from a rect in `describe()`, not from layout maths. Who wins a touch (tap, scroll, swipe) is the arena in `runtime.rs`; its tests are the `arena` block at the end of that file. A `list_var` list only knows its range once rows are built, so assert on positions of rows in view (their rects in `describe()`) across a scroll step, not on `max_offset`, which is marked `"estimated": true`.
- Pixel checks: `Runtime::screenshot(scale)` returns an image with `width()`, `height()`, `pixel(x, y)` (px = pt x scale); see the `screenshot_*` tests. Renderer unit tests are in `kiln/src/render.rs` (`cargo test -p kiln` includes them).
- Confirm nothing was skipped: read the `test result` lines (one ignored doctest in `kiln/src/lib.rs` is expected).

## 4. Running app on a device
Not exercised in this session; recipe from `README.md` ("On a device"). A running app reads commands from `<data dir>/agent-in.txt` and answers in `agent-out.txt`; the host polls about every 250 ms, so wait about 1 s before reading.
- Compare a screenshot with `describe()`: same texts and state. Disagreement is a rendering bug.
- Run kiln flow tests first; they cover layout and state without a device.

## 5. Benchmark
- `cargo run --release -p kiln-bench` prints per-workload frame cost and a pass line; it rewrites `bench/results/headless.json`, so `git checkout` that file unless refreshing results is the task.
- Device harnesses (`bench/ios-perf`, `bench/native-*`, `bench/scripts`) not exercised.

## 6. Gotchas
- `do <id>` for an action that is not on screen is refused with `ok:false` and an `available` list; read it instead of guessing ids.
- Anything clipped or scrolled out of view is absent from `texts` and `actions`; scroll first.
- No sleeps are needed: the Rust clock is fast-forwarded by `describe` / `perform`.
- The PNG is not a device screenshot: shapes, clips and icons match the hosts; text is laid out (wrapped, sized, aligned) by the same shaped metrics as `describe()`, from the project's font (`App::fonts()`, else `<app crate>/assets/fonts/`, or `--fonts DIR` / `KILN_FONTS`; no font there means `screenshot` replies `ok:false` saying so and layout falls back to the approximate half-size-per-character measure). The reference hosts paint with that same font when the app bundle has it (the scaffold copies it in), so only glyph rasterization differs on a device; a host without it uses the system font, whose widths differ slightly. Symbols the font lacks (e.g. emoji) show as a stand-in square. Check `describe()["text_metrics"]`: `"font"` = real metrics, `"approximate"` = no font found, so wrapping is a guess. Compare layout, wrapping and colors, not text pixels. It has no status bar or system chrome (insets are just empty space).
- Text tests that need a font set it in code (`App::fonts()` or `FontSource::from_dir(kiln/testdata/fonts)`); `cargo test` for an example crate finds its own `assets/fonts` through `CARGO_MANIFEST_DIR`. Pass a width to `Runtime::resize` to re-wrap; wrapped lines show up as separate entries in `texts`.
- `screenshot` needs kiln's `render` feature: on by default in the examples and the scaffolded crate; an app built with `--no-default-features` (device builds) answers `ok:false` to it.
- Transitions (`Nav`) cannot be observed through `describe` / `perform` / `screenshot`: they fast-forward first. To test mid-transition state, pin the clock (`rt.clock.set(t)` before the action, then `rt.clock.set(t + 140)`), call `rt.frame()` and compare `hits` with the `cmds` rects, or use `rt.pointer(..)`; see the navigation tests in `examples/counter/tests/flows.rs`. Do not call `describe()` in between: it settles the clock.
- If a simulator, emulator or device is not available, report "inconclusive", not "done".
## 7. The `kiln` CLI (scaffold, build, dev)
- Run it from the repo: `cargo run -q -p kiln-cli --bin kiln -- <args>`, or `cargo build -p kiln-cli` and use `target/debug/kiln`. `kiln <command> --help` lists flags. Add `--json` for one JSON object on stdout; tool output is on stderr; exit 0 ok, 1 failed, 2 usage.
- End-to-end check (verified: iOS simulator and Android build; Android install/launch/inbox not exercised): `cd $(mktemp -d) && kiln new demo && cd demo && kiln build ios && kiln build android`, then `(cd demo && cargo test)` for the generated flow tests. Scaffold outside the repo: inside it Cargo reports a workspace clash.
- `kiln dev ios --device <udid|name> --then "ls"` rebuilds, reinstalls, relaunches and returns the `ls` JSON; a Rust edit round trip took about 20 s on a warm simulator. Always pass `--device` when other simulators or devices are in use: without it kiln takes the only booted one, or refuses if there are several.
- `kiln build android` needs `android/gradlew` (the scaffold creates it when Gradle is installed), JDK 21 (found via `JAVA_HOME` or `java_home -v 21`) and the NDK; missing prerequisites are reported together in one error.
