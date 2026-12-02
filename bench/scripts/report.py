#!/usr/bin/env python3
"""Aggregates bench/results/runs/**/*.json into bench/results/report.md (median and min-max over runs)."""
import glob, json, os, statistics as st, collections

ROOT = os.path.join(os.path.dirname(__file__), "..", "results")
cells = collections.defaultdict(list)
for f in glob.glob(os.path.join(ROOT, "runs", "*", "*", "*.json")):
    r = json.load(open(f))
    cells[(r["device"], r["app"], r["workload"], r["impl"])].append(r)

def get(r, key):
    if key == "janky": return r["frames"]["janky_pct"]
    if key == "p50": return r["frames"]["p50_ms"]
    if key == "p95": return r["frames"]["p95_ms"]
    if key == "frames": return r["frames"]["count"]
    if key == "cpu": return r["cpu_pct"]
    if key == "rss": return r["rss_mb"]
    if key == "cold": return r["cold_start_ms"]
    if key == "hitches": return next(v for k, v in r["metrics"].items() if k.startswith("Number of Hitches"))
    if key == "hitchratio": return next(v for k, v in r["metrics"].items() if k.startswith("Hitch Time Ratio"))
    m = r["metrics"]
    if key == "cputime": return m[next(k for k in m if k.startswith("CPU Time"))]
    if key == "cycles": return m[next(k for k in m if k.startswith("CPU Cycles"))] / 1e3  # MC
    if key == "mem": return m[next(k for k in m if k.startswith("Memory Physical"))] / 1024
    if key == "clock": return m["Clock Monotonic Time, s"]
    if key == "launch": return m["Duration (AppLaunch), s"] * 1000
    raise KeyError(key)

def agg(platform, app, w, impl, key):
    rs = cells.get((platform, app, w, impl), [])
    if not rs: return None
    v = [get(r, key) for r in rs]
    return st.median(v), min(v), max(v), len(v)

def fmt(a, d=1):
    return "-" if a is None else f"{a[0]:.{d}f} ({a[1]:.{d}f}-{a[2]:.{d}f})"

def ratio(k, n):
    return "-" if not k or not n or not n[0] else f"{k[0] / n[0]:.2f}x"

out = ["# Benchmark report", "",
       "Release builds, 5 runs per cell after one warm-up. Values are median (min-max). Simulator and emulator numbers are",
       "relative only; `*-device` sections are real hardware. Raw runs: `bench/results/runs/`.", ""]

devices = sorted({k[0] for k in cells})
for dev in devices:
    plat = "android" if any(r["platform"] == "android" for k, v in cells.items() if k[0] == dev for r in v) else "ios"
    real = dev.endswith("-device")
    out += [f"## {dev}", "", "| app | workload | metric | kiln | native | kiln/native |", "|---|---|---|---|---|---|"]
    if plat == "android":
        spec = [("todo", "W2", ["janky", "p50", "p95", "cpu", "rss"]), ("todo", "W3", ["janky", "p50", "p95", "cpu", "rss"]),
                ("todo", "W1", ["cpu", "rss"]), ("game2048", "W4", ["janky", "p50", "p95", "frames", "cpu", "rss"]),
                ("todo", "W5", ["cold"]), ("game2048", "W5", ["cold"])]
        d = 1
    else:
        frame = ["hitches", "hitchratio"] if real else []
        spec = [("todo", "W1", ["cputime", "mem"]), ("todo", "W2", frame + ["clock", "cputime", "mem"]),
                ("todo", "W3", frame + ["clock", "cputime", "mem"]), ("game2048", "W4", frame + ["clock", "cputime", "mem"]),
                ("todo", "W5", ["launch"]), ("game2048", "W5", ["launch"])]
        d = 2
    for app, w, keys in spec:
        for k in keys:
            a, b = agg(dev, app, w, "kiln", k), agg(dev, app, w, "native", k)
            out.append(f"| {app} | {w} | {k} | {fmt(a, d)} | {fmt(b, d)} | {ratio(a, b)} |")
    out.append("")

out += ["", "## Headless Rust frame build", ""]
hl = json.load(open(os.path.join(ROOT, "headless.json")))
out += ["| app | workload | p50 us | p99 us | max us |", "|---|---|---|---|---|"]
by = collections.defaultdict(list)
for r in hl: by[(r["app"], r["workload"])].append(r["rust_us"])
for (app, w), v in sorted(by.items()):
    out.append(f"| {app} | {w} | {st.median(x['p50'] for x in v):.2f} | {st.median(x['p99'] for x in v):.2f} | {max(x['max'] for x in v):.1f} |")

out += ["", "## Reading these numbers", "",
 "- Headless: Rust builds a frame in 0.6-2.7 us p99, far under the 2 ms limit. Rust is not the bottleneck.",
 "- Android host fixes (`hosts/android/MainActivity.kt`): the first Android runs (`*-before-fix` sections) had kiln missing the frame deadline on 50-100% of animated frames, because the host recomposed the whole view and restarted an effect every frame and allocated a `Paint` per text command. Both are fixed. The 250 ms agent-inbox poll (about 3 ms per call through JNA on the A20) is replaced by a `FileObserver`: idle CPU on the A20 fell from 2.5% to 0.4% (native 0.5%).",
 "- iPhone 15 (iOS 26.6, XCTHitchMetric): 0 hitches for both kiln and native on every workload. The iOS host no longer re-evaluates its SwiftUI body every frame (`dark` is state now); idle CPU is 1.08x native.",
 "- Galaxy A20 method: this phone throttles. The same build alternates between a fast state (p50 8 ms) and a slow one (p50 18 ms) within minutes, for kiln and native alike, so block-wise runs (all kiln, then all native) are not comparable. The Android A20 W2/W3/W4 cells were therefore re-run as interleaved A/B rounds (`bench/scripts/ab-android.sh`: kiln then native, order swapped each round, 5 rounds). Medians of those:",
 "  - 2048 slides (W4): janky 9% kiln vs 24% native, p95 20 vs 20 ms. Pass.",
 "  - todo typing (W3): janky 32% vs 31%, p95 26 vs 36 ms, CPU 0.61x. Pass.",
 "  - todo fling (W2): round 1 (cool phone) 3.4% vs 2.7%; rounds 2-5 (throttled) kiln 59-72% vs native 15-62%, about 10 points worse per round, p95 equal (21-22 ms), frames delivered 1160 vs ~1040, CPU 70% vs 55-60%. Not a clear pass: kiln is within about 10 points of native when throttled, equal when cool, and burns about 1.2x the CPU while flinging because it redraws every command each frame.",
 "- Cold start: kiln is 0.75-0.87x native on the A20, 0.77-0.92x on the emulator, 0.99-1.06x on the iPhone.",
 "- Open items: (1) todo fling on a throttled low-end Android phone is the one place kiln trails native: candidates are caching static draw commands between frames and cheaper text drawing; (2) iPhone physical memory is 1.4-3.4x native (27-61 MB vs 16-18 MB), bimodal between runs for kiln, so use min-max, not the median; (3) touch-to-pixel latency is not measured.",
 "- iOS W2 `clock` differs (38-42 s vs 19-20 s) because XCUITest waits for the native list's fling momentum to settle; kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.",
 "- Android emulator and the iOS simulator are relative only. Android W1: gfxinfo reports no frames at idle (kiln draws only while animating); the percentiles there are meaningless."]
open(os.path.join(ROOT, "report.md"), "w").write("\n".join(out) + "\n")
print("\n".join(out))
