//! Navigation stack with slide transitions. `Nav<S>` is plain app state (`S` is the app's screen
//! type): push / pop / replace screens in `App::update`, draw them with `Nav::show` in `App::view`.
//! A transition is a pure function of the Rust clock (`Ui::now - start`), so tests and agents
//! fast-forward it like any animation, and what is tappable always matches what is drawn.
use crate::anim::{ease_out, lerp, progress};
use crate::app::Cx;
use crate::theme::with_alpha;
use crate::ui::Ui;

/// Length of a push, pop or replace transition.
pub const NAV_MS: f32 = 280.0;
/// How far the screen underneath slides while the top one covers or uncovers it (fraction of the width).
const PARALLAX: f32 = 0.3;
/// Opacity of the dimming veil over the lower screen at its darkest.
const VEIL: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Push,
    Pop,
    Replace,
}

#[derive(Clone, Debug)]
struct Transition<S> {
    kind: Kind,
    /// The screen that is on its way out (for a pop: the one that was popped).
    leaving: S,
    start: u64,
}

/// A stack of screens, never empty. The last one is on top.
#[derive(Clone, Debug)]
pub struct Nav<S> {
    stack: Vec<S>,
    last: Option<Transition<S>>,
}

impl<S: Clone> Nav<S> {
    pub fn new(root: S) -> Self {
        Nav { stack: vec![root], last: None }
    }

    /// The screen the user is on (or heading to, mid-transition).
    pub fn top(&self) -> &S {
        self.stack.last().expect("a Nav is never empty")
    }

    /// All screens, root first.
    pub fn stack(&self) -> &[S] {
        &self.stack
    }

    /// Number of screens on the stack (1 = only the root).
    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    pub fn can_pop(&self) -> bool {
        self.stack.len() > 1
    }

    fn go(&mut self, kind: Kind, leaving: S, cx: &mut Cx) {
        self.last = Some(Transition { kind, leaving, start: cx.now });
        cx.animate(NAV_MS);
    }

    /// Opens `screen` on top, sliding in from the right.
    pub fn push(&mut self, screen: S, cx: &mut Cx) {
        let leaving = self.top().clone();
        self.stack.push(screen);
        self.go(Kind::Push, leaving, cx);
    }

    /// Goes back one screen, sliding the top one out to the right. False (and nothing happens) at the root.
    pub fn pop(&mut self, cx: &mut Cx) -> bool {
        if !self.can_pop() {
            return false;
        }
        let leaving = self.stack.pop().expect("checked above");
        self.go(Kind::Pop, leaving, cx);
        true
    }

    /// Goes back to the root screen in one pop transition.
    pub fn pop_to_root(&mut self, cx: &mut Cx) -> bool {
        if !self.can_pop() {
            return false;
        }
        let leaving = self.top().clone();
        self.stack.truncate(1);
        self.go(Kind::Pop, leaving, cx);
        true
    }

    /// Swaps the top screen for `screen` with a cross-fade (the stack keeps its depth).
    pub fn replace(&mut self, screen: S, cx: &mut Cx) {
        let leaving = std::mem::replace(self.stack.last_mut().expect("a Nav is never empty"), screen);
        self.go(Kind::Replace, leaving, cx);
    }

    /// Draws the screens. Settled: just the top one, through `draw`. Mid-transition: the screen on
    /// its way out (drawn only, not tappable) and the top one, both moved to where the transition is
    /// now. The top screen's taps, accessibility nodes and fields move with its pixels; the screen
    /// on its way out has none. Give each screen its own scroll-area ids and text-field ids.
    pub fn show<A: Clone + PartialEq>(&self, ui: &mut Ui<A>, mut draw: impl FnMut(&mut Ui<A>, &S)) {
        let Some(t) = self.last.as_ref().filter(|t| progress(ui.now, t.start, NAV_MS) < 1.0) else {
            draw(ui, self.top());
            return;
        };
        ui.animate_until(t.start + NAV_MS.ceil() as u64);
        let p = ease_out(progress(ui.now, t.start, NAV_MS));
        let (view, bg) = (ui.viewport, ui.theme.bg);
        let (top, gone) = (self.top(), &t.leaving);
        // The screen on its way out is drawn but inert; the top one stays live.
        let mut part = |ui: &mut Ui<A>, screen: &S, live: bool, backdrop: bool, dx: f32, alpha: f32| {
            let m = ui.snapshot();
            if backdrop {
                ui.fill(view, 0.0, bg);
            }
            draw(ui, screen);
            if !live {
                ui.inert_since(m);
            }
            if alpha < 1.0 {
                ui.transform_since(m.cmds, 0.0, 0.0, alpha);
            }
            if dx != 0.0 {
                ui.shift_since(m, dx);
            }
        };
        let (w, veil) = (view.w, |ui: &mut Ui<A>, dim: f32| ui.fill(view, 0.0, with_alpha(0xFF000000, VEIL * dim)));
        match t.kind {
            Kind::Push => {
                part(ui, gone, false, false, -w * PARALLAX * p, 1.0);
                veil(ui, p);
                part(ui, top, true, true, lerp(w, 0.0, p), 1.0);
            }
            Kind::Pop => {
                part(ui, top, true, false, -w * PARALLAX * (1.0 - p), 1.0);
                veil(ui, 1.0 - p);
                part(ui, gone, false, true, w * p, 1.0);
            }
            Kind::Replace => {
                part(ui, gone, false, false, 0.0, 1.0 - p);
                part(ui, top, true, false, 0.0, p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Env};
    use crate::draw::{DrawCmd, Phase};
    use crate::geom::{Insets, Rect};
    use crate::runtime::Runtime;
    use crate::ui::ButtonKind;
    use serde_json::Value;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Screen {
        A,
        B,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Act {
        Open,
        Back,
        Swap,
        Ping,
    }

    /// Screen A has "Open" and "Swap"; screen B has "Back" and "Ping" (at different places).
    struct Probe {
        nav: Nav<Screen>,
        pings: u32,
    }

    impl App for Probe {
        type Action = Act;
        fn new(_: &Env) -> Self {
            Probe { nav: Nav::new(Screen::A), pings: 0 }
        }
        fn view(&self, ui: &mut Ui<Act>) {
            self.nav.show(ui, |ui, s| match s {
                Screen::A => {
                    ui.button(Rect::new(20.0, 100.0, 120.0, 50.0), "Open", ButtonKind::Primary, Act::Open);
                    ui.button(Rect::new(20.0, 200.0, 120.0, 50.0), "Swap", ButtonKind::Secondary, Act::Swap);
                }
                Screen::B => {
                    ui.button(Rect::new(20.0, 100.0, 120.0, 50.0), "Back", ButtonKind::Secondary, Act::Back);
                    ui.button(Rect::new(20.0, 300.0, 120.0, 50.0), "Ping", ButtonKind::Primary, Act::Ping);
                }
            });
        }
        fn update(&mut self, a: Act, cx: &mut Cx) {
            match a {
                Act::Open => self.nav.push(Screen::B, cx),
                Act::Back => {
                    self.nav.pop(cx);
                }
                Act::Swap => self.nav.replace(Screen::B, cx),
                Act::Ping => self.pings += 1,
            }
        }
        fn back(&self) -> Option<Act> {
            self.nav.can_pop().then_some(Act::Back)
        }
        fn action_id(a: &Act) -> String {
            format!("{a:?}")
        }
        fn parse_action(id: &str) -> Option<Act> {
            [Act::Open, Act::Back, Act::Swap, Act::Ping].into_iter().find(|a| format!("{a:?}").eq_ignore_ascii_case(id.trim()))
        }
        fn screen(&self) -> String {
            format!("{:?}", self.nav.top())
        }
    }

    const T0: u64 = 1000;

    fn rt() -> Runtime<Probe> {
        let mut r = Runtime::<Probe>::new("");
        r.resize(300.0, 600.0, Insets::default());
        r.clock.set(T0);
        r
    }

    fn ids(r: &mut Runtime<Probe>) -> Vec<String> {
        r.frame().hits.iter().map(|h| format!("{:?}", h.action().unwrap())).collect()
    }

    fn hit(r: &mut Runtime<Probe>, a: Act) -> Option<Rect> {
        r.frame().hits.iter().find(|h| h.action() == Some(&a)).map(|h| h.rect)
    }

    /// The rect of the filled button drawn with this label, from the draw commands (what the pixels say).
    fn drawn(r: &mut Runtime<Probe>, label: &str) -> Option<Rect> {
        let f = r.frame();
        f.cmds.iter().find_map(|c| match c {
            DrawCmd::Text { text, x, y, w, h, .. } if text == label => Some(Rect::new(*x, *y, *w, *h)),
            _ => None,
        })
    }

    fn tap(r: &mut Runtime<Probe>, p: (f32, f32)) {
        r.pointer(Phase::Down, p.0, p.1);
        r.pointer(Phase::Up, p.0, p.1);
    }

    #[test]
    fn a_push_slides_in_from_the_right_and_only_the_new_screen_is_tappable() {
        let mut r = rt();
        assert_eq!(ids(&mut r), ["Open", "Swap"]);
        r.dispatch(Act::Open);
        assert!(r.is_animating());
        assert!(ids(&mut r).is_empty(), "at the first instant the new screen is fully off to the right");
        // Halfway in time: eased to 87.5%, so 12.5% of the width is still to go.
        r.clock.set(T0 + 140);
        let back = hit(&mut r, Act::Back).unwrap();
        assert_eq!(back, Rect::new(20.0 + 37.5, 100.0, 120.0, 50.0));
        assert_eq!(drawn(&mut r, "Back"), Some(back), "the tap region is where the pixels are");
        assert_eq!(ids(&mut r), ["Back", "Ping"], "the screen it covers has no taps while it leaves");
        // The old screen is still drawn, sliding left under the veil: 30% parallax.
        let open = drawn(&mut r, "Open").unwrap();
        assert!((open.x - (20.0 - 300.0 * 0.3 * 0.875)).abs() < 1e-3, "{open:?}");
        // A real tap on the moving "Ping" button lands.
        let ping = hit(&mut r, Act::Ping).unwrap().center();
        tap(&mut r, ping);
        assert_eq!(r.app.pings, 1);
        // Settled: the top screen at rest, nothing animates.
        r.clock.set(T0 + 281);
        assert_eq!(hit(&mut r, Act::Ping), Some(Rect::new(20.0, 300.0, 120.0, 50.0)));
        assert!(drawn(&mut r, "Open").is_none(), "the old screen is no longer drawn");
        assert!(!r.is_animating());
    }

    #[test]
    fn a_pop_slides_the_top_screen_out_and_the_screen_below_is_the_live_one() {
        let mut r = rt();
        r.dispatch(Act::Open);
        r.clock.skip(1000);
        r.dispatch(Act::Back);
        assert_eq!(r.app.nav.depth(), 1);
        r.clock.set(r.now() + 140);
        // Below: sliding back in from -30% (12.5% of the way still to go), tappable where drawn.
        let open = hit(&mut r, Act::Open).unwrap();
        assert!((open.x - (20.0 - 300.0 * 0.3 * 0.125)).abs() < 1e-3, "{open:?}");
        assert_eq!(drawn(&mut r, "Open"), Some(open));
        // The popped screen slides out to the right: drawn, but its buttons are gone.
        let gone = drawn(&mut r, "Back").unwrap();
        assert!((gone.x - (20.0 + 300.0 * 0.875)).abs() < 1e-3, "{gone:?}");
        assert_eq!(ids(&mut r), ["Open", "Swap"]);
        r.clock.skip(1000);
        assert!(drawn(&mut r, "Back").is_none());
        assert_eq!(hit(&mut r, Act::Open), Some(Rect::new(20.0, 100.0, 120.0, 50.0)));
    }

    #[test]
    fn replace_cross_fades_and_keeps_the_depth() {
        let mut r = rt();
        r.dispatch(Act::Swap);
        assert_eq!(r.app.nav.depth(), 1);
        r.clock.set(T0 + 140);
        let alpha = |r: &mut Runtime<Probe>, label: &str| {
            r.frame().cmds.iter().find_map(|c| match c {
                DrawCmd::Text { text, color, .. } if text == label => Some(*color >> 24),
                _ => None,
            })
        };
        let (out, inn) = (alpha(&mut r, "Open").unwrap(), alpha(&mut r, "Back").unwrap());
        assert!(out < 0x40 && inn > 0xC0, "old fades out ({out:#x}), new fades in ({inn:#x})");
        assert_eq!(ids(&mut r), ["Back", "Ping"], "only the new screen is tappable");
        r.clock.skip(1000);
        assert_eq!(ids(&mut r), ["Back", "Ping"]);
        assert!(alpha(&mut r, "Open").is_none());
    }

    #[test]
    fn pop_at_the_root_does_nothing_and_pop_to_root_is_one_transition() {
        let mut r = rt();
        let mut cx = Cx { now: T0, busy_until: 0 };
        assert!(!r.app.nav.pop(&mut cx) && !r.app.nav.pop_to_root(&mut cx));
        assert_eq!(cx.busy_until, 0, "no transition was started");
        r.app.nav.push(Screen::B, &mut cx);
        r.app.nav.push(Screen::A, &mut cx);
        assert_eq!((r.app.nav.depth(), r.app.nav.top()), (3, &Screen::A));
        assert!(r.app.nav.pop_to_root(&mut cx));
        assert_eq!((r.app.nav.stack(), r.app.nav.can_pop()), (&[Screen::A][..], false));
    }

    #[test]
    fn describe_and_perform_fast_forward_and_the_system_back_is_always_allowed() {
        let mut r = rt();
        let d = |r: &mut Runtime<Probe>| -> Value { serde_json::from_str(&r.describe()).unwrap() };
        assert!(d(&mut r).get("back").is_none(), "nothing to go back to at the root");
        let bad: Value = serde_json::from_str(&r.run_command("back")).unwrap();
        assert_eq!(bad["ok"], false, "{bad}");
        let reply: Value = serde_json::from_str(&r.perform("Open")).unwrap();
        assert_eq!((reply["ok"].clone(), reply["screen"].clone()), (true.into(), "B".into()));
        assert!(!r.is_animating(), "perform fast-forwarded the slide");
        let ls = d(&mut r);
        let ids: Vec<&str> = ls["actions"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
        assert_eq!((ids, ls["back"].clone()), (vec!["Back", "Ping"], "Back".into()));
        let reply: Value = serde_json::from_str(&r.run_command("back")).unwrap();
        assert_eq!((reply["ok"].clone(), reply["screen"].clone()), (true.into(), "A".into()));
        assert!(!r.back(), "root again: the host may leave the app");
    }

    #[test]
    fn the_transition_is_the_same_whatever_the_frame_rate() {
        let at = |step: u64| {
            let mut r = rt();
            r.dispatch(Act::Open);
            while r.now() < T0 + 100 {
                r.clock.skip(step);
                r.frame();
            }
            r.clock.set(T0 + 100);
            (drawn(&mut r, "Back"), hit(&mut r, Act::Back))
        };
        assert_eq!(at(1), at(16));
    }
}
