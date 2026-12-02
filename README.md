# kiln

**An app framework built for AI agents to drive, test and verify.** Write the whole app in Rust: state, layout, input,
animation and drawing. Each platform host is **one canvas view** (about 120 lines of Swift / Kotlin, no app logic).
Think React Native's "write once", but the UI is drawn by Rust, so iOS and Android are pixel-identical, and an agent
can use the real UI through plain text and JSON, with no simulator, no screenshots to interpret and no flaky waits.

## Agent-friendly by design

Most UI frameworks make an agent guess: it reads pixels, taps coordinates, sleeps and hopes. kiln makes the UI a
semantic, deterministic API, because the same Rust code that draws the screen also describes it.

| An agent needs to | kiln gives it |
|---|---|
| **See** the screen | `describe()` JSON: `screen`, visible `texts`, `actions` (id, label, rect), `fields`, `scrolls`, `keyboard`, app `state`. It is built from the frame being drawn, so it cannot disagree with the pixels, and anything clipped or scrolled out of view is left out. |
| **Act** | `do <action id>` (stable string ids), `tap` / `drag` / `swipe` through real hit-testing, `focus` / `type` / `key` for text, `scroll`. Asking for something not on screen is refused and the reply lists what *is* available. |
| **Wait** | It never has to. Rust owns the clock, animations are pure functions of time, and `describe` / `perform` fast-forward them. Tests and agents run in microseconds and are fully deterministic. |
| **Run anywhere** | Headless CLI (`cargo run -p <app>-reflex -- -c "..."`) on a laptop or CI; on a device the same commands go through `agent-in.txt` / `agent-out.txt`. |
| **Verify** | Flow tests are ordinary `cargo test` against the real app logic and layout (safe areas, small and landscape screens, scrolling, game over). The same `describe()` is compared with screenshots on iOS and Android. |

Because widgets draw and register their tap region in one call, *what is drawn* and *what is tappable* cannot drift
apart, and every action an agent can send is the same one a finger can.

```rust
struct Counter { n: i64 }

impl kiln::App for Counter {
    type Action = Action;                       // everything a user can do
    fn new(env: &Env) -> Self { .. }
    fn view(&self, ui: &mut Ui<Action>) {       // draw the screen; widgets register their own taps
        ui.button(rect, "+", ButtonKind::Primary, Action::Increment);
    }
    fn update(&mut self, a: Action, cx: &mut Cx) { .. }   // react (cx.animate(ms) starts an animation)
    fn action_id(a: &Action) -> String { .. }   // stable ids = the agent/test API
    fn parse_action(id: &str) -> Option<Action> { .. }
}
kiln::host!(Counter);                           // generates the Swift/Kotlin API (UniFFI)
```

## Layout

| Path | What |
|---|---|
| `kiln/` | the framework: `App` trait, `Ui` widgets, flex layout, geometry, pointer + swipe handling, clock/easing, agent API, headless CLI, `host!` macro |
| `examples/counter/` | smallest app (tabs, toggle) |
| `examples/todo/` | text field, scrolling list, filters, animated check-off |
| `examples/game2048/` | 2048 ported from `rust-core-demo`: rules unchanged, slide/pop/count-up animation from the Rust clock, swipes, saved best |
| `hosts/` | reference host views (`ContentView.swift`, `MainActivity.kt`): paint, pointer, keyboard; copy into a scaffolded project |
| `tools/uniffi-bindgen/` | bindgen runner for the generated Swift/Kotlin |

## Try it (no simulator)

```bash
cargo test                                                        # engine + both apps' flow tests
cargo run -q -p todo --bin todo-reflex -- -c "ls; do Toggle:1; do Filter:Active; ls; tap 100 160"
cargo run -q -p game2048 --bin game2048-reflex -- -c "swipe Left; swipe Up; ls"
```

This is the loop an agent uses: `ls` prints the JSON description (current `screen`, visible `texts`, available
`actions` with id, label, rect, and the app's `state`); `do <id>` performs an action (refused, with the list of what *is*
available, if it isn't on screen); `tap` / `drag` / `swipe` send real pointer events through hit-testing.

## On a device

`host!` generates `UiApp` (`resize`, `pointer`, `text_input`, `key`, `wants_keyboard`, `scene`, `images`,
`is_animating`, `describe`, `perform`, `run_command`, `agent_pump`). The host view in the `rust-core-mobile` skill (`--ui canvas`) works with any `kiln` app:
copy the example crate in place of the template's, point its `Cargo.toml` at `kiln`, build.

A running app takes commands from `<data dir>/agent-in.txt` and answers in `agent-out.txt`:

```bash
# iOS simulator
D="$(xcrun simctl get_app_container booted <bundle id> data)/Library/Application Support"
echo "do Toggle:1; ls" > "$D/agent-in.txt"; sleep 1; cat "$D/agent-out.txt"
# Android (quote so the redirect runs as the app, not as the shell user)
adb shell "run-as <package> sh -c 'echo \"do Toggle:1; ls\" > files/agent-in.txt'"
adb shell "run-as <package> cat files/agent-out.txt"
```

Verified on an iOS simulator and an Android emulator, each against `describe()`: the `todo` example (typing with the real
keyboards, scrolling, drag and fling) and `game2048` (real swipes, mid-animation frames). Earlier: the `todo` example builds and runs on an iOS simulator and an Android emulator, rendering identically; the JSON
state matched the screenshot on both, and a real touch on Android changed the filter.

## Design

- **Canvas, not native widgets.** Rust emits `RoundRect | Text | Image` commands in points; hosts only scale and paint.
  Wrapping is done in Rust with an approximate glyph width, so text metrics differ slightly per platform.
- **Immediate mode.** `view()` rebuilds the frame; a widget draws and registers its hit region in one call, so what is drawn and what is tappable cannot disagree.
- **Rust owns time.** `Cx::animate(ms)` / `Ui::animate_until`; hosts loop frames only while `is_animating()`. Agents' `describe`/`perform` fast-forward the clock, so tests never sleep.
- **Actions are the API.** Every action has a stable string id; `describe()` lists only actions that are really on screen. This is the agent interface, and humans use the same actions with their fingers.

## Text input

`ui.text_field(id, rect, &value, placeholder)`: the app owns the string and edits it in `App::on_input(field, Input, cx)`
(`Input::Text | Backspace | Submit`, `input.apply(&mut s)`); the runtime owns focus. Tapping a field focuses it, tapping empty
space dismisses. The host watches `wants_keyboard()`, shows the system keyboard through one hidden view
(iOS `UIKeyInput`, Android `InputConnection`) and forwards committed text and keys. The keyboard counts as a bottom
inset, so Rust lays out above it. Agents: `focus <field>`, `type <text>`, `key Backspace|Enter`; `describe()` lists `fields`
and `keyboard`. Limits for now: caret is always at the end (no selection, cursor moves, marked-text underline) and its
x position uses the approximate glyph width, so it can sit a few points off.

## Scrolling

`ui.scroll_area(id, rect, content_h, |ui, content_rect| ..)` clips (host `PushClip`/`PopClip`), shifts content by the
scroll offset and clips hit regions to the area; `ui.list(id, rect, row_h, count, |ui, i, row_rect| ..)` also builds only the
visible rows. The runtime owns offsets: drag past a 10 pt slop scrolls (and cancels the tap), release flings with
exponential decay (a pure function of the Rust clock, so agents fast-forward it), touching stops it, edges clamp
(no overscroll bounce yet). Vertical only. Agents: `describe()` lists `scrolls` (offset, max_offset, content/viewport
height) and `texts`/`actions` only include what is inside the clip; `scroll <area> <offset|top|bottom|by dy>` jumps.

## Safe area

`ui.viewport` is the whole view, `ui.safe` is the view minus every system inset, `ui.insets` holds the raw
values. `ui.safe_edges(Edges::TOP | Edges::RIGHT)` respects only the chosen edges (`Edges::VERTICAL`,
`HORIZONTAL`, `ALL`, `NONE`). For edge-to-edge lists give `scroll_area_padded` / `list_padded` the full-bleed
rect plus `pad_top` / `pad_bottom` (the insets): content scrolls under the bars but rests clear of them.

## Declarative layout

`kiln::layout` is flex-style layout (on [`taffy`](https://crates.io/crates/taffy), flexbox only) that ends in plain
`Rect`s, so agents write structure instead of rect math. Describe the screen with `column()` / `row()` / `spacer()` /
`item(key)` / `text(s, size)`, `.solve(area)` it, and pass `layout["key"]` to the same `Ui` widgets as before. Layout never
draws or registers hits, so a widget still draws and hits one rect and `describe()` still equals the pixels.

```rust
let l = column().pad(16.0).gap(12.0)                       // constraints down ...
    .child(item("title").h(40.0))
    .child(row().h(48.0).gap(8.0).child(item("field").grow(1.0)).child(item("add").w(80.0)))
    .child(item("list").grow(1.0))                         // ... takes what is left
    .child(item("footer").h(52.0))
    .solve(ui.safe);                                       // ... sizes up: rects in points
ui.text_field("new", l["field"], &draft, "What needs doing?");
ui.button(l["add"], "Add", ButtonKind::Primary, Action::Add);
ui.list("rows", l["list"], 64.0, n, |ui, i, r| ..);
```

Fixed `w`/`h`, `grow(n)` (like CSS `flex: n`), `min_*`/`max_*`, `gap`, `pad`/`pad_xy`/`insets`, `align` / `align_self`
(`Stretch` default), `justify` (`Start|Center|End|SpaceBetween|..`); `text(..)` nodes size and wrap from the same approximate
text measure as `ui.paragraph`. Children never shrink by default: on a small screen the `grow` item (a list) gets 0
and fixed controls keep their tappable size. Solve into `ui.safe` or `ui.safe_edges(..)`, or into `ui.viewport` with
`.insets(ui.insets)` on the root. Rects are not rounded. Keys are unique per tree (`layout["x"]` panics, listing the known keys,
on a typo). `counter` and `todo` use it. Cost: about 130-145 KB on a stripped, LTO, size-optimised arm64 library, and
roughly 13 µs per `todo` frame on a laptop.

## Roadmap (not built yet)

1. Scrolling extras: horizontal areas, overscroll bounce, wheel/trackpad, variable-height virtualized rows.
2. **Accessibility tree** from the same frame the agent API reads (VoiceOver / TalkBack), plus selectable text.
3. **Real text layout** (shaping, fonts, RTL): either host-measured callbacks or a Rust text engine.
4. **Navigation stack and transitions**, gestures (long press, pinch), haptics, system APIs via a plugin trait.
5. **CLI**: `kiln new`, `kiln dev` (rebuild + hot reload into a running app via the inbox), `kiln build ios|android`.
6. A native-widget escape hatch for things Rust should not draw.
