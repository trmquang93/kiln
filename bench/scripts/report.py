#!/usr/bin/env python3
"""Aggregates bench/results/runs/**/*.json into bench/results/report.md (median and min-max over runs)."""
import glob, json, os, statistics as st, collections

ROOT = os.path.join(os.path.dirname(__file__), "..", "results")
cells = collections.defaultdict(list)
for f in glob.glob(os.path.join(ROOT, "runs", "*", "*", "*.json")):
    r = json.load(open(f))
    cells[(r["platform"], r["app"], r["workload"], r["impl"])].append(r)

def get(r, key):
    if key == "janky": return r["frames"]["janky_pct"]
    if key == "p50": return r["frames"]["p50_ms"]
    if key == "p95": return r["frames"]["p95_ms"]
    if key == "frames": return r["frames"]["count"]
    if key == "cpu": return r["cpu_pct"]
    if key == "rss": return r["rss_mb"]
    if key == "cold": return r["cold_start_ms"]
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

out = ["# Benchmark report (simulator / emulator)", "",
       "Release builds, 5 runs per cell after one warm-up. Values are median (min-max). Simulator and emulator numbers are",
       "relative only; real devices are phase 4. Raw runs: `bench/results/runs/`.", ""]

out += ["## Android emulator (dumpsys gfxinfo, /proc CPU, PSS)", "",
        "| app | workload | metric | kiln | native | kiln/native |", "|---|---|---|---|---|---|"]
for app, w, keys in [("todo", "W2", ["janky", "p50", "p95", "cpu", "rss"]), ("todo", "W3", ["janky", "p95", "cpu", "rss"]),
                     ("todo", "W1", ["cpu", "rss"]), ("game2048", "W4", ["janky", "p50", "p95", "frames", "cpu", "rss"]),
                     ("todo", "W5", ["cold"]), ("game2048", "W5", ["cold"])]:
    for k in keys:
        a, b = agg("android", app, w, "kiln", k), agg("android", app, w, "native", k)
        out.append(f"| {app} | {w} | {k} | {fmt(a)} | {fmt(b)} | {ratio(a, b)} |")

out += ["", "## iOS simulator (XCUITest metrics)", "",
        "| app | workload | metric | kiln | native | kiln/native |", "|---|---|---|---|---|---|"]
for app, w, keys in [("todo", "W1", ["cputime", "mem"]), ("todo", "W2", ["clock", "cputime", "cycles", "mem"]),
                     ("todo", "W3", ["clock", "cputime", "mem"]), ("game2048", "W4", ["clock", "cputime", "mem"]),
                     ("todo", "W5", ["launch"]), ("game2048", "W5", ["launch"])]:
    for k in keys:
        a, b = agg("ios", app, w, "kiln", k), agg("ios", app, w, "native", k)
        out.append(f"| {app} | {w} | {k} | {fmt(a, 2)} | {fmt(b, 2)} | {ratio(a, b)} |")

out += ["", "## Headless Rust frame build", ""]
hl = json.load(open(os.path.join(ROOT, "headless.json")))
out += ["| app | workload | p50 us | p99 us | max us |", "|---|---|---|---|---|"]
by = collections.defaultdict(list)
for r in hl: by[(r["app"], r["workload"])].append(r["rust_us"])
for (app, w), v in sorted(by.items()):
    out.append(f"| {app} | {w} | {st.median(x['p50'] for x in v):.2f} | {st.median(x['p99'] for x in v):.2f} | {max(x['max'] for x in v):.1f} |")

out += ["", "## Reading these numbers", "",
 "- Headless: Rust builds a frame in 0.6-2.7 us p99, far under the 2 ms limit. Rust is not the bottleneck.",
 "- iOS simulator W2: `clock` differs because XCUITest waits for the native list's fling momentum to settle (38 s vs 19 s); kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.",
 "- iOS simulator has no frame-pacing data (XCTHitchMetric needs iOS 26+ and a real device), so hitch/dropped-frame thresholds are judged in phase 4.",
 "- Android jank: kiln misses the 16.7 ms frame deadline on almost every animated frame (`Number Frame deadline missed` ~ all, `Slow issue draw commands` ~ 75%) although p50/p95 frame time equals native (18-22 ms on this 60 Hz software-GPU emulator). Kiln replays ~50-250 draw commands (rounded rects and text) on the UI thread each frame; native Compose/SwiftUI likely skips unchanged nodes (hypothesis, unverified). Treat as an open finding: re-measure on a real device before concluding.",
 "- Android W1: gfxinfo reports no frames at idle for both (kiln draws only while animating); percentiles there are meaningless and omitted.",
 "- Touch-to-pixel latency is not measured yet (phase 4: high-speed camera or `Number High input latency`).",
 "- kiln CPU is lower than native on Android W2/W3/W4 and on iOS W3 (0.5-0.9x) but 1.2-1.3x on iOS W2/W4 (CPU time per run, simulator)."]
open(os.path.join(ROOT, "report.md"), "w").write("\n".join(out) + "\n")
print("\n".join(out))
