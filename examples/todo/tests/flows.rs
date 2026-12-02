use kiln::{Insets, Runtime};
use serde_json::Value;
use todo::Todo;

fn app() -> Runtime<Todo> {
    let mut rt = Runtime::new("");
    rt.resize(393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 });
    rt
}

fn ls(rt: &mut Runtime<Todo>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn ok(rt: &mut Runtime<Todo>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

fn sees(rt: &mut Runtime<Todo>, text: &str) -> bool {
    ls(rt)["texts"].as_array().unwrap().iter().any(|t| t == text)
}

#[test]
fn starts_with_three_open_tasks() {
    let mut a = app();
    assert_eq!(ls(&mut a)["state"]["left"], 3);
    assert!(sees(&mut a, "3 left") && sees(&mut a, "Buy milk"));
}

#[test]
fn checking_off_filters_and_clearing() {
    let mut a = app();
    ok(&mut a, "Toggle:1");
    assert!(sees(&mut a, "2 left"));
    ok(&mut a, "Filter:Done");
    assert!(sees(&mut a, "Buy milk") && !sees(&mut a, "Ship it"));
    ok(&mut a, "Filter:Active");
    assert!(!sees(&mut a, "Buy milk") && sees(&mut a, "Ship it"));
    ok(&mut a, "Filter:All");
    ok(&mut a, "ClearDone");
    assert_eq!(ls(&mut a)["state"]["tasks"].as_array().unwrap().len(), 2);
}

fn cmd(rt: &mut Runtime<Todo>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap()
}

#[test]
fn add_needs_a_title_and_uses_the_typed_one() {
    let mut a = app();
    // Nothing typed: Add is not offered.
    assert_eq!(cmd(&mut a, "do Add")["ok"], false);
    assert_eq!(cmd(&mut a, "type hello")["ok"], false, "no field is focused yet");
    ok(&mut a, "Focus:new_task");
    assert_eq!(cmd(&mut a, "type Call mum")["value"], "Call mum");
    assert_eq!(ls(&mut a)["fields"][0]["focused"], true);
    ok(&mut a, "Add");
    assert!(sees(&mut a, "Call mum"));
    assert_eq!(ls(&mut a)["state"]["draft"], "");
    assert_eq!(ls(&mut a)["state"]["tasks"][3]["title"], "Call mum");
}

#[test]
fn enter_submits_backspace_edits_and_blank_titles_are_ignored() {
    let mut a = app();
    ok(&mut a, "Focus:new_task");
    cmd(&mut a, "type   ");
    cmd(&mut a, "key Enter");
    assert_eq!(ls(&mut a)["state"]["tasks"].as_array().unwrap().len(), 3);
    cmd(&mut a, "type Walkk");
    assert_eq!(cmd(&mut a, "key Backspace")["value"], "  Walk");
    cmd(&mut a, "type  dog");
    assert_eq!(cmd(&mut a, "key Enter")["changed"], true);
    assert!(sees(&mut a, "Walk dog"), "{}", ls(&mut a));
    assert_eq!(cmd(&mut a, "key Tab")["ok"], false);
}

#[test]
fn a_real_tap_focuses_the_field_and_a_tap_elsewhere_dismisses_the_keyboard() {
    let mut a = app();
    assert_eq!(ls(&mut a)["keyboard"], false);
    let d = ls(&mut a);
    let r = d["fields"][0]["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    cmd(&mut a, &format!("tap {} {}", r[0] + 20.0, r[1] + 10.0));
    assert_eq!(ls(&mut a)["keyboard"], true);
    assert!(a.wants_keyboard());
    cmd(&mut a, "tap 5 700"); // empty space
    assert!(!a.wants_keyboard());
}

#[test]
fn text_with_a_semicolon_survives_the_command_splitter() {
    let mut a = app();
    ok(&mut a, "Focus:new_task");
    for line in kiln::agent::split_commands("type a\\;b; ls") {
        a.run_command(&line);
    }
    assert_eq!(ls(&mut a)["state"]["draft"], "a;b");
}

#[test]
fn add_and_delete() {
    let mut a = app();
    ok(&mut a, "Focus:new_task");
    cmd(&mut a, "type Extra");
    ok(&mut a, "Add");
    assert!(sees(&mut a, "Extra"));
    ok(&mut a, "Delete:2");
    let tasks = ls(&mut a)["state"]["tasks"].clone();
    assert!(tasks.as_array().unwrap().iter().all(|t| t["id"] != 2));
}

#[test]
fn clear_done_is_offered_only_when_something_is_done() {
    let mut a = app();
    let r: Value = serde_json::from_str(&a.perform("ClearDone")).unwrap();
    assert_eq!(r["ok"], false);
    ok(&mut a, "Toggle:3");
    ok(&mut a, "ClearDone");
}

#[test]
fn checking_a_task_animates_on_the_framework_clock() {
    let mut a = app();
    a.clock.set(5_000);
    a.dispatch(todo::Action::Toggle(1));
    a.frame();
    assert!(a.is_animating(), "the check mark grows in");
    a.clock.skip(1_000);
    a.frame();
    assert!(!a.is_animating());
}

fn add_many(a: &mut Runtime<Todo>, n: usize) {
    ok(a, "Focus:new_task");
    for i in 1..=n {
        cmd(a, &format!("type Item {i}"));
        cmd(a, "key Enter");
    }
}

#[test]
fn a_long_list_scrolls_and_only_shows_what_is_on_screen() {
    let mut a = app();
    add_many(&mut a, 12); // 15 tasks, 64 pt each: more than fits
    assert!(sees(&mut a, "Buy milk") && !sees(&mut a, "Item 12"));
    let d = ls(&mut a);
    assert_eq!(d["state"]["tasks"].as_array().unwrap().len(), 15);
    assert_eq!(d["scrolls"][0]["id"], "tasks");
    assert_eq!(d["scrolls"][0]["offset"], 0.0);
    assert!(d["scrolls"][0]["max_offset"].as_f64().unwrap() > 300.0);
    // An off-screen task cannot be toggled until it is scrolled into view.
    assert_eq!(cmd(&mut a, "do Toggle:15")["ok"], false);
    cmd(&mut a, "scroll tasks bottom");
    assert!(sees(&mut a, "Item 12") && !sees(&mut a, "Buy milk"));
    ok(&mut a, "Toggle:15");
    assert_eq!(ls(&mut a)["state"]["tasks"][14]["done"], true);
}

#[test]
fn dragging_the_list_with_a_finger_scrolls_it() {
    let mut a = app();
    add_many(&mut a, 12);
    let before = ls(&mut a)["scrolls"][0]["rect"].clone();
    let y = before[1].as_f64().unwrap() + 200.0;
    cmd(&mut a, &format!("drag 100 {y} 100 {}", y - 150.0));
    let after = ls(&mut a);
    assert_eq!(after["scrolls"][0]["offset"], 150.0);
    assert!(!sees(&mut a, "Buy milk"));
    assert_eq!(after["state"]["tasks"].as_array().unwrap().iter().filter(|t| t["done"] == true).count(), 0, "a drag is not a tap");
}

#[test]
fn deleting_rows_shrinks_the_scroll_range() {
    let mut a = app();
    add_many(&mut a, 12);
    cmd(&mut a, "scroll tasks bottom");
    // Each delete removes the last row, which is always in view at the bottom.
    for id in (4..=15).rev() {
        ok(&mut a, &format!("Delete:{id}"));
    }
    let d = ls(&mut a);
    assert_eq!(d["scrolls"][0]["offset"], 0.0);
    assert_eq!(d["scrolls"][0]["max_offset"], 0.0);
    assert!(sees(&mut a, "Buy milk"));
}

#[test]
fn host_status_reports_keyboard_and_animation_in_one_call() {
    // What a host asks after every event or frame: `UiApp::status` must agree with the runtime.
    let app = todo::kiln_host::UiApp::new(String::new());
    app.resize(393.0, 852.0, todo::kiln_host::Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 });
    let idle = app.status();
    assert!(!idle.keyboard && !idle.dark);
    let d: Value = serde_json::from_str(&app.describe()).unwrap();
    let r = d["fields"][0]["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect::<Vec<_>>();
    for phase in [todo::kiln_host::PointerPhase::Down, todo::kiln_host::PointerPhase::Up] {
        app.pointer(phase, r[0] + 20.0, r[1] + 10.0);
    }
    assert!(app.status().keyboard, "tapping the field asks for the keyboard");
    assert_eq!(app.status().keyboard, app.wants_keyboard());
    assert_eq!(app.status().animating, app.is_animating());
}

// --- screenshot (headless renderer) ---

const BG: [u8; 4] = [0xFA, 0xF8, 0xEF, 0xFF];
const ACCENT: [u8; 4] = [0xE8, 0x66, 0x3A, 0xFF];

fn px(v: f64) -> u32 {
    (v * 2.0).round() as u32
}

fn count(img: &kiln::render::Image, want: [u8; 4]) -> usize {
    (0..img.height()).flat_map(|y| (0..img.width()).map(move |x| (x, y))).filter(|&(x, y)| img.pixel(x, y) == want).count()
}

#[test]
fn screenshot_follows_the_state_checking_a_task_paints_its_box() {
    let mut a = app();
    let before = a.screenshot(2.0).unwrap();
    assert_eq!((before.width(), before.height()), (786, 1704));
    ok(&mut a, "Toggle:1");
    let after = a.screenshot(2.0).unwrap();
    // The check box is accent colored once the task is done (the "All" filter chip already is).
    assert!(count(&after, ACCENT) > count(&before, ACCENT), "no new accent pixels after Toggle:1");
    // Each listed action's rect is drawn: the field, chips and rows all differ from the page.
    for act in ls(&mut a)["actions"].as_array().unwrap() {
        let r: Vec<f64> = act["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert_ne!(after.pixel(px(r[0] + r[2] - 4.0), px(r[1] + r[3] / 2.0)), BG, "{act}");
    }
}

#[test]
fn screenshot_clips_a_scrolled_list_to_its_area() {
    let mut a = app();
    add_many(&mut a, 12);
    cmd(&mut a, "scroll tasks 150"); // a row straddles the top edge of the area
    let r = ls(&mut a)["scrolls"][0]["rect"].clone();
    let (x, y) = (px(r[0].as_f64().unwrap() + 100.0), r[1].as_f64().unwrap());
    let img = a.screenshot(2.0).unwrap();
    assert_ne!(img.pixel(x, px(y + 2.0)), BG, "the partly scrolled row shows inside the area");
    assert_eq!(img.pixel(x, px(y - 3.0)), BG, "but does not bleed above it");
}

#[test]
fn screenshot_fits_small_and_landscape_views() {
    for (w, h, i) in [(320.0, 568.0, Insets { top: 20.0, ..Default::default() }), (852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 })] {
        let mut rt = Runtime::<Todo>::new("");
        rt.resize(w, h, i);
        let img = rt.screenshot(2.0).unwrap();
        assert_eq!((img.width(), img.height()), ((w * 2.0) as u32, (h * 2.0) as u32));
        for act in ls(&mut rt)["actions"].as_array().unwrap() {
            let v: Vec<f64> = act["rect"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
            assert_ne!(img.pixel(px(v[0] + v[2] - 4.0), px(v[1] + v[3] / 2.0)), BG, "{act} on {w}x{h}");
        }
    }
}
