#!/usr/bin/env python3
"""Aggregates bench/results/runs/**/*.json into bench/results/report.md (median and min-max over runs)."""
import glob, json, os, statistics as st, collections

ROOT = os.path.join(os.path.dirname(__file__), "..", "results")
cells = collections.defaultdict(list)
for f in glob.glob(os.path.join(ROOT, "runs", "*", "*", "*.json")):
    r = json.load(open(f))
    if r["impl"] == "kiln": r["impl"] = "rustcanvas"  # legacy alias: results recorded before the kiln -> RustCanvas rename keep impl "kiln"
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
    out += [f"## {dev}", "", "| app | workload | metric | rustcanvas | native | rustcanvas/native |", "|---|---|---|---|---|---|"]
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
            a, b = agg(dev, app, w, "rustcanvas", k), agg(dev, app, w, "native", k)
            out.append(f"| {app} | {w} | {k} | {fmt(a, d)} | {fmt(b, d)} | {ratio(a, b)} |")
    out.append("")

# Touch-to-pixel latency (W6): rounds are interleaved rustcanvas/native, so each round is a pair.
FRAME_MS = 1000 / 60
def touch_rounds(dev, app, impl):
    """{round: [per-tap latency ms]} of the W6 records of one device, app and implementation."""
    return {r["run"]: [t["latency_ms"] for t in r["touch"]["taps"] if "latency_ms" in t] for r in cells.get((dev, app, "W6", impl), [])}

def pct(v, q):
    v = sorted(v)
    return v[int(round(q * (len(v) - 1)))]

touch_keys = sorted({(k[0], k[1]) for k in cells if k[2] == "W6"})
if touch_keys:
    out += ["", "## Touch-to-pixel latency (todo: tap on a filter chip; game2048: tap on New game)", "",
            "Per round: mean over the taps of that round (about 30 taps, ms; Android values are relative to the system pointer overlay, iOS values are touch-up to commit). Rounds are interleaved rustcanvas/native, so the",
            "rustcanvas - native difference is taken per round (paired) and summarised as median (min-max) over rounds.",
            "Limit: rustcanvas <= native + 1 frame (16.7 ms at 60 Hz). Method and error bar: `bench/PLAN.md`, `bench/scripts/touch_android.py`, `bench/native-ios/Sources/TouchProbe.swift`.", "",
            "| device | app | what is timed | rustcanvas rounds (mean ms) | native rounds (mean ms) | rustcanvas pooled p50 / p90 | native pooled p50 / p90 | rustcanvas - native (paired, ms) | in frames | limit |",
            "|---|---|---|---|---|---|---|---|---|---|"]
    for dev, app in touch_keys:
        k, n = touch_rounds(dev, app, "rustcanvas"), touch_rounds(dev, app, "native")
        rounds = sorted(set(k) & set(n))
        km = {r: st.mean(k[r]) for r in rounds if k[r]}; nm = {r: st.mean(n[r]) for r in rounds if n[r]}
        rounds = sorted(set(km) & set(nm))
        if not rounds: continue
        diff = [km[r] - nm[r] for r in rounds]
        kp = [x for r in rounds for x in k[r]]; npl = [x for r in rounds for x in n[r]]
        what = f"touch-up to the {'tapped chip' if app == 'todo' else 'new board'} on screen, relative to the system pointer overlay (screen recording)" if dev.startswith("SM-") or "emulator" in dev \
            else "touch-up event to end of the Core Animation commit that has the change (in-app probe)"
        verdict = "pass" if max(diff) <= FRAME_MS else ("pass (median)" if st.median(diff) <= FRAME_MS else "not met")
        if not dev.endswith("-device"): verdict += ", relative only"
        out.append(f"| {dev} | {app} | {what} | " + " ".join(f"{km[r]:.1f}" for r in rounds) + " | " + " ".join(f"{nm[r]:.1f}" for r in rounds)
                   + f" | {st.median(kp):.1f} / {pct(kp, .9):.1f} | {st.median(npl):.1f} / {pct(npl, .9):.1f} | {st.median(diff):+.1f} ({min(diff):+.1f} to {max(diff):+.1f})"
                   + f" | {st.median(diff) / FRAME_MS:+.2f} | {verdict} |")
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
 "- Android host fixes (`hosts/android/MainActivity.kt`): the first Android runs (`*-before-fix` sections) had rustcanvas missing the frame deadline on 50-100% of animated frames, because the host recomposed the whole view and restarted an effect every frame and allocated a `Paint` per text command. Both are fixed. The 250 ms agent-inbox poll (about 3 ms per call through JNA on the A20) is replaced by a `FileObserver`: idle CPU on the A20 fell from 2.5% to 0.4% (native 0.5%).",
 "- iPhone 15 (iOS 26.6, XCTHitchMetric): 0 hitches for both rustcanvas and native on every workload. The iOS host no longer re-evaluates its SwiftUI body every frame (`dark` is state now) and reads `UiApp::status()` once per sync; idle CPU is 1.08x native, and 0 hitches also holds with the `status()` build.",
 "- Galaxy A20 method: this phone throttles. The same build alternates between a fast state (p50 8 ms) and a slow one (p50 18 ms) within minutes, for rustcanvas and native alike, so block-wise runs (all rustcanvas, then all native) are not comparable. The Android A20 W2/W3/W4 cells were therefore re-run as interleaved A/B rounds (`bench/scripts/ab-android.sh`: rustcanvas then native, order swapped each round, 5 rounds). Medians of those:",
 "  - 2048 slides (W4): janky 11% rustcanvas vs 24% native, p95 19 vs 20 ms. Pass.",
 "  - todo typing (W3): janky 23% vs 28%, p95 22 vs 36 ms, CPU 0.59x. Pass.",
 "  - todo fling (W2): janky 50% vs 42% (median of 5 rounds), p95 equal (21 ms), frames delivered 1168 vs 1053, CPU 1.06x. Per round the result is dominated by which build the throttle hits (round 1 cool: 8.9% vs 6.9%; round 2 rustcanvas 62% vs native 5%; round 3 rustcanvas 46% vs native 52%; round 5 rustcanvas 74% vs native 41%). Within noise on a throttling phone, but rustcanvas is not better: treat as a borderline pass.",
 "  - A second host change (`UiApp::status()` returns animating, keyboard and dark in one call, and the Android view only calls `resize` when the layout changed) cut the per-frame foreign calls from 5 to 2; the A20 fling went from 65% janky / 1.16x CPU to 50% / 1.06x versus native in the same method.",
 "- Cold start: rustcanvas is 0.75-0.87x native on the A20, 0.77-0.92x on the emulator, 0.99-1.06x on the iPhone.",
 "- Open items: (1) todo fling on a throttled low-end Android phone is the one place rustcanvas does not beat native: candidates are caching static draw commands between frames and cheaper text drawing; (2) iPhone physical memory is 1.4-3.4x native (27-61 MB vs 16-18 MB), bimodal between runs for rustcanvas, so use min-max, not the median; (3) touch-to-pixel latency is measured on the A20 only (pass, see the touch section above and `bench/PLAN.md`); there is no real-device iOS number (the iPhone was not available); the iOS simulator number is relative only.",
 "- iOS W2 `clock` differs (38-42 s vs 19-20 s) because XCUITest waits for the native list's fling momentum to settle; rustcanvas has no momentum yet, so the two flings are not equal work and the CPU ratio there is not like-for-like.",
 "- Android emulator and the iOS simulator are relative only. Android W1: gfxinfo reports no frames at idle (rustcanvas draws only while animating); the percentiles there are meaningless."]
open(os.path.join(ROOT, "report.md"), "w").write("\n".join(out) + "\n")
print("\n".join(out))
