//! rustcanvas-plugin-battery: the Rust half of the `battery` plugin, an example of a third-party plugin
//! (a crate outside `rustcanvas/`, plus a Swift package and a Gradle module, one version).
//!
//! * `level(cx)` asks for the battery level; the answer arrives in `App::on_host`.
//! * The platform also reports changes on its own (`changed` events), so a screen can follow the battery.
//! * `BatteryEvent::parse(&event)` turns both into a typed value; the JSON envelope never reaches the app.
//! * `fake` plays the native half headless: a phone at 80% that is not charging, until a test or the
//!   reflex CLI says otherwise (`plugin battery set {"percent":15,"charging":false}`).
use rustcanvas::plugin::{Fake, Token};
use rustcanvas::{Cx, Plugin, PluginCall, PluginEvent, Requires};
use serde_json::{json, Value};
use std::any::Any;

/// Namespace of every call and event. Equal to `ns` in `rustcanvas-plugin.toml` and in the Swift and Kotlin halves.
pub const NS: &str = "battery";
/// Wire version. Equal to `api` in `rustcanvas-plugin.toml` and in both native halves; bump it when ops or json change.
pub const API: u32 = 1;

/// Asks the platform for the battery level. The answer is a `BatteryEvent::Level` carrying the returned token.
pub fn level(cx: &mut Cx) -> Token {
    cx.plugin(NS).call("level", json!({}))
}

/// One reading of the battery.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    /// 0 to 100, or `None` when the platform cannot say (the iOS simulator has no battery).
    pub percent: Option<u8>,
    pub charging: bool,
    /// Who measured it: `ios`, `android` or `fake`. Show it, so nobody mistakes a fake for a real value.
    pub source: String,
}

impl Reading {
    /// At or below 20% and not charging.
    pub fn low(&self) -> bool {
        !self.charging && self.percent.is_some_and(|p| p <= 20)
    }

    /// `80%`, `15% (charging)`, `unknown`.
    pub fn label(&self) -> String {
        match (self.percent, self.charging) {
            (None, _) => "unknown".into(),
            (Some(p), true) => format!("{p}% (charging)"),
            (Some(p), false) => format!("{p}%"),
        }
    }

    fn parse(v: &Value) -> Reading {
        Reading {
            percent: v["percent"].as_u64().map(|p| p.min(100) as u8),
            charging: v["charging"].as_bool().unwrap_or(false),
            source: v["source"].as_str().unwrap_or("?").to_string(),
        }
    }
}

/// What this plugin tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum BatteryEvent {
    /// The answer to `level`.
    Level { token: Token, reading: Reading },
    /// The platform noticed a change (level or charging state) on its own.
    Changed(Reading),
}

impl BatteryEvent {
    /// `None` for events of other plugins and for events this plugin does not know.
    pub fn parse(ev: &PluginEvent) -> Option<Self> {
        if ev.ns != NS {
            return None;
        }
        match ev.name.as_str() {
            "reply" => Some(BatteryEvent::Level {
                token: ev.token()?,
                reading: Reading::parse(&ev.value()),
            }),
            "changed" => Some(BatteryEvent::Changed(Reading::parse(&ev.value()))),
            _ => None,
        }
    }
}

/// The plugin. Register it in the app: `Plugins::builtin().with(rustcanvas_plugin_battery::Battery::new())`.
pub struct Battery {
    /// What the fake native half reports.
    fake: Reading,
    /// The last reading the app was told about (shows in `describe()["plugins"]`).
    last: Option<Reading>,
}

impl Battery {
    pub fn new() -> Self {
        Battery {
            fake: Reading {
                percent: Some(80),
                charging: false,
                source: "fake".into(),
            },
            last: None,
        }
    }
}

impl Default for Battery {
    fn default() -> Self {
        Self::new()
    }
}

fn wire(r: &Reading) -> Value {
    json!({ "percent": r.percent, "charging": r.charging, "source": r.source })
}

impl Plugin for Battery {
    fn ns(&self) -> &'static str {
        NS
    }

    fn api(&self) -> u32 {
        API
    }

    /// Optional: an app that cannot get a battery reading (a tablet kiosk) still runs; calls are dropped and logged.
    fn requires(&self) -> Requires {
        Requires {
            rustcanvas_api: 1,
            required: false,
        }
    }

    /// The native half, headless: report `self.fake`.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            "level" => fx.reply(call.token, wire(&self.fake)),
            other => fx.fail(call.token, &format!("unknown op '{other}'")),
        }
    }

    fn on_event(&mut self, ev: &PluginEvent) {
        if let Some(BatteryEvent::Level { reading, .. } | BatteryEvent::Changed(reading)) =
            BatteryEvent::parse(ev)
        {
            self.last = Some(reading);
        }
    }

    fn state(&self) -> Value {
        match &self.last {
            Some(r) => json!({ "last": wire(r) }),
            None => json!({ "last": null }),
        }
    }

    /// Reflex `plugin battery set {"percent":15,"charging":false}`: the phone's battery changed. The fake
    /// reports it from now on and the app hears a `changed` event, as it would from a real device.
    fn agent(&mut self, op: &str, args: &Value, fx: &mut Fake) -> Value {
        match op {
            "set" => {
                self.fake.percent = args["percent"].as_u64().map(|p| p.min(100) as u8);
                self.fake.charging = args["charging"].as_bool().unwrap_or(false);
                fx.emit("changed", wire(&self.fake));
                json!({ "ok": true, "fake": wire(&self.fake) })
            }
            _ => {
                fx.emit(op, args.clone());
                json!({ "emitted": op })
            }
        }
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
