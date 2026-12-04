//! Navigation stack with slide transitions. `Nav<S>` is plain app state (`S` is the app's screen
//! type): push / pop / replace screens in `App::update`, draw them with `Nav::show` in `App::view`.
//! A transition is a pure function of the Rust clock (`Ui::now - start`), so tests and agents
//! fast-forward it like any animation, and what is tappable always matches what is drawn.
//! The swipe back is the same picture driven by a finger: `Nav::drag` while it moves, `drag_end` when it lifts.
use crate::anim::{ease_out, lerp, progress};
use crate::app::Cx;
use crate::gesture::BackDrag;
use crate::theme::with_alpha;
use crate::ui::Ui;

/// Length of a push, pop or replace transition.
pub const NAV_MS: f32 = 280.0;
/// The shortest a pop or spring back takes, however fast the finger was.
const MIN_MS: f32 = 80.0;
/// How far the screen underneath slides while the top one covers or uncovers it (fraction of the width).
const PARALLAX: f32 = 0.3;
/// Opacity of the dimming veil over the lower screen at its darkest.
const VEIL: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Push,
    Pop,
    Replace,
    /// A back drag let go too early: the top screen springs back to the right place (the stack is unchanged).
    Cancel,
}

#[derive(Clone, Debug)]
struct Transition<S> {
    kind: Kind,
    /// The screen that is on its way out (for a pop: the one that was popped).
    leaving: S,
    start: u64,
    /// Where it starts, as a fraction of the way: 0 for a push, a pop or a replace, the drag's progress
    /// for a pop that finishes a swipe back (heading to 1) or a spring back (heading to 0).
    from: f32,
    ms: f32,
}

/// A swipe back in progress: the top screen is `base + p` of the width to the right of rest.
#[derive(Clone, Copy, Debug)]
struct Dragging {
    /// Where the top screen already was when the finger grabbed it (a spring back still on its way).
    base: f32,
    p: f32,
}

impl Dragging {
    fn shown(&self) -> f32 {
        (self.base + self.p).clamp(0.0, 1.0)
    }
}

/// A stack of screens, never empty. The last one is on top.
#[derive(Clone, Debug)]
pub struct Nav<S> {
    stack: Vec<S>,
    last: Option<Transition<S>>,
    drag: Option<Dragging>,
}

impl<S: Clone> Nav<S> {
    pub fn new(root: S) -> Self {
        Nav {
            stack: vec![root],
            last: None,
            drag: None,
        }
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

    fn go(&mut self, kind: Kind, leaving: S, from: f32, ms: f32, cx: &mut Cx) {
        self.last = Some(Transition {
            kind,
            leaving,
            start: cx.now,
            from,
            ms,
        });
        cx.animate(ms);
    }

    /// The transition if it is still running at `now`.
    fn running(&self, now: u64) -> Option<&Transition<S>> {
        self.last
            .as_ref()
            .filter(|t| progress(now, t.start, t.ms) < 1.0)
    }

    /// How far to the right of rest the top screen is, as a fraction of the width, while a finger holds
    /// it or it springs back (None: it is at rest, or another transition is running).
    fn pulled(&self, now: u64) -> Option<f32> {
        if let Some(d) = &self.drag {
            return Some(d.shown());
        }
        self.running(now)
            .filter(|t| t.kind == Kind::Cancel)
            .map(|t| lerp(t.from, 0.0, ease_out(progress(now, t.start, t.ms))))
    }

    /// Ends the drag or spring back in progress and says where the top screen was (0 if at rest).
    fn take_pulled(&mut self, now: u64) -> f32 {
        let from = self.pulled(now).unwrap_or(0.0);
        self.drag = None;
        from
    }

    /// Opens `screen` on top, sliding in from the right.
    pub fn push(&mut self, screen: S, cx: &mut Cx) {
        let leaving = self.top().clone();
        self.drag = None;
        self.stack.push(screen);
        self.go(Kind::Push, leaving, 0.0, NAV_MS, cx);
    }

    /// Goes back one screen, sliding the top one out to the right (from where a swipe back or a spring
    /// back has it, if one is in progress). False (and nothing happens) at the root.
    pub fn pop(&mut self, cx: &mut Cx) -> bool {
        if !self.can_pop() {
            return false;
        }
        let from = self.take_pulled(cx.now);
        self.finish_pop(from, 0.0, cx);
        true
    }

    /// Pops the top screen from `from` of the way out, at speed `v` (fractions of the width per ms).
    fn finish_pop(&mut self, from: f32, v: f32, cx: &mut Cx) {
        let leaving = self.stack.pop().expect("checked by the caller");
        let ms = Self::finish_ms(1.0 - from, v);
        self.go(Kind::Pop, leaving, from, ms, cx);
    }

    /// How long covering `left` of the width takes: the whole transition for the whole way, less for a
    /// part, and no longer than the finger's own speed `v` (fractions of the width per ms, toward the goal) implies.
    fn finish_ms(left: f32, v: f32) -> f32 {
        let by_distance = left * NAV_MS;
        let ms = if v > 0.0 {
            by_distance.min(left / v)
        } else {
            by_distance
        };
        ms.max(MIN_MS).min(NAV_MS)
    }

    /// Goes back to the root screen in one pop transition.
    pub fn pop_to_root(&mut self, cx: &mut Cx) -> bool {
        if !self.can_pop() {
            return false;
        }
        let from = self.take_pulled(cx.now);
        let leaving = self.top().clone();
        self.stack.truncate(1);
        self.go(
            Kind::Pop,
            leaving,
            from,
            Self::finish_ms(1.0 - from, 0.0),
            cx,
        );
        true
    }

    /// Swaps the top screen for `screen` with a cross-fade (the stack keeps its depth).
    pub fn replace(&mut self, screen: S, cx: &mut Cx) {
        self.drag = None;
        let leaving =
            std::mem::replace(self.stack.last_mut().expect("a Nav is never empty"), screen);
        self.go(Kind::Replace, leaving, 0.0, NAV_MS, cx);
    }

    /// A finger drags the top screen to the right: `p` is how far it has gone since the drag began, as a
    /// fraction of the width (0..1). The screen underneath is uncovered as it goes. Call it on every
    /// `BackDrag::Update`. If the top screen was still springing back from an earlier drag, the finger takes it
    /// where it is. False (and nothing moves) at the root, or while a push, pop or replace is still running.
    pub fn drag(&mut self, p: f32, cx: &mut Cx) -> bool {
        if !self.can_pop() {
            return false;
        }
        if self.drag.is_none() {
            if self.running(cx.now).is_some_and(|t| t.kind != Kind::Cancel) {
                return false;
            }
            let base = self.pulled(cx.now).unwrap_or(0.0);
            self.last = None;
            self.drag = Some(Dragging { base, p: 0.0 });
        }
        if let Some(d) = self.drag.as_mut() {
            d.p = p.clamp(0.0, 1.0);
        }
        true
    }

    /// The finger lifted. `commit` pops the screen from where it is, `!commit` springs it back; `v` is the
    /// finger's speed in widths per ms, positive to the right, and shortens the rest of the way. Both
    /// run on the Rust clock from this moment, so the end state is the same at any frame rate. A commit
    /// without a `drag` (it was refused) is a plain `pop`. False when nothing happened.
    pub fn drag_end(&mut self, commit: bool, v: f32, cx: &mut Cx) -> bool {
        let Some(d) = self.drag.take() else {
            return commit && self.pop(cx);
        };
        let from = d.shown();
        if commit && self.can_pop() {
            self.finish_pop(from, v, cx);
        } else if from > 0.0 {
            let leaving = self.top().clone();
            self.go(Kind::Cancel, leaving, from, Self::finish_ms(from, -v), cx);
        }
        true
    }

    /// `App::back_drag` in one line: the three events of a swipe back, forwarded to `drag` / `drag_end`.
    pub fn back_drag(&mut self, event: BackDrag, cx: &mut Cx) -> bool {
        match event {
            BackDrag::Update(p) => self.drag(p, cx),
            BackDrag::Commit { v } => self.drag_end(true, v, cx),
            BackDrag::Cancel { v } => self.drag_end(false, v, cx),
        }
    }

    /// True while a finger holds the top screen (between the first `drag` and `drag_end`).
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Draws the screens. Settled: just the top one, through `draw`. Mid-transition: the screen on
    /// its way out (drawn only, not tappable) and the top one, both moved to where the transition is
    /// now. The top screen's taps, accessibility nodes and fields move with its pixels; the screen
    /// on its way out has none. Give each screen its own scroll-area ids and text-field ids.
    /// A swipe back (and the spring back after it) draws the top screen over the one underneath, at the
    /// finger; the top screen stays live, the one it uncovers is only drawn.
    pub fn show<A: Clone + PartialEq>(&self, ui: &mut Ui<A>, mut draw: impl FnMut(&mut Ui<A>, &S)) {
        let (view, bg) = (ui.viewport, ui.theme.bg);
        let mut part =
            |ui: &mut Ui<A>, screen: &S, live: bool, backdrop: bool, dx: f32, alpha: f32| {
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
        let (w, veil) = (view.w, |ui: &mut Ui<A>, dim: f32| {
            ui.fill(view, 0.0, with_alpha(0xFF000000, VEIL * dim))
        });
        let now = ui.now;
        let running = self.running(now);
        if let (Some(q), [.., below, top]) = (self.pulled(now), self.stack.as_slice()) {
            if let Some(t) = running.filter(|_| self.drag.is_none()) {
                ui.animate_until(t.start + t.ms.ceil() as u64);
            }
            part(ui, below, false, false, -w * PARALLAX * (1.0 - q), 1.0);
            veil(ui, 1.0 - q);
            part(ui, top, true, true, w * q, 1.0);
            return;
        }
        let Some(t) = running else {
            draw(ui, self.top());
            return;
        };
        ui.animate_until(t.start + t.ms.ceil() as u64);
        let p = ease_out(progress(now, t.start, t.ms));
        let (top, gone) = (self.top(), &t.leaving);
        match t.kind {
            Kind::Push => {
                part(ui, gone, false, false, -w * PARALLAX * p, 1.0);
                veil(ui, p);
                part(ui, top, true, true, lerp(w, 0.0, p), 1.0);
            }
            Kind::Pop => {
                let p = lerp(t.from, 1.0, p);
                part(ui, top, true, false, -w * PARALLAX * (1.0 - p), 1.0);
                veil(ui, 1.0 - p);
                part(ui, gone, false, true, w * p, 1.0);
            }
            Kind::Replace => {
                part(ui, gone, false, false, 0.0, 1.0 - p);
                part(ui, top, true, false, 0.0, p);
            }
            Kind::Cancel => unreachable!("a spring back is drawn through `pulled`"),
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
            Probe {
                nav: Nav::new(Screen::A),
                pings: 0,
            }
        }
        fn view(&self, ui: &mut Ui<Act>) {
            self.nav.show(ui, |ui, s| match s {
                Screen::A => {
                    ui.button(
                        Rect::new(20.0, 100.0, 120.0, 50.0),
                        "Open",
                        ButtonKind::Primary,
                        Act::Open,
                    );
                    ui.button(
                        Rect::new(20.0, 200.0, 120.0, 50.0),
                        "Swap",
                        ButtonKind::Secondary,
                        Act::Swap,
                    );
                }
                Screen::B => {
                    ui.button(
                        Rect::new(20.0, 100.0, 120.0, 50.0),
                        "Back",
                        ButtonKind::Secondary,
                        Act::Back,
                    );
                    ui.button(
                        Rect::new(20.0, 300.0, 120.0, 50.0),
                        "Ping",
                        ButtonKind::Primary,
                        Act::Ping,
                    );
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
            [Act::Open, Act::Back, Act::Swap, Act::Ping]
                .into_iter()
                .find(|a| format!("{a:?}").eq_ignore_ascii_case(id.trim()))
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
        r.frame()
            .hits
            .iter()
            .map(|h| format!("{:?}", h.action().unwrap()))
            .collect()
    }

    fn hit(r: &mut Runtime<Probe>, a: Act) -> Option<Rect> {
        r.frame()
            .hits
            .iter()
            .find(|h| h.action() == Some(&a))
            .map(|h| h.rect)
    }

    /// The rect of the filled button drawn with this label, from the draw commands (what the pixels say).
    fn drawn(r: &mut Runtime<Probe>, label: &str) -> Option<Rect> {
        let f = r.frame();
        f.cmds.iter().find_map(|c| match c {
            DrawCmd::Text {
                text, x, y, w, h, ..
            } if text == label => Some(Rect::new(*x, *y, *w, *h)),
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
        assert!(
            ids(&mut r).is_empty(),
            "at the first instant the new screen is fully off to the right"
        );
        // Halfway in time: eased to 87.5%, so 12.5% of the width is still to go.
        r.clock.set(T0 + 140);
        let back = hit(&mut r, Act::Back).unwrap();
        assert_eq!(back, Rect::new(20.0 + 37.5, 100.0, 120.0, 50.0));
        assert_eq!(
            drawn(&mut r, "Back"),
            Some(back),
            "the tap region is where the pixels are"
        );
        assert_eq!(
            ids(&mut r),
            ["Back", "Ping"],
            "the screen it covers has no taps while it leaves"
        );
        // The old screen is still drawn, sliding left under the veil: 30% parallax.
        let open = drawn(&mut r, "Open").unwrap();
        assert!(
            (open.x - (20.0 - 300.0 * 0.3 * 0.875)).abs() < 1e-3,
            "{open:?}"
        );
        // A real tap on the moving "Ping" button lands.
        let ping = hit(&mut r, Act::Ping).unwrap().center();
        tap(&mut r, ping);
        assert_eq!(r.app.pings, 1);
        // Settled: the top screen at rest, nothing animates.
        r.clock.set(T0 + 281);
        assert_eq!(
            hit(&mut r, Act::Ping),
            Some(Rect::new(20.0, 300.0, 120.0, 50.0))
        );
        assert!(
            drawn(&mut r, "Open").is_none(),
            "the old screen is no longer drawn"
        );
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
        assert!(
            (open.x - (20.0 - 300.0 * 0.3 * 0.125)).abs() < 1e-3,
            "{open:?}"
        );
        assert_eq!(drawn(&mut r, "Open"), Some(open));
        // The popped screen slides out to the right: drawn, but its buttons are gone.
        let gone = drawn(&mut r, "Back").unwrap();
        assert!((gone.x - (20.0 + 300.0 * 0.875)).abs() < 1e-3, "{gone:?}");
        assert_eq!(ids(&mut r), ["Open", "Swap"]);
        r.clock.skip(1000);
        assert!(drawn(&mut r, "Back").is_none());
        assert_eq!(
            hit(&mut r, Act::Open),
            Some(Rect::new(20.0, 100.0, 120.0, 50.0))
        );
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
        let (out, inn) = (
            alpha(&mut r, "Open").unwrap(),
            alpha(&mut r, "Back").unwrap(),
        );
        assert!(
            out < 0x40 && inn > 0xC0,
            "old fades out ({out:#x}), new fades in ({inn:#x})"
        );
        assert_eq!(
            ids(&mut r),
            ["Back", "Ping"],
            "only the new screen is tappable"
        );
        r.clock.skip(1000);
        assert_eq!(ids(&mut r), ["Back", "Ping"]);
        assert!(alpha(&mut r, "Open").is_none());
    }

    #[test]
    fn pop_at_the_root_does_nothing_and_pop_to_root_is_one_transition() {
        let mut r = rt();
        let mut cx = Cx::new(T0);
        assert!(!r.app.nav.pop(&mut cx) && !r.app.nav.pop_to_root(&mut cx));
        assert_eq!(cx.busy_until, 0, "no transition was started");
        r.app.nav.push(Screen::B, &mut cx);
        r.app.nav.push(Screen::A, &mut cx);
        assert_eq!((r.app.nav.depth(), r.app.nav.top()), (3, &Screen::A));
        assert!(r.app.nav.pop_to_root(&mut cx));
        assert_eq!(
            (r.app.nav.stack(), r.app.nav.can_pop()),
            (&[Screen::A][..], false)
        );
    }

    #[test]
    fn describe_and_perform_fast_forward_and_the_system_back_is_always_allowed() {
        let mut r = rt();
        let d = |r: &mut Runtime<Probe>| -> Value { serde_json::from_str(&r.describe()).unwrap() };
        assert!(
            d(&mut r).get("back").is_none(),
            "nothing to go back to at the root"
        );
        let bad: Value = serde_json::from_str(&r.run_command("back")).unwrap();
        assert_eq!(bad["ok"], false, "{bad}");
        let reply: Value = serde_json::from_str(&r.perform("Open")).unwrap();
        assert_eq!(
            (reply["ok"].clone(), reply["screen"].clone()),
            (true.into(), "B".into())
        );
        assert!(!r.is_animating(), "perform fast-forwarded the slide");
        let ls = d(&mut r);
        let ids: Vec<&str> = ls["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            (ids, ls["back"].clone()),
            (vec!["Back", "Ping"], "Back".into())
        );
        let reply: Value = serde_json::from_str(&r.run_command("back")).unwrap();
        assert_eq!(
            (reply["ok"].clone(), reply["screen"].clone()),
            (true.into(), "A".into())
        );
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

    /// Two screens that are each a scrolling list of 40 rows (ids "la" / "lb"), rows tappable.
    struct Lists {
        nav: Nav<Screen>,
        taps: Vec<(char, u32)>,
    }

    impl App for Lists {
        type Action = (char, u32);
        fn new(_: &Env) -> Self {
            Lists {
                nav: Nav::new(Screen::A),
                taps: vec![],
            }
        }
        fn view(&self, ui: &mut Ui<(char, u32)>) {
            self.nav.show(ui, |ui, s| {
                let (c, id) = if *s == Screen::A {
                    ('a', "la")
                } else {
                    ('b', "lb")
                };
                ui.list(
                    id,
                    Rect::new(0.0, 100.0, 300.0, 400.0),
                    50.0,
                    40,
                    |ui, i, r| {
                        ui.button(
                            r.inset(2.0),
                            &format!("{c}{i}"),
                            ButtonKind::Secondary,
                            (c, i as u32),
                        );
                    },
                );
            });
        }
        fn update(&mut self, a: (char, u32), cx: &mut Cx) {
            match a {
                ('a', 0) => self.nav.push(Screen::B, cx),
                ('b', 0) => {
                    self.nav.pop(cx);
                }
                _ => self.taps.push(a),
            }
        }
        fn back(&self) -> Option<(char, u32)> {
            self.nav.can_pop().then_some(('b', 0))
        }
        fn action_id(a: &(char, u32)) -> String {
            format!("{}{}", a.0, a.1)
        }
        fn parse_action(id: &str) -> Option<(char, u32)> {
            Some((id.chars().next()?, id[1..].parse().ok()?))
        }
    }

    fn lists() -> Runtime<Lists> {
        let mut r = Runtime::<Lists>::new("");
        r.resize(300.0, 600.0, Insets::default());
        r.clock.set(T0);
        r
    }

    #[test]
    fn a_drag_during_a_push_scrolls_only_the_incoming_list_and_never_taps() {
        let mut r = lists();
        r.dispatch(('a', 0));
        r.clock.set(T0 + 140); // the incoming list is 37.5 pt from rest, still sliding
        let f = r.frame();
        assert_eq!(
            f.scrolls.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            ["lb"],
            "the outgoing list is not an arena candidate"
        );
        // Down on a row of the incoming list, then a vertical drag past the slop: the list claims it.
        r.pointer(Phase::Down, 150.0, 300.0);
        r.pointer(Phase::Move, 150.0, 280.0);
        r.pointer(Phase::Move, 150.0, 200.0);
        r.pointer(Phase::Up, 150.0, 200.0);
        assert_eq!(r.scroll_offset("lb"), 100.0);
        assert_eq!(r.scroll_offset("la"), 0.0);
        assert!(
            r.app.taps.is_empty(),
            "a claimed sequence is not also a tap"
        );
        // The strip left of the sliding screen shows the old list, but touching it grabs nothing.
        r.pointer(Phase::Down, 10.0, 300.0);
        r.pointer(Phase::Move, 10.0, 200.0);
        r.pointer(Phase::Up, 10.0, 200.0);
        assert_eq!(
            r.scroll_offset("la"),
            0.0,
            "the screen on its way out cannot be scrolled"
        );
        assert!(r.app.taps.is_empty());
    }

    #[test]
    fn a_tap_inside_the_slop_on_a_moving_row_still_taps_once() {
        let mut r = lists();
        r.dispatch(('a', 0));
        r.clock.set(T0 + 140);
        let row = r
            .frame()
            .hits
            .iter()
            .find(|h| h.action() == Some(&('b', 3)))
            .unwrap()
            .rect;
        let (x, y) = row.center();
        r.pointer(Phase::Down, x, y);
        r.pointer(Phase::Move, x + 3.0, y + 4.0);
        r.pointer(Phase::Up, x + 3.0, y + 4.0);
        assert_eq!(r.app.taps, vec![('b', 3)]);
    }

    #[test]
    fn a_scroll_claimed_before_a_pop_ends_cleanly_and_the_next_sequence_is_fresh() {
        let mut r = lists();
        r.perform("a0");
        r.pointer(Phase::Down, 150.0, 300.0);
        r.pointer(Phase::Move, 150.0, 200.0); // "lb" claims the sequence
        assert_eq!(r.scroll_offset("lb"), 100.0);
        assert!(r.back(), "system back while the finger is down");
        assert!(
            r.pointer(Phase::Up, 150.0, 200.0),
            "the release is still the scroll's"
        );
        assert!(r.app.taps.is_empty());
        r.clock.skip(1000);
        // The popped screen is gone; the next touch belongs to the screen below and taps normally.
        let row = r
            .frame()
            .hits
            .iter()
            .find(|h| h.action() == Some(&('a', 2)))
            .unwrap()
            .rect;
        let (x, y) = row.center();
        r.pointer(Phase::Down, x, y);
        r.pointer(Phase::Up, x, y);
        assert_eq!(r.app.taps, vec![('a', 2)]);
    }
}
