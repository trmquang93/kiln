//! The edge recognizer of the swipe back (`App::back_drag`) against the rest of the arena: a touch that
//! starts at the left screen edge is a back drag only when it moves right first, and scroll, tap, pinch and
//! long press keep working from there. Test-only app `Edge`: a root screen and a screen pushed over it with
//! a full-width scroll page, a button at the edge, a pinch region and a long press region. Three sizes,
//! the clock pinned, everything through pointer / touch events.
use rustcanvas::{
    App, BackDrag, ButtonKind, Cx, Env, GestureEvent, Insets, Kinds, Nav, Phase, PinchPhase, Rect,
    Runtime, Ui,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Open,
    Back,
    Edge,
}

pub struct Edge {
    nav: Nav<u8>,
    /// Every back-drag event the app received.
    drags: Vec<BackDrag>,
    taps: u32,
    gestures: Vec<(String, GestureEvent)>,
}

impl App for Edge {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Edge {
            nav: Nav::new(0),
            drags: vec![],
            taps: 0,
            gestures: vec![],
        }
    }

    fn view(&self, ui: &mut Ui<Act>) {
        let v = ui.viewport;
        self.nav.show(ui, |ui, s| {
            if *s == 0 {
                ui.button(
                    Rect::new(80.0, 100.0, 120.0, 50.0),
                    "Open",
                    ButtonKind::Primary,
                    Act::Open,
                );
                return;
            }
            ui.scroll_area("page", v, 2000.0, |ui, c| {
                ui.button(
                    Rect::new(0.0, c.y + 60.0, 48.0, 48.0),
                    "E",
                    ButtonKind::Secondary,
                    Act::Edge,
                );
                let zoom = Rect::new(0.0, c.y + 130.0, v.w, 100.0);
                ui.gesture("zoom", zoom, Kinds::PINCH);
                let note = Rect::new(0.0, c.y + 250.0, v.w, 80.0);
                ui.gesture("note", note, Kinds::LONG_PRESS);
            });
        });
    }

    fn update(&mut self, a: Act, cx: &mut Cx) {
        match a {
            Act::Open => self.nav.push(1, cx),
            Act::Back => {
                self.nav.pop(cx);
            }
            Act::Edge => self.taps += 1,
        }
    }

    fn back(&self) -> Option<Act> {
        self.nav.can_pop().then_some(Act::Back)
    }

    fn back_drag(&mut self, e: BackDrag, cx: &mut Cx) -> bool {
        self.drags.push(e);
        self.nav.back_drag(e, cx)
    }

    fn on_gesture(&mut self, id: &str, ev: GestureEvent, _: &mut Cx) -> bool {
        self.gestures.push((id.to_string(), ev));
        true
    }

    fn action_id(a: &Act) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Act> {
        [Act::Open, Act::Back, Act::Edge]
            .into_iter()
            .find(|a| format!("{a:?}").eq_ignore_ascii_case(id.trim()))
    }
}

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
        480.0,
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

/// The pushed screen at rest, clock pinned.
fn at(w: f32, h: f32, i: Insets) -> Runtime<Edge> {
    let mut rt = Runtime::<Edge>::new("");
    rt.resize(w, h, i);
    rt.perform("Open");
    rt.clock.skip(1000);
    rt.frame();
    rt
}

fn updates(rt: &Runtime<Edge>) -> usize {
    rt.app
        .drags
        .iter()
        .filter(|e| matches!(e, BackDrag::Update(_)))
        .count()
}

#[test]
fn a_rightward_edge_touch_is_a_back_drag_and_neither_scrolls_nor_taps() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        // Down on the edge button, then right.
        r.pointer(Phase::Down, 10.0, 84.0);
        r.pointer(Phase::Move, 10.0 + 0.3 * w, 130.0);
        assert_eq!(r.app.drags.len(), 1, "{name}: {:?}", r.app.drags);
        match r.app.drags[0] {
            BackDrag::Update(p) => assert!((p - 0.3).abs() < 1e-4, "{name}: {p}"),
            e => panic!("{name}: {e:?}"),
        }
        assert!(r.app.nav.is_dragging(), "{name}");
        r.pointer(Phase::Move, 10.0 + 0.7 * w, 140.0);
        r.pointer(Phase::Up, 10.0 + 0.7 * w, 140.0);
        assert!(
            matches!(r.app.drags.last(), Some(BackDrag::Commit { .. })),
            "{name}: {:?}",
            r.app.drags.last()
        );
        assert_eq!((r.app.taps, r.scroll_offset("page")), (0, 0.0), "{name}");
        assert_eq!(r.app.nav.depth(), 1, "{name}: went back");
    }
}

#[test]
fn a_vertical_edge_touch_scrolls_and_a_tap_at_the_edge_taps() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        r.pointer(Phase::Down, 10.0, 200.0);
        r.pointer(Phase::Move, 12.0, 150.0);
        r.pointer(Phase::Move, 12.0 + 0.5 * w, 120.0); // turns right later: still the scroll's
        r.pointer(Phase::Up, 12.0 + 0.5 * w, 120.0);
        assert_eq!(r.app.drags.len(), 0, "{name}");
        assert!(r.scroll_offset("page") > 40.0, "{name}: the page scrolled");
        assert_eq!(r.app.nav.depth(), 2, "{name}");
        let mut r = at(w, h, i);
        r.pointer(Phase::Down, 10.0, 84.0);
        r.pointer(Phase::Up, 10.0, 84.0);
        assert_eq!((r.app.taps, r.app.drags.len()), (1, 0), "{name}");
    }
}

#[test]
fn a_rightward_touch_that_starts_inside_the_screen_is_not_a_back_drag() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        r.pointer(Phase::Down, 40.0, 200.0);
        r.pointer(Phase::Move, 40.0 + 0.5 * w, 205.0);
        r.pointer(Phase::Up, 40.0 + 0.5 * w, 205.0);
        assert!(r.app.drags.is_empty(), "{name}");
        assert_eq!(r.app.nav.depth(), 2, "{name}");
        // At the root there is no back: the same swipe from the edge does nothing either.
        r.perform("Back");
        r.clock.skip(1000);
        r.pointer(Phase::Down, 10.0, 200.0);
        r.pointer(Phase::Move, 10.0 + 0.5 * w, 205.0);
        r.pointer(Phase::Up, 10.0 + 0.5 * w, 205.0);
        assert!(r.app.drags.is_empty(), "{name}: nothing to go back to");
    }
}

#[test]
fn a_second_finger_pinches_from_an_edge_touch_that_nothing_has_claimed() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        let y = 180.0; // inside the zoom region
        r.pointer(Phase::Down, 10.0, y);
        r.touch(1, Phase::Down, 150.0, y);
        r.touch(0, Phase::Move, 60.0, y);
        r.touch(1, Phase::Move, 250.0, y);
        r.touch(1, Phase::Up, 250.0, y);
        r.touch(0, Phase::Up, 60.0, y);
        let phases: Vec<PinchPhase> = r
            .app
            .gestures
            .iter()
            .filter_map(|(id, e)| match e {
                GestureEvent::Pinch { phase, .. } if id == "zoom" => Some(*phase),
                _ => None,
            })
            .collect();
        assert_eq!(
            phases.first(),
            Some(&PinchPhase::Begin),
            "{name}: {:?}",
            r.app.gestures
        );
        assert_eq!(phases.last(), Some(&PinchPhase::End), "{name}");
        assert!(
            r.app.drags.is_empty(),
            "{name}: the pinch owns the touch, no back drag: {:?}",
            r.app.drags
        );
    }
}

#[test]
fn a_second_finger_during_a_back_drag_is_ignored() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        let y = 180.0; // inside the zoom region (the page is at rest)
        r.pointer(Phase::Down, 10.0, y);
        r.pointer(Phase::Move, 10.0 + 0.2 * w, y);
        assert_eq!(updates(&r), 1, "{name}");
        r.touch(1, Phase::Down, 150.0 + 0.2 * w, y);
        r.touch(1, Phase::Move, 250.0, y);
        r.touch(1, Phase::Up, 250.0, y);
        r.pointer(Phase::Move, 10.0 + 0.4 * w, y);
        assert!(
            r.app
                .gestures
                .iter()
                .all(|(_, e)| !matches!(e, GestureEvent::Pinch { .. })),
            "{name}: {:?}",
            r.app.gestures
        );
        assert_eq!(updates(&r), 2, "{name}: the first finger still drags");
        r.pointer(Phase::Cancel, 0.0, 0.0);
        assert!(
            matches!(r.app.drags.last(), Some(BackDrag::Cancel { v }) if *v == 0.0),
            "{name}"
        );
    }
}

#[test]
fn a_long_press_at_the_edge_keeps_the_touch() {
    for (name, w, h, i) in SIZES {
        let mut r = at(w, h, i);
        let y = 290.0; // inside the note
        r.pointer(Phase::Down, 10.0, y);
        r.clock.skip(600);
        r.frame(); // the press is due
        r.pointer(Phase::Move, 10.0 + 0.5 * w, y);
        r.pointer(Phase::Up, 10.0 + 0.5 * w, y);
        let kinds: Vec<&str> = r
            .app
            .gestures
            .iter()
            .map(|(_, e)| match e {
                GestureEvent::LongPress { .. } => "press",
                GestureEvent::HoldMove { .. } => "move",
                GestureEvent::HoldEnd { .. } => "end",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["press", "move", "end"], "{name}");
        assert!(r.app.drags.is_empty(), "{name}");
    }
}

#[test]
fn an_app_that_ignores_back_drag_still_goes_back_after_60_points() {
    // The default `back_drag`: nothing follows the finger, a release past 60 pt runs `back()`.
    struct Plain(u32);
    impl App for Plain {
        type Action = u8;
        fn new(_: &Env) -> Self {
            Plain(0)
        }
        fn view(&self, _: &mut Ui<u8>) {}
        fn update(&mut self, _: u8, _: &mut Cx) {
            self.0 += 1;
        }
        fn back(&self) -> Option<u8> {
            Some(0)
        }
        fn action_id(a: &u8) -> String {
            a.to_string()
        }
        fn parse_action(id: &str) -> Option<u8> {
            id.parse().ok()
        }
    }
    for (dx, expect) in [(59.0, 0), (61.0, 1)] {
        let mut r = Runtime::<Plain>::new("");
        r.resize(393.0, 852.0, Insets::default());
        r.pointer(Phase::Down, 10.0, 300.0);
        r.pointer(Phase::Move, 10.0 + dx, 305.0);
        r.pointer(Phase::Up, 10.0 + dx, 305.0);
        assert_eq!(r.app.0, expect, "dx {dx}");
    }
}
