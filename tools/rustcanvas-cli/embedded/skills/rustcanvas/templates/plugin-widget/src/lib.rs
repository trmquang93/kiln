//! __NAME__: the Rust half of the `__NS__` widget plugin. It provides one native view kind, `__KIND__`.
//!
//! * `__WIDGET__` is the builder the app places: `ui.widget(&__WIDGET__::new("id").text("Hello"), rect)`. Rust draws a placeholder
//!   and registers the slot; the host puts the real view (see `ios/` and `android/`) at it, above the canvas.
//! * `__WIDGET__Event::parse(&ev)` is what the view tells the app (`App::on_host`): here `Tapped`.
//! * `__TYPE__` is the `Plugin` the app registers (`.with(__CRATE_IDENT__::__TYPE__::new())`, which `rustcanvas plugin add` does for you).
//!   `widgets()` names the kinds its native half provides; `fake` plays that native half headless, so `cargo test` and the
//!   reflex CLI need no device (`plugin __NS__ tapped {"id":"v"}` taps the fake view).
use rustcanvas::native::{Touch, Widget};
use rustcanvas::plugin::{Fake, OP_CMD, OP_DESTROY, OP_PROPS};
use rustcanvas::{Plugin, PluginCall, PluginEvent, Requires};
use serde_json::{json, Value};
use std::any::Any;

/// Namespace of every call and event. Equal to `ns` in `rustcanvas-plugin.toml` and in the Swift and Kotlin halves.
pub const NS: &str = "__NS__";
/// Wire version. Equal to `api` in `rustcanvas-plugin.toml` and in both native halves; bump it when ops or json change.
pub const API: u32 = 1;
/// The view kind this plugin provides. Equal to `[[widget]] kind` in `rustcanvas-plugin.toml` and to the `kind` the Swift and
/// Kotlin `makeWidget` answer.
pub const KIND: &str = "__KIND__";

/// The view the app places: `ui.widget(&__WIDGET__::new("v").text("Tap me"), rect)`.
#[derive(Clone, Debug, PartialEq)]
pub struct __WIDGET__ {
    id: String,
    text: String,
    touch: Touch,
    label: Option<String>,
}

impl __WIDGET__ {
    /// `id` must be unique on screen: it is the handle in every call and event.
    pub fn new(id: &str) -> Self {
        __WIDGET__ { id: id.to_string(), text: String::new(), touch: Touch::Native, label: None }
    }

    /// What the view shows (a property: changing it sends one `native.props`, an unchanged one sends nothing).
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Who gets a touch inside the rect (default: the view).
    pub fn touch_mode(mut self, t: Touch) -> Self {
        self.touch = t;
        self
    }

    /// The placeholder text and accessibility label (default: the text).
    pub fn named(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }
}

impl Widget for __WIDGET__ {
    const NS: &'static str = NS;
    const KIND: &'static str = KIND;
    type Event = __WIDGET__Event;

    fn id(&self) -> &str {
        &self.id
    }

    /// The properties the native half receives (`update(props)`). Name them once, here.
    fn props(&self) -> Value {
        json!({ "text": self.text })
    }

    fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| self.text.clone())
    }

    fn touch(&self) -> Touch {
        self.touch
    }

    fn event(ev: &PluginEvent) -> Option<__WIDGET__Event> {
        __WIDGET__Event::parse(ev)
    }
}

/// What the view tells the app (`App::on_host`): `if let Some(e) = __WIDGET__::event(&ev) { .. }`.
#[derive(Clone, Debug, PartialEq)]
pub enum __WIDGET__Event {
    /// The user tapped the view; `count` is how many taps it has seen.
    Tapped { id: String, count: u32 },
}

impl __WIDGET__Event {
    /// `None` for events of other plugins and for events this plugin does not know.
    pub fn parse(ev: &PluginEvent) -> Option<__WIDGET__Event> {
        if ev.ns != NS || ev.name != rustcanvas::plugin::EV_EVENT {
            return None;
        }
        let id = ev.native_id();
        match ev.native_name().as_str() {
            "tapped" => Some(__WIDGET__Event::Tapped { id, count: ev.data()["count"].as_u64().unwrap_or(0) as u32 }),
            _ => None,
        }
    }

    /// The view this event came from.
    pub fn id(&self) -> &str {
        match self {
            __WIDGET__Event::Tapped { id, .. } => id,
        }
    }
}

/// The plugin. Register it in the app: `Plugins::builtin().with(__CRATE_IDENT__::__TYPE__::new())`.
#[derive(Default)]
pub struct __TYPE__ {
    /// `native.props` calls the fake native half got (the first creates the view, later ones update it).
    props_calls: usize,
    /// Views it destroyed.
    destroyed: usize,
    /// Taps the fake views reported.
    taps: u32,
}

impl __TYPE__ {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Plugin for __TYPE__ {
    fn ns(&self) -> &'static str {
        NS
    }

    fn api(&self) -> u32 {
        API
    }

    /// The one line that makes this a widget plugin: the kinds its native half provides.
    fn widgets(&self) -> &'static [&'static str] {
        &[KIND]
    }

    /// A required plugin without its native half stops the app on an error screen that says how to fix it.
    /// Make it optional (`required: false`) when the app can live without it: the placeholder stays.
    fn requires(&self) -> Requires {
        Requires { rustcanvas_api: 1, required: true }
    }

    /// The native half, headless: a view "is created" and says what it shows. Label it (`source: "fake"`) so a fake value
    /// is never mistaken for a real one.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            OP_PROPS => {
                self.props_calls += 1;
                fx.native_ready(call, json!({ "source": "fake", "props": call.props() }));
            }
            OP_CMD => {} // imperative commands (`call.cmd()`), none yet
            OP_DESTROY => self.destroyed += 1,
            _ => {}
        }
    }

    fn state(&self) -> Value {
        json!({ "props_calls": self.props_calls, "destroyed": self.destroyed, "taps": self.taps })
    }

    /// Reflex `plugin __NS__ tapped {"id":"v"}`: a person tapped the view `id`. Any op becomes the event of that name.
    fn agent(&mut self, op: &str, args: &Value, fx: &mut Fake) -> Value {
        let id = args["id"].as_str().unwrap_or_default().to_string();
        let mut data = args["data"].clone();
        if op == "tapped" {
            self.taps += 1;
            data = json!({ "count": self.taps });
        }
        fx.emit_native(&id, op, data);
        json!({ "ok": true, "emitted": op, "id": id })
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
