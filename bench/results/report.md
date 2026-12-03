# Benchmark report

Release builds, 5 runs per cell after one warm-up. Values are median (min-max). Simulator and emulator numbers are
relative only; `*-device` sections are real hardware. Raw runs: `bench/results/runs/`.

## SM-A205F-11-device

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 50.1 (8.9-74.0) | 41.5 (4.8-53.6) | 1.21x |
| todo | W2 | p50 | 16.0 (8.0-19.0) | 12.0 (8.0-17.0) | 1.33x |
| todo | W2 | p95 | 21.0 (18.0-22.0) | 21.0 (16.0-22.0) | 1.00x |
| todo | W2 | cpu | 59.4 (54.9-60.0) | 56.2 (55.2-70.4) | 1.06x |
| todo | W2 | rss | 54.8 (51.3-58.6) | 102.5 (101.5-113.5) | 0.53x |
| todo | W3 | janky | 22.8 (10.1-32.6) | 28.2 (21.4-33.5) | 0.81x |
| todo | W3 | p50 | 12.0 (11.0-12.0) | 12.0 (11.0-12.0) | 1.00x |
| todo | W3 | p95 | 22.0 (21.0-27.0) | 36.0 (32.0-38.0) | 0.61x |
| todo | W3 | cpu | 14.6 (14.0-15.0) | 24.7 (24.0-25.4) | 0.59x |
| todo | W3 | rss | 57.1 (56.9-57.2) | 62.1 (60.6-62.3) | 0.92x |
| todo | W1 | cpu | 0.4 (0.3-0.4) | 0.5 (0.5-0.6) | 0.80x |
| todo | W1 | rss | 45.2 (45.2-45.3) | 54.3 (54.2-61.6) | 0.83x |
| game2048 | W4 | janky | 10.8 (5.3-26.6) | 23.9 (13.1-37.5) | 0.45x |
| game2048 | W4 | p50 | 9.0 (8.0-9.0) | 10.0 (9.0-11.0) | 0.90x |
| game2048 | W4 | p95 | 19.0 (17.0-20.0) | 20.0 (19.0-20.0) | 0.95x |
| game2048 | W4 | frames | 741.0 (740.0-742.0) | 694.0 (693.0-697.0) | 1.07x |
| game2048 | W4 | cpu | 26.2 (25.5-26.8) | 24.1 (23.0-24.7) | 1.09x |
| game2048 | W4 | rss | 59.5 (54.5-60.2) | 61.7 (53.7-62.1) | 0.96x |
| todo | W5 | cold | 362.0 (355.0-366.0) | 481.0 (477.0-495.0) | 0.75x |
| game2048 | W5 | cold | 356.0 (351.0-360.0) | 426.0 (423.0-435.0) | 0.84x |

## SM-A205F-11-device-before-fix

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 86.0 (81.0-87.1) | - | - |
| todo | W2 | p50 | 19.0 (19.0-20.0) | - | - |
| todo | W2 | p95 | 30.0 (28.0-36.0) | - | - |
| todo | W2 | cpu | 45.4 (40.7-46.2) | - | - |
| todo | W2 | rss | 52.7 (50.6-54.8) | - | - |
| todo | W3 | janky | 56.1 (55.1-69.6) | - | - |
| todo | W3 | p50 | 24.0 (23.0-25.0) | - | - |
| todo | W3 | p95 | 57.0 (40.0-61.0) | - | - |
| todo | W3 | cpu | 14.4 (14.2-15.0) | - | - |
| todo | W3 | rss | 57.9 (57.4-58.2) | - | - |
| todo | W1 | cpu | 1.8 (1.8-2.0) | - | - |
| todo | W1 | rss | 45.1 (45.0-45.4) | - | - |
| game2048 | W4 | janky | 97.0 (94.8-98.9) | - | - |
| game2048 | W4 | p50 | 20.0 (19.0-21.0) | - | - |
| game2048 | W4 | p95 | 25.0 (24.0-36.0) | - | - |
| game2048 | W4 | frames | 366.0 (350.0-369.0) | - | - |
| game2048 | W4 | cpu | 21.3 (20.6-32.4) | - | - |
| game2048 | W4 | rss | 54.9 (54.4-65.5) | - | - |
| todo | W5 | cold | 334.0 (329.0-339.0) | - | - |
| game2048 | W5 | cold | 330.0 (326.0-341.0) | - | - |

## iPhone_15-device

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W1 | cputime | 0.51 (0.48-0.53) | 0.48 (0.43-0.50) | 1.07x |
| todo | W1 | mem | 27.44 (27.12-28.16) | 16.30 (16.19-16.85) | 1.68x |
| todo | W2 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W2 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W2 | clock | 20.04 (19.99-20.08) | 41.66 (40.58-41.84) | 0.48x |
| todo | W2 | cputime | 8.05 (8.01-8.37) | 5.52 (5.26-5.61) | 1.46x |
| todo | W2 | mem | 60.85 (31.34-60.98) | 18.14 (18.03-18.18) | 3.35x |
| todo | W3 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W3 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W3 | clock | 9.21 (9.09-9.37) | 10.55 (10.52-10.62) | 0.87x |
| todo | W3 | cputime | 1.94 (1.92-1.98) | 2.51 (2.50-2.53) | 0.77x |
| todo | W3 | mem | 32.99 (32.86-62.67) | 23.14 (23.01-23.42) | 1.43x |
| game2048 | W4 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| game2048 | W4 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| game2048 | W4 | clock | 23.24 (23.22-23.27) | 24.58 (24.50-24.69) | 0.95x |
| game2048 | W4 | cputime | 5.67 (5.65-5.82) | 4.91 (4.87-5.04) | 1.15x |
| game2048 | W4 | mem | 32.43 (32.10-62.05) | 18.02 (17.66-18.06) | 1.80x |
| todo | W5 | launch | 185.42 (169.59-202.07) | 187.98 (179.77-198.23) | 0.99x |
| game2048 | W5 | launch | 173.56 (172.58-181.96) | 163.94 (161.62-167.00) | 1.06x |

## sdk_gphone64_arm64-17-emulator

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 0.1 (0.1-0.3) | 0.6 (0.3-1.4) | 0.25x |
| todo | W2 | p50 | 18.0 (18.0-18.0) | 18.0 (18.0-18.0) | 1.00x |
| todo | W2 | p95 | 20.0 (19.0-20.0) | 21.0 (21.0-22.0) | 0.95x |
| todo | W2 | cpu | 16.3 (15.2-16.4) | 26.0 (25.2-26.3) | 0.63x |
| todo | W2 | rss | 40.6 (40.5-40.9) | 42.9 (40.9-43.2) | 0.95x |
| todo | W3 | janky | 9.7 (9.6-10.5) | 17.0 (15.2-17.4) | 0.57x |
| todo | W3 | p50 | 18.0 (18.0-18.0) | 18.0 (18.0-18.0) | 1.00x |
| todo | W3 | p95 | 19.0 (19.0-20.0) | 21.0 (21.0-22.0) | 0.90x |
| todo | W3 | cpu | 7.0 (6.8-7.2) | 10.2 (9.7-10.6) | 0.69x |
| todo | W3 | rss | 39.9 (39.8-39.9) | 39.1 (39.0-39.2) | 1.02x |
| todo | W1 | cpu | 0.1 (0.0-0.1) | 0.0 (0.0-0.1) | - |
| todo | W1 | rss | 30.1 (30.0-30.1) | 34.7 (34.6-34.7) | 0.87x |
| game2048 | W4 | janky | 2.1 (2.1-2.3) | 5.6 (5.5-5.8) | 0.38x |
| game2048 | W4 | p50 | 18.0 (18.0-18.0) | 19.0 (19.0-19.0) | 0.95x |
| game2048 | W4 | p95 | 19.0 (19.0-20.0) | 22.0 (22.0-22.0) | 0.86x |
| game2048 | W4 | frames | 513.0 (512.0-514.0) | 432.0 (417.0-434.0) | 1.19x |
| game2048 | W4 | cpu | 15.0 (14.6-15.1) | 15.5 (15.0-15.6) | 0.97x |
| game2048 | W4 | rss | 40.3 (40.2-40.8) | 35.9 (35.8-35.9) | 1.12x |
| todo | W5 | cold | 90.0 (81.0-93.0) | 113.0 (107.0-117.0) | 0.80x |
| game2048 | W5 | cold | 97.0 (93.0-99.0) | 102.0 (96.0-109.0) | 0.95x |

## sdk_gphone64_arm64-17-emulator-before-fix

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 86.9 (86.8-95.3) | - | - |
| todo | W2 | p50 | 18.0 (18.0-18.0) | - | - |
| todo | W2 | p95 | 22.0 (21.0-22.0) | - | - |
| todo | W2 | cpu | 13.0 (12.9-13.3) | - | - |
| todo | W2 | rss | 37.9 (37.7-38.0) | - | - |
| todo | W3 | janky | 50.5 (49.5-52.8) | - | - |
| todo | W3 | p50 | 18.0 (18.0-19.0) | - | - |
| todo | W3 | p95 | 22.0 (21.0-22.0) | - | - |
| todo | W3 | cpu | 6.7 (6.5-7.2) | - | - |
| todo | W3 | rss | 39.1 (39.0-39.2) | - | - |
| todo | W1 | cpu | 0.5 (0.5-0.5) | - | - |
| todo | W1 | rss | 31.3 (31.2-31.3) | - | - |
| game2048 | W4 | janky | 99.6 (98.8-100.0) | - | - |
| game2048 | W4 | p50 | 19.0 (19.0-19.0) | - | - |
| game2048 | W4 | p95 | 22.0 (22.0-23.0) | - | - |
| game2048 | W4 | frames | 260.0 (260.0-260.0) | - | - |
| game2048 | W4 | cpu | 11.6 (11.4-12.2) | - | - |
| game2048 | W4 | rss | 37.3 (37.1-37.5) | - | - |
| todo | W5 | cold | 99.0 (94.0-101.0) | - | - |
| game2048 | W5 | cold | 99.0 (96.0-102.0) | - | - |

## sim-pool-ephemeral-47c73a61-simulator

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W1 | cputime | 2.29 (2.26-2.32) | 2.33 (2.32-2.34) | 0.98x |
| todo | W1 | mem | 24.71 (24.58-24.74) | 27.51 (27.46-27.67) | 0.90x |
| todo | W2 | clock | 18.64 (18.63-18.77) | 38.39 (37.57-38.66) | 0.49x |
| todo | W2 | cputime | 7.95 (7.72-8.11) | 6.05 (5.96-6.11) | 1.31x |
| todo | W2 | mem | 27.94 (27.81-28.00) | 29.75 (29.67-29.76) | 0.94x |
| todo | W3 | clock | 7.85 (7.83-7.96) | 7.66 (7.59-7.77) | 1.02x |
| todo | W3 | cputime | 3.11 (3.10-3.15) | 3.54 (3.53-3.58) | 0.88x |
| todo | W3 | mem | 30.29 (30.26-30.56) | 36.02 (35.92-36.10) | 0.84x |
| game2048 | W4 | clock | 20.25 (20.22-20.30) | 20.29 (20.22-20.38) | 1.00x |
| game2048 | W4 | cputime | 5.94 (5.86-6.01) | 5.07 (5.00-5.14) | 1.17x |
| game2048 | W4 | mem | 28.21 (28.15-28.43) | 27.71 (27.52-27.86) | 1.02x |
| todo | W5 | launch | 1735.07 (1732.74-1743.94) | 1776.40 (1750.95-1785.52) | 0.98x |
| game2048 | W5 | launch | 1728.27 (1704.90-1735.11) | 1715.17 (1712.47-1731.20) | 1.01x |

## sim-pool-ephemeral-ad037f76-simulator

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W1 | cputime | - | - | - |
| todo | W1 | mem | - | - | - |
| todo | W2 | clock | - | - | - |
| todo | W2 | cputime | - | - | - |
| todo | W2 | mem | - | - | - |
| todo | W3 | clock | - | - | - |
| todo | W3 | cputime | - | - | - |
| todo | W3 | mem | - | - | - |
| game2048 | W4 | clock | - | - | - |
| game2048 | W4 | cputime | - | - | - |
| game2048 | W4 | mem | - | - | - |
| todo | W5 | launch | - | - | - |
| game2048 | W5 | launch | - | - | - |


## Touch-to-pixel latency (todo: tap on a filter chip; game2048: tap on New game)

Per round: mean over the taps of that round (about 30 taps, ms; Android values are relative to the system pointer overlay, iOS values are touch-up to commit). Rounds are interleaved kiln/native, so the
kiln - native difference is taken per round (paired) and summarised as median (min-max) over rounds.
Limit: kiln <= native + 1 frame (16.7 ms at 60 Hz). Method and error bar: `bench/PLAN.md`, `bench/scripts/touch_android.py`, `bench/native-ios/Sources/TouchProbe.swift`.

| device | app | what is timed | kiln rounds (mean ms) | native rounds (mean ms) | kiln pooled p50 / p90 | native pooled p50 / p90 | kiln - native (paired, ms) | in frames | limit |
|---|---|---|---|---|---|---|---|---|---|
| SM-A205F-11-device | game2048 | touch-up to the new board on screen, relative to the system pointer overlay (screen recording) | -17.7 -12.4 -14.1 -11.1 -12.4 | -1.1 4.1 -0.1 2.0 -0.3 | -16.1 / 0.0 | 0.0 / 15.7 | -14.1 (-16.6 to -12.0) | -0.84 | pass |
| SM-A205F-11-device | todo | touch-up to the tapped chip on screen, relative to the system pointer overlay (screen recording) | -6.9 -8.7 -6.5 -11.4 -11.7 | 1.9 -1.5 -0.1 1.0 3.6 | -15.6 / 0.0 | 0.0 / 16.0 | -8.7 (-15.3 to -6.4) | -0.52 | pass |
| sim-pool-ephemeral-ad037f76-simulator | todo | touch-up event to end of the Core Animation commit that has the change (in-app probe) | 25.7 25.5 27.1 25.7 27.1 | 15.7 16.0 15.1 16.0 16.8 | 25.6 / 32.2 | 16.1 / 22.9 | +10.0 (+9.5 to +12.0) | +0.60 | pass, relative only |


## Headless Rust frame build

| app | workload | p50 us | p99 us | max us |
|---|---|---|---|---|
| game2048 | W4-slide | 0.58 | 0.67 | 5.8 |
| todo | W1-idle | 1.12 | 1.33 | 10.2 |
| todo | W2-fling | 2.33 | 2.50 | 11.4 |
| todo | W3-interact | 2.17 | 2.71 | 43.0 |

## Reading these numbers

- Headless: Rust builds a frame in 0.6-2.7 us p99, far under the 2 ms limit. Rust is not the bottleneck.
- Android host fixes (`hosts/android/MainActivity.kt`): the first Android runs (`*-before-fix` sections) had kiln missing the frame deadline on 50-100% of animated frames, because the host recomposed the whole view and restarted an effect every frame and allocated a `Paint` per text command. Both are fixed. The 250 ms agent-inbox poll (about 3 ms per call through JNA on the A20) is replaced by a `FileObserver`: idle CPU on the A20 fell from 2.5% to 0.4% (native 0.5%).
- iPhone 15 (iOS 26.6, XCTHitchMetric): 0 hitches for both kiln and native on every workload. The iOS host no longer re-evaluates its SwiftUI body every frame (`dark` is state now) and reads `UiApp::status()` once per sync; idle CPU is 1.08x native, and 0 hitches also holds with the `status()` build.
- Galaxy A20 method: this phone throttles. The same build alternates between a fast state (p50 8 ms) and a slow one (p50 18 ms) within minutes, for kiln and native alike, so block-wise runs (all kiln, then all native) are not comparable. The Android A20 W2/W3/W4 cells were therefore re-run as interleaved A/B rounds (`bench/scripts/ab-android.sh`: kiln then native, order swapped each round, 5 rounds). Medians of those:
  - 2048 slides (W4): janky 11% kiln vs 24% native, p95 19 vs 20 ms. Pass.
  - todo typing (W3): janky 23% vs 28%, p95 22 vs 36 ms, CPU 0.59x. Pass.
  - todo fling (W2): janky 50% vs 42% (median of 5 rounds), p95 equal (21 ms), frames delivered 1168 vs 1053, CPU 1.06x. Per round the result is dominated by which build the throttle hits (round 1 cool: 8.9% vs 6.9%; round 2 kiln 62% vs native 5%; round 3 kiln 46% vs native 52%; round 5 kiln 74% vs native 41%). Within noise on a throttling phone, but kiln is not better: treat as a borderline pass.
  - A second host change (`UiApp::status()` returns animating, keyboard and dark in one call, and the Android view only calls `resize` when the layout changed) cut the per-frame foreign calls from 5 to 2; the A20 fling went from 65% janky / 1.16x CPU to 50% / 1.06x versus native in the same method.
- Cold start: kiln is 0.75-0.87x native on the A20, 0.77-0.92x on the emulator, 0.99-1.06x on the iPhone.
- Open items: (1) todo fling on a throttled low-end Android phone is the one place kiln does not beat native: candidates are caching static draw commands between frames and cheaper text drawing; (2) iPhone physical memory is 1.4-3.4x native (27-61 MB vs 16-18 MB), bimodal between runs for kiln, so use min-max, not the median; (3) touch-to-pixel latency is measured on the A20 only (pass, see the touch section above and `bench/PLAN.md`); there is no real-device iOS number (the iPhone was not available); the iOS simulator number is relative only.
- iOS W2 `clock` differs (38-42 s vs 19-20 s) because XCUITest waits for the native list's fling momentum to settle; kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.
- Android emulator and the iOS simulator are relative only. Android W1: gfxinfo reports no frames at idle (kiln draws only while animating); the percentiles there are meaningless.
