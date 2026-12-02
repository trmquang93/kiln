# Benchmark report (simulator / emulator)

Release builds, 5 runs per cell after one warm-up. Values are median (min-max). Simulator and emulator numbers are
relative only; real devices are phase 4. Raw runs: `bench/results/runs/`.

## Android emulator (dumpsys gfxinfo, /proc CPU, PSS)

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 86.9 (86.8-95.3) | 0.6 (0.3-1.4) | 144.78x |
| todo | W2 | p50 | 18.0 (18.0-18.0) | 18.0 (18.0-18.0) | 1.00x |
| todo | W2 | p95 | 22.0 (21.0-22.0) | 21.0 (21.0-22.0) | 1.05x |
| todo | W2 | cpu | 13.0 (12.9-13.3) | 26.0 (25.2-26.3) | 0.50x |
| todo | W2 | rss | 37.9 (37.7-38.0) | 42.9 (40.9-43.2) | 0.88x |
| todo | W3 | janky | 50.5 (49.5-52.8) | 17.0 (15.2-17.4) | 2.97x |
| todo | W3 | p95 | 22.0 (21.0-22.0) | 21.0 (21.0-22.0) | 1.05x |
| todo | W3 | cpu | 6.7 (6.5-7.2) | 10.2 (9.7-10.6) | 0.66x |
| todo | W3 | rss | 39.1 (39.0-39.2) | 39.1 (39.0-39.2) | 1.00x |
| todo | W1 | cpu | 0.5 (0.5-0.5) | 0.0 (0.0-0.1) | - |
| todo | W1 | rss | 31.3 (31.2-31.3) | 34.7 (34.6-34.7) | 0.90x |
| game2048 | W4 | janky | 99.6 (98.8-100.0) | 5.6 (5.5-5.8) | 17.92x |
| game2048 | W4 | p50 | 19.0 (19.0-19.0) | 19.0 (19.0-19.0) | 1.00x |
| game2048 | W4 | p95 | 22.0 (22.0-23.0) | 22.0 (22.0-22.0) | 1.00x |
| game2048 | W4 | frames | 260.0 (260.0-260.0) | 432.0 (417.0-434.0) | 0.60x |
| game2048 | W4 | cpu | 11.6 (11.4-12.2) | 15.5 (15.0-15.6) | 0.75x |
| game2048 | W4 | rss | 37.3 (37.1-37.5) | 35.9 (35.8-35.9) | 1.04x |
| todo | W5 | cold | 99.0 (94.0-101.0) | 113.0 (107.0-117.0) | 0.88x |
| game2048 | W5 | cold | 99.0 (96.0-102.0) | 102.0 (96.0-109.0) | 0.97x |

## iOS simulator (XCUITest metrics)

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W1 | cputime | 2.29 (2.26-2.32) | 2.33 (2.32-2.34) | 0.98x |
| todo | W1 | mem | 24.71 (24.58-24.74) | 27.51 (27.46-27.67) | 0.90x |
| todo | W2 | clock | 18.64 (18.63-18.77) | 38.39 (37.57-38.66) | 0.49x |
| todo | W2 | cputime | 7.95 (7.72-8.11) | 6.05 (5.96-6.11) | 1.31x |
| todo | W2 | cycles | 21247.11 (21121.57-21880.33) | 15729.89 (15565.31-15827.51) | 1.35x |
| todo | W2 | mem | 27.94 (27.81-28.00) | 29.75 (29.67-29.76) | 0.94x |
| todo | W3 | clock | 7.85 (7.83-7.96) | 7.66 (7.59-7.77) | 1.02x |
| todo | W3 | cputime | 3.11 (3.10-3.15) | 3.54 (3.53-3.58) | 0.88x |
| todo | W3 | mem | 30.29 (30.26-30.56) | 36.02 (35.92-36.10) | 0.84x |
| game2048 | W4 | clock | 20.25 (20.22-20.30) | 20.29 (20.22-20.38) | 1.00x |
| game2048 | W4 | cputime | 5.94 (5.86-6.01) | 5.07 (5.00-5.14) | 1.17x |
| game2048 | W4 | mem | 28.21 (28.15-28.43) | 27.71 (27.52-27.86) | 1.02x |
| todo | W5 | launch | 1735.07 (1732.74-1743.94) | 1776.40 (1750.95-1785.52) | 0.98x |
| game2048 | W5 | launch | 1728.27 (1704.90-1735.11) | 1715.17 (1712.47-1731.20) | 1.01x |

## Headless Rust frame build

| app | workload | p50 us | p99 us | max us |
|---|---|---|---|---|
| game2048 | W4-slide | 0.58 | 0.67 | 5.8 |
| todo | W1-idle | 1.12 | 1.33 | 10.2 |
| todo | W2-fling | 2.33 | 2.50 | 11.4 |
| todo | W3-interact | 2.17 | 2.71 | 43.0 |

## Reading these numbers

- Headless: Rust builds a frame in 0.6-2.7 us p99, far under the 2 ms limit. Rust is not the bottleneck.
- iOS simulator W2: `clock` differs because XCUITest waits for the native list's fling momentum to settle (38 s vs 19 s); kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.
- iOS simulator has no frame-pacing data (XCTHitchMetric needs iOS 26+ and a real device), so hitch/dropped-frame thresholds are judged in phase 4.
- Android jank: kiln misses the 16.7 ms frame deadline on almost every animated frame (`Number Frame deadline missed` ~ all, `Slow issue draw commands` ~ 75%) although p50/p95 frame time equals native (18-22 ms on this 60 Hz software-GPU emulator). Kiln replays ~50-250 draw commands (rounded rects and text) on the UI thread each frame; native Compose/SwiftUI likely skips unchanged nodes (hypothesis, unverified). Treat as an open finding: re-measure on a real device before concluding.
- Android W1: gfxinfo reports no frames at idle for both (kiln draws only while animating); percentiles there are meaningless and omitted.
- Touch-to-pixel latency is not measured yet (phase 4: high-speed camera or `Number High input latency`).
- kiln CPU is lower than native on Android W2/W3/W4 and on iOS W3 (0.5-0.9x) but 1.2-1.3x on iOS W2/W4 (CPU time per run, simulator).
