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
