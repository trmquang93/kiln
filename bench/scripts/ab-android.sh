#!/usr/bin/env bash
# Interleaved A/B on one device: round r runs rustcanvas then native (order swapped every round), so slow
# drifts of the phone (thermal state, CPU/GPU governor) hit both implementations equally.
#   ab-android.sh <todo|game2048> <W1..W5> [rounds=5] [top-dp] [out]
# Env: ANDROID_SERIAL picks the device. Each call warms up once and records one run.
set -uo pipefail
cd "$(dirname "$0")/../.."
APP="$1"; W="$2"; ROUNDS="${3:-5}"; TOP="${4:-49}"; OUT="${5:-bench/results}"
for r in $(seq 1 "$ROUNDS"); do
  if [ $((r % 2)) -eq 1 ]; then order="rustcanvas native"; else order="native rustcanvas"; fi
  for impl in $order; do
    python3 bench/scripts/perf_android.py "$APP" "$impl" "$W" --runs 1 --run-start "$r" --top-dp "$TOP" --out "$OUT"
  done
done
