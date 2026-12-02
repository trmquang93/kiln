use counter::Counter;
use kiln::{Insets, Phase, Runtime};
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

fn nodes(rt: &mut Runtime<Counter>) -> Vec<Value> {
    ls(rt)["nodes"].as_array().unwrap().clone()
}

fn rect(v: &Value) -> Vec<f64> {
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
                let r = rect(n);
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
    let ys: Vec<f64> = n.iter().map(|n| rect(n)[1]).collect();
    assert!(ys.windows(2).all(|w| w[0] <= w[1]), "{ys:?}");
}

#[test]
fn a_switch_node_reports_its_state_and_a_tap_on_its_rect_flips_it() {
    let mut a = app();
    ok(&mut a, "Tab:Settings");
    let sw = |a: &mut Runtime<Counter>| nodes(a).into_iter().find(|n| n["role"] == "switch").unwrap();
    let n = sw(&mut a);
    assert_eq!((n["label"].as_str().unwrap(), n["checked"].as_bool().unwrap(), n["action"].as_str().unwrap()), ("Dark mode", false, "ToggleDark"));
    let r = rect(&n);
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
