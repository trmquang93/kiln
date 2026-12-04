#!/usr/bin/env bash
# Runs the whole measurement matrix, one cell at a time (never in parallel: the numbers would interfere).
#   run-all.sh android|ios [udid]
set -uo pipefail
cd "$(dirname "$0")/../.."
PLATFORM="${1:?android|ios}"; UDID="${2:-}"
cells=("todo W1" "todo W2" "todo W3" "todo W5" "game2048 W4" "game2048 W5")
for cell in "${cells[@]}"; do
  set -- $cell
  for impl in rustcanvas native; do
    if [ "$PLATFORM" = android ]; then python3 bench/scripts/perf_android.py "$1" "$impl" "$2" ${TOP_DP:+--top-dp $TOP_DP}
    else python3 bench/scripts/perf_ios.py "$1" "$impl" "$2" --udid "$UDID"; fi
  done
done
echo "RUN-ALL-DONE $PLATFORM"
