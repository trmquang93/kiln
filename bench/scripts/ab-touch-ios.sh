#!/usr/bin/env bash
# Interleaved A/B touch-latency rounds on one iOS device or simulator (see touch_ios.py): round r runs rustcanvas then
# native (order swapped every round).
#   ab-touch-ios.sh UDID [rounds=5] [out=bench/results]
set -uo pipefail
cd "$(dirname "$0")/../.."
UDID="${1:?usage: ab-touch-ios.sh UDID [rounds] [out]}"; ROUNDS="${2:-5}"; OUT="${3:-bench/results}"
for r in $(seq 1 "$ROUNDS"); do
  if [ $((r % 2)) -eq 1 ]; then order="rustcanvas native"; else order="native rustcanvas"; fi
  for impl in $order; do
    python3 bench/scripts/touch_ios.py todo "$impl" --udid "$UDID" --run "$r" --out "$OUT"
  done
done
