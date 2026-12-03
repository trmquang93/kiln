#!/usr/bin/env bash
# Builds the release iOS-simulator app and the release Android APK of a kiln host made by make-kiln-host.sh.
#   build-kiln-host.sh <todo|game2048|counter|plugin_demo|native_widget|native> [ios|android|both] [dest-root]
set -euo pipefail
CRATE="${1:?usage: build-kiln-host.sh <todo|game2048|counter|plugin_demo|native_widget|native> [ios|android|both] [dest-root]}"
WHAT="${2:-both}"
ROOT="${3:-/tmp/kiln-bench}"
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
case "$CRATE" in todo) NAME=KilnTodo ;; game2048) NAME=KilnGame ;; counter) NAME=KilnCounter ;; plugin_demo) NAME=KilnPluginDemo ;; native_widget) NAME=KilnNativeWidget ;; native|native_app) NAME=KilnNative; CRATE=native_app ;; *) exit 2 ;; esac
D="$ROOT/$CRATE"
if [ "$WHAT" != android ]; then
  ( cd "$D/ios" && xcodegen generate >/dev/null \
    && xcodebuild -project "$NAME.xcodeproj" -scheme "$NAME" -configuration Release -sdk iphonesimulator \
         -destination 'generic/platform=iOS Simulator' ARCHS=arm64 ONLY_ACTIVE_ARCH=YES -derivedDataPath "$D/dd" build -quiet )
  echo "ios app: $(ls -d "$D"/dd/Build/Products/Release-iphonesimulator/*.app)"
fi
if [ "$WHAT" != ios ]; then
  ( cd "$D/android" && JAVA_HOME="$(/usr/libexec/java_home -v 21)" ./gradlew :app:assembleRelease --offline -q )
  echo "android apk: $(ls "$D"/android/app/build/outputs/apk/release/*.apk)"
fi
