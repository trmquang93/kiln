#!/usr/bin/env bash
# Interleaved A/B touch-latency rounds on one Android device (see touch_android.py): round r records rustcanvas then
# native (order swapped every round), so the phone's throttling hits both alike.
#   ab-touch-android.sh [todo|game2048] [rounds=5] [taps=30] [out=bench/results]
# Env: ANDROID_SERIAL picks the device.
set -uo pipefail
cd "$(dirname "$0")/../.."
APP="${1:-todo}"; ROUNDS="${2:-5}"; TAPS="${3:-30}"; OUT="${4:-bench/results}"
for r in $(seq 1 "$ROUNDS"); do
  if [ $((r % 2)) -eq 1 ]; then order="rustcanvas native"; else order="native rustcanvas"; fi
  for impl in $order; do
    python3 bench/scripts/touch_android.py "$APP" "$impl" --run "$r" --taps "$TAPS" --out "$OUT"
  done
done
