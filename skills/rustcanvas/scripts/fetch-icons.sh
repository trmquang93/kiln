#!/usr/bin/env bash
# Downloads the app's icons from the Iconify API (https://iconify.design) and converts them to
# white-on-transparent PNGs in __CRATE__/assets/icons/png/. The app draws them as template
# images and tints them with the theme color, so the PNG color does not matter.
#
# Same method as the ios-icon-gen skill: curl (SVG) + sips (SVG -> PNG, built into macOS).
#
# Usage: scripts/fetch-icons.sh
# To change an icon: edit its id below (find ids with Iconify search), re-run, rebuild.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/__CRATE__/assets/icons/png"
SIZE=96   # px; icons are drawn up to ~28 pt, i.e. 84 px on a 3x screen

# <collection>:<icon>  -> saved as <icon>.png (Icon::name() in __CRATE__/src (your icons module))
ICONS=(
  lucide:plus
  lucide:minus
  lucide:settings
)

mkdir -p "$OUT"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
for id in "${ICONS[@]}"; do
  collection="${id%%:*}"; name="${id#*:}"
  curl -sf "https://api.iconify.design/${collection}/${name}.svg?width=${SIZE}&height=${SIZE}&color=%23FFFFFF" -o "$TMP/$name.svg" \
    || { echo "ERROR: icon '$id' not found" >&2; exit 1; }
  sips -s format png "$TMP/$name.svg" --out "$OUT/$name.png" >/dev/null
  echo "$name.png"
done
