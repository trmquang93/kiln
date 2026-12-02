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

fn nodes(rt: &mut Runtime<Todo>) -> Vec<Value> {
    ls(rt)["nodes"].as_array().unwrap().clone()
}

fn node(rt: &mut Runtime<Todo>, role: &str, label: &str) -> Option<Value> {
    nodes(rt).into_iter().find(|n| n["role"] == role && n["label"] == label)
}

#[test]
fn rows_are_checkboxes_with_state_and_delete_buttons_say_what_they_delete() {
    let mut a = app();
    let n = node(&mut a, "checkbox", "Buy milk").unwrap();
    assert_eq!((n["checked"].as_bool(), n["action"].as_str()), (Some(false), Some("Toggle:1")));
    assert!(node(&mut a, "button", "Delete Buy milk").is_some_and(|n| n["action"] == "Delete:1"));
    ok(&mut a, "Toggle:1");
    assert_eq!(node(&mut a, "checkbox", "Buy milk").unwrap()["checked"], true);
}

#[test]
fn text_field_node_tracks_value_and_focus_and_a_disabled_button_has_no_action() {
    let mut a = app();
    let f = node(&mut a, "textfield", "What needs doing?").unwrap();
    assert_eq!((f["value"].as_str(), f["focused"].as_bool(), f["action"].as_str(), f["id"].as_str()), (Some(""), Some(false), Some("Focus:new_task"), Some("new_task")));
    let add = node(&mut a, "button", "Add").unwrap();
    assert_eq!((add["enabled"].as_bool(), add.get("action")), (Some(false), None), "nothing typed: Add is described but not actionable");
    ok(&mut a, "Focus:new_task");
    cmd(&mut a, "type Call mum");
    let f = node(&mut a, "textfield", "What needs doing?").unwrap();
    assert_eq!((f["value"].as_str(), f["focused"].as_bool()), (Some("Call mum"), Some(true)));
    assert_eq!(node(&mut a, "button", "Add").unwrap()["action"], "Add");
}

#[test]
fn a_scroll_area_node_reports_its_range_and_rows_scrolled_out_are_not_nodes() {
    let mut a = app();
    add_many(&mut a, 12);
    let area = node(&mut a, "scrollarea", "tasks").unwrap();
    assert_eq!(area["offset"], 0.0);
    assert!(area["max_offset"].as_f64().unwrap() > 300.0);
    let rows = |a: &mut Runtime<Todo>| nodes(a).iter().filter(|n| n["role"] == "checkbox").map(|n| n["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let before = rows(&mut a);
    assert!(before.contains(&"Buy milk".to_string()) && !before.contains(&"Item 12".to_string()) && before.len() < 15, "{before:?}");
    // Every row node sits inside the area, even the half-visible ones (clipped to it).
    let ar = area["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    for n in nodes(&mut a).iter().filter(|n| n["role"] == "checkbox") {
        let r = n["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
        assert!(r[1] >= ar[1] - 0.1 && r[1] + r[3] <= ar[1] + ar[3] + 0.1, "{n}");
    }
    cmd(&mut a, "scroll tasks bottom");
    let after = rows(&mut a);
    assert!(after.contains(&"Item 12".to_string()) && !after.contains(&"Buy milk".to_string()));
    let area = node(&mut a, "scrollarea", "tasks").unwrap();
    assert_eq!(area["offset"], area["max_offset"]);
}

#[test]
fn the_tree_is_readable_on_small_and_landscape_views() {
    for (w, h, i) in [
        (320.0, 568.0, Insets { top: 20.0, ..Default::default() }),
        (852.0, 393.0, Insets { top: 0.0, left: 59.0, bottom: 21.0, right: 59.0 }),
    ] {
        let mut a = Runtime::<Todo>::new("");
        a.resize(w, h, i);
        let d = ls(&mut a);
        let ns = d["nodes"].as_array().unwrap();
        for n in ns {
            let r: Vec<f64> = n["rect"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            assert!(r[0] >= -0.5 && r[1] >= -0.5 && r[0] + r[2] <= w as f64 + 0.5 && r[1] + r[3] <= h as f64 + 0.5, "{n} on {w}x{h}");
            assert!(!n["label"].as_str().unwrap().is_empty());
        }
        // Everything tappable is a node, with the rect `actions` lists.
        for act in d["actions"].as_array().unwrap().iter().filter(|a| a.get("rect").is_some()) {
            assert!(ns.iter().any(|n| n["action"] == act["id"] && n["rect"] == act["rect"]), "{act} on {w}x{h}");
        }
        // Text that is scrolled or clipped out of view is not described either.
        // (A glyph inside a button with its own label, like the delete "✕", is replaced by that label.)
        for t in d["texts"].as_array().unwrap().iter().filter(|t| *t != "✕") {
            assert!(ns.iter().any(|n| n["label"].as_str().unwrap().split(", ").any(|l| l == t.as_str().unwrap())), "'{t}' on {w}x{h}");
        }
    }
}
