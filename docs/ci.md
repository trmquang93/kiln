# CI

Workflow: [`.github/workflows/ci.yml`](../.github/workflows/ci.yml), on push to `main` and on every pull request. Headless only. Superseded runs of the same ref are cancelled; token is read-only, no secrets. (`mirror-kits.yml` is the separate kit-mirror workflow.)

| Job | Runner | Runs | Blocking |
| --- | --- | --- | --- |
| `rust` | ubuntu, macos | `cargo test --workspace --no-fail-fast` (386 tests at the time of writing) | yes |
| `fmt-clippy` | ubuntu | `cargo fmt --check`, `cargo clippy --workspace --all-targets` | no: main has ~1000 fmt diffs and ~95 clippy warnings; flip to blocking (drop `continue-on-error`, add `-D warnings`) once clean |
| `swift-kit` | macos | `swift build`, `swift test` in `hosts/ios/RustCanvasPluginKit` (core files build on macOS) | yes |
| `android-kit` | ubuntu | `./gradlew assembleDebug` on the Android kit laid out like the mirror (`scripts/kit-overlay/android` settings + wrapper) | yes |

## Same commands locally
```bash
cargo test --workspace --no-fail-fast
cargo fmt --check
cargo clippy --workspace --all-targets
(cd hosts/ios/RustCanvasPluginKit && swift build && swift test)
kit=$(mktemp -d) && cp -R hosts/android/rustcanvas-plugin-kit/. "$kit" && cp -R scripts/kit-overlay/android/{gradle,gradlew,settings.gradle.kts} "$kit" && (cd "$kit" && ./gradlew assembleDebug)
```
The Android build needs JDK 21 and the Android SDK (`ANDROID_HOME`, platform 36).

## Not covered
- iOS simulator or device runs, the reference iOS host and the iOS app build (`rustcanvas build ios`).
- Android emulator or device runs, the reference Android host, the NDK app build (`rustcanvas build android`), Android unit tests (the kit has none yet).
- Benchmarks (`bench/`) and device perf harnesses.
- Kit mirroring (`mirror-kits.yml`, `scripts/test-mirror-kits.sh`).
- Windows.

See `docs/testing-guide.md` for the device recipes.
