#!/usr/bin/env bash
# Builds the native Compose baseline as a release APK (debug-signed) in /tmp/rustcanvas-bench/native-android.
# Needs the Gradle wrapper of a rustcanvas host made by make-rustcanvas-host.sh (so no wrapper jar is committed).
set -euo pipefail
REPO="$(cd "$(dirname "$0")/../.." && pwd)"
OUT="${1:-/tmp/rustcanvas-bench}/native-android"
WRAP="${GRADLE_WRAPPER_FROM:-/tmp/rustcanvas-bench/todo/android}"
rm -rf "$OUT"; mkdir -p "$OUT"
cp -R "$REPO/bench/native-android/." "$OUT/"
cp -R "$WRAP/gradle" "$WRAP/gradlew" "$OUT/"
cd "$OUT"
JAVA_HOME="$(/usr/libexec/java_home -v 21)" ./gradlew :app:assembleRelease --offline -q
ls "$OUT"/app/build/outputs/apk/release/*.apk
