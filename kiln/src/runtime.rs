//! Runs an `App`: owns size, clock, pointer tracking and animation state. Hosts talk to this
//! (through the `host!` bindings) and nothing else.
use crate::anim::Clock;
use crate::app::{App, Cx, Env};
use crate::draw::{Dir, DrawCmd, Phase};
use crate::geom::{Insets, Rect};
use crate::theme::Theme;
use crate::ui::{Hit, Ui};

pub struct Frame<A> {
    pub cmds: Vec<DrawCmd>,
    pub hits: Vec<Hit<A>>,
}

struct Drag<A> {
    start: (f32, f32),
    target: Option<Hit<A>>,
    current: (f32, f32),
}

pub struct Runtime<A: App> {
    pub app: A,
    pub data_dir: String,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) insets: Insets,
    pub clock: Clock,
    busy_until: u64,
    drag: Option<Drag<A::Action>>,
}

impl<A: App> Runtime<A> {
    pub fn new(data_dir: &str) -> Self {
        Runtime {
            app: A::new(&Env { data_dir: data_dir.to_string() }),
            data_dir: data_dir.to_string(),
            width: 0.0,
            height: 0.0,
            insets: Insets::default(),
            clock: Clock::default(),
            busy_until: 0,
            drag: None,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, insets: Insets) {
        self.width = width.max(0.0);
        self.height = height.max(0.0);
        self.insets = insets;
    }

    pub fn now(&self) -> u64 {
        self.clock.now()
    }

    /// True while something is moving: the host keeps requesting frames until this is false.
    pub fn is_animating(&self) -> bool {
        self.now() < self.busy_until
    }

    /// Fast-forwards every animation (agents and tests; results are always the settled state).
    pub fn settle(&mut self) {
        self.clock.skip(10_000);
    }

    fn cx(&self) -> Cx {
        Cx { now: self.now(), busy_until: self.busy_until }
    }

    /// Applies a user action (tap or agent) to the app.
    pub fn dispatch(&mut self, action: A::Action) -> bool {
        let mut cx = self.cx();
        self.app.update(action, &mut cx);
        self.busy_until = cx.busy_until;
        true
    }

    pub fn autoplay(&mut self, n: u32) {
        let mut cx = self.cx();
        self.app.autoplay(n, &mut cx);
        self.busy_until = cx.busy_until;
    }

    /// Builds the current frame (and learns how long it keeps animating).
    pub fn frame(&mut self) -> Frame<A::Action> {
        let pressed = self.pressed();
        let mut ui = Ui::new(self.width, self.height, self.insets, Theme::new(self.app.dark()), self.now(), pressed);
        ui.background();
        self.app.view(&mut ui);
        self.busy_until = self.busy_until.max(ui.busy_until);
        Frame { cmds: ui.cmds, hits: ui.hits }
    }

    fn pressed(&self) -> Option<A::Action> {
        let d = self.drag.as_ref()?;
        let t = d.target.as_ref()?;
        t.rect.contains(d.current.0, d.current.1).then(|| t.action.clone())
    }

    fn hit_at(&mut self, x: f32, y: f32) -> Option<Hit<A::Action>> {
        self.frame().hits.into_iter().rev().find(|h| h.rect.contains(x, y))
    }

    /// Forward a touch / mouse event. Returns true if the scene changed.
    pub fn pointer(&mut self, phase: Phase, x: f32, y: f32) -> bool {
        match phase {
            Phase::Down => {
                let target = self.hit_at(x, y);
                let pressed = target.is_some();
                self.drag = Some(Drag { start: (x, y), target, current: (x, y) });
                pressed
            }
            Phase::Move => {
                let before = self.pressed();
                if let Some(d) = self.drag.as_mut() {
                    d.current = (x, y);
                }
                before != self.pressed()
            }
            Phase::Up => {
                let Some(d) = self.drag.take() else { return false };
                if let Some(hit) = d.target {
                    // A tap fires only if the finger is still on the widget it went down on.
                    if hit.rect.contains(x, y) {
                        self.dispatch(hit.action);
                    }
                    return true;
                }
                match swipe_direction(d.start, (x, y), self.app.swipe_min()) {
                    Some(dir) => {
                        let mut cx = self.cx();
                        let did = self.app.on_swipe(dir, &mut cx);
                        self.busy_until = cx.busy_until;
                        did
                    }
                    None => false,
                }
            }
            Phase::Cancel => self.drag.take().is_some_and(|d| d.target.is_some()),
        }
    }

    pub fn swipe(&mut self, dir: Dir) -> bool {
        let mut cx = self.cx();
        let did = self.app.on_swipe(dir, &mut cx);
        self.busy_until = cx.busy_until;
        did
    }

    pub fn viewport(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width, self.height)
    }
}

pub fn swipe_direction(start: (f32, f32), end: (f32, f32), min: f32) -> Option<Dir> {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    if dx.abs() < min && dy.abs() < min {
        return None;
    }
    Some(if dx.abs() > dy.abs() {
        if dx > 0.0 { Dir::Right } else { Dir::Left }
    } else if dy > 0.0 {
        Dir::Down
    } else {
        Dir::Up
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ButtonKind, Rect};

    /// A tiny app used to test the engine itself.
    struct Probe {
        taps: u32,
        swipes: Vec<Dir>,
    }

    impl App for Probe {
        type Action = u32;
        fn new(_: &Env) -> Self {
            Probe { taps: 0, swipes: vec![] }
        }
        fn view(&self, ui: &mut Ui<u32>) {
            ui.button(Rect::new(100.0, 100.0, 100.0, 50.0), "Tap me", ButtonKind::Primary, 7);
        }
        fn update(&mut self, a: u32, cx: &mut Cx) {
            self.taps += a;
            cx.animate(300.0);
        }
        fn action_id(a: &u32) -> String {
            format!("Tap:{a}")
        }
        fn parse_action(id: &str) -> Option<u32> {
            id.strip_prefix("Tap:")?.parse().ok()
        }
        fn handles_swipes() -> bool {
            true
        }
        fn on_swipe(&mut self, d: Dir, _: &mut Cx) -> bool {
            self.swipes.push(d);
            true
        }
    }

    fn rt() -> Runtime<Probe> {
        let mut r = Runtime::<Probe>::new("");
        r.resize(300.0, 600.0, Insets::default());
        r.clock.set(1000);
        r
    }

    #[test]
    fn tap_fires_only_when_released_on_the_same_widget() {
        let mut r = rt();
        r.pointer(Phase::Down, 150.0, 120.0);
        r.pointer(Phase::Up, 150.0, 120.0);
        assert_eq!(r.app.taps, 7);
        r.pointer(Phase::Down, 150.0, 120.0);
        r.pointer(Phase::Up, 150.0, 400.0); // slid off the button
        assert_eq!(r.app.taps, 7);
    }

    #[test]
    fn swipes_start_on_empty_space_and_respect_the_threshold() {
        let mut r = rt();
        r.pointer(Phase::Down, 50.0, 400.0);
        r.pointer(Phase::Up, 55.0, 402.0); // too short
        r.pointer(Phase::Down, 50.0, 400.0);
        r.pointer(Phase::Up, 150.0, 405.0);
        r.pointer(Phase::Down, 150.0, 400.0);
        r.pointer(Phase::Up, 140.0, 300.0);
        // Starting on the button is a drag of a widget, not a swipe.
        r.pointer(Phase::Down, 150.0, 120.0);
        r.pointer(Phase::Up, 150.0, 300.0);
        assert_eq!(r.app.swipes, vec![Dir::Right, Dir::Up]);
    }

    #[test]
    fn animation_runs_on_rust_clock_and_settle_finishes_it() {
        let mut r = rt();
        assert!(!r.is_animating());
        r.dispatch(1);
        assert!(r.is_animating());
        r.clock.skip(299);
        assert!(r.is_animating());
        r.clock.skip(2);
        assert!(!r.is_animating());
    }

    #[test]
    fn describe_lists_actions_and_swipes_and_perform_refuses_unknown_ones() {
        let mut r = rt();
        let d: serde_json::Value = serde_json::from_str(&r.describe()).unwrap();
        let ids: Vec<&str> = d["actions"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["Tap:7", "Swipe:Up", "Swipe:Down", "Swipe:Left", "Swipe:Right"]);
        assert_eq!(d["actions"][0]["label"], "Tap me");
        let bad: serde_json::Value = serde_json::from_str(&r.perform("Tap:8")).unwrap();
        assert_eq!(bad["ok"], false);
        assert_eq!(bad["available"][0], "Tap:7");
        let good: serde_json::Value = serde_json::from_str(&r.perform("Tap:7")).unwrap();
        assert_eq!(good["ok"], true);
        assert_eq!(r.app.taps, 7);
    }
}
