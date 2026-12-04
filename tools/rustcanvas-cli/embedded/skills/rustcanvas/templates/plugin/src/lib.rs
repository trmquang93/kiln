//! __NAME__: the Rust half of the `__NS__` plugin.
//!
//! * `__TYPE__` is the `Plugin` the app registers (`.with(__CRATE_IDENT__::__TYPE__::new())`, which `rustcanvas plugin add` does for you).
//! * `ping(cx, text)` and `__TYPE__Event::parse(&event)` are the typed API: they hide the JSON envelope from the app.
//! * `fake` plays the native half headless, so `cargo test` and the reflex CLI need no device.
use rustcanvas::plugin::{Fake, Token};
use rustcanvas::{Cx, Plugin, PluginCall, PluginEvent, Requires};
use serde_json::{json, Value};
use std::any::Any;

/// Namespace of every call and event. Equal to `ns` in `rustcanvas-plugin.toml` and in the Swift and Kotlin halves.
pub const NS: &str = "__NS__";
/// Wire version. Equal to `api` in `rustcanvas-plugin.toml` and in both native halves; bump it when ops or json change.
pub const API: u32 = 1;

/// Asks the platform to echo `text`. The answer arrives in `App::on_host` as a `reply` event carrying the returned token;
/// read it with `__TYPE__Event::parse`.
pub fn ping(cx: &mut Cx, text: &str) -> Token {
    cx.plugin(NS).call("ping", json!({ "text": text }))
}

/// What this plugin tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum __TYPE__Event {
    /// The answer to `ping`: the same text and who answered (`ios`, `android` or `fake`).
    Pong { token: Token, text: String, platform: String },
}

impl __TYPE__Event {
    /// `None` for events of other plugins and for events this plugin does not know.
    pub fn parse(ev: &PluginEvent) -> Option<Self> {
        if ev.ns != NS {
            return None;
        }
        let v = ev.value();
        match ev.name.as_str() {
            "reply" => Some(__TYPE__Event::Pong {
                token: ev.token()?,
                text: v["text"].as_str()?.to_string(),
                platform: v["platform"].as_str().unwrap_or("?").to_string(),
            }),
            _ => None,
        }
    }
}

/// The plugin. Register it in the app: `Plugins::builtin().with(__CRATE_IDENT__::__TYPE__::new())`.
#[derive(Default)]
pub struct __TYPE__ {
    /// Pings seen so far (shows in `describe()["plugins"]`).
    pings: u32,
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

    /// A required plugin without its native half stops the app on an error screen that says how to fix it.
    /// Make it optional (`required: false`) when the app can live without it: calls are then dropped and logged.
    fn requires(&self) -> Requires {
        Requires { rustcanvas_api: 1, required: true }
    }

    /// The native half, headless: answer every call the way the Swift and Kotlin halves do.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            "ping" => {
                self.pings += 1;
                fx.reply(call.token, json!({ "text": call.value()["text"], "platform": "fake" }));
            }
            other => fx.fail(call.token, &format!("unknown op '{other}'")),
        }
    }

    fn state(&self) -> Value {
        json!({ "pings": self.pings })
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
