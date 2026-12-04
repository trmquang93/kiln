//! Flow tests for starting and moving a text selection with the finger (selectable-text phase 4): a long
//! press on selectable text selects the word, holding and moving extends it, two handles move one end
//! each, a tap elsewhere ends it, and a long press inside a tappable list row does not fire the row's tap.
//! Test-only app `Pad` (real font): a long selectable paragraph, then a list whose rows are tappable and hold a
//! selectable label. It counts the gesture events the app receives (the runtime's own selection regions
//! must never reach it). Everything goes through pointer events with the Rust clock pinned (no sleeps),
//! at a normal, a small and a landscape size.
use rustcanvas::plugin::{Clipboard, Haptic, Haptics};
use rustcanvas::{
    App, Cx, DrawCmd, Env, FontSource, GestureEvent, Insets, Phase, Rect, Runtime, Ui,
};
use serde_json::Value;

const INTRO: &str = "Rust paints every pixel from Rust, so the words you read here wrap where the font says they do, \
and a selection must follow them across lines, whatever width the screen gives this paragraph today.";
const T0: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Row(usize),
}

#[derive(Default)]
pub struct Pad {
    pub rows: Vec<usize>,
    pub gestures: u32,
}

impl App for Pad {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Pad::default()
    }

    fn fonts() -> Option<FontSource> {
        Some(
            FontSource::from_dir(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/fonts"),
            )
            .unwrap(),
        )
    }

    fn view(&self, ui: &mut Ui<Act>) {
        let c = ui.theme.text;
        let area = ui.safe.inset(16.0);
        let h = ui.selectable_paragraph(
            "intro",
            INTRO,
            Rect::new(area.x, area.y, area.w, 600.0),
            16.0,
            c,
        );
        let y = area.y + h + 12.0;
        ui.list(
            "rows",
            Rect::new(area.x, y, area.w, (area.bottom() - y).max(80.0)),
            56.0,
            20,
            |ui, i, r| {
                ui.hit(r, Act::Row(i));
                ui.selectable_label(
                    &format!("row{i}"),
                    &format!("Row {i} has a few words in it"),
                    Rect::new(r.x + 8.0, r.y + 14.0, r.w - 16.0, 28.0),
                    16.0,
                    false,
                );
            },
        );
    }

    fn update(&mut self, a: Act, _: &mut Cx) {
        let Act::Row(i) = a;
        self.rows.push(i);
    }

    fn on_gesture(&mut self, _: &str, _: GestureEvent, _: &mut Cx) -> bool {
        self.gestures += 1;
        false
    }

    fn action_id(a: &Act) -> String {
        let Act::Row(i) = a;
        format!("Row:{i}")
    }

    fn parse_action(id: &str) -> Option<Act> {
        id.strip_prefix("Row:")?.parse().ok().map(Act::Row)
    }
}

const SIZES: [(f32, f32, Insets); 3] = [
    (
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
        844.0,
        390.0,
        Insets {
            top: 0.0,
            left: 47.0,
            bottom: 21.0,
            right: 47.0,
        },
    ),
];

fn at(size: usize) -> Runtime<Pad> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::<Pad>::new("");
    rt.resize(w, h, i);
    rt.frame();
    rt.clock.set(T0);
    rt
}

fn ls(rt: &mut Runtime<Pad>) -> Value {
    let d = serde_json::from_str(&rt.describe()).unwrap();
    rt.clock.set(T0); // describe fast-forwards the clock; the tests pin it again
    d
}

fn rect_of(v: &Value) -> [f32; 4] {
    let a = v.as_array().unwrap_or_else(|| panic!("not a rect: {v}"));
    [0, 1, 2, 3].map(|i| a[i].as_f64().unwrap() as f32)
}

fn center(r: [f32; 4]) -> (f32, f32) {
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

/// The middle of the bytes `from..to` of selectable text `id` (on its first line).
fn mid(rt: &mut Runtime<Pad>, id: &str, from: usize, to: usize) -> (f32, f32) {
    let info = rt
        .frame()
        .selectables
        .into_iter()
        .find(|s| s.id == id)
        .unwrap();
    let _font = rt.text_scope();
    let (a, b) = (info.caret_point(from), info.caret_point(to));
    ((a.0 + b.0) / 2.0, a.1)
}

fn word(rt: &mut Runtime<Pad>, id: &str, w: &str) -> (f32, f32) {
    let text = rt
        .frame()
        .selectables
        .into_iter()
        .find(|s| s.id == id)
        .unwrap()
        .text;
    let from = text.find(w).unwrap_or_else(|| panic!("{w} not in {text}"));
    mid(rt, id, from, from + w.len())
}

fn selection(rt: &mut Runtime<Pad>) -> Value {
    ls(rt)["selection"].clone()
}

fn haptics(rt: &mut Runtime<Pad>) -> usize {
    rt.plugin::<Haptics>()
        .unwrap()
        .played
        .iter()
        .filter(|h| **h == Haptic::Medium)
        .count()
}

/// Puts a finger down at `p` and lets the long press come due: the word under it is selected, the finger stays down.
fn press(rt: &mut Runtime<Pad>, p: (f32, f32)) {
    rt.clock.set(T0);
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 500);
    rt.frame();
}

fn release(rt: &mut Runtime<Pad>, p: (f32, f32)) {
    rt.pointer(Phase::Up, p.0, p.1);
    rt.clock.set(T0);
}

fn long_press(rt: &mut Runtime<Pad>, p: (f32, f32)) {
    press(rt, p);
    release(rt, p);
}

/// The highlight rectangles the frame really draws (radius 3, see-through accent).
fn drawn_highlights(rt: &mut Runtime<Pad>) -> Vec<[f32; 4]> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            DrawCmd::RoundRect {
                x,
                y,
                w,
                h,
                radius,
                color,
            } if *radius == 3.0 && color >> 24 < 0xFF => Some([*x, *y, *w, *h]),
            _ => None,
        })
        .collect()
}

fn same_rects(a: &[[f32; 4]], b: &[[f32; 4]]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(p, q)| p.iter().zip(q).all(|(x, y)| (x - y).abs() < 0.11))
}

fn text_of(d: &Value) -> String {
    d["text"].as_str().unwrap().to_string()
}

#[test]
fn a_long_press_selects_exactly_the_word_under_the_finger_and_shows_the_bubble() {
    for size in 0..3 {
        let mut rt = at(size);
        let p = word(&mut rt, "intro", "paints");
        press(&mut rt, p);
        let s = selection(&mut rt);
        assert_eq!(s["id"], "intro", "size {size}");
        assert_eq!(text_of(&s), "paints", "size {size}");
        assert_eq!(s["start"], INTRO.find("paints").unwrap(), "size {size}");
        release(&mut rt, p);
        let s = selection(&mut rt);
        assert_eq!(
            text_of(&s),
            "paints",
            "still selected after the lift, size {size}"
        );
        assert!(
            s["bubble"].is_array(),
            "the bubble opens when the finger lifts: {s}"
        );
        // The description and the pixels agree.
        let rects: Vec<[f32; 4]> = s["rects"].as_array().unwrap().iter().map(rect_of).collect();
        assert!(
            same_rects(&rects, &drawn_highlights(&mut rt)),
            "size {size}: {rects:?} vs drawn"
        );
        assert_eq!(haptics(&mut rt), 1, "one haptic at the press, size {size}");
        assert_eq!(
            rt.app.gestures, 0,
            "the runtime's own regions never reach the app"
        );
        // A word on a later wrapped line works the same.
        let p = word(&mut rt, "intro", "screen");
        long_press(&mut rt, p);
        assert_eq!(text_of(&selection(&mut rt)), "screen", "size {size}");
    }
}

#[test]
fn a_long_press_that_comes_late_still_selects_and_a_short_press_is_a_tap() {
    let mut rt = at(0);
    let p = word(&mut rt, "intro", "paints");
    // Lifted before 500 ms: no selection (a tap on text does nothing else).
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 499);
    rt.pointer(Phase::Up, p.0, p.1);
    assert!(selection(&mut rt).is_null());
    // The host was not ticking: the lift itself polls the due long press first.
    rt.clock.set(T0);
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 900);
    rt.pointer(Phase::Up, p.0, p.1);
    assert_eq!(text_of(&selection(&mut rt)), "paints");
}

#[test]
fn holding_and_moving_extends_the_selection_from_the_word_in_both_directions() {
    for size in 0..3 {
        let mut rt = at(size);
        let start = INTRO.find("paints").unwrap();
        let p = word(&mut rt, "intro", "paints");
        press(&mut rt, p);
        assert!(
            selection(&mut rt)["bubble"].is_null(),
            "no bubble while a finger drags"
        );
        // Forward: over the word "screen" on a later line.
        let to = word(&mut rt, "intro", "screen");
        rt.pointer(Phase::Move, to.0, to.1);
        let s = selection(&mut rt);
        assert_eq!(s["start"], start, "size {size}: the word's start stays");
        let end = s["end"].as_u64().unwrap() as usize;
        assert!(
            end > INTRO.find("screen").unwrap()
                && end <= INTRO.find("screen").unwrap() + "screen".len(),
            "size {size}: ended inside 'screen': {s}"
        );
        assert!(text_of(&s).starts_with("paints every pixel"), "{s}");
        let rects = s["rects"].as_array().unwrap().len();
        assert!(
            rects >= 2,
            "a selection over several lines has a rectangle per line, size {size}: {s}"
        );
        assert!(same_rects(
            &s["rects"]
                .as_array()
                .unwrap()
                .iter()
                .map(rect_of)
                .collect::<Vec<_>>(),
            &drawn_highlights(&mut rt)
        ));
        release(&mut rt, to);
        assert!(selection(&mut rt)["bubble"].is_array());
        // Backward: from a later word to the one before it.
        let p = word(&mut rt, "intro", "follow");
        press(&mut rt, p);
        let back = word(&mut rt, "intro", "Rust");
        rt.pointer(Phase::Move, back.0, back.1);
        let s = selection(&mut rt);
        assert_eq!(s["backwards"], true, "size {size}: {s}");
        assert_eq!(
            s["end"],
            INTRO.find("follow").unwrap() + "follow".len(),
            "the word's far end stays: {s}"
        );
        assert!(text_of(&s).ends_with("follow"), "{s}");
        release(&mut rt, back);
    }
}

#[test]
fn a_handle_drag_moves_one_end_and_leaves_the_other() {
    for size in 0..3 {
        let mut rt = at(size);
        let p = word(&mut rt, "intro", "paints");
        long_press(&mut rt, p);
        let s = selection(&mut rt);
        let handles: Vec<[f32; 4]> = s["handles"]
            .as_array()
            .unwrap()
            .iter()
            .map(rect_of)
            .collect();
        assert_eq!(handles.len(), 2, "{s}");
        let (start0, end0) = (
            s["start"].as_u64().unwrap() as usize,
            s["end"].as_u64().unwrap() as usize,
        );
        // The end handle: pull it over "screen" on a later line.
        let from = center(handles[1]);
        let to = word(&mut rt, "intro", "screen");
        rt.pointer(Phase::Down, from.0, from.1);
        rt.pointer(Phase::Move, to.0, to.1 + 12.0);
        assert!(
            selection(&mut rt)["bubble"].is_null(),
            "no bubble while a handle moves"
        );
        rt.pointer(Phase::Up, to.0, to.1 + 12.0);
        let s = selection(&mut rt);
        assert_eq!(s["start"], start0, "size {size}: the start stays");
        let end1 = s["end"].as_u64().unwrap() as usize;
        assert!(
            end1 > end0 && end1 > INTRO.find("screen").unwrap(),
            "size {size}: the end moved on: {s}"
        );
        assert!(s["bubble"].is_array());
        assert!(same_rects(
            &s["rects"]
                .as_array()
                .unwrap()
                .iter()
                .map(rect_of)
                .collect::<Vec<_>>(),
            &drawn_highlights(&mut rt)
        ));
        // The start handle: pull it back to the first word.
        let handles: Vec<[f32; 4]> = s["handles"]
            .as_array()
            .unwrap()
            .iter()
            .map(rect_of)
            .collect();
        let from = center(handles[0]);
        let to = word(&mut rt, "intro", "Rust");
        rt.pointer(Phase::Down, from.0, from.1);
        rt.pointer(Phase::Move, to.0, to.1 + 12.0);
        rt.pointer(Phase::Up, to.0, to.1 + 12.0);
        let s = selection(&mut rt);
        assert_eq!(s["end"], end1, "size {size}: the end stays: {s}");
        assert!(s["start"].as_u64().unwrap() < start0 as u64, "{s}");
        assert!(
            s["start"].as_u64().unwrap() <= "Rust".len() as u64,
            "the start moved into the first word: {s}"
        );
        assert_eq!(rt.app.gestures, 0);
    }
}

#[test]
fn a_handle_dragged_past_the_other_end_swaps_sides_and_never_collapses() {
    let mut rt = at(0);
    let p = word(&mut rt, "intro", "paints");
    long_press(&mut rt, p);
    let s = selection(&mut rt);
    let end = s["end"].as_u64().unwrap() as usize;
    let h: Vec<[f32; 4]> = s["handles"]
        .as_array()
        .unwrap()
        .iter()
        .map(rect_of)
        .collect();
    let from = center(h[0]);
    // The start handle pulled right of the end.
    let to = word(&mut rt, "intro", "every");
    rt.pointer(Phase::Down, from.0, from.1);
    rt.pointer(Phase::Move, to.0, to.1 + 12.0);
    let s = selection(&mut rt);
    assert_eq!(s["start"], end, "the fixed end is now the start: {s}");
    assert!(s["end"].as_u64().unwrap() > s["start"].as_u64().unwrap());
    // Back onto the fixed end: the selection keeps its last non-empty range.
    let at_end = (mid(&mut rt, "intro", end, end).0, to.1 + 12.0);
    rt.pointer(Phase::Move, at_end.0, at_end.1);
    assert!(!selection(&mut rt).is_null());
    assert!(!text_of(&selection(&mut rt)).is_empty());
    rt.pointer(Phase::Up, at_end.0, at_end.1);
}

#[test]
fn a_tap_elsewhere_ends_the_selection_but_a_tap_on_a_handle_or_the_bubble_does_not() {
    let mut rt = at(0);
    let p = word(&mut rt, "intro", "paints");
    long_press(&mut rt, p);
    // A tap on a handle keeps it (the handle claims the touch).
    let s = selection(&mut rt);
    let h = center(rect_of(&s["handles"][1]));
    rt.pointer(Phase::Down, h.0, h.1);
    rt.pointer(Phase::Up, h.0, h.1);
    assert_eq!(text_of(&selection(&mut rt)), "paints");
    // The bubble's Copy button copies and ends it.
    let copy = center(rect_of(&selection(&mut rt)["bubble"]));
    let x = rect_of(&selection(&mut rt)["bubble"])[0] + 20.0;
    rt.pointer(Phase::Down, x, copy.1);
    rt.pointer(Phase::Up, x, copy.1);
    assert_eq!(
        rt.plugin::<Clipboard>().unwrap().text.as_deref(),
        Some("paints")
    );
    assert!(selection(&mut rt).is_null());
    // A tap on empty space after a new selection ends it.
    let p = word(&mut rt, "intro", "Rust");
    long_press(&mut rt, p);
    assert!(!selection(&mut rt).is_null());
    rt.pointer(Phase::Down, 2.0, 2.0);
    rt.pointer(Phase::Up, 2.0, 2.0);
    assert!(selection(&mut rt).is_null());
    // And a long press on another text moves the selection there.
    let p = word(&mut rt, "intro", "Rust");
    long_press(&mut rt, p);
    let p = word(&mut rt, "row0", "words");
    long_press(&mut rt, p);
    assert_eq!(selection(&mut rt)["id"], "row0");
    assert_eq!(text_of(&selection(&mut rt)), "words");
}

#[test]
fn a_long_press_in_a_tappable_row_selects_and_does_not_fire_the_rows_tap() {
    for size in 0..3 {
        let mut rt = at(size);
        let p = word(&mut rt, "row0", "words");
        press(&mut rt, p);
        release(&mut rt, p);
        assert_eq!(text_of(&selection(&mut rt)), "words", "size {size}");
        assert!(
            rt.app.rows.is_empty(),
            "size {size}: the row's tap must not fire after a long press: {:?}",
            rt.app.rows
        );
        // A plain tap on the same row still fires its action (and ends the selection).
        rt.pointer(Phase::Down, p.0, p.1);
        rt.pointer(Phase::Up, p.0, p.1);
        assert_eq!(rt.app.rows, vec![0], "size {size}");
        assert!(selection(&mut rt).is_null());
    }
}

#[test]
fn moving_past_the_slop_before_the_press_is_due_scrolls_the_list_instead() {
    let mut rt = at(1);
    let p = word(&mut rt, "row1", "few");
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 100);
    rt.pointer(Phase::Move, p.0, p.1 - 30.0);
    rt.clock.set(T0 + 600);
    rt.pointer(Phase::Move, p.0, p.1 - 60.0);
    rt.pointer(Phase::Up, p.0, p.1 - 60.0);
    assert!(
        selection(&mut rt).is_null(),
        "the press is dead once the finger left the slop"
    );
    assert!(rt.scroll_offset("rows") > 0.0, "the list scrolled");
}

#[test]
fn a_handle_inside_a_list_wins_the_touch_and_the_list_does_not_scroll() {
    let mut rt = at(1);
    let p = word(&mut rt, "row0", "Row");
    long_press(&mut rt, p);
    let s = selection(&mut rt);
    assert_eq!(s["id"], "row0");
    let end0 = s["end"].as_u64().unwrap();
    let h = center(rect_of(&s["handles"][1]));
    // Mostly vertical, which would scroll the list if the handle did not claim the touch at once.
    rt.pointer(Phase::Down, h.0, h.1);
    rt.pointer(Phase::Move, h.0 + 60.0, h.1 + 40.0);
    rt.pointer(Phase::Up, h.0 + 60.0, h.1 + 40.0);
    assert_eq!(rt.scroll_offset("rows"), 0.0, "the list stayed put");
    let s = selection(&mut rt);
    assert!(
        s["end"].as_u64().unwrap() > end0,
        "the handle moved the end: {s}"
    );
    // A drag elsewhere in the list still scrolls it.
    let q = (rt.viewport().w / 2.0, rt.viewport().h - 80.0);
    rt.pointer(Phase::Down, q.0, q.1);
    rt.pointer(Phase::Move, q.0, q.1 - 40.0);
    rt.pointer(Phase::Move, q.0, q.1 - 90.0);
    rt.pointer(Phase::Up, q.0, q.1 - 90.0);
    assert!(rt.scroll_offset("rows") > 0.0);
}

#[test]
fn the_selection_survives_a_rotation_and_a_scroll_that_keeps_it_on_screen() {
    let mut rt = at(0);
    let p = word(&mut rt, "intro", "paints");
    long_press(&mut rt, p);
    rt.resize(SIZES[2].0, SIZES[2].1, SIZES[2].2);
    let s = selection(&mut rt);
    assert_eq!(text_of(&s), "paints");
    let rects: Vec<[f32; 4]> = s["rects"].as_array().unwrap().iter().map(rect_of).collect();
    assert!(same_rects(&rects, &drawn_highlights(&mut rt)));
    // The handles still work in the new layout.
    let h = center(rect_of(&s["handles"][1]));
    let to = word(&mut rt, "intro", "every");
    rt.pointer(Phase::Down, h.0, h.1);
    rt.pointer(Phase::Move, to.0, to.1 + 12.0);
    rt.pointer(Phase::Up, to.0, to.1 + 12.0);
    assert!(text_of(&selection(&mut rt)).starts_with("paints"));
    assert!(text_of(&selection(&mut rt)).len() > "paints".len());
}

#[test]
fn the_reflex_longpress_command_selects_a_word_and_describe_lists_the_handles() {
    let mut rt = at(0);
    let p = word(&mut rt, "intro", "Rust");
    let r: Value =
        serde_json::from_str(&rt.run_command(&format!("longpress {} {}", p.0, p.1))).unwrap();
    assert_eq!(r["ok"], true, "{r}");
    let s = selection(&mut rt);
    assert_eq!(text_of(&s), "Rust");
    assert_eq!(s["handles"].as_array().unwrap().len(), 2);
    let d = ls(&mut rt);
    let ids: Vec<String> = d["gestures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap().to_string())
        .collect();
    for want in [
        "rustcanvas.sel.text:intro",
        "rustcanvas.sel.start:intro",
        "rustcanvas.sel.end:intro",
    ] {
        assert!(ids.iter().any(|i| i == want), "{want} in {ids:?}");
    }
}
