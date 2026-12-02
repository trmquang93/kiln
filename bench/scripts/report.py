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
 "- iPhone 15 (iOS 26.6, XCTHitchMetric): 0 hitches for both kiln and native on every workload, including the todo fling and the 2048 slides. No frame-pacing difference was measurable on this 60 Hz phone.",
 "- Galaxy A20 (2019 low-end, Android 11): kiln is clearly worse on frame pacing. It misses the 16.7 ms deadline on 86-97% of animated frames (native 25-48%), p95 frame time is 1.25-1.9x native, and it renders about half as many frames in the 2048 run (366 vs 696): roughly 50 fps instead of 60.",
 "- Likely cause (unverified): the Android host allocates a new `android.graphics.Paint` for every text command on every frame and re-reads the whole scene through UniFFI each frame (`hosts/android/*.kt`, Text branch). `gfxinfo` flags `Slow issue draw commands` on ~75% of kiln frames. Fixing this is the first thing to try.",
 "- kiln wins elsewhere on the A20: cold start 0.69-0.77x native (330 vs 430-480 ms), CPU on W2/W3/W4 0.59-0.89x, memory 0.5-1.0x. Idle CPU is worse (1.8% vs 0.5%, the 250 ms agent-inbox timer and per-frame work).",
 "- iOS W2 `clock` differs (simulator 38 s vs 19 s) because XCUITest waits for the native list's fling momentum to settle; kiln has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.",
 "- iOS memory on device is bimodal for kiln (about 32 MB or 63 MB between runs); the median is unreliable, use min-max.",
 "- Android emulator and the iOS simulator are relative only. Android W1: gfxinfo reports no frames at idle (kiln draws only while animating); the percentiles there are meaningless.",
 "- Touch-to-pixel latency is not measured yet."]
open(os.path.join(ROOT, "report.md"), "w").write("\n".join(out) + "\n")
print("\n".join(out))
