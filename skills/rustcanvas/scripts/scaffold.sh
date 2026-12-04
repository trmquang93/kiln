#!/usr/bin/env bash
# Scaffold an iOS (SwiftUI) + Android (Compose) project with a shared Rust core (UniFFI).
#
#   scaffold.sh --name MyApp --bundle-id com.acme.myapp --crate my_core --dest ~/Projects/MyApp \
#               [--no-ios] [--no-android] [--ui native|canvas]
#
#   --name       App name, PascalCase identifier (e.g. MyApp). Used for the Xcode target and Swift types.
#   --bundle-id  iOS bundle id and Android applicationId/package (lowercase, dots, e.g. com.acme.myapp).
#   --crate      Rust crate name, snake_case (e.g. my_core). Swift module is <crate>FFI, Kotlin package uniffi.<crate>.
#   --dest       Destination directory; must be missing or empty.
#   --ui         native (default): SwiftUI/Compose screens over a Rust logic core.
#                canvas: ONE canvas view per host; Rust owns layout, input, state and drawing, plus the
#                agent API (describe/perform), a headless `reflex` CLI and flow tests.
set -euo pipefail

die() { echo "error: $*" >&2; exit 1; }
# In-place sed that works with both BSD (macOS) and GNU (Linux) sed: `sed -i ''` is BSD-only. Last argument is the file.
sedi() { local f="${!#}" t; t="$(mktemp)" && sed "${@:1:$#-1}" "$f" > "$t" && cat "$t" > "$f"; local rc=$?; rm -f "$t"; return $rc; }
usage() { sed -n '2,14p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }

NAME=""; BUNDLE=""; CRATE=""; DEST=""; IOS=1; ANDROID=1; UI=native
while [ $# -gt 0 ]; do
  case "$1" in
    --name) NAME="${2:-}"; shift 2 ;;
    --bundle-id) BUNDLE="${2:-}"; shift 2 ;;
    --crate) CRATE="${2:-}"; shift 2 ;;
    --dest) DEST="${2:-}"; shift 2 ;;
    --ui) UI="${2:-}"; shift 2 ;;
    --no-ios) IOS=0; shift ;;
    --no-android) ANDROID=0; shift ;;
    -h|--help) usage ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
done

[ -n "$NAME" ] && [ -n "$BUNDLE" ] && [ -n "$CRATE" ] && [ -n "$DEST" ] || usage
[[ "$NAME" =~ ^[A-Z][A-Za-z0-9]*$ ]] || die "--name must be PascalCase letters/digits (got '$NAME')"
[[ "$BUNDLE" =~ ^[a-z][a-z0-9]*(\.[a-z][a-z0-9]*)+$ ]] || die "--bundle-id must be lowercase dotted, e.g. com.acme.myapp (got '$BUNDLE')"
[[ "$CRATE" =~ ^[a-z][a-z0-9_]*$ ]] || die "--crate must be snake_case (got '$CRATE')"
[ "$UI" = native ] || [ "$UI" = canvas ] || die "--ui must be native or canvas (got '$UI')"
[ "$IOS" = 1 ] || [ "$ANDROID" = 1 ] || die "nothing to generate (--no-ios and --no-android)"
if [ -e "$DEST" ] && [ -n "$(ls -A "$DEST" 2>/dev/null)" ]; then die "destination is not empty: $DEST"; fi

SRC="$(cd "$(dirname "$0")/../templates" && pwd)"
BUNDLE_PATH="${BUNDLE//.//}"

mkdir -p "$DEST"
DEST="$(cd "$DEST" && pwd)"
cp -R "$SRC/." "$DEST/"
mv "$DEST/gitignore" "$DEST/.gitignore"

# canvas: the app is a rustcanvas app. Nothing about the framework is stored in this skill; the starter app,
# its flow tests, the reflex CLI and the host views are copied from the rustcanvas repo at scaffold time.
if [ "$UI" = canvas ]; then
  # rustcanvas checkout: $RUSTCANVAS, else the repo this skill ships in (<rustcanvas>/skills/rustcanvas)
  if [ -z "${RUSTCANVAS:-}" ]; then
    SELF="$(readlink -f "$0" 2>/dev/null || echo "$0")"
    RUSTCANVAS="$(cd "$(dirname "$SELF")/../../.." 2>/dev/null && pwd)"
  fi
  [ -f "$RUSTCANVAS/rustcanvas/Cargo.toml" ] && [ -f "$RUSTCANVAS/examples/counter/src/lib.rs" ] && [ -f "$RUSTCANVAS/hosts/ios/ContentView.swift" ] \
    || die "rustcanvas repo not found at '$RUSTCANVAS': clone it and run with RUSTCANVAS=<path to rustcanvas checkout>"
  RUSTCANVAS="$(cd "$RUSTCANVAS" && pwd)"
  C="$RUSTCANVAS/examples/counter"
  mkdir -p "$DEST/__CRATE__/src/bin" "$DEST/__CRATE__/tests"
  # app + reflex CLI + flow tests: the counter example, with its crate name replaced
  cp "$C/src/lib.rs" "$DEST/__CRATE__/src/lib.rs"
  cp "$C/src/bin/reflex.rs" "$DEST/__CRATE__/src/bin/reflex.rs"
  cp "$C/tests/flows.rs" "$DEST/__CRATE__/tests/flows.rs"
  # font for the headless `screenshot` (a project resource: swap in your own .ttf/.otf)
  mkdir -p "$DEST/__CRATE__/assets" && cp -R "$C/assets/fonts" "$DEST/__CRATE__/assets/fonts"
  for f in "$DEST/__CRATE__/src/bin/reflex.rs" "$DEST/__CRATE__/tests/flows.rs"; do
    sedi -e 's/counter::/__CRATE__::/g' -e 's/counter-reflex/reflex/g' -e 's/-p counter --bin //g' "$f"
  done
  cat > "$DEST/__CRATE__/Cargo.toml" <<EOF
[package]
name = "__CRATE__"
version = "0.1.0"
edition = "2021"

[lib]
name = "__CRATE__"
crate-type = ["staticlib", "cdylib", "lib"]

[[bin]]
name = "uniffi-bindgen"
path = "src/bin/uniffi-bindgen.rs"

[[bin]]
name = "reflex"
path = "src/bin/reflex.rs"

[features]
# the screenshot command in the reflex CLI (headless PNG renderer). The build scripts pass --no-default-features so the app does not carry it.
default = ["render"]
render = ["rustcanvas/render"]

[dependencies]
rustcanvas = { path = "$RUSTCANVAS/rustcanvas" }
serde_json = "1"
uniffi = { version = "0.29", features = ["cli"] }

[profile.release]
opt-level = "s"
lto = true
strip = true
EOF
  # host views (one canvas view per platform); placeholders are substituted below
  [ "$IOS" = 1 ] && cp "$RUSTCANVAS/hosts/ios/ContentView.swift" "$DEST/ios/__APP_NAME__/ContentView.swift"
  [ "$ANDROID" = 1 ] && cp "$RUSTCANVAS/hosts/android/MainActivity.kt" "$DEST/android/app/src/main/kotlin/__BUNDLE_PATH__/MainActivity.kt"
  # the same font in each app bundle: the host views register it and hand it to Rust (system font if absent)
  [ "$IOS" = 1 ] && mkdir -p "$DEST/ios/__APP_NAME__/Fonts" && cp "$C"/assets/fonts/*.otf "$DEST/ios/__APP_NAME__/Fonts/"
  [ "$ANDROID" = 1 ] && mkdir -p "$DEST/android/app/src/main/assets/fonts" && cp "$C"/assets/fonts/*.otf "$DEST/android/app/src/main/assets/fonts/"
  mkdir -p "$DEST/scripts" && cp "$SRC/../scripts/fetch-icons.sh" "$DEST/scripts/fetch-icons.sh"
fi
[ "$IOS" = 1 ] || rm -rf "$DEST/ios" "$DEST/build-ios.sh"
[ "$ANDROID" = 1 ] || rm -rf "$DEST/android" "$DEST/build-android.sh"
chmod +x "$DEST"/build-*.sh 2>/dev/null || true

# 1) Android package directory: kotlin/__BUNDLE_PATH__ -> kotlin/com/acme/myapp
if [ -d "$DEST/android/app/src/main/kotlin/__BUNDLE_PATH__" ]; then
  K="$DEST/android/app/src/main/kotlin"
  mkdir -p "$K/$BUNDLE_PATH"
  mv "$K/__BUNDLE_PATH__"/* "$K/$BUNDLE_PATH/"
  rmdir "$K/__BUNDLE_PATH__"
fi

# 2) Contents
grep -rIl '__[A-Z_]*__' "$DEST" 2>/dev/null | while read -r f; do
  sedi -e "s/__APP_NAME__/$NAME/g" -e "s/__BUNDLE_ID__/$BUNDLE/g" -e "s/__CRATE__/$CRATE/g" "$f"
done

# 3) Names (deepest first)
find "$DEST" -depth -name '*__*__*' | while read -r p; do
  base="$(basename "$p")"
  new="$(echo "$base" | sed -e "s/__APP_NAME__/$NAME/g" -e "s/__CRATE__/$CRATE/g")"
  [ "$base" = "$new" ] || mv "$p" "$(dirname "$p")/$new"
done

# 3b) canvas: the plugin channel's native side (RustCanvasPluginKit + rustcanvas-plugin-kit, rustcanvas-plugins.toml, generated RustCanvasPlugins.*)
if [ "$UI" = canvas ]; then
  "$RUSTCANVAS/skills/rustcanvas/scripts/add-plugin-kit.sh" "$RUSTCANVAS" "$DEST" "$NAME" "$BUNDLE" "$CRATE"
fi

# 4) Gradle wrapper (best effort): needs any Gradle install or cached distribution
if [ "$ANDROID" = 1 ]; then
  GRADLE="$(command -v gradle || ls -d "$HOME"/.gradle/wrapper/dists/gradle-*-bin/*/gradle-*/bin/gradle 2>/dev/null | tail -1 || true)"
  if [ -n "$GRADLE" ]; then
    JAVA_HOME="${JAVA_HOME:-$(/usr/libexec/java_home -v 21 2>/dev/null || true)}" \
      "$GRADLE" -p "$DEST/android" wrapper --gradle-version 8.13 --quiet >/dev/null 2>&1 \
      && echo "gradle wrapper: created" || echo "gradle wrapper: skipped (run 'gradle wrapper' in android/)"
  else
    echo "gradle wrapper: skipped (no Gradle found; run 'gradle wrapper' in android/ or open in Android Studio)"
  fi
fi

cat <<EOF

Created: $DEST   (app $NAME, id $BUNDLE, crate $CRATE, ui $UI)
Next:
  cd $DEST/$CRATE && cargo test                 # logic, ~1 s after the first build
$( [ "$IOS" = 1 ] && echo "  cd $DEST/ios && xcodegen generate             # builds Rust + bindings first, then the Xcode project" )
$( [ "$IOS" = 1 ] && echo "  open $DEST/ios/$NAME.xcodeproj" )
$( [ "$ANDROID" = 1 ] && echo "  cd $DEST/android && ./gradlew :app:assembleDebug   # or open android/ in Android Studio" )
$( [ "$UI" = canvas ] && echo "  cd $DEST/$CRATE && cargo run -q --bin reflex -- -c \"ls; do Increment; ls\"   # drive the UI headlessly" )
EOF
