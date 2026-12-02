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

/// One entry of `describe()["scrolls"]` by id.
fn area(d: &Value, id: &str) -> Value {
    d["scrolls"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap_or_else(|| panic!("no scroll area {id}: {}", d["scrolls"])).clone()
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
    assert_eq!(area(&d, "tasks")["axis"], "vertical");
    assert_eq!(area(&d, "tasks")["offset"], 0.0);
    assert!(area(&d, "tasks")["max_offset"].as_f64().unwrap() > 300.0);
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
    let before = area(&ls(&mut a), "tasks")["rect"].clone();
    let y = before[1].as_f64().unwrap() + 200.0;
    cmd(&mut a, &format!("drag 100 {y} 100 {}", y - 150.0));
    let after = ls(&mut a);
    assert_eq!(area(&after, "tasks")["offset"], 150.0);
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
    assert_eq!(area(&d, "tasks")["offset"], 0.0);
    assert_eq!(area(&d, "tasks")["max_offset"], 0.0);
    assert!(sees(&mut a, "Buy milk"));
}

// ---- overscroll bounce, horizontal areas, wheel ------------------------------------------------

use kiln::draw::Phase;

type Size = (&'static str, f32, f32, Insets);

/// A normal phone, a small one (iPhone SE) and a phone on its side with a notch and home indicator.
fn sizes() -> [Size; 3] {
    [
        ("portrait", 393.0, 852.0, Insets { top: 59.0, left: 0.0, bottom: 34.0, right: 0.0 }),
        ("small", 320.0, 568.0, Insets { top: 20.0, left: 0.0, bottom: 0.0, right: 0.0 }),
        ("landscape", 852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
    ]
}

/// A todo list with 15 tasks at `size`, on a pinned clock (so every animation is a function of it).
fn sized(size: &Size) -> Runtime<Todo> {
    let mut a = Runtime::new("");
    a.resize(size.1, size.2, size.3);
    a.clock.set(10_000);
    add_many(&mut a, 12);
    a.clock.set(10_000);
    a
}

fn rect(d: &Value) -> [f32; 4] {
    let v = d["rect"].as_array().unwrap();
    [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap() as f32)
}

fn action_rect(d: &Value, id: &str) -> Option<[f32; 4]> {
    d["actions"].as_array().unwrap().iter().find(|a| a["id"] == id).map(rect)
}

fn offset(a: &mut Runtime<Todo>, id: &str) -> f32 {
    a.frame().scrolls.iter().find(|s| s.id == id).unwrap().offset
}

#[test]
fn pulling_the_list_past_the_top_resists_and_springs_back_at_every_size() {
    for size in sizes() {
        let mut a = sized(&size);
        let list = rect(&area(&ls(&mut a), "tasks"));
        let (x, y) = (list[0] + 100.0, list[1] + 30.0);
        let t = a.now();
        a.pointer(Phase::Down, x, y);
        a.clock.set(t + 100);
        a.pointer(Phase::Move, x, y + 40.0);
        a.pointer(Phase::Move, x, y + 60.0); // 60 pt of finger past the top
        let pulled = offset(&mut a, "tasks");
        assert!(pulled < -15.0 && pulled > -60.0, "{}: resists the finger: {pulled}", size.0);
        // describe agrees with the pixels: the first row's tap target moved down with the content.
        let d = ls(&mut a);
        assert_eq!(area(&d, "tasks")["offset"].as_f64().unwrap() as f32, (pulled * 10.0).round() / 10.0, "{}", size.0);
        let row = action_rect(&d, "Toggle:1").unwrap();
        assert!((row[1] - (list[1] - pulled)).abs() < 0.2, "{}: row at {} for pull {pulled}", size.0, row[1]);
        a.clock.set(t + 600); // held still for a while: no fling
        a.pointer(Phase::Up, x, y + 60.0);
        assert!(a.is_animating(), "{}", size.0);
        a.clock.skip(80);
        let back = offset(&mut a, "tasks");
        assert!(back < 0.0 && back > pulled, "{}: on its way back {pulled} -> {back}", size.0);
        a.clock.skip(1_000);
        assert_eq!(offset(&mut a, "tasks"), 0.0, "{}", size.0);
        assert!(!a.is_animating(), "{}", size.0);
        assert!(sees(&mut a, "Buy milk"), "{}", size.0);
    }
}

#[test]
fn a_fling_to_the_bottom_overshoots_a_little_and_rests_exactly_on_the_end() {
    for size in sizes() {
        let mut a = sized(&size);
        let max = area(&ls(&mut a), "tasks")["max_offset"].as_f64().unwrap() as f32;
        cmd(&mut a, "scroll tasks bottom");
        let list = rect(&area(&ls(&mut a), "tasks"));
        let (x, y) = (list[0] + 100.0, list[1] + list[3] - 10.0);
        let t = a.now();
        a.pointer(Phase::Down, x, y);
        a.clock.set(t + 10);
        a.pointer(Phase::Move, x, y - 30.0);
        a.clock.set(t + 20);
        a.pointer(Phase::Move, x, y - 60.0); // 3 pt/ms toward the end, which is already here
        a.pointer(Phase::Up, x, y - 60.0);
        let mut peak = 0.0f32;
        for _ in 0..150 {
            a.clock.skip(8);
            peak = peak.max(offset(&mut a, "tasks"));
        }
        assert!(peak > max + 3.0 && peak < max + 100.0, "{}: bounced {} past the end", size.0, peak - max);
        assert_eq!(offset(&mut a, "tasks"), max, "{}", size.0);
        assert!(!a.is_animating(), "{}", size.0);
        assert!(sees(&mut a, "Item 12"), "{}", size.0);
    }
}

#[test]
fn filter_chips_share_the_row_on_a_normal_phone_and_do_not_scroll_or_bounce() {
    let mut a = sized(&sizes()[0]);
    let d = ls(&mut a);
    let chips = area(&d, "filters");
    assert_eq!((chips["axis"].clone(), chips["max_offset"].clone()), ("horizontal".into(), 0.0.into()));
    let r = rect(&chips);
    cmd(&mut a, &format!("drag {} {} {} {}", r[0] + 200.0, r[1] + 20.0, r[0] + 80.0, r[1] + 20.0));
    assert_eq!(area(&ls(&mut a), "filters")["offset"], 0.0);
    assert!(!a.is_animating());
    assert_eq!(ls(&mut a)["state"]["filter"], "All", "a drag is not a tap");
}

#[test]
fn filter_chips_scroll_sideways_when_the_screen_is_too_narrow() {
    let mut a = sized(&sizes()[1]); // 288 pt of room for 3 chips of 104 pt
    let d = ls(&mut a);
    let chips = area(&d, "filters");
    assert_eq!((chips["max_offset"].clone(), chips["content_size"].clone(), chips["viewport_size"].clone()), (40.0.into(), 328.0.into(), 288.0.into()));
    assert!(chips.get("content_height").is_none(), "height keys are for vertical areas");
    let r = rect(&chips);
    // "Done" is half cut off on the right: its tap target is only the visible part.
    let done = action_rect(&d, "Filter:Done").unwrap();
    assert!((done[0] + done[2] - (r[0] + r[2])).abs() < 0.2 && done[2] < 104.0, "{done:?}");
    // Drag it into view with a finger.
    let y = r[1] + 20.0;
    cmd(&mut a, &format!("drag {} {y} {} {y}", r[0] + 200.0, r[0] + 170.0));
    let d = ls(&mut a);
    assert_eq!(area(&d, "filters")["offset"], 30.0);
    ok(&mut a, "Filter:Done");
    assert_eq!(ls(&mut a)["state"]["filter"], "Done");
    // A real tap at the middle of the described rect lands on the same chip.
    let active = action_rect(&ls(&mut a), "Filter:Active").unwrap();
    cmd(&mut a, &format!("tap {} {}", active[0] + active[2] / 2.0, active[1] + active[3] / 2.0));
    assert_eq!(ls(&mut a)["state"]["filter"], "Active");
    // Pulling far past the end bounces and rests on it; nothing was tapped.
    cmd(&mut a, &format!("drag {} {y} {} {y}", r[0] + 250.0, r[0] + 50.0));
    assert_eq!(area(&ls(&mut a), "filters")["offset"], 40.0);
    assert_eq!(ls(&mut a)["state"]["filter"], "Active");
}

#[test]
fn wheel_scrolls_the_list_and_the_chips_and_stops_at_the_ends() {
    for size in sizes() {
        let mut a = sized(&size);
        let d = ls(&mut a);
        let list = rect(&area(&d, "tasks"));
        let max = area(&d, "tasks")["max_offset"].as_f64().unwrap();
        let (x, y) = (list[0] + 50.0, list[1] + 20.0);
        assert_eq!(cmd(&mut a, &format!("wheel {x} {y} 0 100"))["changed"], true, "{}", size.0);
        assert_eq!(area(&ls(&mut a), "tasks")["offset"], 100.0, "{}", size.0);
        assert_eq!(cmd(&mut a, &format!("wheel {x} {y} 0 100000"))["changed"], true);
        assert_eq!(area(&ls(&mut a), "tasks")["offset"], max, "{}: clamped, no bounce", size.0);
        assert!(!a.is_animating());
        assert_eq!(cmd(&mut a, &format!("wheel {x} {y} 0 50"))["changed"], false, "{}", size.0);
        assert_eq!(cmd(&mut a, "wheel 5 5 0 50")["changed"], false, "outside every area");
        assert_eq!(cmd(&mut a, "wheel 1 2")["ok"], false);
        // Sideways wheel over the chips moves them when they overflow; the list ignores it.
        let chips = rect(&area(&d, "filters"));
        let cmax = area(&d, "filters")["max_offset"].as_f64().unwrap();
        let moved = cmd(&mut a, &format!("wheel {} {} 25 0", chips[0] + 40.0, chips[1] + 10.0))["changed"] == true;
        assert_eq!(moved, cmax > 0.0, "{}", size.0);
        assert_eq!(area(&ls(&mut a), "filters")["offset"], if cmax > 0.0 { 25.0 } else { 0.0 }, "{}", size.0);
        assert_eq!(cmd(&mut a, &format!("wheel {x} {y} 25 0"))["changed"], false, "{}: a vertical list ignores dx", size.0);
    }
}

#[test]
fn touching_a_bouncing_list_catches_it_and_is_not_a_tap() {
    let mut a = sized(&sizes()[0]);
    let list = rect(&area(&ls(&mut a), "tasks"));
    let (x, y) = (list[0] + 100.0, list[1] + 30.0);
    a.pointer(Phase::Down, x, y);
    a.pointer(Phase::Move, x, y + 60.0);
    a.pointer(Phase::Up, x, y + 60.0);
    a.clock.skip(50);
    let held = offset(&mut a, "tasks");
    assert!(held < 0.0);
    a.pointer(Phase::Down, x, y + 100.0); // on a row's check box area
    a.pointer(Phase::Up, x, y + 100.0);
    a.clock.skip(2_000);
    assert_eq!(offset(&mut a, "tasks"), held, "it stayed where the finger caught it");
    assert_eq!(ls(&mut a)["state"]["tasks"].as_array().unwrap().iter().filter(|t| t["done"] == true).count(), 0);
}
