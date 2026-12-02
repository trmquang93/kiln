//! Runs an `App`: owns size, clock, pointer tracking, keyboard focus, scroll positions and
//! animation state. Hosts talk to this (through the `host!` bindings) and nothing else.
use crate::anim::Clock;
use crate::app::{App, Cx, Env};
use crate::draw::{Dir, DrawCmd, Input, Key, Phase};
use crate::geom::{Insets, Rect};
use crate::theme::Theme;
use crate::a11y::Node;
use crate::ui::{FieldInfo, Hit, ScrollInfo, Target, Ui};
use std::collections::HashMap;

/// Finger travel (points) before a touch becomes a scroll or stops being a tap.
pub const TOUCH_SLOP: f32 = 10.0;
/// Fling deceleration: velocity decays as `e^(-FLING_K * ms)`.
const FLING_K: f32 = 0.003;
/// A fling stops once it is slower than this (points per ms).
const FLING_STOP: f32 = 0.02;
/// Releases slower than this (points per ms) do not fling.
const FLING_START: f32 = 0.15;
const FLING_MAX: f32 = 8.0;

pub struct Frame<A> {
    pub cmds: Vec<DrawCmd>,
    pub hits: Vec<Hit<A>>,
    pub nodes: Vec<Node<A>>,
    pub fields: Vec<FieldInfo>,
    pub scrolls: Vec<ScrollInfo>,
}

struct Drag<A> {
    start: (f32, f32),
    target: Option<Hit<A>>,
    current: (f32, f32),
    /// The innermost scroll area under the finger at touch-down.
    scroll: Option<String>,
    scrolling: bool,
    anchor_y: f32,
    anchor_offset: f32,
    /// Recent (time, y) samples, for the fling velocity.
    samples: Vec<(u64, f32)>,
}

/// A coasting scroll: a pure function of time, so tests and agents can fast-forward it.
#[derive(Clone, Copy)]
struct Fling {
    start: u64,
    from: f32,
    /// Points per ms, in scroll-offset direction.
    v: f32,
}

impl Fling {
    fn offset_at(&self, now: u64) -> f32 {
        let dt = now.saturating_sub(self.start) as f32;
        self.from + self.v / FLING_K * (1.0 - (-FLING_K * dt).exp())
    }
    fn end(&self) -> u64 {
        self.start + ((self.v.abs() / FLING_STOP).ln() / FLING_K).ceil().max(0.0) as u64
    }
}

#[derive(Default)]
struct ScrollState {
    offset: f32,
    fling: Option<Fling>,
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
    /// The focused text field (validated every frame: it must still be on screen).
    pub(crate) focus: Option<String>,
    scrolls: HashMap<String, ScrollState>,
    /// Largest scroll offset per area, learned from the last frame.
    max_offsets: HashMap<String, f32>,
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
            focus: None,
            scrolls: HashMap::new(),
            max_offsets: HashMap::new(),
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

    // ---- scrolling ----------------------------------------------------------------------------

    fn max_offset(&self, id: &str) -> f32 {
        self.max_offsets.get(id).copied().unwrap_or(f32::MAX)
    }

    /// Current scroll offset of an area (coasting included).
    pub fn scroll_offset(&self, id: &str) -> f32 {
        let Some(s) = self.scrolls.get(id) else { return 0.0 };
        let raw = s.fling.map_or(s.offset, |f| f.offset_at(self.now()));
        raw.clamp(0.0, self.max_offset(id))
    }

    /// Jumps to an offset (clamped) and stops any fling. Used by agents.
    pub fn scroll_to(&mut self, id: &str, offset: f32) {
        let o = offset.clamp(0.0, self.max_offset(id));
        let s = self.scrolls.entry(id.to_string()).or_default();
        s.offset = o;
        s.fling = None;
    }

    fn stop_fling(&mut self, id: &str) -> bool {
        let o = self.scroll_offset(id);
        match self.scrolls.get_mut(id) {
            Some(s) if s.fling.is_some() => {
                s.offset = o;
                s.fling = None;
                true
            }
            _ => false,
        }
    }

    // ---- frames -------------------------------------------------------------------------------

    /// Builds the current frame (and learns how long it keeps animating).
    pub fn frame(&mut self) -> Frame<A::Action> {
        let now = self.now();
        let pressed = self.pressed();
        let mut ui = Ui::new(self.width, self.height, self.insets, Theme::new(self.app.dark()), now, pressed);
        ui.focus = self.focus.clone();
        for id in self.scrolls.keys() {
            ui.scroll_offsets.insert(id.clone(), self.scroll_offset(id));
        }
        ui.background();
        self.app.view(&mut ui);
        self.busy_until = self.busy_until.max(ui.busy_until);

        // Learn the scroll extents, then settle flings that have ended or hit an edge.
        for s in &ui.scrolls {
            self.max_offsets.insert(s.id.clone(), s.max_offset());
        }
        let mut until = 0;
        for (id, st) in self.scrolls.iter_mut() {
            let max = self.max_offsets.get(id).copied().unwrap_or(f32::MAX);
            st.offset = st.offset.clamp(0.0, max);
            if let Some(f) = st.fling {
                let raw = f.offset_at(now);
                if now >= f.end() || raw <= 0.0 || raw >= max {
                    st.offset = raw.clamp(0.0, max);
                    st.fling = None;
                } else {
                    until = until.max(f.end());
                }
            }
        }
        self.busy_until = self.busy_until.max(until);

        if self.focus.as_ref().is_some_and(|f| !ui.fields.iter().any(|x| &x.id == f)) {
            self.focus = None;
        }
        Frame { cmds: ui.cmds, hits: ui.hits, nodes: ui.nodes, fields: ui.fields, scrolls: ui.scrolls }
    }

    fn pressed(&self) -> Option<A::Action> {
        let d = self.drag.as_ref()?;
        if d.scrolling {
            return None;
        }
        let t = d.target.as_ref()?;
        t.rect.contains(d.current.0, d.current.1).then(|| t.action().cloned()).flatten()
    }

    // ---- pointer ------------------------------------------------------------------------------

    /// Forward a touch / mouse event. Returns true if the scene changed.
    pub fn pointer(&mut self, phase: Phase, x: f32, y: f32) -> bool {
        match phase {
            Phase::Down => {
                let frame = self.frame();
                let mut target = frame.hits.into_iter().rev().find(|h| h.rect.contains(x, y));
                let scroll = frame.scrolls.iter().rev().find(|s| s.rect.contains(x, y)).map(|s| s.id.clone());
                // Touching a coasting list stops it, and that touch is not a tap.
                let stopped = scroll.as_deref().is_some_and(|id| self.stop_fling(id));
                if stopped {
                    target = None;
                }
                let pressed = target.is_some() || stopped;
                let anchor_offset = scroll.as_deref().map_or(0.0, |id| self.scroll_offset(id));
                self.drag = Some(Drag { start: (x, y), target, current: (x, y), scroll, scrolling: false, anchor_y: y, anchor_offset, samples: vec![(self.now(), y)] });
                pressed
            }
            Phase::Move => {
                let before = self.pressed();
                let now = self.now();
                let Some(d) = self.drag.as_mut() else { return false };
                d.current = (x, y);
                let mut scrolled = None;
                if let Some(id) = d.scroll.clone() {
                    let (dx, dy) = (x - d.start.0, y - d.start.1);
                    if !d.scrolling && dy.abs() > TOUCH_SLOP && dy.abs() >= dx.abs() {
                        d.scrolling = true;
                    }
                    if d.scrolling {
                        d.samples.push((now, y));
                        d.samples.retain(|(t, _)| now.saturating_sub(*t) <= 100);
                        scrolled = Some((id, d.anchor_offset - (y - d.anchor_y)));
                    }
                }
                if let Some((id, offset)) = scrolled {
                    self.scroll_to(&id, offset);
                    return true;
                }
                before != self.pressed()
            }
            Phase::Up => {
                // Some hosts and synthetic drags deliver only down and up: treat the jump as a move first.
                if self.drag.as_ref().is_some_and(|d| d.current != (x, y)) {
                    self.pointer(Phase::Move, x, y);
                }
                let Some(d) = self.drag.take() else { return false };
                if d.scrolling {
                    let id = d.scroll.clone().unwrap_or_default();
                    let now = self.now();
                    let first = d.samples.first().copied().unwrap_or((now, y));
                    let dt = now.saturating_sub(first.0) as f32;
                    if dt >= 1.0 {
                        // Fingers move up to scroll down, so the offset velocity is the opposite sign.
                        let v = (-(y - first.1) / dt).clamp(-FLING_MAX, FLING_MAX);
                        if v.abs() >= FLING_START {
                            let from = self.scroll_offset(&id);
                            self.scrolls.entry(id).or_default().fling = Some(Fling { start: now, from, v });
                            self.busy_until = self.busy_until.max(Fling { start: now, from, v }.end());
                        }
                    }
                    return true;
                }
                if let Some(hit) = d.target {
                    // A tap fires only if the finger is still on the widget it went down on.
                    if hit.rect.contains(x, y) {
                        match hit.target {
                            Target::Action(a) => {
                                self.dispatch(a);
                            }
                            Target::Focus(id) => self.focus = Some(id),
                        }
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
                    // A tap on empty space dismisses the keyboard.
                    None => self.focus.take().is_some(),
                }
            }
            Phase::Cancel => {
                let d = self.drag.take();
                d.is_some_and(|d| d.target.is_some() || d.scrolling)
            }
        }
    }

    pub fn swipe(&mut self, dir: Dir) -> bool {
        let mut cx = self.cx();
        let did = self.app.on_swipe(dir, &mut cx);
        self.busy_until = cx.busy_until;
        did
    }

    // ---- keyboard -----------------------------------------------------------------------------

    /// Should the host show the soft keyboard? (True while a text field has focus.)
    pub fn wants_keyboard(&mut self) -> bool {
        self.frame();
        self.focus.is_some()
    }

    pub fn focus(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    /// Focuses a text field by id; false if it is not on screen.
    pub fn focus_field(&mut self, id: &str) -> bool {
        match self.frame().fields.iter().find(|f| f.id == id) {
            Some(f) => {
                self.focus = Some(f.id.clone());
                true
            }
            None => false,
        }
    }

    /// Typed, pasted or IME-committed text for the focused field. False if none is focused.
    pub fn text_input(&mut self, text: &str) -> bool {
        self.input(Input::Text(text.to_string()))
    }

    pub fn key(&mut self, key: Key) -> bool {
        self.input(match key {
            Key::Backspace => Input::Backspace,
            Key::Enter => Input::Submit,
        })
    }

    fn input(&mut self, input: Input) -> bool {
        let Some(field) = self.focus.clone() else { return false };
        let mut cx = self.cx();
        let did = self.app.on_input(&field, input, &mut cx);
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

    /// A list of 40 rows of 50 pt in a 400 pt viewport at y = 100 (max offset 1600).
    struct ListApp {
        built: std::cell::Cell<usize>,
        taps: Vec<u32>,
    }

    impl App for ListApp {
        type Action = u32;
        fn new(_: &Env) -> Self {
            ListApp { built: Default::default(), taps: vec![] }
        }
        fn view(&self, ui: &mut Ui<u32>) {
            self.built.set(0);
            ui.list("l", Rect::new(0.0, 100.0, 300.0, 400.0), 50.0, 40, |ui, i, r| {
                self.built.set(self.built.get() + 1);
                ui.button(r.inset(2.0), &format!("Row {i}"), ButtonKind::Secondary, i as u32);
            });
        }
        fn update(&mut self, a: u32, _: &mut Cx) {
            self.taps.push(a);
        }
        fn action_id(a: &u32) -> String {
            format!("Row:{a}")
        }
        fn parse_action(id: &str) -> Option<u32> {
            id.strip_prefix("Row:")?.parse().ok()
        }
    }

    fn list_rt() -> Runtime<ListApp> {
        let mut r = Runtime::<ListApp>::new("");
        r.resize(300.0, 600.0, Insets::default());
        r.clock.set(1000);
        r.frame();
        r
    }

    fn texts(r: &mut Runtime<ListApp>) -> Vec<String> {
        let d: serde_json::Value = serde_json::from_str(&r.describe()).unwrap();
        d["texts"].as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect()
    }

    #[test]
    fn a_list_only_builds_the_rows_that_are_visible() {
        let mut r = list_rt();
        r.frame();
        assert_eq!(r.app.built.get(), 8, "400 / 50 rows, not 40");
        r.scroll_to("l", 125.0);
        r.frame();
        assert_eq!(r.app.built.get(), 9, "a row is partly cut at both ends");
    }

    #[test]
    fn dragging_scrolls_by_the_finger_distance_and_is_not_a_tap() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 300.0); // on a row button
        r.pointer(Phase::Move, 150.0, 280.0);
        assert!(r.pressed().is_none(), "the press look goes away once it scrolls");
        r.pointer(Phase::Move, 150.0, 200.0);
        r.pointer(Phase::Up, 150.0, 200.0); // same instant: no fling
        assert_eq!(r.scroll_offset("l"), 100.0);
        assert!(r.app.taps.is_empty());
        assert!(!r.is_animating());
    }

    #[test]
    fn a_drag_with_only_down_and_up_still_scrolls() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 400.0);
        r.pointer(Phase::Up, 150.0, 250.0);
        assert_eq!(r.scroll_offset("l"), 150.0);
        assert!(r.app.taps.is_empty());
    }

    #[test]
    fn small_movement_is_still_a_tap_and_taps_land_on_scrolled_rows() {
        let mut r = list_rt();
        r.scroll_to("l", 200.0);
        r.pointer(Phase::Down, 150.0, 130.0); // content y 230 = row 4
        r.pointer(Phase::Move, 152.0, 133.0);
        r.pointer(Phase::Up, 152.0, 133.0);
        assert_eq!(r.app.taps, vec![4]);
    }

    #[test]
    fn clipped_rows_are_neither_visible_nor_tappable() {
        let mut r = list_rt();
        r.scroll_to("l", 125.0);
        let t = texts(&mut r);
        assert!(!t.contains(&"Row 0".to_string()) && !t.contains(&"Row 1".to_string()), "{t:?}");
        assert!(t.contains(&"Row 2".to_string()), "partly visible still counts");
        // The strip above the list (y < 100) shows a row's top half in the content, but not on screen.
        r.pointer(Phase::Down, 150.0, 90.0);
        r.pointer(Phase::Up, 150.0, 90.0);
        assert!(r.app.taps.is_empty());
        let d: serde_json::Value = serde_json::from_str(&r.describe()).unwrap();
        assert_eq!(d["scrolls"][0]["offset"], 125.0);
        assert_eq!(d["scrolls"][0]["max_offset"], 1600.0);
        assert_eq!(d["scrolls"][0]["content_height"], 2000.0);
        let ids: Vec<&str> = d["actions"].as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap()).collect();
        assert!(!ids.contains(&"Row:0") && ids.contains(&"Row:2"));
    }

    #[test]
    fn scrolling_is_clamped_and_agents_can_jump() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 200.0);
        r.pointer(Phase::Move, 150.0, 400.0); // pulls past the top
        r.pointer(Phase::Up, 150.0, 400.0);
        assert_eq!(r.scroll_offset("l"), 0.0);
        let reply: serde_json::Value = serde_json::from_str(&r.run_command("scroll l bottom")).unwrap();
        assert_eq!(reply["offset"], 1600.0);
        r.run_command("scroll l by -100");
        assert_eq!(r.scroll_offset("l"), 1500.0);
        r.run_command("scroll l 999999");
        assert_eq!(r.scroll_offset("l"), 1600.0);
        assert_eq!(texts(&mut r).last().unwrap(), "Row 39");
        let bad: serde_json::Value = serde_json::from_str(&r.run_command("scroll nope 3")).unwrap();
        assert_eq!(bad["areas"][0], "l");
    }

    #[test]
    fn a_fast_release_flings_and_decays_on_the_rust_clock() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 400.0);
        r.clock.set(1010);
        r.pointer(Phase::Move, 150.0, 360.0);
        r.clock.set(1020);
        r.pointer(Phase::Move, 150.0, 320.0); // 4 pt/ms upward
        r.pointer(Phase::Up, 150.0, 320.0);
        let at_release = r.scroll_offset("l");
        assert_eq!(at_release, 80.0);
        assert!(r.is_animating());
        r.clock.set(1120);
        r.frame();
        let mid = r.scroll_offset("l");
        assert!(mid > at_release + 100.0, "still coasting: {mid}");
        r.clock.skip(60_000);
        r.frame();
        let end = r.scroll_offset("l");
        assert!(end > mid && end < 1600.0, "came to rest before the end: {end}");
        assert!(!r.is_animating());
        assert_eq!(r.scroll_offset("l"), end, "rest is stable");
    }

    #[test]
    fn a_fling_into_the_edge_stops_there() {
        let mut r = list_rt();
        r.scroll_to("l", 1500.0);
        r.pointer(Phase::Down, 150.0, 400.0);
        r.clock.set(1010);
        r.pointer(Phase::Move, 150.0, 350.0);
        r.clock.set(1020);
        r.pointer(Phase::Move, 150.0, 300.0);
        r.pointer(Phase::Up, 150.0, 300.0);
        r.clock.skip(60_000);
        r.frame();
        assert_eq!(r.scroll_offset("l"), 1600.0);
        assert!(!r.is_animating());
    }

    #[test]
    fn touching_a_coasting_list_stops_it_without_tapping() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 400.0);
        r.clock.set(1010);
        r.pointer(Phase::Move, 150.0, 360.0);
        r.clock.set(1020);
        r.pointer(Phase::Move, 150.0, 320.0);
        r.pointer(Phase::Up, 150.0, 320.0);
        r.clock.set(1100);
        r.frame();
        let before = r.scroll_offset("l");
        r.pointer(Phase::Down, 150.0, 300.0);
        r.pointer(Phase::Up, 150.0, 300.0);
        r.clock.skip(60_000);
        r.frame();
        assert_eq!(r.scroll_offset("l"), before, "it stopped where it was touched");
        assert!(r.app.taps.is_empty());
        assert!(!r.is_animating());
    }
}
