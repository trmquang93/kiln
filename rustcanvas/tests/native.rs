//! Phase 1 flow tests for native widgets (`rustcanvas::native`): a `ui.native` call draws a placeholder and
//! registers one slot, one `Role::Native` node and one `describe()["natives"]` entry, all at the same
//! rectangle; inside a scroll area the slot's visible part is clipped like a hit; during a navigation
//! transition the incoming view moves with its screen and the outgoing one goes not-live; rustcanvas drawn
//! inside a live slot is reported as a warning. Everything runs at a normal, a small and a landscape
//! size, through `describe` / `perform` / pointer events, with no device.
use rustcanvas::native::Touch;
use rustcanvas::{App, Cx, Env, Insets, Nav, Runtime, Ui};
use serde_json::{json, Value};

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
            left: 59.0,
            bottom: 21.0,
            right: 59.0,
        },
    ),
];

/// The slot the test app places; its rect is the layout rect the test asserts against.
const SLOT: rustcanvas::Rect = rustcanvas::Rect {
    x: 20.0,
    y: 120.0,
    w: 300.0,
    h: 200.0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    Detail,
    Scrolled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Open,
    Back,
    Scroll,
}

/// A `w`-like builder the app passes to `ui.widget`, so the typed path is exercised too.
struct Map {
    id: String,
    center: (f64, f64),
    touch: Touch,
}

impl Map {
    fn new(id: &str) -> Self {
        Map {
            id: id.into(),
            center: (16.05, 108.2),
            touch: Touch::Native,
        }
    }
}

impl rustcanvas::Widget for Map {
    const NS: &'static str = "maps";
    const KIND: &'static str = "map";
    /// The plugin's own type. An app never sees the JSON envelope.
    type Event = (f64, f64);

    /// The typed parse of a `native.event`: the plugin crate owns the field names.
    fn event(ev: &PluginEvent) -> Option<(f64, f64)> {
        (ev.ns == "maps" && ev.is_native("m", "moved")).then(|| {
            (
                ev.data()["lat"].as_f64().unwrap_or(0.0),
                ev.data()["lon"].as_f64().unwrap_or(0.0),
            )
        })
    }

    fn id(&self) -> &str {
        &self.id
    }

    fn props(&self) -> Value {
        json!({ "center": [self.center.0, self.center.1], "zoom": 12 })
    }

    fn label(&self) -> String {
        format!("Map {}", self.id)
    }

    fn touch(&self) -> Touch {
        self.touch
    }
}

/// The app under test: a map on the home screen, another on a pushed screen, and one inside a scroll
/// area on a third.
struct Maps {
    nav: Nav<Screen>,
    /// RustCanvas drawing inside the live slot: turns the overdraw warning on.
    overdraw: bool,
    /// The map takes the touch (default) or passes it to the canvas below it.
    pass_touch: bool,
}

impl App for Maps {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Maps {
            nav: Nav::new(Screen::Home),
            overdraw: false,
            pass_touch: false,
        }
    }

    fn view(&self, ui: &mut Ui<Act>) {
        self.nav.show(ui, |ui, s| match s {
            Screen::Home => {
                ui.label(
                    "Home",
                    rustcanvas::Rect::new(16.0, 60.0, 200.0, 30.0),
                    20.0,
                    true,
                );
                let mut map = Map::new("h");
                map.touch = if self.pass_touch {
                    Touch::Pass
                } else {
                    Touch::Native
                };
                // A button under the map: unreachable while the map is live (the view keeps the touch),
                // reachable again when the slot is `Touch::Pass`.
                ui.hit_labeled(
                    rustcanvas::Rect::new(120.0, 200.0, 100.0, 44.0),
                    "under the map",
                    Act::Scroll,
                );
                ui.widget(&map, SLOT);
                if self.overdraw {
                    ui.fill(
                        rustcanvas::Rect::new(SLOT.x + 10.0, SLOT.y + 10.0, 40.0, 40.0),
                        0.0,
                        0xFF00FF00,
                    );
                }
                ui.hit(rustcanvas::Rect::new(16.0, 340.0, 120.0, 44.0), Act::Open);
            }
            Screen::Detail => {
                ui.label(
                    "Detail",
                    rustcanvas::Rect::new(16.0, 60.0, 200.0, 30.0),
                    20.0,
                    true,
                );
                ui.native(
                    "d",
                    "maps",
                    "map",
                    rustcanvas::Rect::new(16.0, 100.0, 200.0, 150.0),
                    json!({ "zoom": 3 }),
                    "Detail map",
                    Touch::Native,
                );
                ui.hit(rustcanvas::Rect::new(16.0, 280.0, 120.0, 44.0), Act::Back);
            }
            Screen::Scrolled => {
                ui.label(
                    "Scrolled",
                    rustcanvas::Rect::new(16.0, 60.0, 200.0, 30.0),
                    20.0,
                    true,
                );
                ui.scroll_area(
                    "list",
                    rustcanvas::Rect::new(0.0, 100.0, 393.0, 300.0),
                    900.0,
                    |ui, content| {
                        ui.native(
                            "s",
                            "maps",
                            "map",
                            rustcanvas::Rect::new(16.0, content.y + 40.0, 200.0, 150.0),
                            Value::Null,
                            "Scrolled map",
                            Touch::Native,
                        );
                        ui.hit(
                            rustcanvas::Rect::new(16.0, content.y + 200.0, 120.0, 44.0),
                            Act::Scroll,
                        );
                    },
                );
            }
        });
    }

    fn update(&mut self, action: Act, cx: &mut Cx) {
        match action {
            Act::Open => self.nav.push(Screen::Detail, cx),
            Act::Back => {
                self.nav.pop(cx);
            }
            Act::Scroll => {}
        }
    }

    fn action_id(a: &Act) -> String {
        match a {
            Act::Open => "Open".into(),
            Act::Back => "Back".into(),
            Act::Scroll => "Scroll".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Act> {
        match id {
            "Open" => Some(Act::Open),
            "Back" => Some(Act::Back),
            "Scroll" => Some(Act::Scroll),
            _ => None,
        }
    }

    fn screen(&self) -> String {
        match self.nav.top() {
            Screen::Home => "Home".into(),
            Screen::Detail => "Detail".into(),
            Screen::Scrolled => "Scrolled".into(),
        }
    }
}

fn app(size: usize) -> Runtime<Maps> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::new("");
    rt.resize(w, h, i);
    rt
}

fn ls<A: App>(rt: &mut Runtime<A>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn rect_of(v: &Value) -> [f64; 4] {
    let a = v.as_array().unwrap();
    [
        a[0].as_f64().unwrap(),
        a[1].as_f64().unwrap(),
        a[2].as_f64().unwrap(),
        a[3].as_f64().unwrap(),
    ]
}

#[test]
fn a_native_slot_matches_its_layout_rect_the_frame_and_describe_at_every_size() {
    for size in 0..3 {
        let mut rt = app(size);
        let d = ls(&mut rt);
        let slots = rt.slots();
        assert_eq!(slots.len(), 1, "one native view at size {size}");
        let s = &slots[0];
        assert_eq!(
            (s.id.as_str(), s.ns.as_str(), s.kind.as_str()),
            ("h", "maps", "map")
        );
        assert_eq!(
            [s.x, s.y, s.w, s.h],
            [SLOT.x, SLOT.y, SLOT.w, SLOT.h],
            "the slot is the layout rect"
        );
        assert_eq!(
            [s.vx, s.vy, s.vw, s.vh],
            [SLOT.x, SLOT.y, SLOT.w, SLOT.h],
            "nothing clips it here"
        );
        assert!(s.live && s.interactive && s.alpha == 1.0);
        // describe()["natives"] agrees with the slot, and the node agrees with both.
        let n = &d["natives"][0];
        assert_eq!(n["id"], "h");
        assert_eq!(n["ns"], "maps");
        assert_eq!(n["rect"], json!([20.0, 120.0, 300.0, 200.0]));
        assert_eq!(n["live"], true);
        assert_eq!(n["props"], json!({ "center": [16.05, 108.2], "zoom": 12 }));
        let node = d["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["role"] == "native")
            .expect("a native node");
        assert_eq!(node["label"], "Map h");
        assert_eq!(node["id"], "maps:h");
        assert_eq!(rect_of(&node["rect"]), [20.0, 120.0, 300.0, 200.0]);
        // The placeholder is drawn as ordinary commands: a round rect at the slot plus its label.
        let frame = rt.frame();
        assert!(frame.cmds.iter().any(|c| matches!(c, rustcanvas::DrawCmd::RoundRect { x, y, w, h, .. } if (*x, *y, *w, *h) == (SLOT.x, SLOT.y, SLOT.w, SLOT.h))));
        assert!(
            d["texts"].as_array().unwrap().iter().any(|t| t == "Map h"),
            "the placeholder label is text on screen"
        );
        assert!(
            d.get("native_warnings").is_none(),
            "a slot with nothing drawn inside it is quiet"
        );
    }
}

#[test]
fn a_slot_inside_a_scroll_area_is_clipped_like_a_hit_and_moves_with_the_content() {
    let mut rt = app(0);
    rt.app.nav = Nav::new(Screen::Scrolled);
    let d = ls(&mut rt);
    let n = &d["natives"][0];
    // The area is y 100..400; the slot is at content y 40 -> 140..290, wholly inside.
    assert_eq!(rect_of(&n["rect"]), [16.0, 140.0, 200.0, 150.0]);
    assert_eq!(rect_of(&n["visible"]), [16.0, 140.0, 200.0, 150.0]);
    // Scroll so the top of the slot leaves the area: the slot keeps its layout rect, `visible` is cut.
    rt.scroll_to("list", 100.0);
    let d = ls(&mut rt);
    let n = &d["natives"][0];
    assert_eq!(
        rect_of(&n["rect"]),
        [16.0, 40.0, 200.0, 150.0],
        "the layout rect follows the content"
    );
    assert_eq!(
        rect_of(&n["visible"]),
        [16.0, 100.0, 200.0, 90.0],
        "the visible part is clipped to the area top"
    );
    // Fully out of the area: nothing visible, and the host is told.
    rt.scroll_to("list", 300.0);
    let slots = rt.slots();
    assert_eq!(slots[0].vh, 0.0, "fully scrolled out");
    assert!(
        slots[0].vx + slots[0].vw <= slots[0].vy + 400.0,
        "the visible rect is empty"
    );
    let d = ls(&mut rt);
    assert_eq!(d["natives"][0]["drawn"], false);
}

#[test]
fn during_a_push_the_incoming_view_moves_with_its_screen_and_the_outgoing_one_goes_not_live() {
    let mut rt = app(0);
    rt.clock.set(1000);
    rt.frame();
    // `dispatch` and not `perform`: `perform` settles the clock, which would rewind this transition.
    rt.dispatch(Act::Open);
    // Mid-push: the incoming screen's map slid part-way in, the outgoing screen's view is not live.
    rt.clock.set(1140);
    let frame = rt.frame();
    let incoming = frame
        .natives
        .iter()
        .find(|s| s.id == "d")
        .expect("the incoming view");
    let outgoing = frame
        .natives
        .iter()
        .find(|s| s.id == "h")
        .expect("the outgoing view");
    assert!(
        incoming.rect.x > 16.0 && incoming.rect.x < 393.0,
        "the incoming view slid in from the right: {}",
        incoming.rect.x
    );
    assert!(
        incoming.live && incoming.interactive,
        "the incoming screen is live"
    );
    assert!(
        !outgoing.live && !outgoing.interactive,
        "the outgoing view is not live: its placeholder shows"
    );
    assert!(
        outgoing.visible.w < outgoing.rect.w,
        "and its visible part is cut by the viewport as it slides out"
    );
    // Settled: only the screen on top draws, so only its view is placed, live, at its layout rect.
    rt.clock.set(1400);
    let slots = rt.slots();
    assert_eq!(
        slots.len(),
        1,
        "a settled transition places the top screen's view only"
    );
    assert_eq!((slots[0].id.as_str(), slots[0].x), ("d", 16.0));
    assert!(slots[0].live && slots[0].interactive && slots[0].alpha == 1.0);
    // A pop: the screen coming back is live and slides in from the left; the leaving one is not live.
    rt.clock.set(2000);
    rt.frame();
    rt.dispatch(Act::Back);
    rt.clock.set(2140);
    let slots = rt.slots();
    assert_eq!(
        slots.len(),
        2,
        "both screens place their view during the pop"
    );
    let incoming = slots
        .iter()
        .find(|s| s.id == "h")
        .expect("the screen coming back");
    let leaving = slots
        .iter()
        .find(|s| s.id == "d")
        .expect("the screen leaving");
    assert!(incoming.live, "the screen coming back is live");
    assert!(
        incoming.x < 20.0,
        "and is still partly off to the left: {}",
        incoming.x
    );
    assert!(
        !leaving.live && !leaving.interactive,
        "the leaving view is hidden, its placeholder shows"
    );
}

#[test]
fn rustcanvas_drawn_inside_a_live_slot_is_overdrawn_and_a_live_slot_drops_the_hits_it_covers() {
    let mut rt = app(0);
    rt.app.overdraw = true;
    let d = ls(&mut rt);
    let w = d["native_warnings"]
        .as_array()
        .expect("an overdraw warning");
    assert!(
        w.iter().any(|s| s.as_str().unwrap().contains("overdrawn")),
        "{w:?}"
    );
    assert!(
        w.iter().any(|s| s.as_str().unwrap().contains("'h'")),
        "{w:?}"
    );
    // A hit fully inside a live interactive slot is dropped: the host's view is above the canvas.
    let ids: Vec<&str> = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert!(
        !ids.contains(&"Scroll"),
        "the button under the map is unreachable: {ids:?}"
    );
    let r: Value = serde_json::from_str(&rt.perform("Scroll")).unwrap();
    assert_eq!(r["ok"], false, "and `do` refuses it: {r}");
    // Without the rustcanvas drawing inside the slot, no warning.
    rt.app.overdraw = false;
    let d = ls(&mut rt);
    assert!(d.get("native_warnings").is_none(), "quiet again: {d}");
    // `Touch::Pass`: the view is not interactive, so the touch is the canvas's and the hit is back.
    rt.app.pass_touch = true;
    let d = ls(&mut rt);
    assert_eq!(d["natives"][0]["interactive"], false);
    let ids: Vec<&str> = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&"Scroll"),
        "a `Touch::Pass` view lets the canvas have the tap: {ids:?}"
    );
}

/// The placeholder is what the headless renderer draws (the real view only exists on a device), so a
/// PNG of a screen with a native view shows the round rect at the slot and the widget's label. The
/// PNG is also written to `$RUSTCANVAS_NATIVE_PNG` when that is set, for a human to look at.
#[test]
fn the_placeholder_is_what_the_png_draws_and_the_slot_rect_is_where_the_host_would_put_the_view() {
    let mut rt = app(0);
    rt.set_fonts(
        rustcanvas::FontSource::from_dir(std::path::Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/testdata/fonts"
        )))
        .unwrap(),
    );
    let d = ls(&mut rt);
    let slot = rt.slots().remove(0);
    let img = rt.screenshot(2.0).unwrap();
    let px = |x: f32, y: f32| img.pixel((x * 2.0) as u32, (y * 2.0) as u32);
    // Inside the slot: the placeholder's fill (the theme's card colour), not the page background.
    let inside = px(SLOT.x + SLOT.w / 2.0, SLOT.y + SLOT.h - 8.0);
    let outside = px(SLOT.x + SLOT.w + 20.0, SLOT.y + SLOT.h - 8.0);
    assert_ne!(
        inside, outside,
        "the placeholder is painted where the slot is"
    );
    // The label's ink is inside the slot, and nothing of it leaks outside.
    let ink = |r: rustcanvas::Rect| {
        let mut n = 0;
        for y in (r.y * 2.0) as u32..((r.y + r.h) * 2.0) as u32 {
            for x in (r.x * 2.0) as u32..((r.x + r.w) * 2.0) as u32 {
                if img.pixel(x, y) != outside {
                    n += 1;
                }
            }
        }
        n
    };
    assert!(ink(slot.rect()) > 200, "the placeholder label is drawn");
    assert!(
        d["texts"].as_array().unwrap().iter().any(|t| t == "Map h"),
        "and describe lists it"
    );
    if let Ok(path) = std::env::var("RUSTCANVAS_NATIVE_PNG") {
        std::fs::write(&path, img.to_png().unwrap()).unwrap();
        eprintln!("wrote {path}");
    }
}

// ---- phase 2: the widget channel (calls, events, the fake, the destroy timer) ---------------------------

use rustcanvas::plugin::{Fake, Plugin, PluginCall, PluginEvent, Plugins};
use rustcanvas::Widget;

/// A map plugin: the Rust half of a widget, written the way a third-party crate would write it.
/// `widgets()` is the one line that makes it a widget plugin.
#[derive(Default)]
struct MapPlugin {
    /// `native.props` calls the fake answered.
    pub props_calls: usize,
    /// `native.destroy` calls the fake received.
    pub destroys: usize,
    /// `native.cmd` calls the fake received (the imperative half of the channel).
    pub cmds: Vec<String>,
    /// What the fake view reports as its own state (what the app's `describe` shows through `state`).
    pub last_props: Value,
}

impl Plugin for MapPlugin {
    fn ns(&self) -> &'static str {
        "maps"
    }

    /// The view kinds this plugin provides a native half for.
    fn widgets(&self) -> &'static [&'static str] {
        &["map"]
    }

    /// The headless native half: "create" the view, remember its props, and report it panning on its
    /// own - an event the app sees in `on_host`, exactly as it would from a real MKMapView.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            rustcanvas::plugin::OP_PROPS => {
                self.props_calls += 1;
                self.last_props = call.props();
                fx.native_ready(
                    call,
                    json!({ "center": call.props()["center"], "source": "fake" }),
                );
                let id = call.id();
                fx.emit_native(
                    &id,
                    "moved",
                    json!({ "lat": 16.06, "lon": 108.21, "source": "fake" }),
                );
            }
            rustcanvas::plugin::OP_CMD => self.cmds.push(call.cmd()),
            rustcanvas::plugin::OP_DESTROY => self.destroys += 1,
            _ => {}
        }
    }

    fn state(&self) -> Value {
        json!({ "props_calls": self.props_calls, "destroys": self.destroys, "last": self.last_props })
    }

    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// A widget plugin whose native half cannot create its view.
struct Broken;

impl Plugin for Broken {
    fn ns(&self) -> &'static str {
        "broken"
    }
    fn widgets(&self) -> &'static [&'static str] {
        &["chart"]
    }
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        if call.op == rustcanvas::plugin::OP_PROPS {
            let id = call.id();
            fx.native_failed(&id, "no chart library on this host");
        }
    }
    fn as_any(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// The app under test: a map whose props the user can change, plus a chart slot that may fail.
struct Widgets {
    center: (f64, f64),
    show_map: bool,
    show_chart: bool,
    /// What the app heard from the platform through the typed path.
    pub moves: Vec<(f64, f64)>,
    pub errors: Vec<String>,
}

impl App for Widgets {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Widgets {
            center: (16.05, 108.2),
            show_map: true,
            show_chart: false,
            moves: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn view(&self, ui: &mut Ui<Act>) {
        if self.show_map {
            let map = Map {
                id: "m".into(),
                center: self.center,
                touch: Touch::Native,
            };
            ui.widget(&map, SLOT);
        }
        if self.show_chart {
            ui.native(
                "c",
                "broken",
                "chart",
                rustcanvas::Rect::new(20.0, 400.0, 200.0, 120.0),
                Value::Null,
                "Chart",
                Touch::Native,
            );
        }
        ui.hit(rustcanvas::Rect::new(16.0, 700.0, 120.0, 44.0), Act::Open);
    }

    fn update(&mut self, action: Act, cx: &mut Cx) {
        if action == Act::Open {
            // New center (one more `native.props`) plus an imperative command, in one call.
            self.center = (16.10, 108.30);
            cx.plugin("maps").notify(
                rustcanvas::plugin::OP_CMD,
                json!({ "id": "m", "name": "fit", "bounds": [1, 2, 3, 4] }),
            );
        }
    }

    fn action_id(a: &Act) -> String {
        match a {
            Act::Open => "Open".into(),
            Act::Back => "Back".into(),
            Act::Scroll => "Scroll".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Act> {
        match id {
            "Open" => Some(Act::Open),
            "Back" => Some(Act::Back),
            "Scroll" => Some(Act::Scroll),
            _ => None,
        }
    }

    /// The typed path an app writes: the plugin's own event type, never the JSON envelope.
    fn on_host(&mut self, ev: PluginEvent, _cx: &mut Cx) -> bool {
        if let Some(e) = Map::event(&ev) {
            self.moves.push(e);
            return true;
        }
        if let Some(err) = ev.native_error() {
            self.errors.push(err);
            return true;
        }
        false
    }

    fn plugins() -> Plugins {
        Plugins::none().with(MapPlugin::default()).with(Broken)
    }
}

fn widgets(size: usize) -> Runtime<Widgets> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::<Widgets>::new("");
    rt.resize(w, h, i);
    rt
}

#[test]
fn a_view_created_by_the_fake_answers_native_props_once_and_sends_its_events_to_the_app() {
    for size in 0..3 {
        let mut rt = widgets(size);
        // The first frame creates the view: one `native.props` carrying the widget's own props.
        let d = ls(&mut rt);
        assert_eq!(
            rt.plugin::<MapPlugin>().unwrap().props_calls,
            1,
            "size {size}: one create"
        );
        assert_eq!(
            rt.plugin::<MapPlugin>().unwrap().last_props,
            json!({ "center": [16.05, 108.2], "zoom": 12 })
        );
        // The props travelled in the frame's slot too, so a host and describe agree.
        assert_eq!(
            d["natives"][0]["props"],
            json!({ "center": [16.05, 108.2], "zoom": 12 })
        );
        assert_eq!(d["natives"][0]["status"], "ok");
        // The fake view reported a move: the app heard it as its own type.
        assert_eq!(
            rt.app.moves,
            [(16.06, 108.21)],
            "size {size}: the typed event reached the app"
        );
        // Unchanged props: no further call, however many frames go by.
        for _ in 0..5 {
            rt.frame();
        }
        assert_eq!(
            rt.plugin::<MapPlugin>().unwrap().props_calls,
            1,
            "size {size}: unchanged props cost nothing"
        );
    }
}

#[test]
fn changed_props_send_exactly_one_more_native_props_and_a_command_goes_out_as_native_cmd() {
    let mut rt = widgets(0);
    ls(&mut rt);
    assert_eq!(rt.plugin::<MapPlugin>().unwrap().props_calls, 1);
    // A tap that changes the center: one more props call, and the imperative command with it.
    let ok: Value = serde_json::from_str(&rt.perform("Open")).unwrap();
    assert_eq!(ok["ok"], true, "{ok}");
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().props_calls,
        2,
        "exactly one more"
    );
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().last_props["center"],
        json!([16.10, 108.30])
    );
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().cmds,
        ["fit"],
        "the command went out as native.cmd"
    );
    // The log shows the call round trip an agent reads.
    let names: Vec<String> = rt
        .host_log()
        .iter()
        .filter(|e| e.ns == "maps")
        .map(|e| e.name.clone())
        .collect();
    assert!(
        names
            .iter()
            .filter(|n| n.as_str() == rustcanvas::plugin::OP_PROPS)
            .count()
            == 2,
        "{names:?}"
    );
    assert!(
        names.contains(&rustcanvas::plugin::OP_CMD.to_string()),
        "{names:?}"
    );
    // A frame later with nothing changed: still two.
    rt.frame();
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().props_calls,
        2,
        "and then nothing"
    );
}

#[test]
fn a_view_that_stops_being_drawn_is_destroyed_after_500_ms_of_the_rust_clock() {
    let mut rt = widgets(0);
    rt.clock.set(1000);
    rt.frame();
    assert_eq!(rt.plugin::<MapPlugin>().unwrap().props_calls, 1);
    // The app stops drawing the map: the view is not destroyed at once.
    rt.app.show_map = false;
    rt.clock.set(1100);
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().destroys,
        0,
        "the view is kept for a moment"
    );
    // Drawing it again inside the window cancels the destroy: a re-render never churns views.
    rt.app.show_map = true;
    rt.clock.set(1400);
    rt.frame();
    assert_eq!(rt.plugin::<MapPlugin>().unwrap().destroys, 0);
    // Gone for good, now past the deadline.
    rt.app.show_map = false;
    rt.clock.set(1500);
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().destroys,
        0,
        "the timer starts when it stops being drawn"
    );
    rt.clock.set(1900);
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().destroys,
        0,
        "400 ms: not yet"
    );
    rt.clock.set(2001);
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().destroys,
        1,
        "500 ms after the last frame that drew it"
    );
    // And a view that comes back afterwards is created again, exactly once.
    rt.app.show_map = true;
    rt.clock.set(2100);
    rt.frame();
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().props_calls,
        2,
        "a new view for the new appearance"
    );
    assert_eq!(rt.slots().len(), 1);
}

#[test]
fn a_view_the_native_half_cannot_create_keeps_the_placeholder_and_says_why_in_describe() {
    let mut rt = widgets(0);
    rt.app.show_chart = true;
    let d = ls(&mut rt);
    // The slot is still placed (the placeholder shows) and the error is attached to it.
    let chart = d["natives"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "c")
        .expect("the chart slot");
    assert_eq!(chart["status"], "ok", "the kind is provided by the plugin");
    assert_eq!(chart["error"], "no chart library on this host");
    assert_eq!(
        chart["live"], true,
        "the placeholder stays; only the real view is missing"
    );
    assert_eq!(
        rt.app.errors,
        ["no chart library on this host"],
        "and the app was told"
    );
    // A slot whose plugin is not registered at all (or does not provide the kind) is a wiring mistake
    // an app can see without a device: the placeholder stays and `status` says "unknown".
    let mut rt = unknown_kind();
    let d = ls(&mut rt);
    let n = &d["natives"][0];
    assert_eq!(n["status"], "unknown", "{d}");
    assert_eq!(n["live"], true, "the placeholder is still drawn");
    assert_eq!(
        rt.plugin::<MapPlugin>().unwrap().props_calls,
        0,
        "and no call went out for it"
    );
}

/// An app whose slot names a namespace that has no plugin (and a kind nobody provides).
struct NoPlugin;

impl App for NoPlugin {
    type Action = Act;
    fn new(_: &Env) -> Self {
        NoPlugin
    }
    fn view(&self, ui: &mut Ui<Act>) {
        ui.native(
            "ghost",
            "nowhere",
            "ghost",
            SLOT,
            json!({}),
            "Ghost",
            Touch::Native,
        );
        // A registered plugin, but a kind it does not provide.
        ui.native(
            "wrong",
            "maps",
            "video",
            rustcanvas::Rect::new(20.0, 400.0, 120.0, 80.0),
            Value::Null,
            "Not a map",
            Touch::Native,
        );
    }
    fn update(&mut self, _: Act, _: &mut Cx) {}
    fn action_id(a: &Act) -> String {
        match a {
            Act::Open => "Open".into(),
            Act::Back => "Back".into(),
            Act::Scroll => "Scroll".into(),
        }
    }
    fn parse_action(_: &str) -> Option<Act> {
        None
    }
    fn plugins() -> Plugins {
        Plugins::none().with(MapPlugin::default())
    }
}

fn unknown_kind() -> Runtime<NoPlugin> {
    let mut rt = Runtime::<NoPlugin>::new("");
    rt.resize(393.0, 852.0, Insets::default());
    rt
}
