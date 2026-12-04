//! Flow tests for the caret in text fields (selectable-text phase 5): a tap puts the caret where the finger is,
//! typing and backspace edit at it, a long press selects a word (or shows the menu on an empty spot), handles move
//! one end, the bubble cuts / copies / pastes / selects all, and the clipboard text lands in the field without the
//! app ever seeing the plugin reply. Test-only app `Notes` (real font): two fields, and a field inside a scroll
//! area. Everything goes through `describe` / `perform` / pointer events with the Rust clock pinned, at a normal,
//! a small and a landscape size. `Plain` is the same screen of an app that does not opt in: nothing changes for it.
use rustcanvas::plugin::Clipboard;
use rustcanvas::{
    App, Cx, DrawCmd, Edit, Env, FontSource, Input, Insets, Phase, Rect, Runtime, Ui,
};
use serde_json::Value;

const T0: u64 = 1_000_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Ping,
}

#[derive(Default)]
pub struct Notes {
    pub title: String,
    pub note: String,
    pub deep: String,
    pub edits: Vec<String>,
    pub submits: u32,
    pub host_events: u32,
    pub pings: u32,
}

fn fonts() -> Option<FontSource> {
    Some(
        FontSource::from_dir(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/fonts"),
        )
        .unwrap(),
    )
}

fn draw(app: &Notes, ui: &mut Ui<Act>) {
    let area = ui.safe.inset(16.0);
    ui.text_field(
        "title",
        Rect::new(area.x, area.y, area.w, 48.0),
        &app.title,
        "Title",
    );
    ui.text_field(
        "note",
        Rect::new(area.x, area.y + 120.0, area.w, 48.0),
        &app.note,
        "Note",
    );
    ui.button(
        Rect::new(area.x, area.y + 190.0, 100.0, 44.0),
        "Ping",
        rustcanvas::ButtonKind::Secondary,
        Act::Ping,
    );
    let y = area.y + 250.0;
    ui.scroll_area(
        "area",
        Rect::new(area.x, y, area.w, (area.bottom() - y).max(120.0)),
        900.0,
        |ui, c| {
            ui.text_field(
                "deep",
                Rect::new(c.x, c.y + 10.0, c.w, 48.0),
                &app.deep,
                "Deep",
            );
            ui.label(
                "end of the area",
                Rect::new(c.x, c.y + 700.0, c.w, 30.0),
                16.0,
                false,
            );
        },
    );
}

impl App for Notes {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Notes {
            title: "Rust paints pixels".into(),
            deep: "Deep field text".into(),
            ..Notes::default()
        }
    }
    fn fonts() -> Option<FontSource> {
        fonts()
    }
    fn view(&self, ui: &mut Ui<Act>) {
        draw(self, ui);
    }
    fn update(&mut self, _: Act, _: &mut Cx) {
        self.pings += 1;
    }
    fn caret_editing() -> bool {
        true
    }
    fn on_edit(&mut self, field: &str, edit: Edit, _: &mut Cx) -> bool {
        self.edits.push(format!(
            "{field}:{}..{}={:?}",
            edit.range.start, edit.range.end, edit.text
        ));
        let buf = match field {
            "title" => &mut self.title,
            "note" => &mut self.note,
            "deep" => &mut self.deep,
            _ => return false,
        };
        edit.apply(buf)
    }
    fn on_input(&mut self, _: &str, input: Input, _: &mut Cx) -> bool {
        if input == Input::Submit {
            self.submits += 1;
        }
        false
    }
    fn on_host(&mut self, _: rustcanvas::PluginEvent, _: &mut Cx) -> bool {
        self.host_events += 1;
        false
    }
    fn action_id(_: &Act) -> String {
        "Ping".into()
    }
    fn parse_action(id: &str) -> Option<Act> {
        id.eq_ignore_ascii_case("ping").then_some(Act::Ping)
    }
}

/// The same screen for an app that did not opt in (the default `caret_editing`).
#[derive(Default)]
pub struct Plain(Notes);

impl App for Plain {
    type Action = Act;
    fn new(env: &Env) -> Self {
        Plain(Notes::new(env))
    }
    fn fonts() -> Option<FontSource> {
        fonts()
    }
    fn view(&self, ui: &mut Ui<Act>) {
        draw(&self.0, ui);
    }
    fn update(&mut self, _: Act, _: &mut Cx) {}
    fn on_input(&mut self, field: &str, input: Input, _: &mut Cx) -> bool {
        match field {
            "title" => input.apply(&mut self.0.title),
            "note" => input.apply(&mut self.0.note),
            _ => false,
        }
    }
    fn action_id(_: &Act) -> String {
        "Ping".into()
    }
    fn parse_action(id: &str) -> Option<Act> {
        id.eq_ignore_ascii_case("ping").then_some(Act::Ping)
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

fn at<A: App>(size: usize) -> Runtime<A> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::<A>::new("");
    rt.resize(w, h, i);
    rt.frame();
    rt.clock.set(T0);
    rt
}

fn ls<A: App>(rt: &mut Runtime<A>) -> Value {
    let d = serde_json::from_str(&rt.describe()).unwrap();
    rt.clock.set(T0);
    d
}

fn cmd<A: App>(rt: &mut Runtime<A>, line: &str) -> Value {
    let v = serde_json::from_str(&rt.run_command(line)).unwrap();
    rt.clock.set(T0);
    v
}

fn field<A: App>(rt: &mut Runtime<A>, id: &str) -> Value {
    ls(rt)["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == id)
        .unwrap_or_else(|| panic!("no field {id}"))
        .clone()
}

fn value<A: App>(rt: &mut Runtime<A>, id: &str) -> String {
    field(rt, id)["value"].as_str().unwrap().to_string()
}

/// (start, end, menu) of the caret of field `id`.
fn caret<A: App>(rt: &mut Runtime<A>, id: &str) -> (u64, u64, bool) {
    let c = field(rt, id)["caret"].clone();
    (
        c["start"].as_u64().unwrap_or(u64::MAX),
        c["end"].as_u64().unwrap_or(u64::MAX),
        c["menu"].as_bool().unwrap_or(false),
    )
}

/// The point of the caret before byte `idx` of field `id` (it must be in the part the field shows).
fn point<A: App>(rt: &mut Runtime<A>, id: &str, idx: usize) -> (f32, f32) {
    let f = rt.frame().fields.into_iter().find(|f| f.id == id).unwrap();
    let _font = rt.text_scope();
    assert!(
        f.view.lines[0].contains(&idx) || f.view.lines[0].end == idx,
        "byte {idx} of '{id}' is scrolled out: shows {:?}",
        f.view.lines[0]
    );
    f.view.caret_point(idx)
}

fn tap<A: App>(rt: &mut Runtime<A>, p: (f32, f32)) {
    rt.clock.set(T0);
    rt.pointer(Phase::Down, p.0, p.1);
    rt.pointer(Phase::Up, p.0, p.1);
}

fn long_press<A: App>(rt: &mut Runtime<A>, p: (f32, f32)) {
    rt.clock.set(T0);
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 500);
    rt.frame();
    rt.pointer(Phase::Up, p.0, p.1);
    rt.clock.set(T0);
}

fn drag<A: App>(rt: &mut Runtime<A>, from: (f32, f32), to: (f32, f32)) {
    rt.clock.set(T0);
    rt.pointer(Phase::Down, from.0, from.1);
    rt.pointer(Phase::Move, (from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    rt.pointer(Phase::Move, to.0, to.1);
    rt.pointer(Phase::Up, to.0, to.1);
}

fn rect_of(v: &Value) -> [f32; 4] {
    let a = v.as_array().unwrap_or_else(|| panic!("not a rect: {v}"));
    [0, 1, 2, 3].map(|i| a[i].as_f64().unwrap() as f32)
}

fn center(r: [f32; 4]) -> (f32, f32) {
    (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)
}

/// The bubble's button `Selection:<op>`: the middle of its rect.
fn button<A: App>(rt: &mut Runtime<A>, op: &str) -> (f32, f32) {
    let id = format!("Selection:{op}");
    let a = ls(rt)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id.as_str())
        .unwrap_or_else(|| panic!("no {id} in the actions"))
        .clone();
    center(rect_of(&a["rect"]))
}

fn has_button<A: App>(rt: &mut Runtime<A>, op: &str) -> bool {
    let id = format!("Selection:{op}");
    ls(rt)["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == id.as_str())
}

fn clipboard(rt: &mut Runtime<Notes>) -> Option<String> {
    rt.plugin::<Clipboard>().unwrap().text.clone()
}

/// Selection highlight rectangles the frame really draws (radius 3, see-through accent).
fn drawn_highlights<A: App>(rt: &mut Runtime<A>) -> Vec<[f32; 4]> {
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
            } if *radius == 3.0 && color >> 24 == 0x59 => {
                Some([*x, *y, *w, *h].map(|v| (v * 10.0).round() / 10.0))
            }
            _ => None,
        })
        .collect()
}

// ---- the caret --------------------------------------------------------------------------------------------

#[test]
fn a_focused_field_has_its_caret_at_the_end_and_typing_appends() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        cmd(&mut rt, "focus title");
        assert_eq!(caret(&mut rt, "title"), (18, 18, false), "size {size}");
        cmd(&mut rt, "type !");
        assert_eq!(value(&mut rt, "title"), "Rust paints pixels!");
        assert_eq!(
            caret(&mut rt, "title"),
            (19, 19, false),
            "the caret follows the text"
        );
    }
}

#[test]
fn a_tap_puts_the_caret_between_the_letters_under_the_finger_and_typing_inserts_there() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        // Between "Rust" and " paints": the point of byte 4.
        let p = point(&mut rt, "title", 4);
        tap(&mut rt, (p.0 + 1.0, p.1));
        assert_eq!(caret(&mut rt, "title"), (4, 4, false), "size {size}");
        assert_eq!(ls(&mut rt)["keyboard"], true, "the tap also focuses");
        cmd(&mut rt, "type ,");
        assert_eq!(value(&mut rt, "title"), "Rust, paints pixels");
        assert_eq!(caret(&mut rt, "title"), (5, 5, false));
        // The edit reached the app as a replacement of an empty range.
        assert_eq!(rt.app.edits.last().unwrap(), "title:4..4=\",\"");
        // A tap further left moves it; one past the end of the text puts it at the end.
        let p = point(&mut rt, "title", 0);
        tap(&mut rt, (p.0 + 1.0, p.1));
        assert_eq!(caret(&mut rt, "title").0, 0);
        let f = rt
            .frame()
            .fields
            .into_iter()
            .find(|f| f.id == "title")
            .unwrap();
        tap(&mut rt, (f.rect.right() - 3.0, f.rect.center().1));
        assert_eq!(caret(&mut rt, "title").0 as usize, rt.app.title.len());
    }
}

#[test]
fn backspace_deletes_before_the_caret_and_does_nothing_at_the_start() {
    let mut rt = at::<Notes>(0);
    let p = point(&mut rt, "title", 4);
    tap(&mut rt, (p.0 + 1.0, p.1));
    cmd(&mut rt, "key Backspace");
    assert_eq!(value(&mut rt, "title"), "Rus paints pixels");
    assert_eq!(caret(&mut rt, "title"), (3, 3, false));
    cmd(&mut rt, "select title 0 0");
    let edits = rt.app.edits.len();
    cmd(&mut rt, "key Backspace");
    assert_eq!(
        rt.app.edits.len(),
        edits,
        "nothing before the caret: the app is not asked"
    );
    assert_eq!(value(&mut rt, "title"), "Rus paints pixels");
}

#[test]
fn a_character_with_a_skin_tone_is_one_backspace() {
    let mut rt = at::<Notes>(0);
    cmd(&mut rt, "focus note");
    rt.text_input("a👍🏽b");
    rt.text_input("c");
    cmd(&mut rt, "key Backspace");
    cmd(&mut rt, "key Backspace");
    assert_eq!(value(&mut rt, "note"), "a👍🏽", "'c' then 'b' went");
    cmd(&mut rt, "key Backspace");
    assert_eq!(
        value(&mut rt, "note"),
        "a",
        "the thumb and its skin tone are one character"
    );
}

#[test]
fn enter_still_goes_to_on_input_as_a_submit() {
    let mut rt = at::<Notes>(0);
    cmd(&mut rt, "focus title");
    cmd(&mut rt, "key Enter");
    assert_eq!(rt.app.submits, 1);
    assert_eq!(rt.app.title, "Rust paints pixels");
}

// ---- selecting ----------------------------------------------------------------------------------------------

#[test]
fn a_long_press_on_a_word_selects_it_and_shows_the_bubble_and_two_handles() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        let p = point(&mut rt, "title", 8); // inside "paints"
        long_press(&mut rt, p);
        assert_eq!(caret(&mut rt, "title"), (5, 11, false), "size {size}");
        assert_eq!(ls(&mut rt)["keyboard"], true);
        let sel = ls(&mut rt)["selection"].clone();
        assert_eq!(
            (sel["field"].clone(), sel["id"].clone(), sel["text"].clone()),
            (true.into(), "title".into(), "paints".into()),
            "size {size}: {sel}"
        );
        // describe agrees with the pixels: one highlight rect, and it is the one drawn.
        let rects = sel["rects"].as_array().unwrap();
        assert_eq!(rects.len(), 1);
        assert_eq!(drawn_highlights(&mut rt), vec![rect_of(&rects[0])]);
        assert_eq!(sel["handles"].as_array().unwrap().len(), 2);
        assert!(sel["bubble"].is_array(), "{sel}");
        for op in ["Cut", "Copy", "Paste", "SelectAll"] {
            assert!(has_button(&mut rt, op), "{op} at size {size}");
        }
        assert_eq!(rt.app.pings, 0);
    }
}

#[test]
fn typing_over_a_selection_replaces_it_and_backspace_deletes_it() {
    let mut rt = at::<Notes>(0);
    cmd(&mut rt, "select title \"paints\"");
    assert_eq!(caret(&mut rt, "title"), (5, 11, false));
    cmd(&mut rt, "type draws");
    assert_eq!(value(&mut rt, "title"), "Rust draws pixels");
    assert_eq!(rt.app.edits.last().unwrap(), "title:5..11=\"draws\"");
    assert_eq!(caret(&mut rt, "title"), (10, 10, false));
    cmd(&mut rt, "select title \"draws \"");
    cmd(&mut rt, "key Backspace");
    assert_eq!(value(&mut rt, "title"), "Rust pixels");
    assert_eq!(caret(&mut rt, "title"), (5, 5, false));
}

#[test]
fn select_all_copy_and_cut_go_through_the_bubble() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        let p = point(&mut rt, "title", 8);
        long_press(&mut rt, p);
        // Select All is offered while the word is not everything.
        let b = button(&mut rt, "SelectAll");
        tap(&mut rt, b);
        assert_eq!(caret(&mut rt, "title"), (0, 18, false), "size {size}");
        assert!(
            !has_button(&mut rt, "SelectAll"),
            "everything is selected already"
        );
        // Copy: clipboard gets the range, the range collapses, the field keeps its text, the app is told nothing.
        let b = button(&mut rt, "Copy");
        tap(&mut rt, b);
        assert_eq!(clipboard(&mut rt).as_deref(), Some("Rust paints pixels"));
        assert_eq!(value(&mut rt, "title"), "Rust paints pixels");
        assert_eq!(ls(&mut rt)["selection"], Value::Null);
        assert_eq!(
            ls(&mut rt)["announcements"]
                .as_array()
                .unwrap()
                .last()
                .unwrap()["text"],
            "Copied"
        );
        // Cut a word: the clipboard has it, the field lost it, the caret sits where it was.
        cmd(&mut rt, "select title \"paints \"");
        let b = button(&mut rt, "Cut");
        tap(&mut rt, b);
        assert_eq!(clipboard(&mut rt).as_deref(), Some("paints "));
        assert_eq!(value(&mut rt, "title"), "Rust pixels");
        assert_eq!(caret(&mut rt, "title"), (5, 5, false));
        assert_eq!(rt.app.edits.last().unwrap(), "title:5..12=\"\"");
    }
}

#[test]
fn a_long_press_on_an_empty_spot_shows_a_menu_with_paste_and_no_cut_or_copy() {
    let mut rt = at::<Notes>(0);
    let f = rt
        .frame()
        .fields
        .into_iter()
        .find(|f| f.id == "note")
        .unwrap();
    long_press(&mut rt, f.rect.center());
    assert_eq!(caret(&mut rt, "note"), (0, 0, true));
    assert!(has_button(&mut rt, "Paste"));
    assert!(
        !has_button(&mut rt, "Cut")
            && !has_button(&mut rt, "Copy")
            && !has_button(&mut rt, "SelectAll"),
        "an empty field has nothing to cut, copy or select"
    );
    // A tap elsewhere hides it.
    tap(&mut rt, (200.0, 400.0));
    assert!(!has_button(&mut rt, "Paste"));
}

#[test]
fn holding_after_the_long_press_extends_the_selection_and_a_handle_moves_one_end() {
    let mut rt = at::<Notes>(0);
    let p = point(&mut rt, "title", 8);
    rt.clock.set(T0);
    rt.pointer(Phase::Down, p.0, p.1);
    rt.clock.set(T0 + 500);
    rt.frame();
    let to = point(&mut rt, "title", 18);
    rt.pointer(Phase::Move, to.0 - 2.0, to.1);
    rt.pointer(Phase::Up, to.0 - 2.0, to.1);
    rt.clock.set(T0);
    assert_eq!(
        caret(&mut rt, "title"),
        (5, 18, false),
        "from the word's start to the end of the text"
    );
    // Drag the start handle onto the 'l' of RustCanvas: the end stays, the start moves.
    let handles = ls(&mut rt)["selection"]["handles"].clone();
    let start = center(rect_of(&handles[0]));
    let dest = point(&mut rt, "title", 2);
    let line_y = point(&mut rt, "title", 5).1;
    drag(&mut rt, start, (dest.0, start.1 + (dest.1 - line_y)));
    let c = caret(&mut rt, "title");
    assert_eq!(
        (c.0, c.1),
        (2, 18),
        "the dragged end moved, the other stayed ({start:?} -> {dest:?})"
    );
    assert_eq!(rt.app.pings, 0);
}

// ---- paste --------------------------------------------------------------------------------------------------

#[test]
fn paste_replaces_the_selection_with_the_clipboard_and_the_app_only_sees_the_edit() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        cmd(&mut rt, "plugin clipboard set {\"text\":\"draws\\nlines\"}");
        let p = point(&mut rt, "title", 8);
        long_press(&mut rt, p);
        let b = button(&mut rt, "Paste");
        tap(&mut rt, b);
        // The reply arrives with the next frame, like a real host's.
        assert_eq!(
            value(&mut rt, "title"),
            "Rust drawslines pixels",
            "size {size}: control characters are dropped"
        );
        assert_eq!(
            rt.app.host_events, 0,
            "the app never sees the paste reply of a field"
        );
        assert_eq!(
            caret(&mut rt, "title"),
            (15, 15, false),
            "after the pasted text"
        );
    }
}

#[test]
fn paste_at_a_plain_caret_inserts_and_an_empty_clipboard_does_nothing() {
    let mut rt = at::<Notes>(0);
    let p = point(&mut rt, "title", 4);
    tap(&mut rt, (p.0 + 1.0, p.1));
    assert_eq!(cmd(&mut rt, "paste")["ok"], true);
    assert_eq!(
        value(&mut rt, "title"),
        "Rust paints pixels",
        "empty clipboard: unchanged"
    );
    cmd(&mut rt, "plugin clipboard set {\"text\":\" rust\"}");
    cmd(&mut rt, "paste");
    assert_eq!(value(&mut rt, "title"), "Rust rust paints pixels");
    assert_eq!(caret(&mut rt, "title"), (9, 9, false));
    // No field focused: nothing to paste into.
    tap(&mut rt, (200.0, 500.0));
    assert_eq!(cmd(&mut rt, "paste")["ok"], false);
}

#[test]
fn a_paste_reply_for_a_field_that_lost_focus_edits_nothing() {
    let mut rt = at::<Notes>(0);
    cmd(&mut rt, "plugin clipboard set {\"text\":\"late\"}");
    cmd(&mut rt, "focus note");
    cmd(&mut rt, "host hold on");
    rt.paste();
    rt.frame();
    tap(&mut rt, (200.0, 500.0)); // unfocus while the clipboard has not answered yet
    assert_eq!(ls(&mut rt)["keyboard"], false);
    cmd(&mut rt, "host hold off");
    rt.frame();
    assert_eq!(
        value(&mut rt, "note"),
        "",
        "the answer found no focused field"
    );
    assert_eq!(rt.app.host_events, 0);
}

// ---- agents, scrolling, long text, old apps ---------------------------------------------------------------

#[test]
fn an_agent_selects_in_a_field_by_offsets_words_or_all() {
    let mut rt = at::<Notes>(0);
    assert_eq!(
        cmd(&mut rt, "select title 5 11")["selection"]["text"],
        "paints"
    );
    assert_eq!(
        cmd(&mut rt, "select title \"pixels\"")["caret"]["start"],
        12
    );
    assert_eq!(
        cmd(&mut rt, "do Select:title")["selection"]["text"],
        "Rust paints pixels"
    );
    assert_eq!(cmd(&mut rt, "select title 1 2")["ok"], true);
    assert_eq!(
        cmd(&mut rt, "select title 0 99")["ok"],
        false,
        "past the end"
    );
    assert_eq!(cmd(&mut rt, "select nothing 0 1")["ok"], false);
    assert_eq!(cmd(&mut rt, "deselect")["changed"], true);
    assert_eq!(
        caret(&mut rt, "title"),
        (2, 2, false),
        "a range becomes a plain caret"
    );
}

#[test]
fn a_field_in_a_scroll_area_selects_by_long_press_without_scrolling_and_its_handle_wins_over_the_area(
) {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        let p = point(&mut rt, "deep", 7); // inside "field"
        long_press(&mut rt, p);
        assert_eq!(caret(&mut rt, "deep"), (5, 10, false), "size {size}");
        assert_eq!(
            ls(&mut rt)["scrolls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "area")
                .unwrap()["offset"],
            0.0,
            "a long press does not scroll"
        );
        // The end handle moves the end although a scroll area is under it, and the area stays put.
        let handles = ls(&mut rt)["selection"]["handles"].clone();
        let end = center(rect_of(&handles[1]));
        let dest = point(&mut rt, "deep", 15);
        drag(&mut rt, end, (dest.0, end.1 - 4.0));
        assert_eq!(caret(&mut rt, "deep"), (5, 15, false), "size {size}");
        assert_eq!(
            ls(&mut rt)["scrolls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "area")
                .unwrap()["offset"],
            0.0,
            "the handle won the touch"
        );
        // A drag elsewhere in the area still scrolls it.
        let area = rt.frame().scrolls[0].rect;
        drag(
            &mut rt,
            (area.x + 40.0, area.bottom() - 20.0),
            (area.x + 40.0, area.y + 20.0),
        );
        assert!(
            ls(&mut rt)["scrolls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "area")
                .unwrap()["offset"]
                .as_f64()
                .unwrap()
                > 0.0,
            "size {size}"
        );
    }
}

#[test]
fn a_value_wider_than_the_field_scrolls_to_keep_the_caret_in_view() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        cmd(&mut rt, "focus note");
        rt.text_input(&"Rust paints every pixel from Rust, so a field longer than its box has to scroll sideways. ".repeat(5));
        let f = rt
            .frame()
            .fields
            .into_iter()
            .find(|f| f.id == "note")
            .unwrap();
        let from = f.view.lines[0].start;
        assert!(from > 0, "size {size}: the tail is shown");
        let end = point(&mut rt, "note", f.value.len());
        assert!(
            end.0 <= f.rect.right(),
            "the caret stays inside the field at the end"
        );
        // A tap on the left part moves the caret there without scrolling the text away from the finger.
        tap(&mut rt, (f.rect.x + 30.0, f.rect.center().1));
        let c = caret(&mut rt, "note").0 as usize;
        assert!(
            c >= from && c < f.value.len(),
            "size {size}: caret {c}, window starts at {from}"
        );
        assert_eq!(
            rt.frame()
                .fields
                .into_iter()
                .find(|f| f.id == "note")
                .unwrap()
                .view
                .lines[0]
                .start,
            from,
            "the window did not jump"
        );
        // Typing there inserts at the tap, not at the end.
        cmd(&mut rt, "type X");
        assert_eq!(&rt.app.note[c..c + 1], "X");
        // Select all, then the highlight stays inside the field.
        cmd(&mut rt, "do Select:note");
        let sel = ls(&mut rt)["selection"].clone();
        for r in sel["rects"].as_array().unwrap() {
            let r = rect_of(r);
            assert!(
                r[0] >= f.rect.x && r[0] + r[2] <= f.rect.right(),
                "highlight {r:?} inside {:?}",
                f.rect
            );
        }
    }
}

#[test]
fn the_caret_follows_the_end_when_the_app_changes_the_value_and_clamps_when_it_shrinks() {
    let mut rt = at::<Notes>(0);
    cmd(&mut rt, "focus title");
    rt.app.title.push_str(" fast");
    assert_eq!(
        caret(&mut rt, "title").0 as usize,
        rt.app.title.len(),
        "a caret at the end stays at the end"
    );
    let p = point(&mut rt, "title", 4);
    tap(&mut rt, (p.0 + 1.0, p.1));
    rt.app.title.push('!');
    assert_eq!(caret(&mut rt, "title").0, 4, "a caret in the middle stays");
    rt.app.title = "Ki".into();
    assert_eq!(caret(&mut rt, "title"), (2, 2, false), "clamped");
    rt.app.title.clear();
    rt.frame();
    cmd(&mut rt, "type a");
    assert_eq!(rt.app.title, "a");
}

#[test]
fn an_app_that_does_not_opt_in_keeps_the_old_behaviour() {
    for size in 0..3 {
        let mut rt = at::<Plain>(size);
        let f = rt
            .frame()
            .fields
            .into_iter()
            .find(|f| f.id == "title")
            .unwrap();
        // A tap focuses; the caret is at the end whatever was tapped; typing appends.
        tap(&mut rt, (f.rect.x + 20.0, f.rect.center().1));
        assert_eq!(ls(&mut rt)["keyboard"], true);
        assert!(
            ls(&mut rt)["fields"][0].get("caret").is_none(),
            "no caret in describe"
        );
        rt.text_input("!");
        assert_eq!(rt.app.0.title, "Rust paints pixels!");
        assert_eq!(
            value(&mut rt, "title"),
            "Rust paints pixels!",
            "size {size}"
        );
        // A long press does not select (the field has no gesture region), and there is no field action.
        long_press(&mut rt, (f.rect.x + 40.0, f.rect.center().1));
        assert_eq!(ls(&mut rt)["selection"], Value::Null);
        assert!(!ls(&mut rt)["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"].as_str().unwrap().starts_with("Select")));
        assert_eq!(cmd(&mut rt, "select title 0 4")["ok"], false);
        assert_eq!(cmd(&mut rt, "paste")["ok"], false);
        cmd(&mut rt, "key Backspace");
        assert_eq!(value(&mut rt, "title"), "Rust paints pixels");
        // No frame of a plain field draws a clip or a highlight.
        assert!(drawn_highlights(&mut rt).is_empty());
    }
}

/// A field as wide as its scroll area must show its whole focus ring: a ring drawn outside the field would have
/// its outer half clipped away at the area's left and right edges (a real device screenshot showed exactly that).
/// The ring goes inside the field then; a field with room around it keeps the ring outside.
#[test]
fn the_focus_ring_of_a_full_width_field_stays_inside_the_scroll_area_at_every_size() {
    for size in 0..3 {
        let mut rt = at::<Notes>(size);
        cmd(&mut rt, "focus deep");
        let d = ls(&mut rt);
        let a = d["scrolls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "area")
            .unwrap()["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect::<Vec<_>>();
        let f = d["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["id"] == "deep")
            .unwrap()["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect::<Vec<_>>();
        let (cmds, _) = rt.scene();
        let ring = cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::RoundRect {
                    x, y, w, h, radius, ..
                } if *x <= f[0] + 0.01
                    && *y <= f[1] + 0.01
                    && x + w >= f[0] + f[2] - 0.01
                    && y + h >= f[1] + f[3] - 0.01
                    && *radius >= 12.0
                    && *w < a[2] + 8.0
                    && *h < f[3] + 8.0 =>
                {
                    Some((*x, *w))
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("size {size}: no ring around the focused field"));
        assert!(
            ring.0 >= a[0] - 0.01 && ring.0 + ring.1 <= a[0] + a[2] + 0.01,
            "size {size}: ring {}..{} is cut by the area {}..{}",
            ring.0,
            ring.0 + ring.1,
            a[0],
            a[0] + a[2]
        );
    }
}
