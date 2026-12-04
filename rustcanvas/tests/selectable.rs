//! Flow tests for selectable text (`Ui::selectable_paragraph`, `Ui::selectable_label`): selecting through
//! the agent API (`select`, `deselect`, `Select:<id>`), the highlight, the Rust-drawn Copy / Select All bubble,
//! `describe()["selection"]`, and `Selection:Copy` reaching the clipboard plugin.
//! Test-only app `Pad` (real font, so wrapping and highlight rects come from shaped metrics): a title label,
//! a long paragraph that wraps to several lines, a right-to-left + emoji label, a button, and a scroll area
//! with a selectable paragraph at its top and one far below the fold. Everything goes through `describe` /
//! `perform` / pointer events / reflex commands at a normal, a small and a landscape size.
//! Long press, handles and text fields are later phases and not tested here.
use rustcanvas::plugin::Clipboard;
use rustcanvas::{App, ButtonKind, Cx, DrawCmd, Env, FontSource, Insets, Phase, Rect, Runtime, Ui};
use serde_json::Value;

const INTRO: &str = "Rust paints every pixel from Rust, so the words you read here wrap where the font says they do, \
and a selection must follow them across lines, whatever width the screen gives this paragraph today.";
const MIXED: &str = "שלום rust 👍🏽 ok";
const INNER: &str = "Inside the scroll area, this paragraph moves with its content and keeps its selection while it moves.";
const FAR: &str = "Far below the fold: this paragraph only becomes selectable once the area scrolls it into view.";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Tap,
    Edit,
}

#[derive(Default)]
pub struct Pad {
    pub taps: u32,
    pub edited: bool,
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
        ui.selectable_label(
            "title",
            "Selectable text",
            Rect::new(area.x, area.y, area.w, 28.0),
            22.0,
            true,
        );
        let text = if self.edited {
            "Edited. Nothing is selected in this text any more."
        } else {
            INTRO
        };
        let h = ui.selectable_paragraph(
            "intro",
            text,
            Rect::new(area.x, area.y + 40.0, area.w, 600.0),
            16.0,
            c,
        );
        let mut y = area.y + 40.0 + h + 8.0;
        ui.selectable_label(
            "mixed",
            MIXED,
            Rect::new(area.x, y, area.w, 24.0),
            16.0,
            false,
        );
        y += 32.0;
        ui.button(
            Rect::new(area.x, y, 120.0, 36.0),
            "Tap",
            ButtonKind::Secondary,
            Act::Tap,
        );
        ui.button(
            Rect::new(area.x + 128.0, y, 120.0, 36.0),
            "Edit",
            ButtonKind::Secondary,
            Act::Edit,
        );
        y += 48.0;
        ui.scroll_area(
            "page",
            Rect::new(area.x, y, area.w, (area.bottom() - y).max(60.0)),
            1000.0,
            |ui, col| {
                ui.selectable_paragraph(
                    "inner",
                    INNER,
                    Rect::new(col.x, col.y, col.w, 400.0),
                    16.0,
                    c,
                );
                ui.selectable_paragraph(
                    "far",
                    FAR,
                    Rect::new(col.x, col.y + 880.0, col.w, 400.0),
                    16.0,
                    c,
                );
            },
        );
    }

    fn update(&mut self, a: Act, _: &mut Cx) {
        match a {
            Act::Tap => self.taps += 1,
            Act::Edit => self.edited = !self.edited,
        }
    }

    fn action_id(a: &Act) -> String {
        match a {
            Act::Tap => "Tap".into(),
            Act::Edit => "Edit".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Act> {
        match id {
            "Tap" => Some(Act::Tap),
            "Edit" => Some(Act::Edit),
            _ => None,
        }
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
    rt
}

fn ls(rt: &mut Runtime<Pad>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn cmd(rt: &mut Runtime<Pad>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn ok(rt: &mut Runtime<Pad>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

fn rect_of(v: &Value) -> [f32; 4] {
    let a = v.as_array().unwrap_or_else(|| panic!("not a rect: {v}"));
    [0, 1, 2, 3].map(|i| a[i].as_f64().unwrap() as f32)
}

fn rects(v: &Value) -> Vec<[f32; 4]> {
    v.as_array().unwrap().iter().map(rect_of).collect()
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 0.11)
}

/// The highlight rectangles the frame really draws: the round rects with the highlight's radius and a see-through accent.
fn drawn_highlights(rt: &mut Runtime<Pad>) -> Vec<[f32; 4]> {
    rt.settle();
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

fn clip(rt: &mut Runtime<Pad>) -> Option<String> {
    rt.plugin::<Clipboard>().unwrap().text.clone()
}

fn actions(d: &Value) -> Vec<String> {
    d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap().to_string())
        .collect()
}

fn center(r: [f32; 4]) -> (f32, f32) {
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

fn tap(rt: &mut Runtime<Pad>, (x, y): (f32, f32)) {
    rt.pointer(Phase::Down, x, y);
    rt.pointer(Phase::Up, x, y);
}

#[test]
fn nothing_is_selected_until_asked_and_every_selectable_text_is_an_action() {
    for size in 0..3 {
        let mut rt = at(size);
        let d = ls(&mut rt);
        assert_eq!(d["selection"], Value::Null);
        let a = actions(&d);
        assert!(
            a.contains(&"Select:intro".to_string())
                && a.contains(&"Select:title".to_string())
                && a.contains(&"Select:inner".to_string()),
            "{a:?}"
        );
        assert!(
            !a.contains(&"Select:far".to_string()),
            "scrolled out of view: not offered ({a:?})"
        );
        assert!(
            !a.iter().any(|i| i.starts_with("Selection:")),
            "no bubble without a selection: {a:?}"
        );
        assert!(drawn_highlights(&mut rt).is_empty());
        let node = d["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "intro")
            .unwrap();
        assert_eq!(
            (node["selectable"].clone(), node["label"].clone()),
            (Value::Bool(true), Value::from(INTRO))
        );
        assert!(node.get("selected_text").is_none());
        assert_eq!(
            cmd(&mut rt, "do Selection:Copy")["ok"],
            false,
            "nothing to copy yet"
        );
    }
}

#[test]
fn selecting_words_draws_exactly_the_highlight_describe_reports() {
    for size in 0..3 {
        let mut rt = at(size);
        let r = cmd(&mut rt, "select intro \"wrap where the font\"");
        assert_eq!(r["ok"], true, "{r}");
        let d = ls(&mut rt);
        let sel = &d["selection"];
        let start = INTRO.find("wrap where the font").unwrap();
        assert_eq!(
            (
                sel["start"].as_u64().unwrap() as usize,
                sel["end"].as_u64().unwrap() as usize
            ),
            (start, start + "wrap where the font".len())
        );
        assert_eq!(sel["text"], "wrap where the font");
        assert_eq!(sel["id"], "intro");
        let described = rects(&sel["rects"]);
        let drawn = drawn_highlights(&mut rt);
        assert!(!described.is_empty());
        assert_eq!(described.len(), drawn.len(), "{described:?} vs {drawn:?}");
        assert!(
            described.iter().all(|r| drawn.iter().any(|d| near(*r, *d))),
            "describe agrees with the pixels: {described:?} vs {drawn:?}"
        );
        // The node says what is selected, and the highlight sits inside the paragraph.
        let node = d["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "intro")
            .unwrap();
        assert_eq!(node["selected_text"], "wrap where the font");
        let para = rect_of(&node["rect"]);
        assert!(described.iter().all(|r| r[0] >= para[0] - 0.1
            && r[0] + r[2] <= para[0] + para[2] + 0.1
            && r[1] >= para[1] - 0.1
            && r[1] + r[3] <= para[1] + para[3] + 0.1));
    }
}

#[test]
fn a_single_line_highlight_is_as_wide_as_the_selected_text() {
    let mut rt = at(0);
    let engine = rustcanvas::TextEngine::new(Pad::fonts().unwrap()).unwrap();
    cmd(&mut rt, "select title \"Selectable\"");
    let d = ls(&mut rt);
    let r = rects(&d["selection"]["rects"]);
    assert_eq!(r.len(), 1);
    let want = engine.measure("Selectable", 22.0, true);
    assert!(
        (r[0][2] - want).abs() < 1.0,
        "highlight {} wide, text {want}",
        r[0][2]
    );
    let title = d["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "title")
        .unwrap();
    assert!(
        (r[0][0] - rect_of(&title["rect"])[0]).abs() < 0.2,
        "starts at the left edge of the label"
    );
}

#[test]
fn a_selection_across_wrapped_lines_is_one_rect_per_line() {
    for size in 0..3 {
        let mut rt = at(size);
        // From the middle of the first sentence to the end of the paragraph.
        let from = INTRO.find("every pixel").unwrap();
        let r = cmd(&mut rt, &format!("select intro {from} {}", INTRO.len()));
        assert_eq!(r["ok"], true, "{r}");
        let d = ls(&mut rt);
        let rs = rects(&d["selection"]["rects"]);
        let lines = d["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "intro")
            .unwrap()["lines"]
            .as_u64()
            .unwrap() as usize;
        assert!(lines >= 2, "the paragraph wraps at every size");
        assert!(
            rs.len() >= 2 && rs.len() <= lines,
            "{} rects for {lines} lines",
            rs.len()
        );
        assert!(
            rs.windows(2).all(|w| w[1][1] > w[0][1] + 5.0),
            "one per line, top to bottom: {rs:?}"
        );
        // Every line after the first starts at the paragraph's left edge: the selection runs through whole lines.
        let left = rect_of(
            &d["nodes"]
                .as_array()
                .unwrap()
                .iter()
                .find(|n| n["id"] == "intro")
                .unwrap()["rect"],
        )[0];
        assert!(rs[1..].iter().all(|r| (r[0] - left).abs() < 0.2), "{rs:?}");
        assert_eq!(d["selection"]["text"], &INTRO[from..]);
        let drawn = drawn_highlights(&mut rt);
        assert!(rs.iter().all(|r| drawn.iter().any(|d| near(*r, *d))));
    }
}

#[test]
fn the_highlight_is_in_the_pixels_and_goes_away_with_the_selection() {
    for size in 0..3 {
        let mut rt = at(size);
        cmd(&mut rt, "select intro \"wrap where\"");
        let d = ls(&mut rt);
        let r = rects(&d["selection"]["rects"])[0];
        let (px, py) = (((r[0] + 2.0) * 2.0) as u32, ((r[1] + 1.0) * 2.0) as u32);
        let outside = (((r[0] - 6.0).max(0.0) * 2.0) as u32, py);
        let with = rt.screenshot(2.0).unwrap();
        let (inside_with, outside_with) = (with.pixel(px, py), with.pixel(outside.0, outside.1));
        cmd(&mut rt, "deselect");
        let without = rt.screenshot(2.0).unwrap();
        assert_ne!(
            inside_with,
            without.pixel(px, py),
            "the tint is painted inside the rect at size {size}"
        );
        assert_eq!(
            outside_with,
            without.pixel(outside.0, outside.1),
            "and only inside it"
        );
    }
}

#[test]
fn the_bubble_is_drawn_and_tappable_where_describe_says() {
    for size in 0..3 {
        let mut rt = at(size);
        cmd(&mut rt, "select intro \"wrap where\"");
        let d = ls(&mut rt);
        let bubble = rect_of(&d["selection"]["bubble"]);
        let a = d["actions"].as_array().unwrap();
        let by = |id: &str| {
            rect_of(
                &a.iter()
                    .find(|x| x["id"] == id)
                    .unwrap_or_else(|| panic!("{id} in {a:?}"))["rect"],
            )
        };
        let (copy, all) = (by("Selection:Copy"), by("Selection:SelectAll"));
        // Both buttons sit inside the bubble, side by side, inside the safe area.
        for b in [copy, all] {
            assert!(
                b[0] >= bubble[0] - 0.1
                    && b[0] + b[2] <= bubble[0] + bubble[2] + 0.1
                    && (b[1] - bubble[1]).abs() < 0.1
            );
        }
        assert!(copy[0] + copy[2] <= all[0] + 0.1);
        let (w, _) = (SIZES[size].0, SIZES[size].1);
        assert!(
            bubble[0] >= SIZES[size].2.left
                && bubble[0] + bubble[2] <= w - SIZES[size].2.right + 0.1,
            "bubble {bubble:?} inside the safe width"
        );
        assert!(
            bubble[1] >= SIZES[size].2.top,
            "{bubble:?} clear of the notch"
        );
        // Its text is drawn.
        let texts: Vec<&str> = d["texts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap())
            .collect();
        assert!(
            texts.contains(&"Copy") && texts.contains(&"Select All"),
            "{texts:?}"
        );
        // Tapping Select All through real pointer events selects everything and hides the button.
        tap(&mut rt, center(all));
        let d = ls(&mut rt);
        assert_eq!(d["selection"]["text"], INTRO, "size {size}");
        assert!(
            !actions(&d).contains(&"Selection:SelectAll".to_string()),
            "nothing left to select"
        );
        assert!(actions(&d).contains(&"Selection:Copy".to_string()));
    }
}

#[test]
fn copy_puts_the_selected_text_on_the_clipboard_and_ends_the_selection() {
    for size in 0..3 {
        let mut rt = at(size);
        cmd(&mut rt, "select intro \"words you read here\"");
        ok(&mut rt, "Selection:Copy");
        assert_eq!(clip(&mut rt).as_deref(), Some("words you read here"));
        let d = ls(&mut rt);
        assert_eq!(d["selection"], Value::Null);
        assert!(
            drawn_highlights(&mut rt).is_empty()
                && !actions(&d).iter().any(|i| i.starts_with("Selection:"))
        );
        // The host log shows one clipboard.copy (text redacted) and the runtime announced it.
        let host = cmd(&mut rt, "host");
        let copies = host["log"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["ns"] == "clipboard" && e["name"] == "copy")
            .count();
        assert_eq!(copies, 1, "{host}");
        assert!(
            host.to_string().contains("<19 chars>"),
            "private text stays out of the log: {host}"
        );
        assert!(d["announcements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["text"] == "Copied"));
    }
}

#[test]
fn the_copy_button_copies_through_a_real_tap() {
    let mut rt = at(0);
    cmd(&mut rt, "select intro \"selection must follow\"");
    let d = ls(&mut rt);
    let copy = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "Selection:Copy")
        .map(|a| rect_of(&a["rect"]))
        .unwrap();
    tap(&mut rt, center(copy));
    assert_eq!(clip(&mut rt).as_deref(), Some("selection must follow"));
    assert_eq!(ls(&mut rt)["selection"], Value::Null);
    assert_eq!(rt.app.taps, 0, "the bubble is not a tap on the app");
}

#[test]
fn right_to_left_text_and_emoji_clusters_copy_as_the_logical_substring() {
    let mut rt = at(0);
    // Hebrew word, then Latin: select the Hebrew word and the space after it.
    let hebrew_end = MIXED.find(' ').unwrap() + 1;
    assert_eq!(
        cmd(&mut rt, &format!("select mixed 0 {hebrew_end}"))["ok"],
        true
    );
    let d = ls(&mut rt);
    let rs = rects(&d["selection"]["rects"]);
    assert!(!rs.is_empty());
    let label = d["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "mixed")
        .unwrap();
    let l = rect_of(&label["rect"]);
    assert!(
        rs.iter()
            .all(|r| r[0] >= l[0] - 0.1 && r[0] + r[2] <= l[0] + l[2] + 0.1),
        "{rs:?} inside {l:?}"
    );
    ok(&mut rt, "Selection:Copy");
    assert_eq!(clip(&mut rt).as_deref(), Some("שלום "));
    // The emoji with its skin tone is one character: select it whole, copy it whole.
    let at_emoji = MIXED.find('👍').unwrap();
    let emoji_end = at_emoji + "👍🏽".len();
    assert_eq!(
        cmd(&mut rt, &format!("select mixed {at_emoji} {emoji_end}"))["ok"],
        true
    );
    ok(&mut rt, "Selection:Copy");
    assert_eq!(clip(&mut rt).as_deref(), Some("👍🏽"));
    // A range that would cut the cluster in two is refused, and says so.
    let cut = cmd(
        &mut rt,
        &format!("select mixed {at_emoji} {}", at_emoji + '👍'.len_utf8()),
    );
    assert_eq!(cut["ok"], false, "{cut}");
    assert!(
        cut["error"]
            .as_str()
            .unwrap()
            .contains("not a character boundary"),
        "{cut}"
    );
    assert_eq!(ls(&mut rt)["selection"], Value::Null);
    // A selection that crosses from Hebrew into Latin still copies in logical order.
    let into_latin = MIXED.find("rust").unwrap() + 4;
    cmd(&mut rt, &format!("select mixed 2 {into_latin}"));
    ok(&mut rt, "Selection:Copy");
    assert_eq!(clip(&mut rt).as_deref(), Some(&MIXED[2..into_latin]));
}

#[test]
fn a_backwards_selection_is_the_same_text() {
    let mut rt = at(0);
    let r = cmd(&mut rt, "select intro 30 10");
    assert_eq!(r["ok"], true, "{r}");
    let sel = &ls(&mut rt)["selection"];
    assert_eq!(
        (
            sel["start"].clone(),
            sel["end"].clone(),
            sel["backwards"].clone()
        ),
        (10.into(), 30.into(), true.into())
    );
    assert_eq!(sel["text"], &INTRO[10..30]);
}

#[test]
fn select_all_and_bad_requests() {
    let mut rt = at(0);
    ok(&mut rt, "Select:intro");
    assert_eq!(ls(&mut rt)["selection"]["text"], INTRO);
    for (line, why) in [
        ("select nosuch", "no selectable text 'nosuch'"),
        ("select intro 5 5", "empty range"),
        ("select intro 0 9999", "not a character boundary"),
        ("select intro \"absent words\"", "does not occur"),
        ("select intro x y", "usage"),
        ("select far", "no selectable text 'far'"),
    ] {
        let r = cmd(&mut rt, line);
        assert_eq!(r["ok"], false, "{line}: {r}");
        assert!(r["error"].as_str().unwrap().contains(why), "{line}: {r}");
    }
    assert_eq!(cmd(&mut rt, "select")["ok"], false);
    assert_eq!(cmd(&mut rt, "deselect")["changed"], true);
    assert_eq!(cmd(&mut rt, "deselect")["changed"], false);
}

#[test]
fn only_one_text_is_selected_at_a_time() {
    let mut rt = at(0);
    cmd(&mut rt, "select intro 0 4");
    cmd(&mut rt, "select title \"Select\"");
    let d = ls(&mut rt);
    assert_eq!(d["selection"]["id"], "title");
    assert_eq!(drawn_highlights(&mut rt).len(), 1);
    let node = d["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "intro")
        .unwrap();
    assert!(node.get("selected_text").is_none());
}

#[test]
fn a_tap_elsewhere_ends_the_selection_and_still_does_its_job() {
    for size in 0..3 {
        let mut rt = at(size);
        cmd(&mut rt, "select intro \"wrap where\"");
        let d = ls(&mut rt);
        let button = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "Tap")
            .map(|a| rect_of(&a["rect"]))
            .unwrap();
        tap(&mut rt, center(button));
        assert_eq!(rt.app.taps, 1);
        assert_eq!(ls(&mut rt)["selection"], Value::Null, "size {size}");
        // Empty space ends it too.
        cmd(&mut rt, "select intro \"wrap where\"");
        tap(&mut rt, (SIZES[size].0 - 3.0, SIZES[size].1 - 3.0));
        assert_eq!(ls(&mut rt)["selection"], Value::Null, "size {size}");
    }
}

#[test]
fn a_changed_text_clears_the_selection() {
    let mut rt = at(0);
    cmd(&mut rt, "select intro \"wrap where\"");
    ok(&mut rt, "Edit");
    let d = ls(&mut rt);
    assert_eq!(d["selection"], Value::Null);
    assert!(drawn_highlights(&mut rt).is_empty());
    assert!(!actions(&d).iter().any(|i| i.starts_with("Selection:")));
    // The new text is selectable all the same.
    ok(&mut rt, "Select:intro");
    assert!(ls(&mut rt)["selection"]["text"]
        .as_str()
        .unwrap()
        .starts_with("Edited."));
}

#[test]
fn a_selection_in_a_scroll_area_moves_with_the_content_and_survives_the_scroll() {
    for size in 0..3 {
        let mut rt = at(size);
        assert_eq!(
            cmd(&mut rt, "select inner \"moves with its content\"")["ok"],
            true
        );
        let before = rects(&ls(&mut rt)["selection"]["rects"]);
        let bubble_before = rect_of(&ls(&mut rt)["selection"]["bubble"]);
        assert_eq!(cmd(&mut rt, "scroll page by 6")["ok"], true);
        let d = ls(&mut rt);
        let after = rects(&d["selection"]["rects"]);
        assert_eq!(after.len(), before.len());
        for (b, a) in before.iter().zip(&after) {
            assert!(
                (b[1] - a[1] - 6.0).abs() < 0.2 && (b[0] - a[0]).abs() < 0.1,
                "moved up by the scroll: {b:?} -> {a:?}"
            );
        }
        assert!(
            (bubble_before[1] - rect_of(&d["selection"]["bubble"])[1] - 6.0).abs() < 0.2
                || rect_of(&d["selection"]["bubble"])[1] > bubble_before[1],
            "the bubble follows (or flips below)"
        );
        let drawn = drawn_highlights(&mut rt);
        assert!(after.iter().all(|r| drawn.iter().any(|d| near(*r, *d))));
        assert_eq!(d["selection"]["text"], "moves with its content");
        // Scrolled away completely: still selected, but out of view, and not offered as actions.
        cmd(&mut rt, "scroll page bottom");
        let d = ls(&mut rt);
        assert_eq!(d["selection"]["text"], "moves with its content");
        assert_eq!(d["selection"]["visible"], false, "size {size}");
        assert!(
            !actions(&d).contains(&"Select:inner".to_string())
                && actions(&d).contains(&"Select:far".to_string())
        );
        cmd(&mut rt, "scroll page top");
        assert_eq!(ls(&mut rt)["selection"]["visible"], true);
    }
}

#[test]
fn a_paragraph_that_was_below_the_fold_can_be_selected_after_scrolling_to_it() {
    let mut rt = at(1);
    assert_eq!(cmd(&mut rt, "select far")["ok"], false);
    cmd(&mut rt, "scroll page bottom");
    assert_eq!(
        cmd(&mut rt, "select far \"becomes selectable\"")["ok"],
        true
    );
    let d = ls(&mut rt);
    let bubble = rect_of(&d["selection"]["bubble"]);
    let page = d["scrolls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "page")
        .map(|s| rect_of(&s["rect"]))
        .unwrap();
    assert!(
        bubble[1] >= page[1] && bubble[1] + bubble[3] <= page[1] + page[3],
        "the bubble {bubble:?} stays inside the area {page:?}, not clipped away"
    );
    ok(&mut rt, "Selection:Copy");
    assert_eq!(clip(&mut rt).as_deref(), Some("becomes selectable"));
}

#[test]
fn rotating_keeps_the_selection_and_lays_its_highlight_out_again() {
    let mut rt = at(0);
    cmd(
        &mut rt,
        "select intro \"selection must follow them across lines\"",
    );
    let portrait = rects(&ls(&mut rt)["selection"]["rects"]);
    let (w, h, i) = SIZES[2];
    rt.resize(w, h, i);
    let d = ls(&mut rt);
    assert_eq!(
        d["selection"]["text"],
        "selection must follow them across lines"
    );
    let landscape = rects(&d["selection"]["rects"]);
    assert_ne!(
        portrait.len() + portrait.iter().map(|r| r[1] as usize).sum::<usize>(),
        landscape.len() + landscape.iter().map(|r| r[1] as usize).sum::<usize>(),
        "re-laid out"
    );
    let drawn = drawn_highlights(&mut rt);
    assert!(
        landscape.iter().all(|r| drawn.iter().any(|d| near(*r, *d))),
        "{landscape:?} vs {drawn:?}"
    );
    assert!(landscape
        .iter()
        .all(|r| r[0] >= i.left - 0.1 && r[0] + r[2] <= w - i.right + 0.1));
    let (w, h, i) = SIZES[1];
    rt.resize(w, h, i);
    assert_eq!(
        ls(&mut rt)["selection"]["text"],
        "selection must follow them across lines"
    );
}

#[test]
fn the_screenshot_command_shows_the_selection_with_its_bubble() {
    let mut rt = at(0);
    cmd(&mut rt, "select intro \"wrap where the font says\"");
    let img = rt.screenshot(2.0).unwrap();
    let d = ls(&mut rt);
    let b = rect_of(&d["selection"]["bubble"]);
    // The bubble's dark fill is in the pixels, left of its text.
    let px = img.pixel(
        ((b[0] + 3.0) * 2.0) as u32,
        ((b[1] + b[3] / 2.0) * 2.0) as u32,
    );
    assert!(
        px[3] == 0xFF && px[0] < 0x50 && px[1] < 0x50,
        "dark bubble background: {px:?}"
    );
}
