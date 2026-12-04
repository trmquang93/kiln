#!/usr/bin/env bash
# Adds the plugin channel's native side to a scaffolded rustcanvas project: the RustCanvasPluginKit (Swift package) and
# rustcanvas-plugin-kit (Gradle module) copied in from this repo's hosts/, wired into project.yml and Gradle, plus
# rustcanvas-plugins.toml, the generated RustCanvasPlugins.swift / RustCanvasPlugins.kt and the `// rustcanvas:plugins` registration marker in
# the app's `fn plugins()`. Run after the names are filled in.
#   add-plugin-kit.sh <rustcanvas-repo> <project-dir> <AppName> <bundle.id> <crate>
# Used by scaffold.sh (--ui canvas) and bench/scripts/make-rustcanvas-host.sh. Skips the platform whose folder is missing.
# In-place sed that works with both BSD (macOS) and GNU (Linux) sed: `sed -i ''` is BSD-only. Last argument is the file.
sedi() { local f="${!#}" t; t="$(mktemp)" && sed "${@:1:$#-1}" "$f" > "$t" && cat "$t" > "$f"; local rc=$?; rm -f "$t"; return $rc; }
set -euo pipefail
RUSTCANVAS="$1"; DEST="$2"; NAME="$3"; BUNDLE="$4"; CRATE="$5"

cat > "$DEST/rustcanvas-plugins.toml" <<'TOML'
# Native halves linked into this app besides the built-ins (haptics, clipboard, a11y, open_url, share, lifecycle).
# Written by `rustcanvas plugin add` (do not edit by hand); `rustcanvas build` regenerates ios/<App>/RustCanvasPlugins.swift and
# android/.../RustCanvasPlugins.kt from it with skills/rustcanvas/scripts/gen-plugins.py (see its header for the keys).
TOML

SWIFT=""; KOTLIN=""
if [ -d "$DEST/ios" ]; then
  rm -rf "$DEST/ios/RustCanvasPluginKit"
  rsync -a --exclude .build "$RUSTCANVAS/hosts/ios/RustCanvasPluginKit/" "$DEST/ios/RustCanvasPluginKit/"
  python3 - "$DEST/ios/project.yml" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
if "RustCanvasPluginKit" not in s:
    s = s.replace("# Separate target so the Rust build", "packages:\n  RustCanvasPluginKit:\n    path: RustCanvasPluginKit\n# Separate target so the Rust build", 1)
    s = s.replace("    dependencies:\n      - target: RustCore\n", "    dependencies:\n      - target: RustCore\n      - package: RustCanvasPluginKit\n", 1)
    assert s.count("RustCanvasPluginKit") == 3, "project.yml layout changed: patch add-plugin-kit.sh"
    open(p, "w").write(s)
PY
  SWIFT="$DEST/ios/$NAME/RustCanvasPlugins.swift"
fi
if [ -d "$DEST/android" ]; then
  rm -rf "$DEST/android/rustcanvas-plugin-kit"
  rsync -a --exclude build "$RUSTCANVAS/hosts/android/rustcanvas-plugin-kit/" "$DEST/android/rustcanvas-plugin-kit/"
  grep -q rustcanvas-plugin-kit "$DEST/android/settings.gradle.kts" || printf 'include(":rustcanvas-plugin-kit")\n' >> "$DEST/android/settings.gradle.kts"
  grep -q rustcanvas-plugin-kit "$DEST/android/app/build.gradle.kts" \
    || sedi 's|^dependencies {|dependencies {\n    implementation(project(":rustcanvas-plugin-kit"))|' "$DEST/android/app/build.gradle.kts"
  KOTLIN="$DEST/android/app/src/main/kotlin/${BUNDLE//.//}/RustCanvasPlugins.kt"
fi
# The registration point `rustcanvas plugin add` appends `.with(..)` lines above (only for an app whose lib.rs has the App impl).
LIB="$DEST/$CRATE/src/lib.rs"
if [ -f "$LIB" ] && grep -q 'fn plugins(' "$LIB" && ! grep -q 'rustcanvas:plugins' "$LIB"; then
  # The app already defines its own plugins(): injecting a second one would not compile, so leave lib.rs alone.
  echo "add-plugin-kit: $LIB already defines fn plugins() without the '// rustcanvas:plugins' marker, so it was left unchanged." >&2
  echo "  Add the line '// rustcanvas:plugins' as the last line inside the builder chain of that fn plugins() (below the .with(..) calls);" >&2
  echo "  \`rustcanvas plugin add\` appends its .with(..) lines above it." >&2
elif [ -f "$LIB" ] && grep -q '    fn action_id(' "$LIB" && ! grep -q 'rustcanvas:plugins' "$LIB"; then
  python3 - "$LIB" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
block = """    /// The plugins this app uses. `rustcanvas plugin add` appends `.with(..)` lines above the marker.
    fn plugins() -> rustcanvas::Plugins {
        rustcanvas::Plugins::builtin()
            // rustcanvas:plugins
    }

"""
s = s.replace("    fn action_id(", block + "    fn action_id(", 1)
open(p, "w").write(s)
PY
fi
python3 "$RUSTCANVAS/skills/rustcanvas/scripts/gen-plugins.py" --toml "$DEST/rustcanvas-plugins.toml" --crate "$CRATE" --bundle "$BUNDLE" \
  ${SWIFT:+--swift "$SWIFT"} ${KOTLIN:+--kotlin "$KOTLIN"}
