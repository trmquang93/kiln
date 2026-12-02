# Codebase map

Where things live and which test guards them. Code and tests are the source of truth; fix this page if it disagrees.

## kiln/src
| Path | Role |
| --- | --- |
| `app.rs` | `App` trait, `Cx` (animation requests), `Env` |
| `ui.rs` | immediate-mode `Ui`: draw commands + hit regions, widgets, scroll areas, lists, safe-area helpers |
| `runtime.rs` | `Runtime<A>`: frame build, pointer/swipe/scroll/keyboard handling, clock, `describe`/`perform` |
| `agent.rs` | agent command parser, JSON replies, inbox-file pump (`agent-in.txt` / `agent-out.txt`) |
| `text.rs` | text engine: shaped measure, wrap (UAX #14), bidi, glyph placement; `FontSource`, `TextEngine`, `measure` / `wrap` for the current app (cargo feature `shaping` = `swash` + `unicode-bidi`, else approximate); `App::fonts()`, `Runtime::set_fonts` |
| `render.rs` | headless PNG renderer (`render` cargo feature: `tiny-skia` + `fontdue`; draws the glyphs `text.rs` shaped; fonts come from `App::fonts()` or the project's `assets/fonts/`, test font in `kiln/testdata/fonts/`); `Runtime::screenshot`, the `screenshot` agent command |
| `cli.rs` | headless `reflex` driver, `cli::run::<App>()` |
| `draw.rs`, `geom.rs`, `anim.rs`, `theme.rs` | draw commands and input types; rects, insets, edges; easing; colours |
| `lib.rs` | re-exports and the `host!` macro that generates the UniFFI `UiApp` surface |

## Elsewhere
| Path | Role |
| --- | --- |
| `examples/counter`, `todo`, `game2048` | sample apps; `game2048/src/game.rs` holds the rules separately from the UI |
| `hosts/ios/ContentView.swift`, `hosts/android/MainActivity.kt` | canvas host views (paint, pointer, keyboard) |
| `skills/rust-core-mobile/` | scaffold script + native templates; canvas mode copies from `examples/counter` and `hosts/` |
| `bench/src/main.rs` | headless frame-cost benchmark; `bench/ios-perf`, `native-*`, `scripts/` are device harnesses |
| `tools/kiln-cli` | the `kiln` binary: `new` (shells out to `skills/.../scaffold.sh`), `build`, `dev`, `agent`; `project.rs` reads a scaffolded project, `proc.rs` runs tools, `agent.rs` is the inbox client |
| `tools/uniffi-bindgen` | bindgen runner for generated Swift/Kotlin |

## Which test guards what
| Area | Test |
| --- | --- |
| widgets, approximate wrap | `#[cfg(test)]` in `kiln/src/ui.rs` |
| text engine: kerning, wrap, bidi order, fallback glyphs, font hand-over | `#[cfg(test)]` in `kiln/src/text.rs`, flows in `kiln/tests/text_flows.rs` (describe/perform, pixels, small and landscape) |
| pointer, scroll, runtime | `#[cfg(test)]` in `kiln/src/runtime.rs` |
| renderer: pixels of round rects, clips, text, tinted images | `#[cfg(test)]` in `kiln/src/render.rs` |
| `screenshot` against `describe()`, small/landscape sizes | `screenshot_*` tests in `examples/<app>/tests/flows.rs` |
| agent command parsing | `#[cfg(test)]` in `kiln/src/agent.rs` |
| `kiln` CLI arg parsing, name derivation, project detection | `#[cfg(test)]` in `tools/kiln-cli/src/*.rs` (the build/dev/agent steps need Xcode/Gradle: see testing-guide §7) |
| each app's flows, small/landscape layout, inbox file | `examples/<app>/tests/flows.rs` |
