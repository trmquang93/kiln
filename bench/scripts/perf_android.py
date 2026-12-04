#!/usr/bin/env python3
"""Runs one benchmark workload on a connected Android device/emulator and writes a run record.

  perf_android.py <todo|game2048> <rustcanvas|native> <W1|W2|W3|W4|W5> [--runs 5] [--out bench/results] [--top-dp 49]

Same gestures for both implementations (`adb shell input`), coordinates derived from the layout the
two apps share (16 dp padding, 40/22 dp header, 48 dp field, ...). `--top-dp` is the top system inset
of the device (49 dp on the rustdemo emulator). Each cell runs `runs`+1 times; the first is a warm-up
and is discarded. Metrics: frame stats from `dumpsys gfxinfo`, CPU from /proc/<pid>/stat, PSS from
`dumpsys meminfo`, cold start from `am start -W`, APK size.
"""
import argparse, json, os, re, subprocess, sys, time

def adb(*a, check=True):
    r = subprocess.run(["adb", *a], capture_output=True, text=True)
    if check and r.returncode != 0:
        raise SystemExit(f"adb {' '.join(a)} failed: {r.stderr or r.stdout}")
    return r.stdout

def sh(cmd):
    return adb("shell", cmd)

def pkg_of(app, impl):
    return "io.github.trmquang93.rustcanvas.bench.nativeapp" if impl == "native" else f"io.github.trmquang93.rustcanvas.bench.{app}"

def launch(app, impl, rows):
    pkg = pkg_of(app, impl)
    sh(f"am force-stop {pkg}")
    extras = ""
    if impl == "native" and app == "game2048":
        extras += " --es screen game"
    if app == "todo" and rows:
        extras += f" --ei rows {rows}"
    out = sh(f"am start -W -n {pkg}/.MainActivity{extras}")
    m = re.search(r"TotalTime:\s*(\d+)", out)
    return int(m.group(1)) if m else None

def pid(pkg):
    return sh(f"pidof {pkg}").strip().split()[0]

def cpu_ticks(p):
    f = sh(f"cat /proc/{p}/stat").split()
    return int(f[13]) + int(f[14])

class Screen:
    def __init__(self, top_dp):
        w, h = map(int, re.search(r"(\d+)x(\d+)", sh("wm size")).groups())
        self.w, self.h = w, h
        self.d = int(re.search(r"(\d+)", sh("wm density")).group(1)) / 160.0
        self.top = top_dp
    def px(self, v): return int(v * self.d)
    def tap(self, x_dp, y_dp): sh(f"input tap {self.px(x_dp)} {self.px(y_dp)}")
    def swipe(self, x1, y1, x2, y2, ms): sh(f"input swipe {x1} {y1} {x2} {y2} {ms}")

def w1_idle(s, app):
    time.sleep(10)

def w2_fling(s, app):
    x, hi, lo = s.w // 2, int(s.h * 0.80), int(s.h * 0.40)
    for k in range(10):
        a, b = (hi, lo) if k % 2 == 0 else (lo, hi)
        s.swipe(x, a, x, b, 60)
        time.sleep(1.0)

def w3_interact(s, app):
    t = s.top
    s.tap(152, t + 114); time.sleep(0.8)
    sh("input text Buy%soat%smilk"); time.sleep(0.5)
    sh("input keyevent 66"); time.sleep(0.5)  # Enter submits (the layout shifts while the keyboard is up)
    if "mInputShown=true" in sh("dumpsys input_method"):
        sh("input keyevent 4")  # dismiss the keyboard
    time.sleep(0.6)
    for k in range(5):
        s.tap(43, t + 230 + 64 * k); time.sleep(0.4)

def w4_slide(s, app):
    cx, cy, r = s.w // 2, s.h // 2, s.w // 4
    dirs = [(cx + r, cy, cx - r, cy), (cx, cy + r, cx, cy - r), (cx - r, cy, cx + r, cy), (cx, cy - r, cx, cy + r)]
    for k in range(20):
        s.swipe(*dirs[k % 4], 80)
        time.sleep(0.4)

WORKLOADS = {"W1": (w1_idle, 40, "idle"), "W2": (w2_fling, 1000, "fling"), "W3": (w3_interact, 1000, "interact"), "W4": (w4_slide, 0, "slide")}

def gfx(pkg):
    out = sh(f"dumpsys gfxinfo {pkg}")
    def num(rx, cast=float):
        m = re.search(rx, out)
        return cast(m.group(1)) if m else None
    return {
        "count": num(r"Total frames rendered:\s*(\d+)", int),
        "dropped": num(r"Janky frames:\s*(\d+)", int),
        "janky_pct": num(r"Janky frames:\s*\d+\s*\(([\d.]+)%\)"),
        "p50_ms": num(r"50th percentile:\s*(\d+)ms"), "p90_ms": num(r"90th percentile:\s*(\d+)ms"),
        "p95_ms": num(r"95th percentile:\s*(\d+)ms"), "p99_ms": num(r"99th percentile:\s*(\d+)ms"),
    }

def pss_mb(pkg):
    m = re.search(r"TOTAL PSS:\s*(\d+)", sh(f"dumpsys meminfo {pkg}")) or re.search(r"TOTAL\s+(\d+)", sh(f"dumpsys meminfo {pkg}"))
    return round(int(m.group(1)) / 1024, 1) if m else None

def apk_mb(pkg):
    path = sh(f"pm path {pkg}").strip().split(":", 1)[1]
    return round(int(sh(f"stat -c %s {path}").strip()) / 1e6, 2)

def run_cell(args, s, n):
    pkg = pkg_of(args.app, args.impl)
    if args.workload == "W5":
        times = []
        for _ in range(5):
            sh("input keyevent 3"); time.sleep(0.5)
            times.append(launch(args.app, args.impl, 0)); time.sleep(1.5)
        times.sort()
        return {"cold_start_ms": times[len(times) // 2], "cold_start_all_ms": times, "size_mb": apk_mb(pkg)}
    fn, rows, _ = WORKLOADS[args.workload]
    launch(args.app, args.impl, rows if args.app == "todo" else 0)
    time.sleep(2.0)
    sh(f"dumpsys gfxinfo {pkg} reset")
    p = pid(pkg)
    t0, c0 = time.time(), cpu_ticks(p)
    fn(s, args.app)
    wall, c1 = time.time() - t0, cpu_ticks(p)
    rec = {"frames": gfx(pkg), "cpu_pct": round((c1 - c0) / 100.0 / wall * 100, 1), "rss_mb": pss_mb(pkg), "size_mb": apk_mb(pkg)}
    return rec

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("app", choices=["todo", "game2048"]); ap.add_argument("impl", choices=["rustcanvas", "native"]); ap.add_argument("workload", choices=["W1", "W2", "W3", "W4", "W5"])
    ap.add_argument("--runs", type=int, default=5); ap.add_argument("--out", default="bench/results"); ap.add_argument("--top-dp", type=float, default=49)
    ap.add_argument("--run-start", type=int, default=1, help="number of the first recorded run (for interleaved A/B rounds)")
    args = ap.parse_args()
    if args.workload == "W4" and args.app != "game2048" or args.workload in ("W1", "W2", "W3") and args.app != "todo":
        raise SystemExit("W1-W3 are todo workloads, W4 is 2048 (W5 is both)")
    s = Screen(args.top_dp)
    device = (sh("getprop ro.product.model").strip() + "-" + sh("getprop ro.build.version.release").strip()).replace(" ", "_")
    kind = "emulator" if adb("get-serialno").startswith("emulator") else "device"
    d = os.path.join(args.out, "runs", "android", f"{device}-{kind}")
    os.makedirs(d, exist_ok=True)
    for n in range(0, args.runs + 1):  # run 0 is the warm-up
        rec = run_cell(args, s, n)
        if n == 0:
            continue
        n += args.run_start - 1
        rec.update({"app": args.app, "impl": args.impl, "platform": "android", "device": f"{device}-{kind}", "workload": args.workload, "run": n})
        with open(os.path.join(d, f"{args.app}-{args.impl}-{args.workload}-{n}.json"), "w") as f:
            json.dump(rec, f, indent=1)
        print(args.app, args.impl, args.workload, n, json.dumps(rec.get("frames", rec.get("cold_start_ms"))), rec.get("cpu_pct"), rec.get("rss_mb"))

main()
