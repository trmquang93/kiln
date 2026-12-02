use counter::Counter;
use kiln::{DrawCmd, Insets, Phase, Rect, Runtime};
use serde_json::Value;

fn app() -> Runtime<Counter> {
    let mut rt = Runtime::new("");
    rt.resize(393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 });
    rt
}

fn ls(rt: &mut Runtime<Counter>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn ok(rt: &mut Runtime<Counter>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

#[test]
fn counting_and_resetting() {
    let mut a = app();
    for _ in 0..3 {
        ok(&mut a, "Increment");
    }
    ok(&mut a, "Decrement");
    assert_eq!(ls(&mut a)["state"]["count"], 2);
    assert!(ls(&mut a)["texts"].as_array().unwrap().iter().any(|t| t == "2"));
    ok(&mut a, "Reset");
    assert_eq!(ls(&mut a)["state"]["count"], 0);
}

#[test]
fn settings_toggle_the_theme_and_hide_counter_actions() {
    let mut a = app();
    ok(&mut a, "Tab:Settings");
    ok(&mut a, "ToggleDark");
    assert_eq!(ls(&mut a)["dark"], true);
    let r: Value = serde_json::from_str(&a.perform("Increment")).unwrap();
    assert_eq!(r["ok"], false);
}

#[test]
fn a_real_tap_on_a_listed_rect_behaves_like_perform() {
    let mut a = app();
    let d = ls(&mut a);
    let plus = d["actions"].as_array().unwrap().iter().find(|x| x["id"] == "Increment").unwrap();
    let r: Vec<f32> = plus["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    a.pointer(Phase::Down, x, y);
    a.pointer(Phase::Up, x, y);
    assert_eq!(ls(&mut a)["state"]["count"], 1);
}

#[test]
fn every_action_is_on_screen_and_big_enough_to_tap_on_small_and_landscape_views() {
    for (w, h, i) in [
        (320.0, 568.0, Insets { top: 20.0, ..Default::default() }),
        (852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
    ] {
        let mut rt = Runtime::<Counter>::new("");
        rt.resize(w, h, i);
        for tab in ["Counter", "Settings"] {
            rt.perform(&format!("Tab:{tab}"));
            for a in ls(&mut rt)["actions"].as_array().unwrap() {
                let v: Vec<f64> = a["rect"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
                assert!(v[0] >= -0.5 && v[1] >= -0.5 && v[0] + v[2] <= w as f64 + 0.5 && v[1] + v[3] <= h as f64 + 0.5, "{tab} {} {v:?} on {w}x{h}", a["id"]);
                assert!(v[2] >= 28.0 && v[3] >= 28.0, "{tab} {} too small: {v:?}", a["id"]);
            }
        }
    }
}

#[test]
fn inbox_file_drives_a_running_app() {
    let dir = std::env::temp_dir().join(format!("kiln-counter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut a = Runtime::<Counter>::new(dir.to_str().unwrap());
    a.resize(393.0, 852.0, Insets::default());
    assert!(!a.pump());
    std::fs::write(dir.join("agent-in.txt"), "do Increment; do Increment; ls").unwrap();
    assert!(a.pump());
    let out = std::fs::read_to_string(dir.join("agent-out.txt")).unwrap();
    let last: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    assert_eq!(last["state"]["count"], 2);
    let _ = std::fs::remove_dir_all(dir);
}

// --- screenshot (headless renderer) ---

const BG: [u8; 4] = [0xFA, 0xF8, 0xEF, 0xFF];
const ACCENT: [u8; 4] = [0xE8, 0x66, 0x3A, 0xFF];

fn centre(a: &Value) -> (u32, u32) {
    let v: Vec<f64> = a["rect"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
    (((v[0] + v[2] / 2.0) * 2.0) as u32, ((v[1] + v[3] / 2.0) * 2.0) as u32)
}

#[test]
fn screenshot_draws_what_describe_lists() {
    let mut a = app();
    let img = a.screenshot(2.0).unwrap();
    assert_eq!((img.width(), img.height()), (786, 1704));
    assert_eq!(img.pixel(2, 2), BG);
    let d = ls(&mut a);
    let find = |d: &Value, id: &str| d["actions"].as_array().unwrap().iter().find(|x| x["id"] == id).cloned();
    // The primary "+" button is drawn in the accent color where describe says it is; "-" is not.
    let plus = find(&d, "Increment").unwrap();
    let (x, y) = centre(&plus);
    assert_eq!(img.pixel(x - 40, y), ACCENT);
    let minus = find(&d, "Decrement").unwrap();
    let (x, y) = centre(&minus);
    assert_ne!(img.pixel(x - 40, y), ACCENT);
    // After switching tab the "+" button is neither listed nor drawn.
    ok(&mut a, "Tab:Settings");
    assert!(find(&ls(&mut a), "Increment").is_none());
    let img = a.screenshot(2.0).unwrap();
    let (x, y) = centre(&plus);
    assert_ne!(img.pixel(x - 40, y), ACCENT);
}

#[test]
fn screenshot_command_writes_a_png_and_reports_its_size() {
    let dir = std::env::temp_dir().join(format!("kiln-shot-counter-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("shot.png");
    let mut a = app();
    let r: Value = serde_json::from_str(&a.run_command(&format!("screenshot {}", path.display()))).unwrap();
    assert_eq!((r["ok"].as_bool(), r["width_px"].as_u64(), r["height_px"].as_u64()), (Some(true), Some(786), Some(1704)), "{r}");
    let png = std::fs::read(&path).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 786, "IHDR width");
    let r: Value = serde_json::from_str(&a.run_command(&format!("screenshot {} 1", path.display()))).unwrap();
    assert_eq!((r["width_px"].as_u64(), r["height_px"].as_u64()), (Some(393), Some(852)), "{r}");
    for bad in ["screenshot", "screenshot a.png 0", "screenshot a.png x", "screenshot /nonexistent-dir/x.png"] {
        let r: Value = serde_json::from_str(&a.run_command(bad)).unwrap();
        assert_eq!(r["ok"], false, "{bad}: {r}");
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn screenshot_shows_every_listed_action_on_small_and_landscape_views() {
    for (w, h, i) in [
        (320.0, 568.0, Insets { top: 20.0, ..Default::default() }),
        (852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
    ] {
        let mut rt = Runtime::<Counter>::new("");
        rt.resize(w, h, i);
        for tab in ["Counter", "Settings"] {
            rt.perform(&format!("Tab:{tab}"));
            let img = rt.screenshot(2.0).unwrap();
            assert_eq!((img.width(), img.height()), ((w * 2.0) as u32, (h * 2.0) as u32));
            for a in ls(&mut rt)["actions"].as_array().unwrap() {
                let (x, y) = centre(a);
                // Control backgrounds differ from the page background: something is drawn there.
                assert_ne!(img.pixel(x - 12, y), BG, "{tab} {} on {w}x{h}", a["id"]);
            }
        }
    }
}

// ---- layout: hit rect = drawn rect, at normal, small and landscape sizes ----------------------

const SIZES: [(&str, f32, f32, Insets); 3] = [
    ("normal", 393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 }),
    ("small", 320.0, 568.0, Insets { top: 20.0, left: 0.0, bottom: 0.0, right: 0.0 }),
    ("landscape", 852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
];

fn rect(v: &Value) -> Rect {
    let n: Vec<f32> = v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap() as f32).collect();
    Rect::new(n[0], n[1], n[2], n[3])
}

/// `describe` rounds rects to 0.1 pt; the draw commands are exact.
fn same(a: &Rect, b: &Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)].iter().all(|(p, q)| (p - q).abs() <= 0.06)
}

fn is_drawn(pixels: &[Rect], r: &Rect) -> bool {
    pixels.iter().any(|p| same(p, r))
}

/// Every rect something is drawn into: fills, texts and images.
fn drawn(rt: &mut Runtime<Counter>) -> Vec<Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundRect { x, y, w, h, .. } | DrawCmd::Text { x, y, w, h, .. } | DrawCmd::Image { x, y, w, h, .. } => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_described_rect_is_drawn_and_tapping_its_centre_runs_that_action() {
    for (name, w, h, insets) in SIZES {
        for tab in ["Counter", "Settings"] {
            let mut rt = Runtime::<Counter>::new("");
            rt.resize(w, h, insets);
            ok(&mut rt, &format!("Tab:{tab}"));
            let pixels = drawn(&mut rt);
            let actions = ls(&mut rt)["actions"].as_array().unwrap().clone();
            assert!(actions.len() >= 3, "{name} {tab}: {actions:?}");
            for a in &actions {
                let r = rect(&a["rect"]);
                assert!(is_drawn(&pixels, &r), "{name} {tab} {}: described {r:?} is not drawn", a["id"]);
            }
        }
        // A real tap at the centre of a described rect is the action (not just `perform`).
        let mut rt = Runtime::<Counter>::new("");
        rt.resize(w, h, insets);
        for id in ["Increment", "Increment", "Decrement"] {
            let d = ls(&mut rt);
            let r = rect(&d["actions"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["rect"]);
            let (x, y) = r.center();
            rt.pointer(Phase::Down, x, y);
            rt.pointer(Phase::Up, x, y);
        }
        assert_eq!(ls(&mut rt)["state"]["count"], 1, "{name}");
    }
}

#[test]
fn the_counter_screen_is_laid_out_without_overlap_and_inside_the_safe_area() {
    for (name, w, h, insets) in SIZES {
        let mut rt = Runtime::<Counter>::new("");
        rt.resize(w, h, insets);
        let d = ls(&mut rt);
        let find = |id: &str| rect(&d["actions"].as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()["rect"]);
        let (dec, inc, reset) = (find("Decrement"), find("Increment"), find("Reset"));
        let safe = Rect::new(insets.left, insets.top, w - insets.left - insets.right, h - insets.top - insets.bottom);
        // Side by side, equal, centred; Reset below them.
        assert_eq!((dec.y, dec.w, dec.h), (inc.y, inc.w, inc.h), "{name}");
        assert_eq!(inc.x - dec.right(), 20.0, "{name}");
        assert!(((dec.x + inc.right()) / 2.0 - (safe.x + safe.w / 2.0)).abs() < 0.01, "{name}: buttons centred in the safe width");
        assert!(reset.y >= dec.bottom() && (reset.center().0 - (safe.x + safe.w / 2.0)).abs() < 0.01, "{name}");
        // The big number sits between the subtitle and the buttons: it is drawn, and does not overlap them.
        let big = rt.frame().cmds.iter().find_map(|c| match c {
            DrawCmd::Text { text, x, y, w, h, size, .. } if *size == 96.0 && text == "0" => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        });
        let big = big.unwrap_or_else(|| panic!("{name}: count not drawn"));
        assert!(big.bottom() <= dec.y, "{name}: count {big:?} overlaps buttons {dec:?}");
        let subtitle = drawn(&mut rt).into_iter().find(|r| r.h == 24.0).unwrap_or_else(|| panic!("{name}: no subtitle"));
        assert!(big.y >= subtitle.bottom(), "{name}: count {big:?} overlaps the subtitle {subtitle:?}");
        for r in [dec, inc, reset] {
            assert!(r.x >= safe.x && r.right() <= safe.right() && r.bottom() <= safe.bottom(), "{name}: {r:?} outside {safe:?}");
        }
    }
}

fn nodes(rt: &mut Runtime<Counter>) -> Vec<Value> {
    ls(rt)["nodes"].as_array().unwrap().clone()
}

fn rect_v(v: &Value) -> Vec<f64> {
    v["rect"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

#[test]
fn the_accessibility_tree_is_the_same_frame_as_the_actions_on_every_size() {
    for (w, h, i) in [
        (393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 }),
        (320.0, 568.0, Insets { top: 20.0, ..Default::default() }),
        (852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
    ] {
        let mut rt = Runtime::<Counter>::new("");
        rt.resize(w, h, i);
        for tab in ["Counter", "Settings"] {
            rt.perform(&format!("Tab:{tab}"));
            let d = ls(&mut rt);
            let nodes = d["nodes"].as_array().unwrap();
            // Every listed action is a node with the same id, rect and label; and the other way round.
            for a in d["actions"].as_array().unwrap().iter().filter(|a| a.get("rect").is_some()) {
                let n = nodes.iter().find(|n| n["action"] == a["id"]).unwrap_or_else(|| panic!("{tab}: no node for {a} on {w}x{h}"));
                assert_eq!(n["rect"], a["rect"], "{tab} {} on {w}x{h}", a["id"]);
                assert_eq!(n["label"], a["label"]);
            }
            for n in nodes {
                if n["action"].is_string() {
                    assert!(d["actions"].as_array().unwrap().iter().any(|a| a["id"] == n["action"]), "{n}");
                }
                let r = rect_v(n);
                assert!(r[0] >= -0.5 && r[1] >= -0.5 && r[0] + r[2] <= w as f64 + 0.5 && r[1] + r[3] <= h as f64 + 0.5, "{tab} {n} on {w}x{h}");
                assert!(!n["label"].as_str().unwrap().is_empty(), "{n}");
                if n["role"] != "text" {
                    assert!(r[2] >= 28.0 && r[3] >= 28.0, "{tab} {n} too small on {w}x{h}");
                }
            }
            // Every visible text is spoken: by a text node or by the label of what holds it.
            for t in d["texts"].as_array().unwrap() {
                let spoken = nodes.iter().filter(|n| n["label"].as_str().unwrap().split(", ").any(|l| l == t.as_str().unwrap())).count();
                assert!(spoken >= 1, "{tab}: '{t}' on {w}x{h}: {nodes:?}");
            }
        }
    }
}

#[test]
fn roles_labels_and_reading_order_on_the_counter_screen() {
    let mut a = app();
    let n = nodes(&mut a);
    let seen: Vec<(&str, &str)> = n.iter().map(|n| (n["role"].as_str().unwrap(), n["label"].as_str().unwrap())).collect();
    assert_eq!(
        seen,
        [("text", "Counter"), ("text", "Drawn and driven by Rust"), ("text", "0"), ("button", "−"), ("button", "+"), ("button", "Reset"), ("button", "Counter"), ("button", "Settings")]
    );
    let tabs: Vec<_> = n.iter().filter(|n| n["selected"].is_boolean()).map(|n| (n["label"].as_str().unwrap(), n["selected"].as_bool().unwrap())).collect();
    assert_eq!(tabs, [("Counter", true), ("Settings", false)]);
    // Reading order: top to bottom.
    let ys: Vec<f64> = n.iter().map(|n| rect_v(n)[1]).collect();
    assert!(ys.windows(2).all(|w| w[0] <= w[1]), "{ys:?}");
}

#[test]
fn a_switch_node_reports_its_state_and_a_tap_on_its_rect_flips_it() {
    let mut a = app();
    ok(&mut a, "Tab:Settings");
    let sw = |a: &mut Runtime<Counter>| nodes(a).into_iter().find(|n| n["role"] == "switch").unwrap();
    let n = sw(&mut a);
    assert_eq!((n["label"].as_str().unwrap(), n["checked"].as_bool().unwrap(), n["action"].as_str().unwrap()), ("Dark mode", false, "ToggleDark"));
    let r = rect_v(&n);
    let (x, y) = ((r[0] + r[2] / 2.0) as f32, (r[1] + r[3] / 2.0) as f32);
    a.pointer(Phase::Down, x, y);
    a.pointer(Phase::Up, x, y);
    assert_eq!(sw(&mut a)["checked"], true);
}

#[test]
fn the_a11y_command_prints_just_the_tree() {
    let mut a = app();
    let v: Value = serde_json::from_str(&a.run_command("a11y")).unwrap();
    assert_eq!(v["screen"], ls(&mut a)["screen"]);
    assert_eq!(v["nodes"], ls(&mut a)["nodes"]);
    // The typed call hosts use agrees with the JSON.
    let typed = a.accessibility();
    assert_eq!(typed.len(), v["nodes"].as_array().unwrap().len());
    assert_eq!(typed[3].action.as_deref(), Some("Decrement"));
}
