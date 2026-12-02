#!/usr/bin/env python3
"""Runs one benchmark workload on an iOS simulator/device through the XCUITest harness and writes run records.

  perf_ios.py <todo|game2048> <kiln|native> <W1..W5> --udid UDID [--out bench/results] [--sim]

Needs the harness built first (see bench/README.md): `xcodebuild build-for-testing` into
/tmp/kiln-bench/perf-dd. XCTest runs each measured block 5 times; run n gets value n of every metric.
"""
import argparse, json, os, re, subprocess, sys

TESTS = {"W1": "testW1Idle", "W2": "testW2Fling", "W3": "testW3Interact", "W4": "testW4Slide", "W5": "testW5ColdStart"}
LINE = re.compile(r"Test Case '-\[PerfUITests\.PerfTests (\w+)\]' measured \[([^\]]+)\] average: ([\d.eE+-]+), relative standard deviation: ([\d.]+)%, values: \[([^\]]*)\]")

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("app", choices=["todo", "game2048"]); ap.add_argument("impl", choices=["kiln", "native"]); ap.add_argument("workload", choices=list(TESTS))
    ap.add_argument("--udid", required=True); ap.add_argument("--out", default="bench/results")
    ap.add_argument("--dd", default="/tmp/kiln-bench/perf-dd")
    a = ap.parse_args()
    env = dict(os.environ, TEST_RUNNER_KILN_APP=a.app, TEST_RUNNER_KILN_IMPL=a.impl)
    cmd = ["xcodebuild", "test-without-building", "-project", "bench/ios-perf/PerfHarness.xcodeproj", "-scheme", "PerfHarness",
           "-destination", f"id={a.udid}", "-derivedDataPath", a.dd, f"-only-testing:PerfUITests/PerfTests/{TESTS[a.workload]}"]
    r = subprocess.run(cmd, capture_output=True, text=True, env=env)
    log = r.stdout + r.stderr
    metrics = {}
    for m in LINE.finditer(log):
        vals = [float(x) for x in m.group(5).split(",") if x.strip()]
        metrics[m.group(2)] = {"average": float(m.group(3)), "rsd_pct": float(m.group(4)), "values": vals}
    skipped = "skipped" in log and not metrics
    if not metrics:
        print(log[-3000:])
        print("SKIPPED (workload does not apply to this app)" if skipped else "NO METRICS PARSED", file=sys.stderr)
        sys.exit(0 if skipped else 1)
    bid = "dev.kiln.bench.native" if a.impl == "native" else f"dev.kiln.bench.{a.app}"
    size = None
    try:
        path = subprocess.run(["xcrun", "simctl", "get_app_container", a.udid, bid, "app"], capture_output=True, text=True).stdout.strip()
        size = round(int(subprocess.run(["du", "-sk", path], capture_output=True, text=True).stdout.split()[0]) / 1024, 2)
    except Exception:
        pass
    dev = subprocess.run(["xcrun", "simctl", "list", "devices"], capture_output=True, text=True).stdout
    name = re.search(r"([^\n(]+)\(" + a.udid + r"\)", dev)
    device = (name.group(1).strip() if name else a.udid).replace(" ", "_") + "-simulator"
    d = os.path.join(a.out, "runs", "ios", device)
    os.makedirs(d, exist_ok=True)
    n_runs = max(len(m["values"]) for m in metrics.values())
    for n in range(1, n_runs + 1):
        rec = {"app": a.app, "impl": a.impl, "platform": "ios", "device": device, "workload": a.workload, "run": n, "size_mb": size,
               "metrics": {k: v["values"][n - 1] for k, v in metrics.items() if len(v["values"]) >= n}}
        with open(os.path.join(d, f"{a.app}-{a.impl}-{a.workload}-{n}.json"), "w") as f:
            json.dump(rec, f, indent=1)
    print(a.app, a.impl, a.workload, json.dumps({k: round(v["average"], 3) for k, v in metrics.items()}))

main()
