//! Headless frame-cost benchmark: how long Rust takes to build a frame (`Runtime::frame()` plus a
//! copy of the draw commands, which is what crossing to the host costs at minimum), per workload.
//! No UI, no device: the clock is pinned, so every run does exactly the same work.
//!
//!   cargo run --release -p rustcanvas-bench [-- --out bench/results --runs 5]
//!
//! Writes `<out>/headless.json` (one record per run) and prints a summary with the pass check.
use game2048::Game2048;
use rustcanvas::{App, Dir, Insets, Phase, Runtime};
use serde_json::{json, Value};
use std::time::Instant;
use todo::Todo;

const W: f32 = 393.0;
const H: f32 = 852.0;
const INSETS: Insets = Insets {
    top: 59.0,
    left: 0.0,
    bottom: 34.0,
    right: 0.0,
};
const FRAME_MS: u64 = 16;
/// Each run repeats its workload this many times and pools the samples.
const REPEATS: usize = 30;
/// Plan threshold: Rust frame build p99 for the 1000-row fling, in microseconds.
const P99_LIMIT_US: f64 = 2000.0;

#[derive(Default)]
struct Sampler {
    us: Vec<f64>,
    cmds: Vec<usize>,
}

impl Sampler {
    /// Pools the samples of several repeats of one workload (microsecond timings are noisy).
    fn merge(&mut self, other: Sampler) {
        self.us.extend(other.us);
        self.cmds.extend(other.cmds);
    }

    /// Times one frame build plus the scene copy.
    fn frame<A: App>(&mut self, rt: &mut Runtime<A>) {
        let t = Instant::now();
        let f = rt.frame();
        let scene = f.cmds.clone();
        let d = t.elapsed();
        self.cmds.push(scene.len());
        std::hint::black_box((&scene, &f));
        self.us.push(d.as_secs_f64() * 1e6);
    }

    fn record(&self, app: &str, workload: &str, rows: usize, run: usize) -> Value {
        let mut v = self.us.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let pct = |p: f64| v[(((v.len() - 1) as f64) * p).round() as usize];
        json!({
            "app": app, "impl": "rustcanvas", "platform": "headless",
            "device": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            "workload": workload, "rows": rows, "run": run,
            "frames": { "count": v.len() },
            "rust_us": { "p50": pct(0.5), "p95": pct(0.95), "p99": pct(0.99), "max": v[v.len() - 1] },
            "cmds": { "avg": self.cmds.iter().sum::<usize>() / self.cmds.len().max(1), "max": self.cmds.iter().max().copied().unwrap_or(0) },
        })
    }
}

fn todo_rt(rows: usize) -> Runtime<Todo> {
    let mut rt = Runtime::<Todo>::new("");
    rt.app = Todo::seeded(rows);
    rt.resize(W, H, INSETS);
    rt.clock.set(0);
    rt
}

fn tap<A: App>(rt: &mut Runtime<A>, t: u64, x: f32, y: f32) {
    rt.clock.set(t);
    rt.pointer(Phase::Down, x, y);
    rt.clock.set(t + 40);
    rt.pointer(Phase::Up, x, y);
}

/// W1: ten seconds of nothing at 60 Hz.
fn idle(rows: usize) -> Sampler {
    let mut rt = todo_rt(rows);
    let mut s = Sampler::default();
    for i in 0..600 {
        rt.clock.set(i * FRAME_MS);
        s.frame(&mut rt);
    }
    s
}

/// W2: ten fast swipes, one second apart, alternating up and down; sample every frame of each fling.
fn fling(rows: usize) -> Sampler {
    let mut rt = todo_rt(rows);
    let mut s = Sampler::default();
    let mut t = 0;
    for k in 0..10 {
        let (y0, y1) = if k % 2 == 0 {
            (700.0, 400.0)
        } else {
            (400.0, 700.0)
        };
        rt.clock.set(t);
        rt.pointer(Phase::Down, 200.0, y0);
        for step in 1..=6 {
            rt.clock.set(t + 10 * step);
            rt.pointer(Phase::Move, 200.0, y0 + (y1 - y0) * step as f32 / 6.0);
            s.frame(&mut rt);
        }
        rt.clock.set(t + 60);
        rt.pointer(Phase::Up, 200.0, y1);
        for f in 1..=62 {
            rt.clock.set(t + 60 + FRAME_MS * f);
            s.frame(&mut rt);
        }
        t += 1060;
    }
    s
}

/// W3: type a title, add it, then toggle five rows (each animates for 220 ms).
fn interact(rows: usize) -> Sampler {
    let mut rt = todo_rt(rows);
    let mut s = Sampler::default();
    let mut t = 100;
    let field = rt
        .frame()
        .fields
        .first()
        .map(|f| (f.rect.x + f.rect.w / 2.0, f.rect.y + f.rect.h / 2.0))
        .expect("a text field");
    tap(&mut rt, t, field.0, field.1);
    for c in "Buy oat milk".chars() {
        t += 120;
        rt.clock.set(t);
        rt.text_input(&c.to_string());
        s.frame(&mut rt);
    }
    t += 120;
    rt.clock.set(t);
    rt.key(rustcanvas::Key::Enter);
    s.frame(&mut rt);
    for k in 0..5 {
        t += 400;
        let frame = rt.frame();
        let hit = frame
            .hits
            .iter()
            .filter(|h| {
                h.action()
                    .is_some_and(|a| Todo::action_id(a).starts_with("Toggle:"))
            })
            .nth(k)
            .expect("a row to toggle");
        let (x, y) = (hit.rect.x + 20.0, hit.rect.y + hit.rect.h / 2.0);
        tap(&mut rt, t, x, y);
        for f in 1..=15 {
            rt.clock.set(t + 40 + FRAME_MS * f);
            s.frame(&mut rt);
        }
        t += 40 + 15 * FRAME_MS;
    }
    s
}

/// W4: twenty swipes, 400 ms apart; every frame of the slide, merge pop and score count-up is sampled.
fn slide() -> Sampler {
    let mut rt = Runtime::<Game2048>::new("");
    rt.resize(W, H, INSETS);
    rt.clock.set(0);
    let mut s = Sampler::default();
    for k in 0..20u64 {
        let t = k * 400;
        rt.clock.set(t);
        rt.swipe([Dir::Left, Dir::Up, Dir::Right, Dir::Down][(k % 4) as usize]);
        for f in 0..25 {
            rt.clock.set(t + FRAME_MS * f);
            s.frame(&mut rt);
        }
    }
    s
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str, default: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
            .unwrap_or(default.to_string())
    };
    let out = arg("--out", "bench/results");
    let runs: usize = arg("--runs", "5").parse().expect("--runs N");

    type Workload = (&'static str, &'static str, usize, Box<dyn Fn() -> Sampler>);
    let workloads: Vec<Workload> = vec![
        ("todo", "W1-idle", 40, Box::new(|| idle(40))),
        ("todo", "W2-fling", 1000, Box::new(|| fling(1000))),
        ("todo", "W3-interact", 1000, Box::new(|| interact(1000))),
        ("game2048", "W4-slide", 0, Box::new(slide)),
    ];

    let mut records = Vec::new();
    println!(
        "{:<10} {:<12} {:>5} {:>9} {:>9} {:>9} {:>9} {:>16}",
        "app", "workload", "rows", "p50 us", "p95 us", "p99 us", "max us", "p99 spread"
    );
    let mut failed = false;
    for (app, name, rows, run) in &workloads {
        let run = || {
            let mut pooled = Sampler::default();
            for _ in 0..REPEATS {
                pooled.merge(run());
            }
            pooled
        };
        run(); // warm-up, discarded
        let mut p99s = Vec::new();
        let mut last = Value::Null;
        for n in 1..=runs {
            let rec = run().record(app, name, *rows, n);
            p99s.push(rec["rust_us"]["p99"].as_f64().unwrap());
            last = rec.clone();
            records.push(rec);
        }
        let mut sorted = p99s.clone();
        sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let median = sorted[sorted.len() / 2];
        let spread = (sorted[sorted.len() - 1] - sorted[0]) / median;
        let r = &last["rust_us"];
        println!(
            "{:<10} {:<12} {:>5} {:>9.0} {:>9.0} {:>9.0} {:>9.0} {:>8.1}us {:>4.0}%",
            app,
            name,
            rows,
            r["p50"].as_f64().unwrap(),
            r["p95"].as_f64().unwrap(),
            median,
            r["max"].as_f64().unwrap(),
            sorted[sorted.len() - 1] - sorted[0],
            spread * 100.0
        );
        if *name == "W2-fling" && median > P99_LIMIT_US {
            failed = true;
        }
    }
    std::fs::create_dir_all(&out).expect("create out dir");
    std::fs::write(
        format!("{out}/headless.json"),
        serde_json::to_string_pretty(&records).unwrap(),
    )
    .expect("write headless.json");
    println!(
        "\nthreshold: W2 1000-row fling p99 <= {P99_LIMIT_US:.0} us -> {}",
        if failed { "FAIL" } else { "PASS" }
    );
    println!("wrote {out}/headless.json ({} records)", records.len());
}
