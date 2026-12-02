# Benchmark report

Release builds, 5 runs per cell after one warm-up. Values are median (min-max). Simulator and emulator numbers are
relative only; `*-device` sections are real hardware. Raw runs: `bench/results/runs/`.

## SM-A205F-11-device

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 11.8 (3.3-13.1) | 48.0 (34.0-51.6) | 0.25x |
| todo | W2 | p50 | 8.0 (8.0-8.0) | 15.0 (11.0-17.0) | 0.53x |
| todo | W2 | p95 | 20.0 (15.0-21.0) | 20.0 (20.0-20.0) | 1.00x |
| todo | W2 | cpu | 66.1 (65.1-66.3) | 58.6 (52.8-59.9) | 1.13x |
| todo | W2 | rss | 57.2 (55.8-59.7) | 101.5 (97.1-103.1) | 0.56x |
| todo | W3 | janky | 19.7 (17.3-47.2) | 25.3 (20.7-32.9) | 0.78x |
| todo | W3 | p50 | 12.0 (10.0-14.0) | 12.0 (11.0-12.0) | 1.00x |
| todo | W3 | p95 | 27.0 (24.0-34.0) | 30.0 (29.0-34.0) | 0.90x |
| todo | W3 | cpu | 15.4 (15.2-16.5) | 24.3 (24.0-24.7) | 0.63x |
| todo | W3 | rss | 63.8 (59.2-64.7) | 59.8 (59.4-60.5) | 1.07x |
| todo | W1 | cpu | 2.5 (2.4-2.6) | 0.5 (0.5-0.6) | 5.00x |
| todo | W1 | rss | 40.1 (39.9-40.1) | 54.3 (54.2-61.6) | 0.74x |
| game2048 | W4 | janky | 8.4 (5.8-19.1) | 31.8 (6.5-40.9) | 0.26x |
| game2048 | W4 | p50 | 9.0 (9.0-10.0) | 11.0 (9.0-12.0) | 0.82x |
| game2048 | W4 | p95 | 20.0 (18.0-21.0) | 20.0 (18.0-20.0) | 1.00x |
| game2048 | W4 | frames | 739.0 (739.0-741.0) | 696.0 (694.0-697.0) | 1.06x |
| game2048 | W4 | cpu | 32.0 (31.5-32.4) | 23.9 (23.7-24.0) | 1.34x |
| game2048 | W4 | rss | 55.5 (55.3-55.8) | 63.1 (63.0-63.2) | 0.88x |
| todo | W5 | cold | 374.0 (364.0-381.0) | 481.0 (477.0-495.0) | 0.78x |
| game2048 | W5 | cold | 370.0 (362.0-390.0) | 426.0 (423.0-435.0) | 0.87x |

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
| todo | W1 | cputime | 0.53 (0.53-0.54) | 0.48 (0.43-0.50) | 1.10x |
| todo | W1 | mem | 27.38 (27.18-27.44) | 16.30 (16.19-16.85) | 1.68x |
| todo | W2 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W2 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W2 | clock | 20.02 (19.97-20.10) | 41.66 (40.58-41.84) | 0.48x |
| todo | W2 | cputime | 8.10 (8.08-8.40) | 5.52 (5.26-5.61) | 1.47x |
| todo | W2 | mem | 60.54 (31.22-60.96) | 18.14 (18.03-18.18) | 3.34x |
| todo | W3 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W3 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| todo | W3 | clock | 9.16 (9.04-9.30) | 10.55 (10.52-10.62) | 0.87x |
| todo | W3 | cputime | 1.87 (1.68-1.95) | 2.51 (2.50-2.53) | 0.74x |
| todo | W3 | mem | 32.94 (32.62-33.10) | 23.14 (23.01-23.42) | 1.42x |
| game2048 | W4 | hitches | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| game2048 | W4 | hitchratio | 0.00 (0.00-0.00) | 0.00 (0.00-0.00) | - |
| game2048 | W4 | clock | 23.24 (23.21-23.31) | 24.58 (24.50-24.69) | 0.95x |
| game2048 | W4 | cputime | 5.91 (5.86-6.10) | 4.91 (4.87-5.04) | 1.20x |
| game2048 | W4 | mem | 61.76 (32.30-62.26) | 18.02 (17.66-18.06) | 3.43x |
| todo | W5 | launch | 178.19 (169.59-186.57) | 187.98 (179.77-198.23) | 0.95x |
| game2048 | W5 | launch | 174.66 (172.58-194.79) | 163.94 (161.62-167.00) | 1.07x |

## sdk_gphone64_arm64-17-emulator

| app | workload | metric | kiln | native | kiln/native |
|---|---|---|---|---|---|
| todo | W2 | janky | 0.1 (0.1-0.3) | 0.6 (0.3-1.4) | 0.25x |
| todo | W2 | p50 | 18.0 (18.0-18.0) | 18.0 (18.0-18.0) | 1.00x |
| todo | W2 | p95 | 19.0 (19.0-20.0) | 21.0 (21.0-22.0) | 0.90x |
| todo | W2 | cpu | 16.3 (16.0-16.6) | 26.0 (25.2-26.3) | 0.63x |
| todo | W2 | rss | 40.7 (40.6-41.1) | 42.9 (40.9-43.2) | 0.95x |
| todo | W3 | janky | 8.8 (8.1-9.7) | 17.0 (15.2-17.4) | 0.52x |
| todo | W3 | p50 | 18.0 (18.0-18.0) | 18.0 (18.0-18.0) | 1.00x |
| todo | W3 | p95 | 20.0 (19.0-20.0) | 21.0 (21.0-22.0) | 0.95x |
| todo | W3 | cpu | 7.2 (7.0-7.6) | 10.2 (9.7-10.6) | 0.71x |
| todo | W3 | rss | 40.2 (40.1-40.4) | 39.1 (39.0-39.2) | 1.03x |
| todo | W1 | cpu | 0.5 (0.4-0.6) | 0.0 (0.0-0.1) | - |
| todo | W1 | rss | 30.5 (30.4-30.6) | 34.7 (34.6-34.7) | 0.88x |
| game2048 | W4 | janky | 2.3 (2.1-2.5) | 5.6 (5.5-5.8) | 0.42x |
| game2048 | W4 | p50 | 18.0 (17.0-18.0) | 19.0 (19.0-19.0) | 0.95x |
| game2048 | W4 | p95 | 19.0 (19.0-20.0) | 22.0 (22.0-22.0) | 0.86x |
| game2048 | W4 | frames | 513.0 (511.0-514.0) | 432.0 (417.0-434.0) | 1.19x |
| game2048 | W4 | cpu | 15.0 (14.9-15.4) | 15.5 (15.0-15.6) | 0.97x |
| game2048 | W4 | rss | 40.6 (40.5-41.2) | 35.9 (35.8-35.9) | 1.13x |
| todo | W5 | cold | 87.0 (84.0-95.0) | 113.0 (107.0-117.0) | 0.77x |
| game2048 | W5 | cold | 94.0 (93.0-100.0) | 102.0 (96.0-109.0) | 0.92x |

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


## Headless Rust frame build

| app | workload | p50 us | p99 us | max us |
|---|---|---|---|---|
| game2048 | W4-slide | 0.58 | 0.67 | 5.8 |
| todo | W1-idle | 1.12 | 1.33 | 10.2 |
| todo | W2-fling | 2.33 | 2.50 | 11.4 |
| todo | W3-interact | 2.17 | 2.71 | 43.0 |

## Reading these numbers

- Headless: Rust builds a frame in 0.6-2.7 us p99, far under the 2 ms limit. Rust is not the bottleneck.
- Android host fix: the first Android runs (`*-before-fix` sections) had kiln missing the frame deadline on 50-100% of animated frames. Cause: the host recomposed the whole view and restarted an effect every frame, and allocated a `Paint` per text command. After fixing both in `hosts/android/MainActivity.kt` kiln is at or better than native on frame pacing on the Galaxy A20 and the emulator (see the device sections).
- iPhone 15 (iOS 26.6, XCTHitchMetric): 0 hitches for both kiln and native on every workload. No frame-pacing difference was measurable on this 60 Hz phone.
- Galaxy A20 (2019 low-end, Android 11), after the fix: janky frames 8-20% vs native 25-48%, p95 frame time 1.0x native or better, frames per run equal to native. CPU while animating is higher than native on the fling and 2048 (1.13x, 1.34x) because kiln now really renders every frame; lower on typing (0.63x).
- Cold start: kiln is 0.78-0.87x native on the A20, 0.77-0.92x on the emulator, 0.95-1.07x on the iPhone.
- Open items: (1) idle CPU on the A20 is 2.5% vs 0.5% for native (250 ms agent-inbox timer and effect wake-ups); (2) iPhone physical memory is 1.4-3.4x native (27-61 MB vs 16-18 MB), bimodal between runs for kiln, so use min-max, not the median; (3) the iOS host still re-evaluates its SwiftUI body every frame (`dark` reads `frame`), harmless on an iPhone 15 but worth the same fix; (4) touch-to-pixel latency is not measured.
- iOS W2 `clock` differs (38-42 s vs 19-20 s) because XCUITest waits for the native list's fling momentum to settle; kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.
- Android emulator and the iOS simulator are relative only. Android W1: gfxinfo reports no frames at idle (kiln draws only while animating); the percentiles there are meaningless.
