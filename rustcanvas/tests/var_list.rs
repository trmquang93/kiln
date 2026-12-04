//! Flow tests for variable-height lists (`Ui::list_var`): a chat-like list of messages whose rows
//! are as tall as their wrapped text. Everything goes through `describe` / `perform` / pointer
//! events, at a normal, a small and a landscape size.
use rustcanvas::ui::paragraph_height;
use rustcanvas::{App, ButtonKind, Cx, Env, Insets, Phase, Rect, Runtime, Ui};
use serde_json::Value;
use std::cell::Cell;

const COUNT: usize = 300;
const PIN_H: f32 = 28.0;

struct Chat {
    msgs: Vec<String>,
    pinned: Vec<usize>,
    asked: Cell<usize>,
    built: Cell<usize>,
}

fn message(i: usize) -> String {
    format!("Message {i}: {}", "word ".repeat(i * 7 % 40 + 1).trim_end())
}

/// Text width inside a row: the row minus its outer margin (12 + 12), padding (12 + 12) and the Pin column (56).
fn text_w(w: f32) -> f32 {
    w - 24.0 - 24.0 - 56.0
}

fn row_h(text: &str, w: f32) -> f32 {
    (paragraph_height(text, text_w(w), 16.0) + 24.0).max(44.0) + 8.0
}

impl App for Chat {
    type Action = usize;

    fn new(_: &Env) -> Self {
        Chat {
            msgs: (0..COUNT).map(message).collect(),
            pinned: vec![],
            asked: Cell::new(0),
            built: Cell::new(0),
        }
    }

    fn view(&self, ui: &mut Ui<usize>) {
        self.asked.set(0);
        self.built.set(0);
        let area = ui.safe;
        ui.label(
            "Chat",
            Rect::new(area.x + 16.0, area.y + 8.0, area.w - 32.0, 30.0),
            24.0,
            true,
        );
        let list = Rect::new(area.x, area.y + 48.0, area.w, (area.h - 48.0).max(0.0));
        let text = ui.theme.text;
        ui.list_var(
            "msgs",
            list,
            self.msgs.len(),
            90.0,
            |i, w| {
                self.asked.set(self.asked.get() + 1);
                row_h(&self.msgs[i], w)
            },
            |ui, i, r| {
                self.built.set(self.built.get() + 1);
                let card = Rect::new(r.x + 12.0, r.y + 4.0, r.w - 24.0, r.h - 8.0);
                ui.card(card);
                ui.paragraph(
                    &self.msgs[i],
                    Rect::new(card.x + 12.0, card.y + 12.0, text_w(r.w), card.h - 24.0),
                    16.0,
                    text,
                );
                ui.button(
                    Rect::new(card.right() - 52.0, card.y + 8.0, 44.0, PIN_H),
                    "Pin",
                    ButtonKind::Secondary,
                    i,
                );
            },
        );
    }

    fn update(&mut self, a: usize, _: &mut Cx) {
        self.pinned.push(a);
    }

    fn action_id(a: &usize) -> String {
        format!("Pin:{a}")
    }

    fn parse_action(id: &str) -> Option<usize> {
        id.strip_prefix("Pin:")?.parse().ok()
    }

    fn screen(&self) -> String {
        "Chat".into()
    }
}

type Size = (&'static str, f32, f32, Insets);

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

fn sized(size: &Size) -> Runtime<Chat> {
    let mut rt = Runtime::<Chat>::new("");
    rt.resize(size.1, size.2, size.3);
    rt.clock.set(10_000);
    rt
}

fn ls(rt: &mut Runtime<Chat>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn rect(v: &Value) -> Rect {
    let a = v.as_array().unwrap();
    Rect::new(
        a[0].as_f64().unwrap() as f32,
        a[1].as_f64().unwrap() as f32,
        a[2].as_f64().unwrap() as f32,
        a[3].as_f64().unwrap() as f32,
    )
}

/// The list's rect and its offset / range from `describe`.
fn list_of(d: &Value) -> (Rect, f32, f32) {
    let s = d["scrolls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "msgs")
        .expect("the list is described");
    (
        rect(&s["rect"]),
        s["offset"].as_f64().unwrap() as f32,
        s["max_offset"].as_f64().unwrap() as f32,
    )
}

/// Pin buttons that are fully visible (not cut by the list's edge): (row, rect). Cut ones are
/// shorter than a whole button.
fn pins(rt: &mut Runtime<Chat>) -> Vec<(usize, Rect)> {
    let d = ls(rt);
    d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| {
            Some((
                a["id"]
                    .as_str()?
                    .strip_prefix("Pin:")?
                    .parse::<usize>()
                    .ok()?,
                rect(&a["rect"]),
            ))
        })
        .filter(|(_, r)| (r.h - PIN_H).abs() < 0.01)
        .collect()
}

/// Rows (cards) are drawn all the way across the list: no hole at the top edge, none at the bottom
/// unless the list ends there.
fn assert_covered(rt: &mut Runtime<Chat>, what: &str) {
    let d = ls(rt);
    let (list, offset, max) = list_of(&d);
    let cards: Vec<Rect> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            rustcanvas::DrawCmd::RoundRect {
                x, y, w, h, radius, ..
            } if *radius == 14.0 && *h > 30.0 => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        })
        .collect();
    let top = cards.iter().map(|c| c.y - 4.0).fold(f32::MAX, f32::min);
    let bottom = cards
        .iter()
        .map(|c| c.bottom() + 4.0)
        .fold(f32::MIN, f32::max);
    assert!(
        top <= list.y + 0.01,
        "{what}: a hole at the top, the first row starts at {top} but the list at {}",
        list.y
    );
    if offset < max - 1.0 {
        assert!(
            bottom >= list.bottom() - 0.01,
            "{what}: a hole at the bottom ({bottom} < {})",
            list.bottom()
        );
    }
}

#[test]
fn only_the_rows_in_view_are_measured_and_built() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        let (asked, built) = (rt.app.asked.get(), rt.app.built.get());
        assert!(
            built > 0 && built <= 20,
            "{}: built {built} of {COUNT}",
            size.0
        );
        assert_eq!(
            asked, built,
            "{}: it measures exactly the rows it builds",
            size.0
        );
        rt.scroll_to("msgs", 4000.0);
        rt.frame();
        assert!(
            rt.app.built.get() <= 20,
            "{}: still only the visible rows after a jump",
            size.0
        );
        let d = ls(&mut rt);
        assert_eq!(
            d["scrolls"][0]["estimated"], true,
            "{}: most rows were never measured",
            size.0
        );
    }
}

#[test]
fn what_is_on_screen_stays_put_while_rows_above_are_measured() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        rt.scroll_to("msgs", 4000.0);
        rt.frame();
        let (list, ..) = list_of(&ls(&mut rt));
        let (x, y) = (list.x + 20.0, list.y + list.h / 2.0);
        let mut corrected = 0;
        for step in 0..120 {
            let (_, before_offset, _) = list_of(&ls(&mut rt));
            if before_offset < 300.0 {
                break;
            }
            let before = pins(&mut rt);
            assert!(rt.wheel(x, y, 0.0, -23.0));
            assert_covered(&mut rt, &format!("{} step {step}", size.0));
            let after = pins(&mut rt);
            let (_, after_offset, _) = list_of(&ls(&mut rt));
            if (before_offset - after_offset - 23.0).abs() > 0.01 {
                corrected += 1;
            }
            let mut common = 0;
            for (i, r0) in &before {
                if let Some((_, r1)) = after.iter().find(|(j, _)| j == i) {
                    common += 1;
                    assert!(
                        (r1.y - r0.y - 23.0).abs() < 0.01,
                        "{} step {step}: row {i} moved {} instead of 23",
                        size.0,
                        r1.y - r0.y
                    );
                }
            }
            assert!(common > 0, "{} step {step}: no row stayed in view", size.0);
        }
        assert!(
            corrected > 0,
            "{}: rows above were measured, so the offset had to be corrected at least once",
            size.0
        );
    }
}

#[test]
fn scrolling_down_through_new_rows_does_not_jump_either() {
    for size in sizes() {
        let mut rt = sized(&size);
        let (list, ..) = list_of(&ls(&mut rt));
        let (x, y) = (list.x + 20.0, list.y + list.h / 2.0);
        for step in 0..150 {
            let before = pins(&mut rt);
            rt.wheel(x, y, 0.0, 31.0);
            assert_covered(&mut rt, &format!("{} down step {step}", size.0));
            let after = pins(&mut rt);
            for (i, r0) in &before {
                if let Some((_, r1)) = after.iter().find(|(j, _)| j == i) {
                    assert!(
                        (r0.y - r1.y - 31.0).abs() < 0.01,
                        "{} step {step}: row {i} moved {}",
                        size.0,
                        r0.y - r1.y
                    );
                }
            }
        }
    }
}

#[test]
fn a_row_that_changes_height_at_the_top_edge_keeps_the_rows_below_in_place() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        let (list, ..) = list_of(&ls(&mut rt));
        // Scroll until a row is cut by the top edge, then grow that row.
        let mut at = 0.0;
        let cut = loop {
            at += 7.0;
            rt.scroll_to("msgs", at);
            let d = ls(&mut rt);
            let all: Vec<(usize, Rect)> = d["actions"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|a| {
                    Some((
                        a["id"].as_str()?.strip_prefix("Pin:")?.parse().ok()?,
                        rect(&a["rect"]),
                    ))
                })
                .collect();
            if let Some((i, r)) = all
                .iter()
                .find(|(_, r)| r.h < PIN_H && (r.y - list.y).abs() < 0.01)
            {
                let _ = r;
                break *i;
            }
            assert!(at < 400.0, "{}: no row was ever cut at the top", size.0);
        };
        let before = pins(&mut rt);
        rt.app.msgs[cut].push_str(&" longer".repeat(30));
        assert_covered(&mut rt, size.0);
        let after = pins(&mut rt);
        let mut common = 0;
        for (i, r0) in before.iter().filter(|(i, _)| *i > cut) {
            if let Some((_, r1)) = after.iter().find(|(j, _)| j == i) {
                common += 1;
                assert!(
                    (r1.y - r0.y).abs() < 0.01,
                    "{}: row {i} jumped by {}",
                    size.0,
                    r1.y - r0.y
                );
            }
        }
        assert!(common > 0, "{}", size.0);
    }
}

#[test]
fn a_row_changed_far_above_is_picked_up_when_it_comes_back_into_view() {
    let size = sizes()[0];
    let mut rt = sized(&size);
    rt.frame();
    // Walk down past row 3 so it is measured, then change it while it is out of view.
    rt.scroll_to("msgs", 600.0);
    rt.frame();
    rt.scroll_to("msgs", 3000.0);
    rt.frame();
    rt.app.msgs[3].push_str(&" extra".repeat(40));
    let (list, ..) = list_of(&ls(&mut rt));
    let (x, y) = (list.x + 20.0, list.y + list.h / 2.0);
    for _ in 0..400 {
        let before = pins(&mut rt);
        if !rt.wheel(x, y, 0.0, -17.0) {
            break;
        }
        let after = pins(&mut rt);
        for (i, r0) in &before {
            if let Some((_, r1)) = after.iter().find(|(j, _)| j == i) {
                if list_of(&ls(&mut rt)).1 > 100.0 {
                    assert!(
                        (r1.y - r0.y - 17.0).abs() < 0.01,
                        "row {i} jumped to {} from {}",
                        r1.y,
                        r0.y
                    );
                }
            }
        }
    }
    let d = ls(&mut rt);
    assert_eq!(list_of(&d).1, 0.0, "back at the top");
    assert!(d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|a| a["id"] == "Pin:0"));
}

#[test]
fn rotating_keeps_the_row_at_the_top_and_measures_again() {
    let mut rt = sized(&sizes()[0]);
    rt.frame();
    rt.scroll_to("msgs", 3000.0);
    rt.frame();
    let first = |rt: &mut Runtime<Chat>| pins(rt).into_iter().map(|(i, _)| i).min().unwrap();
    let before = first(&mut rt);
    let l = sizes()[2];
    rt.resize(l.1, l.2, l.3);
    rt.frame();
    let after = first(&mut rt);
    assert!(
        (after as i64 - before as i64).abs() <= 1,
        "the same part of the list is on screen: row {before} -> {after}"
    );
    let (list, offset, max) = list_of(&ls(&mut rt));
    assert!(offset > 0.0 && offset <= max, "offset {offset} of {max}");
    assert!(pins(&mut rt)
        .iter()
        .all(|(_, r)| r.y >= list.y && r.bottom() <= list.bottom() + 0.01));
}

#[test]
fn described_rects_are_clipped_and_every_listed_action_is_tappable_where_it_says() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        rt.scroll_to("msgs", 1234.0);
        let d = ls(&mut rt);
        let (list, offset, max) = list_of(&d);
        assert!(offset <= max);
        let actions: Vec<(String, Rect)> = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["rect"].is_array())
            .map(|a| (a["id"].as_str().unwrap().to_string(), rect(&a["rect"])))
            .collect();
        assert!(actions.len() >= 2, "{}: {actions:?}", size.0);
        for (id, r) in &actions {
            assert!(
                r.y >= list.y - 0.01 && r.bottom() <= list.bottom() + 0.01,
                "{}: {id} {r:?} sticks out of the list {list:?}",
                size.0
            );
        }
        // Texts: a row's text is listed only while its card is visible.
        let texts: Vec<&str> = d["texts"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|t| t.as_str())
            .collect();
        assert!(
            texts.iter().any(|t| t.starts_with("Message ")),
            "{}: {texts:?}",
            size.0
        );
        // The accessibility tree agrees: the scroll area node and a button per visible Pin.
        let nodes = d["nodes"].as_array().unwrap();
        let area = nodes
            .iter()
            .find(|n| n["role"] == "scrollarea")
            .expect("a scrollarea node");
        assert_eq!(area["offset"].as_f64().unwrap() as f32, offset);
        assert_eq!(area["max_offset"].as_f64().unwrap() as f32, max);
        for n in nodes.iter().filter(|n| n["role"] == "button") {
            let r = rect(&n["rect"]);
            assert!(
                r.y >= list.y - 0.01 && r.bottom() <= list.bottom() + 0.01,
                "{}: node {n}",
                size.0
            );
        }
        // A real tap at the centre of each listed rect performs that very action.
        for (id, r) in actions {
            let mut rt2 = sized(&size);
            rt2.frame();
            rt2.scroll_to("msgs", 1234.0);
            ls(&mut rt2);
            rt2.pointer(Phase::Down, r.x + r.w / 2.0, r.y + r.h / 2.0);
            rt2.pointer(Phase::Up, r.x + r.w / 2.0, r.y + r.h / 2.0);
            assert_eq!(
                rt2.app
                    .pinned
                    .iter()
                    .map(Chat::action_id)
                    .collect::<Vec<_>>(),
                vec![id.clone()],
                "{}: tapping {id}",
                size.0
            );
        }
        // And `perform` refuses a row that is scrolled out of view.
        let r: Value = serde_json::from_str(&rt.perform("Pin:0")).unwrap();
        assert_eq!(r["ok"], false, "{}", size.0);
    }
}

#[test]
fn scroll_bottom_ends_on_the_last_row_at_every_size() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        let r: Value = serde_json::from_str(&rt.run_command("scroll msgs bottom")).unwrap();
        assert_eq!(r["ok"], true);
        let d = ls(&mut rt);
        let (list, offset, max) = list_of(&d);
        assert!(
            (offset - max).abs() < 0.01,
            "{}: offset {offset} is the end {max}",
            size.0
        );
        let last = pins(&mut rt).into_iter().max_by_key(|(i, _)| *i).unwrap();
        assert_eq!(last.0, COUNT - 1, "{}", size.0);
        let card_bottom = last.1.y - 8.0
            + (row_h(&message(COUNT - 1), size.1 - size.3.left - size.3.right) - 8.0);
        assert!(
            (card_bottom + 4.0 - list.bottom()).abs() < 1.0,
            "{}: the last row rests on the list's bottom edge ({card_bottom} vs {})",
            size.0,
            list.bottom()
        );
        // Nothing can scroll further, and back to the top is exact too.
        assert!(!rt.wheel(list.x + 20.0, list.y + 20.0, 0.0, 50.0));
        rt.run_command("scroll msgs top");
        let d = ls(&mut rt);
        assert_eq!(list_of(&d).1, 0.0);
        assert!(d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a["id"] == "Pin:0"));
    }
}

#[test]
fn a_fling_through_unmeasured_rows_comes_to_rest_inside_the_list() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.frame();
        let (list, ..) = list_of(&ls(&mut rt));
        let (x, y0) = (list.x + 20.0, list.bottom() - 30.0);
        for round in 0..6 {
            let t = rt.now();
            rt.pointer(Phase::Down, x, y0);
            rt.clock.set(t + 10);
            rt.pointer(Phase::Move, x, y0 - 40.0);
            rt.clock.set(t + 20);
            rt.pointer(Phase::Move, x, y0 - 80.0);
            rt.pointer(Phase::Up, x, y0 - 80.0);
            for _ in 0..400 {
                rt.clock.skip(16);
                let f = rt.frame();
                let s = f.scrolls.iter().find(|s| s.id == "msgs").unwrap();
                assert!(s.offset.is_finite(), "{} round {round}", size.0);
                if !rt.is_animating() {
                    break;
                }
            }
            assert!(
                !rt.is_animating(),
                "{} round {round}: it came to rest",
                size.0
            );
            let (_, offset, max) = list_of(&ls(&mut rt));
            assert!(
                offset >= 0.0 && offset <= max + 0.01,
                "{} round {round}: rests inside 0..={max}: {offset}",
                size.0
            );
        }
        let (_, offset, _) = list_of(&ls(&mut rt));
        assert!(offset > 1000.0, "{}: it travelled far ({offset})", size.0);
    }
}

#[test]
fn a_drag_keeps_following_the_finger_while_rows_are_measured_under_it() {
    for size in sizes() {
        let mut rt = sized(&size);
        rt.scroll_to("msgs", 4000.0);
        rt.frame();
        let (list, ..) = list_of(&ls(&mut rt));
        let x = list.x + 20.0;
        let mut y = list.y + 100.0;
        rt.pointer(Phase::Down, x, y);
        // Pull the finger down in small steps: rows above are measured one after another, and the
        // row under the finger moves with the finger, 1:1 (the content follows it, no jumps).
        rt.pointer(Phase::Move, x, y + 12.0);
        y += 12.0;
        let probe = pins(&mut rt).first().cloned().expect("a row in view");
        let mut expect_y = probe.1.y;
        for _ in 0..40 {
            y += 9.0;
            expect_y += 9.0;
            rt.pointer(Phase::Move, x, y);
            let now = pins(&mut rt);
            if let Some((_, r)) = now.iter().find(|(i, _)| *i == probe.0) {
                assert!(
                    (r.y - expect_y).abs() < 0.01,
                    "{}: the row under the finger drifted by {}",
                    size.0,
                    r.y - expect_y
                );
            } else {
                break; // moved out of view: fine
            }
        }
        rt.pointer(Phase::Up, x, y);
        assert!(rt.app.pinned.is_empty(), "{}: a drag is not a tap", size.0);
    }
}
