//! Flow tests for long press and drag gesture regions (`Ui::hit_long`, `Ui::gesture`, `App::on_gesture`)
//! and the arena that decides them. Test-only app `Lab`: one scrolling page with a chip strip (a
//! sideways scroll area, long press on each chip), a note (long press region), a pad (drag region),
//! a knob (grab region) and rows (tap or long press). Everything goes through `describe` / pointer
//! events / the reflex commands, at a normal, a small and a landscape size, with the clock pinned.
use rustcanvas::plugin::Haptics;
use rustcanvas::{App, Cx, Env, GestureEvent, Haptic, Insets, Kinds, Phase, Rect, Runtime, Ui};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Chip(u32),
    ChipMenu(u32),
    Row(u32),
    RowMenu(u32),
}

pub struct Lab {
    /// Every action that ran, as its id.
    pub log: Vec<String>,
    /// Every gesture event, with its region.
    pub events: Vec<(String, GestureEvent)>,
}

const T0: u64 = 1000;

impl App for Lab {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Lab {
            log: vec![],
            events: vec![],
        }
    }

    fn view(&self, ui: &mut Ui<Act>) {
        let (fill, card) = (ui.theme.accent, ui.theme.card);
        ui.scroll_area("page", ui.safe.inset(16.0), 1300.0, |ui, c| {
            ui.hscroll_area("strip", Rect::new(c.x, c.y, c.w, 44.0), 960.0, |ui, s| {
                for k in 0..10 {
                    let r = Rect::new(s.x + k as f32 * 96.0, s.y, 88.0, 44.0);
                    ui.fill(r, 10.0, fill);
                    ui.label(&format!("Chip {k}"), r, 15.0, true);
                    ui.hit_long(r, Act::Chip(k), Act::ChipMenu(k));
                }
            });
            let note = Rect::new(c.x, c.y + 60.0, c.w, 80.0);
            ui.fill(note, 12.0, card);
            ui.label("Note", note, 16.0, false);
            ui.gesture("note", note, Kinds::LONG_PRESS);
            let pad = Rect::new(c.x, c.y + 150.0, c.w, 80.0);
            ui.fill(pad, 12.0, card);
            ui.label("Pad", pad, 16.0, false);
            ui.gesture("pad", pad, Kinds::DRAG);
            let knob = Rect::new(c.x, c.y + 240.0, 60.0, 44.0);
            ui.fill(knob, 22.0, fill);
            ui.gesture("knob", knob, Kinds::GRAB);
            for i in 0..16 {
                let r = Rect::new(c.x, c.y + 300.0 + i as f32 * 60.0, c.w, 56.0);
                ui.fill(r, 12.0, card);
                ui.label(&format!("Row {i}"), r, 16.0, false);
                ui.hit_long(r, Act::Row(i), Act::RowMenu(i));
            }
        });
    }

    fn update(&mut self, a: Act, _: &mut Cx) {
        self.log.push(Lab::action_id(&a));
    }

    fn on_gesture(&mut self, id: &str, ev: GestureEvent, _: &mut Cx) -> bool {
        self.events.push((id.to_string(), ev));
        true
    }

    fn action_id(a: &Act) -> String {
        match a {
            Act::Chip(k) => format!("Chip:{k}"),
            Act::ChipMenu(k) => format!("ChipMenu:{k}"),
            Act::Row(i) => format!("Row:{i}"),
            Act::RowMenu(i) => format!("RowMenu:{i}"),
        }
    }

    fn parse_action(id: &str) -> Option<Act> {
        let (head, n) = id.trim().split_once(':')?;
        let n = n.parse().ok()?;
        Some(match head.to_lowercase().as_str() {
            "chip" => Act::Chip(n),
            "chipmenu" => Act::ChipMenu(n),
            "row" => Act::Row(n),
            "rowmenu" => Act::RowMenu(n),
            _ => return None,
        })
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
        480.0,
        Insets {
            top: 20.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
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
];

fn at(w: f32, h: f32, i: Insets) -> Runtime<Lab> {
    let mut rt = Runtime::<Lab>::new("");
    rt.resize(w, h, i);
    rt.frame();
    rt.clock.set(T0);
    rt
}

fn ls(rt: &mut Runtime<Lab>) -> Value {
    let d = serde_json::from_str(&rt.describe()).unwrap();
    rt.clock.set(T0); // describe fast-forwards the clock; the tests pin it again
    d
}

fn rect(v: &Value) -> Rect {
    let r: Vec<f32> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap() as f32)
        .collect();
    Rect::new(r[0], r[1], r[2], r[3])
}

/// Middle of an action's (visible part of its) rect, from `describe`.
fn centre(rt: &mut Runtime<Lab>, id: &str) -> (f32, f32) {
    let d = ls(rt);
    let a = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("{id} is not on screen: {:?}", d["actions"]));
    rect(&a["rect"]).center()
}

fn region(rt: &mut Runtime<Lab>, id: &str) -> Rect {
    let d = ls(rt);
    rect(
        &d["gestures"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["id"] == id)
            .unwrap_or_else(|| panic!("no gesture region {id}"))["rect"],
    )
}

fn offset(rt: &mut Runtime<Lab>, id: &str) -> f32 {
    rt.scroll_offset(id)
}

fn medium_haptics(rt: &mut Runtime<Lab>) -> usize {
    rt.plugin::<Haptics>()
        .unwrap()
        .played
        .iter()
        .filter(|h| **h == Haptic::Medium)
        .count()
}

#[test]
fn longpress_fires_once_at_500_ms_of_rust_clock_and_cancels_the_tap() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 499);
        rt.pointer(Phase::Move, x + 1.0, y);
        rt.frame();
        assert!(
            rt.app.log.is_empty(),
            "not yet at 499 ms: {:?} on {w}x{h}",
            rt.app.log
        );
        rt.clock.set(T0 + 500);
        rt.frame(); // the host's next frame is what notices it is due
        assert_eq!(rt.app.log, ["RowMenu:0"], "fired at 500 ms on {w}x{h}");
        assert_eq!(medium_haptics(&mut rt), 1, "one medium haptic");
        rt.clock.set(T0 + 3000);
        rt.frame();
        rt.pointer(Phase::Up, x, y);
        rt.frame();
        assert_eq!(
            rt.app.log,
            ["RowMenu:0"],
            "once, and the tap is cancelled: {w}x{h}"
        );
        assert_eq!(medium_haptics(&mut rt), 1);
    }
}

#[test]
fn longpress_a_release_before_500_ms_is_still_a_tap() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 499);
        rt.pointer(Phase::Up, x, y);
        assert_eq!(rt.app.log, ["Row:0"], "{w}x{h}");
        assert_eq!(medium_haptics(&mut rt), 0);
    }
}

#[test]
fn longpress_up_polls_first_so_a_late_lift_still_gets_the_press() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 700); // no frame in between: the host was not ticking
        rt.pointer(Phase::Up, x, y);
        assert_eq!(rt.app.log, ["RowMenu:0"], "{w}x{h}");
    }
}

#[test]
fn longpress_12pt_move_first_scrolls_and_the_press_is_dead() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 100);
        rt.pointer(Phase::Move, x, y - 12.0); // past the 10 pt slop
        rt.pointer(Phase::Move, x, y - 40.0);
        rt.clock.set(T0 + 900); // long after the due time, finger still down
        rt.frame();
        rt.pointer(Phase::Move, x, y - 41.0);
        assert_eq!(
            offset(&mut rt, "page"),
            41.0,
            "the page followed the finger on {w}x{h}"
        );
        rt.pointer(Phase::Up, x, y - 41.0);
        assert!(
            rt.app.log.is_empty(),
            "neither a tap nor a long press: {:?}",
            rt.app.log
        );
        assert_eq!(medium_haptics(&mut rt), 0);
    }
}

#[test]
fn longpress_a_wobble_inside_the_slop_still_fires() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        for (t, dx) in [(100, 4.0), (200, -5.0), (300, 6.0), (400, 0.0)] {
            rt.clock.set(T0 + t);
            rt.pointer(Phase::Move, x + dx, y + dx / 2.0);
        }
        rt.clock.set(T0 + 500);
        rt.frame();
        assert_eq!(rt.app.log, ["RowMenu:0"], "{w}x{h}");
    }
}

#[test]
fn longpress_nested_chip_strip_the_innermost_region_wins_and_the_strip_cannot_steal() {
    for (w, h, i) in SIZES {
        // Held still: the chip (innermost long press region, inside the strip, inside the page) fires.
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Chip:1");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 500);
        rt.frame();
        assert_eq!(rt.app.log, ["ChipMenu:1"], "{w}x{h}");
        // After it fired, a long sideways move does not scroll the strip or the page.
        rt.pointer(Phase::Move, x - 60.0, y + 3.0);
        rt.pointer(Phase::Move, x - 120.0, y - 80.0);
        rt.pointer(Phase::Up, x - 120.0, y - 80.0);
        assert_eq!(
            (offset(&mut rt, "strip"), offset(&mut rt, "page")),
            (0.0, 0.0),
            "the hold keeps the touch"
        );
        assert_eq!(rt.app.log, ["ChipMenu:1"]);

        // Moving sideways first: the strip scrolls (innermost area on that axis), the page does not, no press.
        let mut rt = at(w, h, i);
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 100);
        rt.pointer(Phase::Move, x - 12.0, y);
        rt.pointer(Phase::Move, x - 52.0, y + 2.0);
        rt.clock.set(T0 + 900);
        rt.frame();
        rt.pointer(Phase::Up, x - 52.0, y + 2.0);
        assert_eq!(
            (offset(&mut rt, "strip"), offset(&mut rt, "page")),
            (52.0, 0.0),
            "{w}x{h}"
        );
        assert!(rt.app.log.is_empty(), "{:?}", rt.app.log);

        // Moving up first: the strip cannot scroll that way, so the page does.
        let mut rt = at(w, h, i);
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 100);
        rt.pointer(Phase::Move, x, y - 12.0);
        rt.pointer(Phase::Move, x, y - 52.0);
        rt.pointer(Phase::Up, x, y - 52.0);
        assert_eq!(
            (offset(&mut rt, "strip"), offset(&mut rt, "page")),
            (0.0, 52.0),
            "{w}x{h}"
        );
        assert!(rt.app.log.is_empty());
    }
}

#[test]
fn longpress_a_touch_that_catches_a_coasting_list_is_not_a_candidate() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = centre(&mut rt, "Row:0");
        // Fling the page: 4 pt/ms upward over 20 ms.
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 10);
        rt.pointer(Phase::Move, x, y - 40.0);
        rt.clock.set(T0 + 20);
        rt.pointer(Phase::Move, x, y - 80.0);
        rt.pointer(Phase::Up, x, y - 80.0);
        rt.clock.set(T0 + 120);
        rt.frame();
        assert!(rt.is_animating(), "still coasting");
        let caught_at = offset(&mut rt, "page");
        assert!(caught_at > 0.0);
        let (px, py) = (x, y.max(120.0));
        rt.pointer(Phase::Down, px, py); // the finger lands on the moving page: it stops, no press candidate
        rt.clock.set(T0 + 120 + 600);
        rt.frame();
        rt.pointer(Phase::Up, px, py);
        assert!(
            rt.app.log.is_empty(),
            "no tap, no long press: {:?} on {w}x{h}",
            rt.app.log
        );
        assert_eq!(medium_haptics(&mut rt), 0);
        assert_eq!(
            offset(&mut rt, "page"),
            caught_at,
            "it stayed where it was caught"
        );
        // Once it rests, the next touch is an ordinary candidate again.
        rt.clock.set(T0 + 10_000);
        rt.frame();
        rt.scroll_to("page", 0.0);
        let (x, y) = centre(&mut rt, "Row:0");
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 500);
        rt.frame();
        assert_eq!(rt.app.log, ["RowMenu:0"]);
    }
}

#[test]
fn longpress_hold_move_and_hold_end_continue_the_sequence() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let r = region(&mut rt, "note");
        let (x, y) = r.center();
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 500);
        rt.frame();
        assert_eq!(
            rt.app.events,
            [("note".to_string(), GestureEvent::LongPress { x, y })],
            "{w}x{h}"
        );
        assert_eq!(medium_haptics(&mut rt), 1);
        // The finger drags far past the slop, up the page: the page does not scroll, the app gets HoldMove.
        rt.clock.set(T0 + 600);
        rt.pointer(Phase::Move, x + 30.0, y - 5.0);
        rt.clock.set(T0 + 700);
        rt.pointer(Phase::Move, x + 90.0, y - 60.0);
        rt.clock.set(T0 + 800);
        rt.pointer(Phase::Up, x + 90.0, y - 60.0);
        let kinds: Vec<GestureEvent> = rt.app.events.iter().map(|(_, e)| *e).collect();
        assert_eq!(
            kinds,
            [
                GestureEvent::LongPress { x, y },
                GestureEvent::HoldMove {
                    x: x + 30.0,
                    y: y - 5.0
                },
                GestureEvent::HoldMove {
                    x: x + 90.0,
                    y: y - 60.0
                },
                GestureEvent::HoldEnd {
                    x: x + 90.0,
                    y: y - 60.0
                },
            ],
            "{w}x{h}"
        );
        assert_eq!(
            offset(&mut rt, "page"),
            0.0,
            "scroll could not steal the held touch"
        );
        assert!(rt.app.log.is_empty());
    }
}

#[test]
fn longpress_cancel_after_the_press_ends_the_hold() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = region(&mut rt, "note").center();
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 500);
        rt.frame();
        rt.pointer(Phase::Move, x + 20.0, y);
        rt.pointer(Phase::Cancel, 0.0, 0.0);
        let last = rt.app.events.last().unwrap().1;
        assert_eq!(last, GestureEvent::HoldEnd { x: x + 20.0, y }, "{w}x{h}");
        // A new touch starts clean.
        rt.pointer(Phase::Down, x, y);
        rt.pointer(Phase::Up, x, y);
        assert_eq!(rt.app.events.len(), 3);
    }
}

#[test]
fn longpress_the_innermost_region_wins_and_a_gesture_region_is_not_a_tap() {
    for (w, h, i) in SIZES {
        // The note has no tap at all: a quick touch does nothing, a hold gives LongPress for "note" only.
        let mut rt = at(w, h, i);
        let (x, y) = region(&mut rt, "note").center();
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 200);
        rt.pointer(Phase::Up, x, y);
        assert!(rt.app.events.is_empty() && rt.app.log.is_empty());
        // A region on a screen that scrolled keeps matching its pixels: scroll the page, press where the note is now.
        rt.scroll_to("page", 30.0);
        let (x, y) = region(&mut rt, "note").center();
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 500);
        rt.frame();
        assert!(
            matches!(rt.app.events.as_slice(), [(id, GestureEvent::LongPress { .. })] if id == "note"),
            "{w}x{h}"
        );
    }
}

#[test]
fn longpress_hosts_get_frames_until_the_press_is_due() {
    let (w, h, i) = SIZES[0];
    let mut rt = at(w, h, i);
    let (x, y) = centre(&mut rt, "Row:0");
    assert!(!rt.is_animating());
    rt.pointer(Phase::Down, x, y);
    assert!(rt.is_animating(), "busy_until covers the wait");
    rt.clock.set(T0 + 499);
    assert!(rt.is_animating());
    rt.clock.set(T0 + 500);
    assert!(
        rt.is_animating(),
        "a frame is still wanted at the due time, and it fires the press"
    );
    rt.frame();
    assert_eq!(rt.app.log, ["RowMenu:0"]);
    rt.clock.set(T0 + 502);
    assert!(!rt.is_animating());
}

#[test]
fn longpress_agent_commands_and_describe() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let d = ls(&mut rt);
        // The long action is listed next to the tap one, marked; the gestures are listed with their kinds.
        let long = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "RowMenu:0")
            .unwrap();
        assert_eq!(long["via"], "long_press", "{w}x{h}");
        assert!(d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "Row:0")
            .unwrap()
            .get("via")
            .is_none());
        let g: Vec<(&str, Vec<&str>)> = d["gestures"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| {
                (
                    g["id"].as_str().unwrap(),
                    g["kinds"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|k| k.as_str().unwrap())
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            g,
            [
                ("note", vec!["long_press"]),
                ("pad", vec!["drag"]),
                ("knob", vec!["drag", "grab"])
            ],
            "{w}x{h}"
        );
        // The accessibility node of the row carries it as `long_action`.
        let node = d["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["action"] == "Row:0")
            .unwrap();
        assert_eq!(node["long_action"], "RowMenu:0");
        // `do` runs it like any action; `longpress <id>` is a real touch.
        let ok: Value = serde_json::from_str(&rt.run_command("do RowMenu:0")).unwrap();
        assert_eq!(ok["ok"], true);
        let lp: Value = serde_json::from_str(&rt.run_command("longpress RowMenu:0")).unwrap();
        assert_eq!(
            (lp["ok"].clone(), lp["long_press"].clone()),
            (true.into(), true.into()),
            "{lp}"
        );
        let bad: Value = serde_json::from_str(&rt.run_command("longpress Row:0")).unwrap();
        assert_eq!(bad["ok"], false);
        assert!(bad["available"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a == "RowMenu:0"));
        assert_eq!(rt.app.log, ["RowMenu:0", "RowMenu:0"]);
        // `longpress x y` on a note, then `hold` with a move.
        let (x, y) = region(&mut rt, "note").center();
        let lp: Value =
            serde_json::from_str(&rt.run_command(&format!("longpress {x} {y}"))).unwrap();
        assert_eq!(lp["long_press"], true);
        let hold: Value =
            serde_json::from_str(&rt.run_command(&format!("hold {x} {y} 40 -30"))).unwrap();
        assert_eq!(hold["long_press"], true);
        let names: Vec<&str> = rt
            .app
            .events
            .iter()
            .map(|(_, e)| match e {
                GestureEvent::LongPress { .. } => "press",
                GestureEvent::HoldMove { .. } => "move",
                GestureEvent::HoldEnd { .. } => "end",
                _ => "other",
            })
            .collect();
        assert_eq!(
            names,
            ["press", "end", "press", "move", "move", "end"],
            "{w}x{h}"
        );
        let usage: Value = serde_json::from_str(&rt.run_command("longpress")).unwrap();
        assert_eq!(usage["ok"], false);
    }
}

// ---- drag regions ----------------------------------------------------------------------------------

#[test]
fn drag_a_region_inside_a_scroll_area_claims_the_move_and_reports_start_move_end() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = region(&mut rt, "pad").center();
        rt.pointer(Phase::Down, x, y);
        assert!(
            rt.app.events.is_empty(),
            "a plain DRAG region waits for the slop"
        );
        rt.clock.set(T0 + 10);
        rt.pointer(Phase::Move, x + 6.0, y + 6.0); // 8.5 pt: inside the slop
        assert!(rt.app.events.is_empty());
        rt.clock.set(T0 + 20);
        rt.pointer(Phase::Move, x, y - 30.0);
        rt.clock.set(T0 + 30);
        rt.pointer(Phase::Move, x + 10.0, y - 70.0);
        rt.clock.set(T0 + 40);
        rt.pointer(Phase::Up, x + 10.0, y - 70.0);
        let ev: Vec<GestureEvent> = rt.app.events.iter().map(|(_, e)| *e).collect();
        assert_eq!(ev[0], GestureEvent::DragStart { x, y }, "{w}x{h}");
        assert_eq!(
            ev[1],
            GestureEvent::DragMove {
                x,
                y: y - 30.0,
                dx: 0.0,
                dy: -30.0
            }
        );
        assert_eq!(
            ev[2],
            GestureEvent::DragMove {
                x: x + 10.0,
                y: y - 70.0,
                dx: 10.0,
                dy: -70.0
            }
        );
        match ev[3] {
            GestureEvent::DragEnd {
                x: ex,
                y: ey,
                vx,
                vy,
            } => {
                assert_eq!((ex, ey), (x + 10.0, y - 70.0));
                assert!(
                    vy < -1.0 && vx > 0.0,
                    "release speed points the way the finger went: {vx} {vy}"
                );
            }
            e => panic!("{e:?}"),
        }
        assert_eq!(ev.len(), 4);
        assert_eq!(
            offset(&mut rt, "page"),
            0.0,
            "the page did not scroll: the region is innermost"
        );
    }
}

#[test]
fn drag_a_grab_region_claims_at_touch_down_before_any_scroll_area() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = region(&mut rt, "knob").center();
        rt.pointer(Phase::Down, x, y);
        assert_eq!(
            rt.app.events,
            [("knob".to_string(), GestureEvent::DragStart { x, y })],
            "{w}x{h}"
        );
        rt.pointer(Phase::Move, x, y - 3.0); // even a tiny move is a drag move
        rt.pointer(Phase::Move, x + 2.0, y - 90.0);
        rt.pointer(Phase::Up, x + 2.0, y - 90.0);
        assert_eq!(rt.app.events.len(), 4);
        assert_eq!(offset(&mut rt, "page"), 0.0);
        // Cancel ends it too.
        rt.pointer(Phase::Down, x, y);
        rt.pointer(Phase::Cancel, 0.0, 0.0);
        assert!(matches!(
            rt.app.events.last().unwrap().1,
            GestureEvent::DragEnd {
                vx: 0.0,
                vy: 0.0,
                ..
            }
        ));
    }
}

#[test]
fn drag_a_hold_beats_nothing_a_drag_region_has_no_long_press_and_sideways_is_a_drag_too() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let (x, y) = region(&mut rt, "pad").center();
        rt.pointer(Phase::Down, x, y);
        rt.clock.set(T0 + 800); // a DRAG-only region is not a long press candidate
        rt.frame();
        assert!(rt.app.events.is_empty() && medium_haptics(&mut rt) == 0);
        rt.pointer(Phase::Move, x - 40.0, y + 2.0);
        rt.pointer(Phase::Up, x - 40.0, y + 2.0);
        assert!(
            matches!(rt.app.events[0].1, GestureEvent::DragStart { .. }),
            "{w}x{h}"
        );
        assert_eq!(offset(&mut rt, "page"), 0.0);
    }
}
