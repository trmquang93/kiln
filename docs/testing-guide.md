# Testing guide

How to run and test kiln apps without getting stuck. Code and tests are the source of truth; fix this page if it disagrees. Items marked "not exercised" were not run when this page was written.

## 1. Set up
- Rust toolchain on `PATH` (on this Mac: `export PATH="/opt/homebrew/opt/rustup/bin:$HOME/.cargo/bin:$PATH"`). Headless work needs nothing else: no simulator, no Xcode.
- Device runs need a project scaffolded by `skills/rust-core-mobile/scripts/scaffold.sh --ui canvas` (see its `SKILL.md` for prerequisites). Scaffold plus `cargo test` in the new crate, and the iOS/Android builds through `kiln` (section 7), were run.

## 2. Drive an app headless (the default way)
`cargo run -q -p <app> --bin <app>-reflex -- -c "cmd; cmd"` where `<app>` is `counter`, `todo` or `game2048`.
- Commands: `reflex --help` (source: `HELP` in `kiln/src/agent.rs`). `;` or newline separates commands; `\;` is a literal `;` in `type`.
- Options: `--size WxH` (default 393x852), `--insets T,L,B,R` (default 59,0,34,0), `--data-dir DIR`, `-f file`, or stdin.
- `ls` returns JSON: `screen`, `texts`, `actions` (id, label, rect), `fields`, `scrolls`, `keyboard`, `dark`, `state`. Assert on it, not on pictures.
- Pick tap points from an action's `rect` in `ls`; `do <id>` is the same action without hit-testing, `tap x y` exercises hit-testing.
- Text: `focus <field>`, `type <text>`, `key Enter|Backspace`. Scroll: `scroll <area> top|bottom|by dy|<offset>` (area ids are in `scrolls`).
- Landscape / small check: `--size 852x393 --insets 0,59,21,59` or `--size 320x568 --insets 20,0,0,0`.

## 3. Automated tests
- `cargo test` runs everything; `cargo test -p todo` one app; add a test name to run one.
- Flow tests use only `describe` / `perform` / pointer events (`examples/*/tests/flows.rs`); copy their `app()`, `ls()`, `ok()` helpers.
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
- If a simulator, emulator or device is not available, report "inconclusive", not "done".

## 7. The `kiln` CLI (scaffold, build, dev)
- Run it from the repo: `cargo run -q -p kiln-cli --bin kiln -- <args>`, or `cargo build -p kiln-cli` and use `target/debug/kiln`. `kiln <command> --help` lists flags. Add `--json` for one JSON object on stdout; tool output is on stderr; exit 0 ok, 1 failed, 2 usage.
- End-to-end check (verified: iOS simulator and Android build; Android install/launch/inbox not exercised): `cd $(mktemp -d) && kiln new demo && cd demo && kiln build ios && kiln build android`, then `(cd demo && cargo test)` for the generated flow tests. Scaffold outside the repo: inside it Cargo reports a workspace clash.
- `kiln dev ios --device <udid|name> --then "ls"` rebuilds, reinstalls, relaunches and returns the `ls` JSON; a Rust edit round trip took about 20 s on a warm simulator. Always pass `--device` when other simulators or devices are in use: without it kiln takes the only booted one, or refuses if there are several.
- `kiln build android` needs `android/gradlew` (the scaffold creates it when Gradle is installed), JDK 21 (found via `JAVA_HOME` or `java_home -v 21`) and the NDK; missing prerequisites are reported together in one error.

