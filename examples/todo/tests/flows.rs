use rustcanvas::{DrawCmd, Insets, Phase, Rect, Runtime};
use serde_json::Value;
use todo::Todo;

fn app() -> Runtime<Todo> {
    let mut rt = Runtime::new("");
    rt.resize(
        393.0,
        852.0,
        Insets {
            top: 59.0,
            left: 0.0,
            bottom: 34.0,
            right: 0.0,
        },
    );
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
    d["scrolls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no scroll area {id}: {}", d["scrolls"]))
        .clone()
}

fn sees(rt: &mut Runtime<Todo>, text: &str) -> bool {
    ls(rt)["texts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == text)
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
    assert_eq!(
        cmd(&mut a, "type hello")["ok"],
        false,
        "no field is focused yet"
    );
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
    let r = d["fields"][0]["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect::<Vec<_>>();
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
    for line in rustcanvas::agent::split_commands("type a\\;b; ls") {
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
    assert_eq!(
        after["state"]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["done"] == true)
            .count(),
        0,
        "a drag is not a tap"
    );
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

#[test]
fn host_status_reports_keyboard_and_animation_in_one_call() {
    // What a host asks after every event or frame: `UiApp::status` must agree with the runtime.
    let app = todo::rustcanvas_host::UiApp::new(String::new());
    app.resize(
        393.0,
        852.0,
        todo::rustcanvas_host::Insets {
            top: 59.0,
            left: 0.0,
            bottom: 34.0,
            right: 0.0,
        },
    );
    let idle = app.status();
    assert!(!idle.keyboard && !idle.dark);
    let d: Value = serde_json::from_str(&app.describe()).unwrap();
    let r = d["fields"][0]["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect::<Vec<_>>();
    for phase in [
        todo::rustcanvas_host::PointerPhase::Down,
        todo::rustcanvas_host::PointerPhase::Up,
    ] {
        app.pointer(phase, r[0] + 20.0, r[1] + 10.0);
    }
    assert!(
        app.status().keyboard,
        "tapping the field asks for the keyboard"
    );
    assert_eq!(app.status().keyboard, app.wants_keyboard());
    assert_eq!(app.status().animating, app.is_animating());
}

// --- screenshot (headless renderer) ---

const BG: [u8; 4] = [0xFA, 0xF8, 0xEF, 0xFF];
const ACCENT: [u8; 4] = [0xE8, 0x66, 0x3A, 0xFF];

fn px(v: f64) -> u32 {
    (v * 2.0).round() as u32
}

fn count(img: &rustcanvas::render::Image, want: [u8; 4]) -> usize {
    (0..img.height())
        .flat_map(|y| (0..img.width()).map(move |x| (x, y)))
        .filter(|&(x, y)| img.pixel(x, y) == want)
        .count()
}

#[test]
fn screenshot_follows_the_state_checking_a_task_paints_its_box() {
    let mut a = app();
    let before = a.screenshot(2.0).unwrap();
    assert_eq!((before.width(), before.height()), (786, 1704));
    ok(&mut a, "Toggle:1");
    let after = a.screenshot(2.0).unwrap();
    // The check box is accent colored once the task is done (the "All" filter chip already is).
    assert!(
        count(&after, ACCENT) > count(&before, ACCENT),
        "no new accent pixels after Toggle:1"
    );
    // Each listed action's rect is drawn: the field, chips and rows all differ from the page.
    for act in ls(&mut a)["actions"].as_array().unwrap() {
        let r: Vec<f64> = act["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert_ne!(
            after.pixel(px(r[0] + r[2] - 4.0), px(r[1] + r[3] / 2.0)),
            BG,
            "{act}"
        );
    }
}

#[test]
fn screenshot_clips_a_scrolled_list_to_its_area() {
    let mut a = app();
    add_many(&mut a, 12);
    cmd(&mut a, "scroll tasks 150"); // a row straddles the top edge of the area
    let r = area(&ls(&mut a), "tasks")["rect"].clone();
    let (x, y) = (px(r[0].as_f64().unwrap() + 100.0), r[1].as_f64().unwrap());
    let img = a.screenshot(2.0).unwrap();
    assert_ne!(
        img.pixel(x, px(y + 2.0)),
        BG,
        "the partly scrolled row shows inside the area"
    );
    assert_eq!(img.pixel(x, px(y - 3.0)), BG, "but does not bleed above it");
}

#[test]
fn screenshot_fits_small_and_landscape_views() {
    for (w, h, i) in [
        (
            320.0,
            568.0,
            Insets {
                top: 20.0,
                ..Default::default()
            },
        ),
        (
            852.0,
            393.0,
            Insets {
                top: 0.0,
                left: 59.0,
                bottom: 21.0,
                right: 59.0,
            },
        ),
    ] {
        let mut rt = Runtime::<Todo>::new("");
        rt.resize(w, h, i);
        let img = rt.screenshot(2.0).unwrap();
        assert_eq!(
            (img.width(), img.height()),
            ((w * 2.0) as u32, (h * 2.0) as u32)
        );
        for act in ls(&mut rt)["actions"].as_array().unwrap() {
            let v: Vec<f64> = act["rect"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            assert_ne!(
                img.pixel(px(v[0] + v[2] - 4.0), px(v[1] + v[3] / 2.0)),
                BG,
                "{act} on {w}x{h}"
            );
        }
    }
}

// ---- layout: hit rect = drawn rect, at normal, small and landscape sizes ----------------------

const SIZES: [(&str, f32, f32, Insets); 3] = [
    (
        "normal",
        393.0,
        852.0,
        Insets {
            top: 59.0,
            left: 0.0,
            bottom: 34.0,
            right: 0.0,
        },
    ),
    (
        "small",
        320.0,
        568.0,
        Insets {
            top: 20.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        },
    ),
    (
        "landscape",
        852.0,
        393.0,
        Insets {
            top: 0.0,
            left: 59.0,
            bottom: 21.0,
            right: 59.0,
        },
    ),
];

fn at(w: f32, h: f32, insets: Insets) -> Runtime<Todo> {
    let mut rt = Runtime::new("");
    rt.resize(w, h, insets);
    rt
}

fn rect(v: &Value) -> Rect {
    let n: Vec<f32> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_f64().unwrap() as f32)
        .collect();
    Rect::new(n[0], n[1], n[2], n[3])
}

fn action_rect(d: &Value, id: &str) -> Rect {
    rect(
        &d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == id)
            .unwrap_or_else(|| panic!("no action {id}: {d}"))["rect"],
    )
}

/// `describe` rounds rects to 0.1 pt; the draw commands are exact.
fn same(a: &Rect, b: &Rect) -> bool {
    [(a.x, b.x), (a.y, b.y), (a.w, b.w), (a.h, b.h)]
        .iter()
        .all(|(p, q)| (p - q).abs() <= 0.06)
}

fn is_drawn(pixels: &[Rect], r: &Rect) -> bool {
    pixels.iter().any(|p| same(p, r))
}

/// Every rect something is drawn into: fills, texts and images.
fn drawn(rt: &mut Runtime<Todo>) -> Vec<Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundRect { x, y, w, h, .. }
            | DrawCmd::Text { x, y, w, h, .. }
            | DrawCmd::Image { x, y, w, h, .. } => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_described_rect_is_drawn_at_every_size() {
    for (name, w, h, insets) in SIZES {
        let mut a = at(w, h, insets);
        ok(&mut a, "Toggle:1"); // a done task makes "Clear done" appear
        let pixels = drawn(&mut a);
        let d = ls(&mut a);
        for act in d["actions"].as_array().unwrap() {
            let (id, r) = (act["id"].as_str().unwrap(), rect(&act["rect"]));
            // Rows are clipped to the list: the hit is the visible part of the drawn row, so it
            // must lie inside a drawn rect; everything else is drawn exactly where it is tappable.
            assert!(
                pixels
                    .iter()
                    .any(|p| p.intersect(&r).is_some_and(|i| same(&i, &r))),
                "{name} {id}: {r:?} is not drawn"
            );
        }
        for f in d["fields"].as_array().unwrap() {
            assert!(is_drawn(&pixels, &rect(&f["rect"])), "{name}: field {f}");
        }
        // The chips are drawn whole where they fit; on a narrow screen the strip scrolls and clips them (checked above).
        let chips_fit = area(&d, "filters")["max_offset"] == 0.0;
        for id in ["Filter:All", "Filter:Active", "Filter:Done", "ClearDone"] {
            if chips_fit || id == "ClearDone" {
                assert!(
                    is_drawn(&pixels, &action_rect(&d, id)),
                    "{name} {id}: not drawn exactly where it is tappable"
                );
            }
        }
    }
}

#[test]
fn the_screen_is_stacked_inside_the_safe_area_and_the_list_takes_the_rest() {
    for (name, w, h, insets) in SIZES {
        let mut a = at(w, h, insets);
        ok(&mut a, "Toggle:1");
        let d = ls(&mut a);
        let safe = Rect::new(
            insets.left,
            insets.top,
            w - insets.left - insets.right,
            h - insets.top - insets.bottom,
        )
        .inset(16.0);
        let (field, all, active, done, clear) = (
            rect(&d["fields"][0]["rect"]),
            action_rect(&d, "Filter:All"),
            action_rect(&d, "Filter:Active"),
            action_rect(&d, "Filter:Done"),
            action_rect(&d, "ClearDone"),
        );
        let list = rect(&area(&d, "tasks")["rect"]);
        // Header, field, chips, list, footer: top to bottom, 12 apart, with no overlap.
        assert_eq!(field.y, safe.y + 40.0 + 22.0 + 12.0, "{name}");
        assert_eq!(all.y, field.bottom() + 12.0, "{name}");
        assert_eq!(list.y, all.bottom() + 12.0, "{name}");
        assert_eq!(clear.y, list.bottom() + 12.0, "{name}");
        assert_eq!(
            (field.x, list.x, clear.x),
            (safe.x, safe.x, safe.x),
            "{name}"
        );
        assert_eq!(
            clear.bottom(),
            safe.bottom(),
            "{name}: footer rests on the bottom of the safe area"
        );
        assert_eq!(
            (list.w, clear.w, done.right()),
            (safe.w, safe.w, safe.right()),
            "{name}"
        );
        // Chips: three equal columns with 8 between them, or (too narrow) a strip that scrolls and clips them.
        if area(&d, "filters")["max_offset"] == 0.0 {
            assert!(
                (active.x - all.right() - 8.0).abs() < 0.25
                    && (done.x - active.right() - 8.0).abs() < 0.25,
                "{name}"
            );
            assert!(
                (all.w - active.w).abs() < 0.25 && (done.w - active.w).abs() < 0.25,
                "{name}"
            );
        } else {
            assert_eq!(name, "small");
            assert!(done.w < all.w, "{name}: the last chip is cut by the strip");
        }
        // The field and Add share a row; Add is not offered until there is a title.
        assert_eq!(field.w, safe.w - 88.0, "{name}");
        assert!(d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["id"] != "Add"));
        assert!(list.h >= 0.0 && list.bottom() <= safe.bottom(), "{name}");
    }
}

#[test]
fn taps_at_the_centre_of_listed_rects_work_at_every_size() {
    for (name, w, h, insets) in SIZES {
        let mut a = at(w, h, insets);
        let tap = |a: &mut Runtime<Todo>, id: &str| {
            let (x, y) = action_rect(&ls(a), id).center();
            a.pointer(Phase::Down, x, y);
            a.pointer(Phase::Up, x, y);
        };
        tap(&mut a, "Filter:Done");
        assert_eq!(ls(&mut a)["state"]["filter"], "Done", "{name}");
        tap(&mut a, "Filter:All");
        // The first row may be clipped by a short list in landscape: it is still tappable where visible.
        tap(&mut a, "Toggle:1");
        assert_eq!(ls(&mut a)["state"]["tasks"][0]["done"], true, "{name}");
        tap(&mut a, "ClearDone");
        assert_eq!(
            ls(&mut a)["state"]["tasks"].as_array().unwrap().len(),
            2,
            "{name}"
        );
        // The field's rect focuses it.
        let (x, y) = rect(&ls(&mut a)["fields"][0]["rect"]).center();
        a.pointer(Phase::Down, x, y);
        a.pointer(Phase::Up, x, y);
        assert_eq!(ls(&mut a)["keyboard"], true, "{name}");
    }
}

#[test]
fn a_row_is_a_card_with_a_check_box_a_title_and_a_delete_button_laid_out_in_a_line() {
    let mut a = app();
    let d = ls(&mut a);
    let (toggle, delete) = (action_rect(&d, "Toggle:1"), action_rect(&d, "Delete:1"));
    assert_eq!((toggle.h, delete.h), (56.0, 56.0));
    assert_eq!(delete.w, 56.0);
    assert_eq!(
        delete.right(),
        rect(&area(&d, "tasks")["rect"]).right(),
        "delete is flush with the row's right edge"
    );
    let card = drawn(&mut a)
        .into_iter()
        .find(|r| r.x == toggle.x && r.y == toggle.y && r.h == 56.0 && r.w > 300.0)
        .expect("row card");
    assert_eq!(card.right(), delete.right());
    // The check box is vertically centred in the card, 14 in from the left.
    let boxr = drawn(&mut a)
        .into_iter()
        .find(|r| r.w == 26.0 && r.h == 26.0 && r.y > card.y && r.y < card.bottom())
        .expect("check box");
    assert_eq!((boxr.x - card.x, boxr.y - card.y), (14.0, 15.0));
}

#[test]
fn a_tiny_screen_squeezes_the_list_not_the_controls() {
    let mut a = at(320.0, 260.0, Insets::default()); // shorter than header + field + chips + footer
    a.dispatch(todo::Action::Toggle(1));
    let d = ls(&mut a);
    assert_eq!(area(&d, "tasks")["rect"][3], 0.0, "{d}");
    for id in ["Filter:All", "Filter:Done", "ClearDone"] {
        assert!(action_rect(&d, id).h >= 40.0, "{id} keeps its size");
    }
}

fn nodes(rt: &mut Runtime<Todo>) -> Vec<Value> {
    ls(rt)["nodes"].as_array().unwrap().clone()
}

fn node(rt: &mut Runtime<Todo>, role: &str, label: &str) -> Option<Value> {
    nodes(rt)
        .into_iter()
        .find(|n| n["role"] == role && n["label"] == label)
}

#[test]
fn rows_are_checkboxes_with_state_and_delete_buttons_say_what_they_delete() {
    let mut a = app();
    let n = node(&mut a, "checkbox", "Buy milk").unwrap();
    assert_eq!(
        (n["checked"].as_bool(), n["action"].as_str()),
        (Some(false), Some("Toggle:1"))
    );
    assert!(node(&mut a, "button", "Delete Buy milk").is_some_and(|n| n["action"] == "Delete:1"));
    ok(&mut a, "Toggle:1");
    assert_eq!(
        node(&mut a, "checkbox", "Buy milk").unwrap()["checked"],
        true
    );
}

#[test]
fn text_field_node_tracks_value_and_focus_and_a_disabled_button_has_no_action() {
    let mut a = app();
    let f = node(&mut a, "textfield", "What needs doing?").unwrap();
    assert_eq!(
        (
            f["value"].as_str(),
            f["focused"].as_bool(),
            f["action"].as_str(),
            f["id"].as_str()
        ),
        (
            Some(""),
            Some(false),
            Some("Focus:new_task"),
            Some("new_task")
        )
    );
    let add = node(&mut a, "button", "Add").unwrap();
    assert_eq!(
        (add["enabled"].as_bool(), add.get("action")),
        (Some(false), None),
        "nothing typed: Add is described but not actionable"
    );
    ok(&mut a, "Focus:new_task");
    cmd(&mut a, "type Call mum");
    let f = node(&mut a, "textfield", "What needs doing?").unwrap();
    assert_eq!(
        (f["value"].as_str(), f["focused"].as_bool()),
        (Some("Call mum"), Some(true))
    );
    assert_eq!(node(&mut a, "button", "Add").unwrap()["action"], "Add");
}

#[test]
fn a_scroll_area_node_reports_its_range_and_rows_scrolled_out_are_not_nodes() {
    let mut a = app();
    add_many(&mut a, 12);
    let area = node(&mut a, "scrollarea", "tasks").unwrap();
    assert_eq!(area["offset"], 0.0);
    assert!(area["max_offset"].as_f64().unwrap() > 300.0);
    let rows = |a: &mut Runtime<Todo>| {
        nodes(a)
            .iter()
            .filter(|n| n["role"] == "checkbox")
            .map(|n| n["label"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    let before = rows(&mut a);
    assert!(
        before.contains(&"Buy milk".to_string())
            && !before.contains(&"Item 12".to_string())
            && before.len() < 15,
        "{before:?}"
    );
    // Every row node sits inside the area, even the half-visible ones (clipped to it).
    let ar = area["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect::<Vec<_>>();
    for n in nodes(&mut a).iter().filter(|n| n["role"] == "checkbox") {
        let r = n["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        assert!(
            r[1] >= ar[1] - 0.1 && r[1] + r[3] <= ar[1] + ar[3] + 0.1,
            "{n}"
        );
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
        (
            320.0,
            568.0,
            Insets {
                top: 20.0,
                ..Default::default()
            },
        ),
        (
            852.0,
            393.0,
            Insets {
                top: 0.0,
                left: 59.0,
                bottom: 21.0,
                right: 59.0,
            },
        ),
    ] {
        let mut a = Runtime::<Todo>::new("");
        a.resize(w, h, i);
        let d = ls(&mut a);
        let ns = d["nodes"].as_array().unwrap();
        for n in ns {
            let r: Vec<f64> = n["rect"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            assert!(
                r[0] >= -0.5
                    && r[1] >= -0.5
                    && r[0] + r[2] <= w as f64 + 0.5
                    && r[1] + r[3] <= h as f64 + 0.5,
                "{n} on {w}x{h}"
            );
            assert!(!n["label"].as_str().unwrap().is_empty());
        }
        // Everything tappable is a node, with the rect `actions` lists.
        for act in d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a.get("rect").is_some())
        {
            // A long press action (`"via":"long_press"`) is the node's `long_action`.
            let key = if act["via"] == "long_press" {
                "long_action"
            } else {
                "action"
            };
            assert!(
                ns.iter()
                    .any(|n| n[key] == act["id"] && n["rect"] == act["rect"]),
                "{act} on {w}x{h}"
            );
        }
        // Text that is scrolled or clipped out of view is not described either.
        // (A glyph inside a button with its own label, like the delete "✕", is replaced by that label.)
        for t in d["texts"].as_array().unwrap().iter().filter(|t| *t != "✕") {
            assert!(
                ns.iter().any(|n| n["label"]
                    .as_str()
                    .unwrap()
                    .split(", ")
                    .any(|l| l == t.as_str().unwrap())),
                "'{t}' on {w}x{h}"
            );
        }
    }
}

// ---- overscroll bounce, horizontal areas, wheel ------------------------------------------------

type Size = (&'static str, f32, f32, Insets);

/// A normal phone, a small one (iPhone SE) and a phone on its side with a notch and home indicator.
fn sizes() -> [Size; 3] {
    [
        (
            "portrait",
            393.0,
            852.0,
            Insets {
                top: 59.0,
                left: 0.0,
                bottom: 34.0,
                right: 0.0,
            },
        ),
        (
            "small",
            320.0,
            568.0,
            Insets {
                top: 20.0,
                left: 0.0,
                bottom: 0.0,
                right: 0.0,
            },
        ),
        (
            "landscape",
            852.0,
            393.0,
            Insets {
                top: 0.0,
                left: 59.0,
                bottom: 21.0,
                right: 59.0,
            },
        ),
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

fn rect_arr(d: &Value) -> [f32; 4] {
    let v = d["rect"].as_array().unwrap();
    [0, 1, 2, 3].map(|i| v[i].as_f64().unwrap() as f32)
}

fn action_arr(d: &Value, id: &str) -> Option<[f32; 4]> {
    d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .map(rect_arr)
}

fn offset(a: &mut Runtime<Todo>, id: &str) -> f32 {
    a.frame()
        .scrolls
        .iter()
        .find(|s| s.id == id)
        .unwrap()
        .offset
}

#[test]
fn pulling_the_list_past_the_top_resists_and_springs_back_at_every_size() {
    for size in sizes() {
        let mut a = sized(&size);
        let list = rect_arr(&area(&ls(&mut a), "tasks"));
        let (x, y) = (list[0] + 100.0, list[1] + 30.0);
        let t = a.now();
        a.pointer(Phase::Down, x, y);
        a.clock.set(t + 100);
        a.pointer(Phase::Move, x, y + 40.0);
        a.pointer(Phase::Move, x, y + 60.0); // 60 pt of finger past the top
        let pulled = offset(&mut a, "tasks");
        assert!(
            pulled < -15.0 && pulled > -60.0,
            "{}: resists the finger: {pulled}",
            size.0
        );
        // describe agrees with the pixels: the first row's tap target moved down with the content.
        let d = ls(&mut a);
        assert_eq!(
            area(&d, "tasks")["offset"].as_f64().unwrap() as f32,
            (pulled * 10.0).round() / 10.0,
            "{}",
            size.0
        );
        let row = action_arr(&d, "Toggle:1").unwrap();
        assert!(
            (row[1] - (list[1] - pulled)).abs() < 0.2,
            "{}: row at {} for pull {pulled}",
            size.0,
            row[1]
        );
        a.clock.set(t + 600); // held still for a while: no fling
        a.pointer(Phase::Up, x, y + 60.0);
        assert!(a.is_animating(), "{}", size.0);
        a.clock.skip(80);
        let back = offset(&mut a, "tasks");
        assert!(
            back < 0.0 && back > pulled,
            "{}: on its way back {pulled} -> {back}",
            size.0
        );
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
        let list = rect_arr(&area(&ls(&mut a), "tasks"));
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
        assert!(
            peak > max + 3.0 && peak < max + 100.0,
            "{}: bounced {} past the end",
            size.0,
            peak - max
        );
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
    assert_eq!(
        (chips["axis"].clone(), chips["max_offset"].clone()),
        ("horizontal".into(), 0.0.into())
    );
    let r = rect_arr(&chips);
    cmd(
        &mut a,
        &format!(
            "drag {} {} {} {}",
            r[0] + 200.0,
            r[1] + 20.0,
            r[0] + 80.0,
            r[1] + 20.0
        ),
    );
    assert_eq!(area(&ls(&mut a), "filters")["offset"], 0.0);
    assert!(!a.is_animating());
    assert_eq!(ls(&mut a)["state"]["filter"], "All", "a drag is not a tap");
}

#[test]
fn filter_chips_scroll_sideways_when_the_screen_is_too_narrow() {
    let mut a = sized(&sizes()[1]); // 288 pt of room for 3 chips of 104 pt
    let d = ls(&mut a);
    let chips = area(&d, "filters");
    assert_eq!(
        (
            chips["max_offset"].clone(),
            chips["content_size"].clone(),
            chips["viewport_size"].clone()
        ),
        (40.0.into(), 328.0.into(), 288.0.into())
    );
    assert!(
        chips.get("content_height").is_none(),
        "height keys are for vertical areas"
    );
    let r = rect_arr(&chips);
    // "Done" is half cut off on the right: its tap target is only the visible part.
    let done = action_arr(&d, "Filter:Done").unwrap();
    assert!(
        (done[0] + done[2] - (r[0] + r[2])).abs() < 0.2 && done[2] < 104.0,
        "{done:?}"
    );
    // Drag it into view with a finger.
    let y = r[1] + 20.0;
    cmd(
        &mut a,
        &format!("drag {} {y} {} {y}", r[0] + 200.0, r[0] + 170.0),
    );
    let d = ls(&mut a);
    assert_eq!(area(&d, "filters")["offset"], 30.0);
    ok(&mut a, "Filter:Done");
    assert_eq!(ls(&mut a)["state"]["filter"], "Done");
    // A real tap at the middle of the described rect lands on the same chip.
    let active = action_arr(&ls(&mut a), "Filter:Active").unwrap();
    cmd(
        &mut a,
        &format!(
            "tap {} {}",
            active[0] + active[2] / 2.0,
            active[1] + active[3] / 2.0
        ),
    );
    assert_eq!(ls(&mut a)["state"]["filter"], "Active");
    // Pulling far past the end bounces and rests on it; nothing was tapped.
    cmd(
        &mut a,
        &format!("drag {} {y} {} {y}", r[0] + 250.0, r[0] + 50.0),
    );
    assert_eq!(area(&ls(&mut a), "filters")["offset"], 40.0);
    assert_eq!(ls(&mut a)["state"]["filter"], "Active");
}

#[test]
fn wheel_scrolls_the_list_and_the_chips_and_stops_at_the_ends() {
    for size in sizes() {
        let mut a = sized(&size);
        let d = ls(&mut a);
        let list = rect_arr(&area(&d, "tasks"));
        let max = area(&d, "tasks")["max_offset"].as_f64().unwrap();
        let (x, y) = (list[0] + 50.0, list[1] + 20.0);
        assert_eq!(
            cmd(&mut a, &format!("wheel {x} {y} 0 100"))["changed"],
            true,
            "{}",
            size.0
        );
        assert_eq!(area(&ls(&mut a), "tasks")["offset"], 100.0, "{}", size.0);
        assert_eq!(
            cmd(&mut a, &format!("wheel {x} {y} 0 100000"))["changed"],
            true
        );
        assert_eq!(
            area(&ls(&mut a), "tasks")["offset"],
            max,
            "{}: clamped, no bounce",
            size.0
        );
        assert!(!a.is_animating());
        assert_eq!(
            cmd(&mut a, &format!("wheel {x} {y} 0 50"))["changed"],
            false,
            "{}",
            size.0
        );
        assert_eq!(
            cmd(&mut a, "wheel 5 5 0 50")["changed"],
            false,
            "outside every area"
        );
        assert_eq!(cmd(&mut a, "wheel 1 2")["ok"], false);
        // Sideways wheel over the chips moves them when they overflow; the list ignores it.
        let chips = rect_arr(&area(&d, "filters"));
        let cmax = area(&d, "filters")["max_offset"].as_f64().unwrap();
        let moved = cmd(
            &mut a,
            &format!("wheel {} {} 25 0", chips[0] + 40.0, chips[1] + 10.0),
        )["changed"]
            == true;
        assert_eq!(moved, cmax > 0.0, "{}", size.0);
        assert_eq!(
            area(&ls(&mut a), "filters")["offset"],
            if cmax > 0.0 { 25.0 } else { 0.0 },
            "{}",
            size.0
        );
        assert_eq!(
            cmd(&mut a, &format!("wheel {x} {y} 25 0"))["changed"],
            false,
            "{}: a vertical list ignores dx",
            size.0
        );
    }
}

#[test]
fn touching_a_bouncing_list_catches_it_and_is_not_a_tap() {
    let mut a = sized(&sizes()[0]);
    let list = rect_arr(&area(&ls(&mut a), "tasks"));
    let (x, y) = (list[0] + 100.0, list[1] + 30.0);
    a.pointer(Phase::Down, x, y);
    a.pointer(Phase::Move, x, y + 60.0);
    a.pointer(Phase::Up, x, y + 60.0);
    a.clock.skip(50);
    let held = offset(&mut a, "tasks");
    assert!(held < 0.0);
    a.pointer(Phase::Down, x, y + 100.0); // on a row's check box area
    a.clock.skip(2_000);
    assert_eq!(
        offset(&mut a, "tasks"),
        held,
        "it stays where the finger caught it while the finger is down"
    );
    a.pointer(Phase::Up, x, y + 100.0);
    assert!(
        a.is_animating(),
        "lifting a list held past its end lets it spring back"
    );
    a.clock.skip(2_000);
    assert_eq!(offset(&mut a, "tasks"), 0.0);
    assert_eq!(
        ls(&mut a)["state"]["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["done"] == true)
            .count(),
        0
    );
}

// ---- long press: a row is pinned ------------------------------------------------------------------------

fn pinned(d: &Value) -> Vec<u64> {
    d["state"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["pinned"] == true)
        .map(|t| t["id"].as_u64().unwrap())
        .collect()
}

#[test]
fn longpress_pins_a_row_at_every_size_and_the_tap_is_cancelled() {
    for (name, w, h, insets) in SIZES {
        let mut a = at(w, h, insets);
        let d = ls(&mut a);
        // The long action is listed next to the tap, marked; the row's node carries it too.
        let long = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == "Pin:1")
            .unwrap_or_else(|| panic!("{name}: {}", d["actions"]));
        assert_eq!(long["via"], "long_press");
        let (x, y) = action_rect(&d, "Pin:1").center();
        assert_eq!(
            d["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["action"] == "Toggle:1")
                .unwrap()["long_action"],
            "Pin:1"
        );
        // 499 ms is still a tap: the row is checked off.
        a.clock.set(10_000);
        a.pointer(Phase::Down, x, y);
        a.clock.set(10_499);
        a.pointer(Phase::Up, x, y);
        let d = ls(&mut a);
        assert_eq!(
            (pinned(&d), d["state"]["tasks"][0]["done"].clone()),
            (vec![], true.into()),
            "{name}"
        );
        // 500 ms of the Rust clock pins it, and the tap does not run (the row stays checked, it is not toggled back).
        a.clock.set(20_000);
        a.pointer(Phase::Down, x, y);
        a.clock.set(20_500);
        a.frame();
        a.pointer(Phase::Up, x, y);
        let d = ls(&mut a);
        assert_eq!(
            (pinned(&d), d["state"]["tasks"][0]["done"].clone()),
            (vec![1], true.into()),
            "{name}"
        );
    }
}

#[test]
fn longpress_on_a_row_of_a_long_list_scrolls_when_the_finger_moves_first() {
    let mut a = app();
    add_many(&mut a, 12);
    let d = ls(&mut a);
    let (x, y) = action_rect(&d, "Pin:1").center();
    a.clock.set(10_000);
    a.pointer(Phase::Down, x, y);
    a.clock.set(10_100);
    a.pointer(Phase::Move, x, y - 12.0);
    a.pointer(Phase::Move, x, y - 60.0);
    a.clock.set(11_000);
    a.frame();
    a.pointer(Phase::Up, x, y - 60.0);
    let d = ls(&mut a);
    assert_eq!(area(&d, "tasks")["offset"], 60.0);
    assert!(pinned(&d).is_empty() && d["state"]["tasks"][0]["done"] == false);
}

#[test]
fn longpress_reflex_commands_pin_by_id_and_by_point() {
    let mut a = app();
    let r = cmd(&mut a, "longpress Pin:2");
    assert_eq!(
        (r["ok"].clone(), r["long_press"].clone()),
        (true.into(), true.into()),
        "{r}"
    );
    assert_eq!(pinned(&ls(&mut a)), vec![2]);
    let (x, y) = action_rect(&ls(&mut a), "Pin:2").center();
    cmd(&mut a, &format!("longpress {x} {y}")); // a second long press unpins
    assert_eq!(pinned(&ls(&mut a)), Vec::<u64>::new());
    ok(&mut a, "Pin:3"); // `do` runs it as an ordinary action
    assert_eq!(pinned(&ls(&mut a)), vec![3]);
    assert_eq!(cmd(&mut a, "longpress Toggle:1")["ok"], false);
}

#[test]
fn the_new_task_field_edits_at_the_caret_selects_a_word_and_pastes() {
    let mut a = app();
    cmd(&mut a, "focus new_task");
    cmd(&mut a, "type Buy bread");
    // Select a word by offsets, replace it by typing, the draft is edited in place.
    assert_eq!(
        cmd(&mut a, "select new_task \"bread\"")["caret"]["start"],
        4
    );
    cmd(&mut a, "type milk");
    assert_eq!(ls(&mut a)["fields"][0]["value"], "Buy milk");
    // A tap in the field puts the caret there: the field is the first of the screen, tap its left part.
    let f = ls(&mut a)["fields"][0]["rect"].clone();
    let (x, y) = (
        f[0].as_f64().unwrap() + 20.0,
        f[1].as_f64().unwrap() + f[3].as_f64().unwrap() / 2.0,
    );
    a.pointer(Phase::Down, x as f32, y as f32);
    a.pointer(Phase::Up, x as f32, y as f32);
    cmd(&mut a, "type >");
    let value = ls(&mut a)["fields"][0]["value"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        value.contains('>') && !value.ends_with('>') && value.replace('>', "") == "Buy milk",
        "inserted at the tap, not at the end: {value}"
    );
    // Paste from the clipboard goes through the menu and lands in the field.
    cmd(&mut a, "plugin clipboard set {\"text\":\" now\"}");
    cmd(&mut a, "select new_task 0 0");
    cmd(&mut a, "paste");
    assert!(ls(&mut a)["fields"][0]["value"]
        .as_str()
        .unwrap()
        .starts_with(" now"));
}
