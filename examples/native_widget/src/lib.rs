//! A native view (a "map") placed by a rustcanvas app, plus the widget plugin that provides it.
//!
//! This is the phase-2 proof app and the device test of the widget channel:
//!
//! * `MapPlugin` is the Rust half a plugin crate would ship: `ns`, `api`, `widgets()` (the view kinds
//!   its native half provides) and the `fake` that plays that native half headless.
//! * The screen places the view with `ui.native(..)` (the typed `ui.widget(&Map::new(..), rect)` path
//!   is exercised by `rustcanvas/tests/native.rs`) and shows what the view reports back, so a screenshot
//!   proves the whole round trip: create (`native.props`) -> the view speaks (`native.event`) -> the
//!   app shows the new center.
//! * The buttons make the two other kinds of traffic visible: a new center (one more `native.props`)
//!   and an imperative command (`native.cmd`).
//!
//! Hosts: `rustcanvas::host!(NativeDemo)` generates the Swift / Kotlin surface. The reference hosts log every
//! take, call and deliver, so the device log is the evidence (`docs/testing-guide.md`).
use rustcanvas::layout::{column, item, row};
use rustcanvas::plugin::{Fake, PluginCall, OP_CMD, OP_DESTROY, OP_PROPS};
use rustcanvas::{App, ButtonKind, Cx, Env, Plugin, PluginEvent, Plugins, Ui};
use serde_json::{json, Value};
use std::any::Any;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A new center: the props change, so the host gets exactly one more `native.props`.
    Recenter,
    /// An imperative command: `native.cmd` (`fit`), the same envelope as every other plugin call.
    Fit,
    /// The view leaves the screen; `native.destroy` follows 500 ms later.
    Hide,
    Show,
}

/// The Rust half of the `maps` widget plugin: two view kinds, one fake native half.
#[derive(Default)]
pub struct Maps {
    pub props_calls: usize,
    pub destroys: usize,
    pub cmds: Vec<String>,
}

impl Plugin for Maps {
    fn ns(&self) -> &'static str {
        "maps"
    }

    /// The view kinds this plugin's native half provides. A kind not listed here is a wiring mistake
    /// the app can see (`describe()["natives"][i]["status"] == "unknown"`).
    fn widgets(&self) -> &'static [&'static str] {
        &["map"]
    }

    /// The native half, in process: "create" the view, keep its props, and report it panning - the
    /// event a real MKMapView / GoogleMap would send once the user moves it.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            OP_PROPS => {
                self.props_calls += 1;
                let id = call.id();
                fx.native_ready(
                    call,
                    json!({ "center": call.props()["center"], "source": "fake" }),
                );
                fx.emit_native(
                    &id,
                    "moved",
                    json!({ "lat": 16.06, "lon": 108.21, "source": "fake" }),
                );
            }
            OP_CMD => self.cmds.push(call.cmd()),
            OP_DESTROY => self.destroys += 1,
            _ => {}
        }
    }

    fn state(&self) -> Value {
        json!({ "props_calls": self.props_calls, "destroys": self.destroys, "cmds": self.cmds })
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

/// The typed side of the widget, the way a plugin crate would expose it: the JSON never reaches the app.
pub struct Map;

impl Map {
    /// `Some((lat, lon))` when this event is the `moved` of the view `id`.
    pub fn moved(ev: &PluginEvent, id: &str) -> Option<(f64, f64)> {
        (ev.ns == "maps" && ev.is_native(id, "moved")).then(|| {
            (
                ev.data()["lat"].as_f64().unwrap_or(0.0),
                ev.data()["lon"].as_f64().unwrap_or(0.0),
            )
        })
    }
}

pub struct NativeDemo {
    pub center: (f64, f64),
    /// The app heard the view settle here (the evidence a device run is checked against).
    pub status: String,
    pub moves: usize,
    /// Is the view on screen at all? (off = the destroy path).
    pub shown: bool,
    /// Every plugin event, `ns.name`, in order.
    pub seen: Vec<String>,
}

impl App for NativeDemo {
    type Action = Action;

    fn new(_: &Env) -> Self {
        NativeDemo {
            center: (16.05, 108.2),
            status: "Ready".into(),
            moves: 0,
            shown: true,
            seen: Vec::new(),
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let btn = |n: &'static str| item(n).grow(1.0);
        // A scroll area, so the view (and every button) is reachable at the landscape size too.
        let area = ui.safe.inset(16.0);
        ui.scroll_area("page", area, 560.0, |ui, content| {
            let l = column()
                .gap(10.0)
                .child(item("title").h(36.0))
                .child(item("status").h(48.0))
                .child(
                    row()
                        .h(48.0)
                        .gap(10.0)
                        .child(btn("recenter"))
                        .child(btn("fit")),
                )
                .child(
                    row()
                        .h(48.0)
                        .gap(10.0)
                        .child(btn("hide"))
                        .child(btn("show")),
                )
                .child(item("map").h(200.0))
                .solve(content);
            ui.label("Native widget", l["title"], 24.0, true);
            ui.paragraph(&self.status, l["status"], 15.0, ui.theme.muted);
            ui.button(
                l["recenter"],
                "Recenter",
                ButtonKind::Primary,
                Action::Recenter,
            );
            ui.button(l["fit"], "Fit", ButtonKind::Secondary, Action::Fit);
            ui.button(l["hide"], "Hide", ButtonKind::Secondary, Action::Hide);
            ui.button(l["show"], "Show", ButtonKind::Secondary, Action::Show);
            if self.shown {
                // The whole point: one call places the view, registers the node and the slot.
                let label = format!("Map {:.2},{:.2}", self.center.0, self.center.1);
                ui.native(
                    "m",
                    "maps",
                    "map",
                    l["map"],
                    json!({ "center": [self.center.0, self.center.1], "zoom": 12 }),
                    &label,
                    rustcanvas::Touch::Native,
                );
            }
        });
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Recenter => {
                self.center = (self.center.0 + 0.01, self.center.1 + 0.01);
                self.status = format!("Recentre {:.2},{:.2}", self.center.0, self.center.1);
            }
            Action::Fit => {
                cx.plugin("maps").notify(
                    OP_CMD,
                    json!({ "id": "m", "name": "fit", "bounds": [1.0, 2.0, 3.0, 4.0] }),
                );
                self.status = "Asked the view to fit".into();
            }
            Action::Hide => {
                self.shown = false;
                self.status = "View off screen (destroyed 500 ms later)".into();
            }
            Action::Show => {
                self.shown = true;
                self.status = "View back on screen".into();
            }
        }
    }

    fn on_host(&mut self, ev: PluginEvent, _cx: &mut Cx) -> bool {
        self.seen.push(format!("{}.{}", ev.ns, ev.name));
        if let Some((lat, lon)) = Map::moved(&ev, "m") {
            self.center = (lat, lon);
            self.moves += 1;
            self.status = format!("Map moved {lat:.2},{lon:.2}");
            return true;
        }
        false
    }

    /// The plugins this app uses. The marker is where `rustcanvas plugin add` appends `.with(..)` lines
    /// (and it tells `add-plugin-kit.sh` this app already has its registration point).
    fn plugins() -> Plugins {
        Plugins::none().with(Maps::default())
        // rustcanvas:plugins
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        Some(match id.trim().to_lowercase().as_str() {
            "recenter" => Action::Recenter,
            "fit" => Action::Fit,
            "hide" => Action::Hide,
            "show" => Action::Show,
            _ => return None,
        })
    }

    fn state(&self) -> Value {
        json!({ "center": [self.center.0, self.center.1], "status": self.status, "moves": self.moves, "shown": self.shown, "seen": self.seen })
    }
}

rustcanvas::host!(NativeDemo);
