#!/usr/bin/env bash
# Checks which remote URLs scripts/mirror-kits.sh resolves (no network, nothing pushed): scripts/test-mirror-kits.sh
set -euo pipefail
cd "$(dirname "$0")/.."
fail=0
check() { # check <name> <expected output> <env...>
  local name="$1" want="$2"; shift 2
  local got; got="$(env -u MIRROR_IOS_URL -u MIRROR_ANDROID_URL -u MIRROR_IOS_SSH_HOST -u MIRROR_ANDROID_SSH_HOST "$@" scripts/mirror-kits.sh --print-remotes)"
  if [ "$got" = "$want" ]; then echo "ok   $name"; else echo "FAIL $name"; echo "  want: $want"; echo "  got:  $got"; fail=1; fi
}
check "default is https" \
"ios     https://github.com/trmquang93/RustCanvasPluginKit.git
android https://github.com/trmquang93/RustCanvasPluginKit-Android.git"
check "CI: one ssh alias per mirror (one deploy key per repo)" \
"ios     git@github-kit-ios:trmquang93/RustCanvasPluginKit.git
android git@github-kit-android:trmquang93/RustCanvasPluginKit-Android.git" \
  MIRROR_IOS_SSH_HOST=github-kit-ios MIRROR_ANDROID_SSH_HOST=github-kit-android
check "explicit URL wins over the alias" \
"ios     file:///tmp/ios.git
android git@github-kit-android:trmquang93/RustCanvasPluginKit-Android.git" \
  MIRROR_IOS_URL=file:///tmp/ios.git MIRROR_IOS_SSH_HOST=github-kit-ios MIRROR_ANDROID_SSH_HOST=github-kit-android
exit $fail
