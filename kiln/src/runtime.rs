//! Runs an `App`: owns size, clock, pointer tracking, keyboard focus, scroll positions and
//! animation state. Hosts talk to this (through the `host!` bindings) and nothing else.
use crate::anim::Clock;
use crate::app::{App, Cx, Env};
use crate::draw::{Dir, DrawCmd, Input, Key, Phase};
use crate::geom::{Insets, Rect};
use crate::theme::Theme;
use crate::a11y::Node;
use crate::ui::{Axis, FieldInfo, Hit, ScrollInfo, Target, Ui};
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
/// Rubber band: pulling `d` points past an end moves the content `dim * (1 - 1 / (d * c / dim + 1))`.
const BAND_C: f32 = 0.55;
/// Bounce spring (critically damped): natural frequency per ms. About 450 ms to rest.
const SPRING_W: f32 = 0.02;
/// The bounce is at rest within this distance (points) and speed (points per ms) of the edge.
const SPRING_REST_POS: f32 = 0.25;
const SPRING_REST_V: f32 = 0.01;

pub struct Frame<A> {
    pub cmds: Vec<DrawCmd>,
    pub hits: Vec<Hit<A>>,
    pub nodes: Vec<Node<A>>,
    pub fields: Vec<FieldInfo>,
    pub scrolls: Vec<ScrollInfo>,
}

/// A scroll gesture that has started (the touch moved past the slop along an area's axis).
struct Active {
    id: String,
    axis: Axis,
    /// Finger position along the axis, and the unbanded offset, at touch-down.
    anchor_pos: f32,
    anchor_raw: f32,
}

struct Drag<A> {
    start: (f32, f32),
    target: Option<Hit<A>>,
    current: (f32, f32),
    /// Scroll areas under the finger at touch-down, innermost first.
    areas: Vec<(String, Axis)>,
    active: Option<Active>,
    /// Recent (time, x, y) samples, for the fling velocity.
    samples: Vec<(u64, f32, f32)>,
}

/// What an area looks like to the scroll math (learned from the last frame).
#[derive(Clone, Copy)]
struct AreaGeom {
    max: f32,
    view: f32,
}

/// Content motion after release. A pure function of time, so tests and agents can fast-forward it.
/// Times are f64 ms so a fling can hand over to the bounce at its exact edge-crossing instant.
#[derive(Clone, Copy, Debug)]
enum Motion {
    /// Coasting with decaying velocity `v` (points per ms, in offset direction).
    Fling { start: f64, from: f32, v: f32 },
    /// Critically damped spring back to `edge`: `x0` is the displacement from it, `v0` the speed.
    Spring { start: f64, edge: f32, x0: f32, v0: f32 },
}

fn spring_at(x0: f32, v0: f32, dt: f32) -> (f32, f32) {
    let (w, b) = (SPRING_W, v0 + SPRING_W * x0);
    let e = (-w * dt).exp();
    ((x0 + b * dt) * e, (v0 - w * b * dt) * e)
}

/// Milliseconds until a bounce starting at (`x0`, `v0`) is at rest.
fn spring_rest(x0: f32, v0: f32) -> f64 {
    let mut t = 0.0;
    while t < 4000.0 {
        let (x, v) = spring_at(x0, v0, t);
        if x.abs() < SPRING_REST_POS && v.abs() < SPRING_REST_V {
            break;
        }
        t += 8.0;
    }
    t as f64
}

impl Motion {
    /// Where a fling meets an end: (ms after the start, edge, displacement past it, speed there).
    fn crossing(start_from: f32, v: f32, max: f32) -> Option<(f64, f32, f32, f32)> {
        if v == 0.0 {
            return None;
        }
        let edge = if v > 0.0 { max } else { 0.0 };
        let dist = edge - start_from;
        if (v > 0.0 && dist <= 0.0) || (v < 0.0 && dist >= 0.0) {
            return Some((0.0, edge, -dist, v));
        }
        let arg = 1.0 - dist * FLING_K / v;
        (arg > 0.0).then(|| {
            let dt = -(arg.ln() / FLING_K);
            (dt as f64, edge, 0.0, v * (-FLING_K * dt).exp())
        })
    }

    fn fling_rest(v: f32) -> f64 {
        ((v.abs() / FLING_STOP).ln() / FLING_K).max(0.0) as f64
    }

    /// The position at `now` and the motion still in progress (None once at rest).
    fn at(self, now: u64, max: f32) -> (f32, Option<Motion>) {
        self.at_ms(now as f64, max)
    }

    fn at_ms(self, now: f64, max: f32) -> (f32, Option<Motion>) {
        match self {
            Motion::Fling { start, from, v } => {
                let dt = (now - start).max(0.0);
                match Motion::crossing(from, v, max) {
                    Some((tc, edge, x0, vc)) if dt >= tc => Motion::Spring { start: start + tc, edge, x0, v0: vc }.at_ms(now, max),
                    _ if dt >= Motion::fling_rest(v) => (from + v / FLING_K * (1.0 - (-FLING_K * dt as f32).exp()), None),
                    _ => (from + v / FLING_K * (1.0 - (-FLING_K * dt as f32).exp()), Some(self)),
                }
            }
            Motion::Spring { start, edge, x0, v0 } => {
                let dt = (now - start).max(0.0);
                if dt >= spring_rest(x0, v0) {
                    return (edge, None);
                }
                (edge + spring_at(x0, v0, dt as f32).0, Some(self))
            }
        }
    }

    /// When the motion is at rest (ms on the clock).
    fn end(self, max: f32) -> u64 {
        let t = match self {
            Motion::Fling { start, from, v } => match Motion::crossing(from, v, max) {
                Some((tc, _, x0, vc)) => start + tc + spring_rest(x0, vc),
                None => start + Motion::fling_rest(v),
            },
            Motion::Spring { start, x0, v0, .. } => start + spring_rest(x0, v0),
        };
        t.ceil() as u64
    }
}

/// Offset to show for a raw (finger-space) offset: past an end it resists like a rubber band.
fn band(raw: f32, max: f32, dim: f32) -> f32 {
    let rubber = |d: f32| if dim <= 0.0 { 0.0 } else { dim * (1.0 - 1.0 / (d * BAND_C / dim + 1.0)) };
    if raw < 0.0 {
        -rubber(-raw)
    } else if raw > max {
        max + rubber(raw - max)
    } else {
        raw
    }
}

/// Inverse of `band`.
fn unband(shown: f32, max: f32, dim: f32) -> f32 {
    let unrubber = |s: f32| if dim <= 0.0 { 0.0 } else { dim / BAND_C * s / (dim - s.min(dim * 0.999)) };
    if shown < 0.0 {
        -unrubber(-shown)
    } else if shown > max {
        max + unrubber(shown - max)
    } else {
        shown
    }
}

/// How much the shown offset moves per point of finger movement at this raw offset.
fn band_slope(raw: f32, max: f32, dim: f32) -> f32 {
    let past = if raw < 0.0 { -raw } else { (raw - max).max(0.0) };
    if dim <= 0.0 {
        return 1.0;
    }
    let u = past * BAND_C / dim + 1.0;
    1.0 / (u * u)
}

#[derive(Default)]
struct ScrollState {
    /// Shown offset when nothing moves it (past an end only mid-drag; frames clamp it otherwise).
    offset: f32,
    motion: Option<Motion>,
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
    /// Extent of each scroll area, learned from the last frame.
    geoms: HashMap<String, AreaGeom>,
    /// Measures, wraps and shapes this app's text (see `text`).
    pub(crate) text: std::sync::Arc<crate::text::TextEngine>,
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
            geoms: HashMap::new(),
            text: std::sync::Arc::new(crate::text::TextEngine::for_app::<A>()),
        }
    }

    /// Measure and shape text with these font files from now on (a host that bundles the project's
    /// font passes it here). False, changing nothing, if they are not readable fonts.
    pub fn set_fonts(&mut self, source: crate::text::FontSource) -> bool {
        match crate::text::TextEngine::new(source) {
            Ok(engine) => {
                self.text = std::sync::Arc::new(engine);
                true
            }
            Err(_) => false,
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

    fn geom(&self, id: &str) -> AreaGeom {
        self.geoms.get(id).copied().unwrap_or(AreaGeom { max: f32::MAX, view: 0.0 })
    }

    /// Current scroll offset of an area, as drawn: coasting and bounce included, so it is a little
    /// outside `0..=max` while the user pulls past an end or the bounce settles.
    pub fn scroll_offset(&self, id: &str) -> f32 {
        let Some(s) = self.scrolls.get(id) else { return 0.0 };
        match s.motion {
            Some(m) => m.at(self.now(), self.geom(id).max).0,
            None => s.offset,
        }
    }

    /// Jumps to an offset (clamped, no bounce) and stops any motion. Used by agents.
    pub fn scroll_to(&mut self, id: &str, offset: f32) {
        let o = offset.clamp(0.0, self.geom(id).max);
        let s = self.scrolls.entry(id.to_string()).or_default();
        s.offset = o;
        s.motion = None;
    }

    /// Stops a coasting or bouncing area where it is. True if it was moving.
    fn stop_motion(&mut self, id: &str) -> bool {
        let o = self.scroll_offset(id);
        match self.scrolls.get_mut(id) {
            Some(s) if s.motion.is_some() => {
                s.offset = o;
                s.motion = None;
                true
            }
            _ => false,
        }
    }

    /// The finger lifted (or the touch was cancelled) after scrolling `id`, moving at `v` points per
    /// ms in offset direction: coast if it is inside its range, bounce back if it is past an end.
    fn release_scroll(&mut self, id: &str, v: f32) {
        let (g, now) = (self.geom(id), self.now());
        let shown = self.scroll_offset(id);
        let motion = if shown < 0.0 || shown > g.max {
            let edge = if shown < 0.0 { 0.0 } else { g.max };
            // The content moves slower than the finger while it is banded.
            let slope = band_slope(unband(shown, g.max, g.view), g.max, g.view);
            Some(Motion::Spring { start: now as f64, edge, x0: shown - edge, v0: v * slope })
        } else if v.abs() >= FLING_START {
            Some(Motion::Fling { start: now as f64, from: shown, v })
        } else {
            None
        };
        let s = self.scrolls.entry(id.to_string()).or_default();
        s.offset = shown;
        s.motion = motion;
        if let Some(m) = motion {
            self.busy_until = self.busy_until.max(m.end(g.max));
        }
    }

    /// Wheel / trackpad scrolling at (`x`, `y`): `dx` / `dy` are points to move the content toward its
    /// end (positive `dy` scrolls down, positive `dx` scrolls right; a host with "natural" scrolling
    /// flips the sign before calling). Moves the innermost area under the pointer that scrolls that
    /// way. It stops any coast, clamps at the ends and does not bounce (trackpads send their own
    /// momentum as more events). True if something moved.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        let frame = self.frame();
        let mut moved = false;
        for (axis, delta) in [(Axis::Vertical, dy), (Axis::Horizontal, dx)] {
            if delta == 0.0 || !delta.is_finite() {
                continue;
            }
            let Some(area) = frame.scrolls.iter().find(|s| s.axis == axis && s.max_offset() > 0.0 && s.rect.contains(x, y)) else { continue };
            let before = self.scroll_offset(&area.id);
            self.scroll_to(&area.id, before + delta);
            moved |= self.scroll_offset(&area.id) != before;
        }
        moved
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
        let _text = crate::text::enter(&self.text);
        self.app.view(&mut ui);
        self.busy_until = self.busy_until.max(ui.busy_until);

        // Learn the scroll extents, then settle motion that has ended and clamp areas at rest.
        for s in &ui.scrolls {
            self.geoms.insert(s.id.clone(), AreaGeom { max: s.max_offset(), view: s.viewport_len() });
        }
        let dragged = self.drag.as_ref().and_then(|d| d.active.as_ref()).map(|a| a.id.as_str());
        let mut until = 0;
        for (id, st) in self.scrolls.iter_mut() {
            let max = self.geoms.get(id).map_or(f32::MAX, |g| g.max);
            match st.motion {
                Some(m) => match m.at(now, max) {
                    (at, Some(m)) => {
                        st.offset = at;
                        until = until.max(m.end(max));
                    }
                    (at, None) => {
                        st.offset = at.clamp(0.0, max);
                        st.motion = None;
                    }
                },
                None if dragged != Some(id.as_str()) => st.offset = st.offset.clamp(0.0, max),
                None => {}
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
        if d.active.is_some() {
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
                // Areas under the finger, innermost first (a nested area is recorded before its parent).
                let areas: Vec<(String, Axis)> = frame.scrolls.iter().filter(|s| s.rect.contains(x, y)).map(|s| (s.id.clone(), s.axis)).collect();
                // Touching a coasting or bouncing list stops it, and that touch is not a tap.
                let mut stopped = false;
                for (id, _) in &areas {
                    stopped |= self.stop_motion(id);
                }
                if stopped {
                    target = None;
                }
                let pressed = target.is_some() || stopped;
                self.drag = Some(Drag { start: (x, y), target, current: (x, y), areas, active: None, samples: vec![(self.now(), x, y)] });
                pressed
            }
            Phase::Move => {
                let before = self.pressed();
                let now = self.now();
                let Some(d) = self.drag.as_mut() else { return false };
                d.current = (x, y);
                if d.active.is_none() {
                    // The first movement past the slop picks the area: the innermost one that scrolls
                    // the way the finger is going (so a vertical drag on a horizontal strip still
                    // scrolls the page behind it).
                    let (dx, dy) = (x - d.start.0, y - d.start.1);
                    let axis = if dy.abs() >= dx.abs() { Axis::Vertical } else { Axis::Horizontal };
                    if dx.abs().max(dy.abs()) > TOUCH_SLOP {
                        let found = d.areas.iter().find(|(id, a)| *a == axis && self.geoms.get(id).is_some_and(|g| g.max > 0.0)).cloned();
                        if let Some((id, axis)) = found {
                            let anchor_pos = if axis == Axis::Vertical { d.start.1 } else { d.start.0 };
                            let g = self.geoms.get(&id).copied().unwrap_or(AreaGeom { max: f32::MAX, view: 0.0 });
                            let shown = self.scrolls.get(&id).map_or(0.0, |s| s.offset);
                            d.active = Some(Active { id, axis, anchor_pos, anchor_raw: unband(shown, g.max, g.view) });
                        }
                    }
                }
                let Some(a) = d.active.as_ref() else { return before != self.pressed() };
                d.samples.push((now, x, y));
                d.samples.retain(|(t, _, _)| now.saturating_sub(*t) <= 100);
                let pos = if a.axis == Axis::Vertical { y } else { x };
                // Fingers move up to scroll down: the content follows the finger, past the ends with resistance.
                let g = self.geoms.get(&a.id).copied().unwrap_or(AreaGeom { max: f32::MAX, view: 0.0 });
                let shown = band(a.anchor_raw - (pos - a.anchor_pos), g.max, g.view);
                let id = a.id.clone();
                let s = self.scrolls.entry(id).or_default();
                s.offset = shown;
                s.motion = None;
                true
            }
            Phase::Up => {
                // Some hosts and synthetic drags deliver only down and up: treat the jump as a move first.
                if self.drag.as_ref().is_some_and(|d| d.current != (x, y)) {
                    self.pointer(Phase::Move, x, y);
                }
                let Some(d) = self.drag.take() else { return false };
                if let Some(a) = &d.active {
                    let now = self.now();
                    let at = |s: &(u64, f32, f32)| if a.axis == Axis::Vertical { s.2 } else { s.1 };
                    let first = d.samples.first().copied().unwrap_or((now, x, y));
                    let dt = now.saturating_sub(first.0) as f32;
                    let pos = if a.axis == Axis::Vertical { y } else { x };
                    // Content velocity is opposite to the finger's.
                    let v = if dt >= 1.0 { (-(pos - at(&first)) / dt).clamp(-FLING_MAX, FLING_MAX) } else { 0.0 };
                    self.release_scroll(&a.id, v);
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
                let Some(d) = self.drag.take() else { return false };
                if let Some(a) = &d.active {
                    self.release_scroll(&a.id, 0.0);
                }
                d.target.is_some() || d.active.is_some()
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
        r.pointer(Phase::Move, 150.0, 400.0); // pulls past the top (rubber band)
        r.pointer(Phase::Up, 150.0, 400.0);
        assert!(r.scroll_offset("l") < 0.0, "it bounces back instead of snapping");
        r.settle();
        r.frame();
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

    /// Drags the list's finger from `y0` to `y1` over 20 ms (two moves), then lifts: the release
    /// speed is (y0 - y1) / 20 points per ms in offset direction.
    fn flick(r: &mut Runtime<ListApp>, y0: f32, y1: f32) {
        let t = r.now();
        r.pointer(Phase::Down, 150.0, y0);
        r.clock.set(t + 10);
        r.pointer(Phase::Move, 150.0, (y0 + y1) / 2.0);
        r.clock.set(t + 20);
        r.pointer(Phase::Move, 150.0, y1);
        r.pointer(Phase::Up, 150.0, y1);
    }

    #[test]
    fn pulling_past_the_top_resists_and_release_springs_back_on_the_rust_clock() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 200.0);
        r.pointer(Phase::Move, 150.0, 300.0); // 100 pt of finger
        let pulled = r.scroll_offset("l");
        assert!(pulled < -30.0 && pulled > -100.0, "resists: {pulled}");
        r.pointer(Phase::Move, 150.0, 500.0); // 300 pt of finger
        assert!(r.scroll_offset("l") > -400.0 && r.scroll_offset("l") < pulled, "keeps giving, ever less");
        // What is drawn agrees: the first row sits below the list's top edge by the pull.
        let f = r.frame();
        assert!((f.scrolls[0].offset - r.scroll_offset("l")).abs() < 1e-3);
        let first = f.hits.iter().find(|h| h.action() == Some(&0)).unwrap();
        assert!((first.rect.y - (100.0 - r.scroll_offset("l") + 2.0)).abs() < 1e-3);
        r.pointer(Phase::Up, 150.0, 500.0);
        assert!(r.is_animating());
        let start = r.scroll_offset("l");
        r.clock.skip(100);
        let mid = r.scroll_offset("l");
        assert!(mid < 0.0 && mid > start, "on its way back: {start} -> {mid}");
        r.clock.skip(1000);
        r.frame();
        assert_eq!(r.scroll_offset("l"), 0.0);
        assert!(!r.is_animating());
    }

    #[test]
    fn a_fling_into_the_end_overshoots_a_little_and_settles_exactly_on_it() {
        let mut r = list_rt();
        r.scroll_to("l", 1500.0);
        flick(&mut r, 400.0, 320.0); // 4 pt/ms toward the end
        let mut peak = 0.0f32;
        for _ in 0..200 {
            r.clock.skip(8);
            r.frame();
            peak = peak.max(r.scroll_offset("l"));
        }
        assert!(peak > 1600.0 + 5.0 && peak < 1600.0 + 120.0, "bounced past the end by {}", peak - 1600.0);
        assert_eq!(r.scroll_offset("l"), 1600.0);
        assert!(!r.is_animating());
    }

    #[test]
    fn the_bounce_is_the_same_whatever_the_frame_rate() {
        let run = |step: u64| {
            let mut r = list_rt();
            r.scroll_to("l", 1500.0);
            flick(&mut r, 400.0, 320.0);
            let t0 = r.now();
            let mut samples = Vec::new();
            for target in [40u64, 120, 240, 400, 600] {
                while r.now() - t0 < target {
                    r.clock.skip(step);
                    r.frame();
                }
                samples.push((r.now() - t0, r.scroll_offset("l")));
            }
            samples
        };
        let (a, b) = (run(8), run(1));
        for (x, y) in a.iter().zip(&b) {
            assert_eq!(x.0, y.0);
            assert!((x.1 - y.1).abs() < 0.01, "{x:?} vs {y:?}");
        }
        assert_eq!(a.last().unwrap().1, 1600.0);
    }

    #[test]
    fn touching_a_bouncing_list_catches_it_where_it_is() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 200.0);
        r.pointer(Phase::Move, 150.0, 400.0);
        r.pointer(Phase::Up, 150.0, 400.0);
        r.clock.skip(60);
        r.frame();
        let held = r.scroll_offset("l");
        assert!(held < 0.0);
        r.pointer(Phase::Down, 150.0, 300.0);
        assert_eq!(r.scroll_offset("l"), held, "no jump when the finger lands");
        r.pointer(Phase::Up, 150.0, 300.0);
        assert!(r.app.taps.is_empty(), "catching it is not a tap");
    }

    #[test]
    fn a_cancelled_pull_still_springs_back() {
        let mut r = list_rt();
        r.pointer(Phase::Down, 150.0, 200.0);
        r.pointer(Phase::Move, 150.0, 400.0);
        assert!(r.pointer(Phase::Cancel, 0.0, 0.0));
        assert!(r.is_animating());
        r.clock.skip(1000);
        r.frame();
        assert_eq!(r.scroll_offset("l"), 0.0);
    }

    #[test]
    fn wheel_scrolls_the_area_under_the_pointer_and_clamps_without_bouncing() {
        let mut r = list_rt();
        assert!(r.wheel(150.0, 300.0, 0.0, 120.0));
        assert_eq!(r.scroll_offset("l"), 120.0);
        assert!(!r.wheel(150.0, 50.0, 0.0, 120.0), "outside the list");
        assert_eq!(r.scroll_offset("l"), 120.0);
        assert!(!r.wheel(150.0, 300.0, 50.0, 0.0), "a vertical list ignores sideways wheel");
        r.wheel(150.0, 300.0, 0.0, -5000.0);
        assert_eq!(r.scroll_offset("l"), 0.0);
        assert!(!r.wheel(150.0, 300.0, 0.0, -10.0), "already at the top");
        assert!(!r.is_animating());
        let reply: serde_json::Value = serde_json::from_str(&r.run_command("wheel 150 300 0 60")).unwrap();
        assert_eq!((reply["ok"].clone(), reply["changed"].clone()), (true.into(), true.into()));
        assert_eq!(r.scroll_offset("l"), 60.0);
    }

    /// A 300 pt wide strip of ten 60 pt chips (content 600, max offset 300) over a vertical list.
    struct StripApp {
        taps: Vec<u32>,
    }

    impl App for StripApp {
        type Action = u32;
        fn new(_: &Env) -> Self {
            StripApp { taps: vec![] }
        }
        fn view(&self, ui: &mut Ui<u32>) {
            ui.list("page", Rect::new(0.0, 0.0, 300.0, 600.0), 100.0, 20, |ui, i, r| {
                if i == 1 {
                    ui.hscroll_area("strip", Rect::new(r.x, r.y, r.w, 50.0), 600.0, |ui, c| {
                        for k in 0..10 {
                            ui.button(Rect::new(c.x + k as f32 * 60.0, c.y, 56.0, 50.0), &format!("Chip {k}"), ButtonKind::Secondary, 100 + k);
                        }
                    });
                }
            });
        }
        fn update(&mut self, a: u32, _: &mut Cx) {
            self.taps.push(a);
        }
        fn action_id(a: &u32) -> String {
            format!("T:{a}")
        }
        fn parse_action(id: &str) -> Option<u32> {
            id.strip_prefix("T:")?.parse().ok()
        }
    }

    fn strip_rt() -> Runtime<StripApp> {
        let mut r = Runtime::<StripApp>::new("");
        r.resize(300.0, 600.0, Insets::default());
        r.clock.set(1000);
        r.frame();
        r
    }

    #[test]
    fn a_horizontal_area_scrolls_sideways_and_hit_tests_where_it_draws() {
        let mut r = strip_rt();
        let f = r.frame();
        let strip = f.scrolls.iter().find(|s| s.id == "strip").unwrap();
        assert_eq!((strip.axis, strip.max_offset(), strip.viewport_len(), strip.content_len), (Axis::Horizontal, 300.0, 300.0, 600.0));
        r.pointer(Phase::Down, 250.0, 125.0); // on chip 4 (x 240..296)
        r.pointer(Phase::Move, 200.0, 126.0);
        r.pointer(Phase::Move, 100.0, 126.0);
        r.pointer(Phase::Up, 100.0, 126.0);
        assert_eq!(r.scroll_offset("strip"), 150.0);
        assert_eq!(r.scroll_offset("page"), 0.0, "a sideways drag does not move the page");
        assert!(r.app.taps.is_empty(), "a drag is not a tap");
        // Chip 4 (x 90..146 now, it was 240..296) is tappable there; the first chip is scrolled out.
        r.pointer(Phase::Down, 100.0, 125.0);
        r.pointer(Phase::Up, 100.0, 125.0);
        assert_eq!(r.app.taps, vec![104]);
        let ids: Vec<u32> = r.frame().hits.iter().filter_map(|h| h.action().copied()).filter(|a| *a >= 100).collect();
        assert_eq!(ids, vec![102, 103, 104, 105, 106, 107], "chip 2 is half cut at the left edge, chips 0 1 8 9 are out of view");
    }

    #[test]
    fn a_vertical_drag_on_a_horizontal_strip_scrolls_the_page_behind_it() {
        let mut r = strip_rt();
        r.pointer(Phase::Down, 150.0, 125.0);
        r.pointer(Phase::Move, 151.0, 80.0);
        r.pointer(Phase::Move, 152.0, 25.0);
        r.pointer(Phase::Up, 152.0, 25.0);
        assert_eq!(r.scroll_offset("page"), 100.0);
        assert_eq!(r.scroll_offset("strip"), 0.0);
    }

    #[test]
    fn a_horizontal_area_bounces_at_its_ends_and_takes_wheel_dx() {
        let mut r = strip_rt();
        r.pointer(Phase::Down, 100.0, 125.0);
        r.pointer(Phase::Move, 200.0, 125.0); // pulls the start edge right
        assert!(r.scroll_offset("strip") < -20.0);
        r.pointer(Phase::Up, 200.0, 125.0);
        r.clock.skip(1000);
        r.frame();
        assert_eq!(r.scroll_offset("strip"), 0.0);
        assert!(r.wheel(100.0, 125.0, 80.0, 0.0));
        assert_eq!(r.scroll_offset("strip"), 80.0);
        assert!(!r.wheel(100.0, 125.0, 0.0, 0.0));
        assert!(r.wheel(100.0, 125.0, 0.0, 70.0), "dy on a strip falls through to the page");
        assert_eq!((r.scroll_offset("strip"), r.scroll_offset("page")), (80.0, 70.0));
        let d: serde_json::Value = serde_json::from_str(&r.describe()).unwrap();
        let strip = d["scrolls"].as_array().unwrap().iter().find(|s| s["id"] == "strip").unwrap().clone();
        assert_eq!((strip["axis"].clone(), strip["max_offset"].clone(), strip["content_size"].clone()), ("horizontal".into(), 300.0.into(), 600.0.into()));
        assert!(strip.get("content_height").is_none());
    }
}
