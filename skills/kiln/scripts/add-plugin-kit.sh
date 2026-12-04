#!/usr/bin/env bash
# Adds the plugin channel's native side to a scaffolded kiln project: the KilnPluginKit (Swift package) and
# kiln-plugin-kit (Gradle module) copied in from this repo's hosts/, wired into project.yml and Gradle, plus
# kiln-plugins.toml, the generated KilnPlugins.swift / KilnPlugins.kt and the `// kiln:plugins` registration marker in
# the app's `fn plugins()`. Run after the names are filled in.
#   add-plugin-kit.sh <kiln-repo> <project-dir> <AppName> <bundle.id> <crate>
# Used by scaffold.sh (--ui canvas) and bench/scripts/make-kiln-host.sh. Skips the platform whose folder is missing.
set -euo pipefail
KILN="$1"; DEST="$2"; NAME="$3"; BUNDLE="$4"; CRATE="$5"

cat > "$DEST/kiln-plugins.toml" <<'TOML'
# Native halves linked into this app besides the built-ins (haptics, clipboard, a11y, open_url, share, lifecycle).
# Written by `kiln plugin add` (do not edit by hand); `kiln build` regenerates ios/<App>/KilnPlugins.swift and
# android/.../KilnPlugins.kt from it with skills/kiln/scripts/gen-plugins.py (see its header for the keys).
TOML

SWIFT=""; KOTLIN=""
if [ -d "$DEST/ios" ]; then
  rm -rf "$DEST/ios/KilnPluginKit"
  rsync -a --exclude .build "$KILN/hosts/ios/KilnPluginKit/" "$DEST/ios/KilnPluginKit/"
  python3 - "$DEST/ios/project.yml" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
if "KilnPluginKit" not in s:
    s = s.replace("# Separate target so the Rust build", "packages:\n  KilnPluginKit:\n    path: KilnPluginKit\n# Separate target so the Rust build", 1)
    s = s.replace("    dependencies:\n      - target: RustCore\n", "    dependencies:\n      - target: RustCore\n      - package: KilnPluginKit\n", 1)
    assert s.count("KilnPluginKit") == 3, "project.yml layout changed: patch add-plugin-kit.sh"
    open(p, "w").write(s)
PY
  SWIFT="$DEST/ios/$NAME/KilnPlugins.swift"
fi
if [ -d "$DEST/android" ]; then
  rm -rf "$DEST/android/kiln-plugin-kit"
  rsync -a --exclude build "$KILN/hosts/android/kiln-plugin-kit/" "$DEST/android/kiln-plugin-kit/"
  grep -q kiln-plugin-kit "$DEST/android/settings.gradle.kts" || printf 'include(":kiln-plugin-kit")\n' >> "$DEST/android/settings.gradle.kts"
  grep -q kiln-plugin-kit "$DEST/android/app/build.gradle.kts" \
    || sed -i '' 's|^dependencies {|dependencies {\n    implementation(project(":kiln-plugin-kit"))|' "$DEST/android/app/build.gradle.kts"
  KOTLIN="$DEST/android/app/src/main/kotlin/${BUNDLE//.//}/KilnPlugins.kt"
fi
# The registration point `kiln plugin add` appends `.with(..)` lines above (only for an app whose lib.rs has the App impl).
LIB="$DEST/$CRATE/src/lib.rs"
if [ -f "$LIB" ] && grep -q 'fn plugins(' "$LIB" && ! grep -q 'kiln:plugins' "$LIB"; then
  # The app already defines its own plugins(): injecting a second one would not compile, so leave lib.rs alone.
  echo "add-plugin-kit: $LIB already defines fn plugins() without the '// kiln:plugins' marker, so it was left unchanged." >&2
  echo "  Add the line '// kiln:plugins' as the last line inside the builder chain of that fn plugins() (below the .with(..) calls);" >&2
  echo "  \`kiln plugin add\` appends its .with(..) lines above it." >&2
elif [ -f "$LIB" ] && grep -q '    fn action_id(' "$LIB" && ! grep -q 'kiln:plugins' "$LIB"; then
  python3 - "$LIB" <<'PY'
import sys
p = sys.argv[1]
s = open(p).read()
block = """    /// The plugins this app uses. `kiln plugin add` appends `.with(..)` lines above the marker.
    fn plugins() -> kiln::Plugins {
        kiln::Plugins::builtin()
            // kiln:plugins
    }

"""
s = s.replace("    fn action_id(", block + "    fn action_id(", 1)
open(p, "w").write(s)
PY
fi
python3 "$KILN/skills/kiln/scripts/gen-plugins.py" --toml "$DEST/kiln-plugins.toml" --crate "$CRATE" --bundle "$BUNDLE" \
  ${SWIFT:+--swift "$SWIFT"} ${KOTLIN:+--kotlin "$KOTLIN"}
