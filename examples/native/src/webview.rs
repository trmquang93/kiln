//! The Rust half of a web view widget plugin, kept inside this example so it needs nothing outside the repository.
//!
//! This is a copy of `src/lib.rs` of the community plugin `rustcanvas-webview` (github.com/trmquang93/rustcanvas-webview,
//! the reference widget plugin). The framework ships no first-party widget; the copy is here so the `NativeLayer` tests
//! of this example run headless. On a device, `bench/scripts/make-rustcanvas-host.sh native` swaps it for the real plugin
//! (Rust + Swift + Kotlin) with `rustcanvas plugin add`.
//!
//! A web view as a native widget (`ui.widget(&Web::new("id").html(..), rect)`).
//!
//! * Rust draws a placeholder and registers the slot; the host puts a `WKWebView` / `android.webkit.WebView` at it.
//! * The page tells the app things with `window.rustcanvas.postMessage(<json value>)`; the app hears `WebEvent::Message`.
//! * Content is **inline html** or a **url on an allow-listed origin**. A navigation anywhere else is blocked and
//!   reported (`WebEvent::Blocked`). There is no bridge to files, storage or the app's data: the only thing a page
//!   can do to the app is `postMessage`, and the app decides what a message means.
//! * `fake` plays the native half headless: it "loads" the page and reports it. The reflex CLI posts a message with
//!   `plugin webview message {"id":"w","data":..}`.
use rustcanvas::native::{Touch, Widget};
use rustcanvas::plugin::{Fake, OP_DESTROY, OP_PROPS};
use rustcanvas::{Plugin, PluginCall, PluginEvent};
use serde_json::{json, Value};
use std::any::Any;

/// Namespace of every call and event. Equal to `ns` in `rustcanvas-plugin.toml` and in the Swift and Kotlin halves.
pub const NS: &str = "webview";
/// Wire version. Equal to `api` in `rustcanvas-plugin.toml` and in both native halves; bump it when ops or json change.
pub const API: u32 = 1;
/// The one view kind this plugin provides.
pub const KIND: &str = "web";

/// A web view the app places: `ui.widget(&Web::new("page").html("<h1>hi</h1>"), rect)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Web {
    id: String,
    html: Option<String>,
    url: Option<String>,
    allow: Vec<String>,
    touch: Touch,
    label: Option<String>,
}

impl Web {
    /// `id` must be unique on screen: it is the handle in every call and event.
    pub fn new(id: &str) -> Self {
        Web {
            id: id.to_string(),
            html: None,
            url: None,
            allow: Vec::new(),
            touch: Touch::Native,
            label: None,
        }
    }

    /// Inline html. It is loaded with no base url, so it cannot reach any origin's cookies or storage.
    pub fn html(mut self, html: &str) -> Self {
        self.html = Some(html.to_string());
        self
    }

    /// A page to load. Its origin (`https://example.com`) must be in `allow`, or nothing loads.
    pub fn url(mut self, url: &str) -> Self {
        self.url = Some(url.to_string());
        self
    }

    /// Origins (`https://example.com`) the page may be on or navigate to. Everything else is blocked.
    pub fn allow(mut self, origins: &[&str]) -> Self {
        self.allow = origins.iter().map(|o| o.to_string()).collect();
        self
    }

    /// Who gets a touch inside the rect (default: the web view).
    pub fn touch_mode(mut self, t: Touch) -> Self {
        self.touch = t;
        self
    }

    /// The placeholder text and accessibility label (default `Web page`).
    pub fn named(mut self, label: &str) -> Self {
        self.label = Some(label.to_string());
        self
    }
}

impl Widget for Web {
    const NS: &'static str = NS;
    const KIND: &'static str = KIND;
    type Event = WebEvent;

    fn id(&self) -> &str {
        &self.id
    }

    fn props(&self) -> Value {
        let mut p = serde_json::Map::new();
        if let Some(h) = &self.html {
            p.insert("html".into(), json!(h));
        }
        if let Some(u) = &self.url {
            p.insert("url".into(), json!(u));
        }
        if !self.allow.is_empty() {
            p.insert("allow".into(), json!(self.allow));
        }
        Value::Object(p)
    }

    fn label(&self) -> String {
        self.label.clone().unwrap_or_else(|| "Web page".to_string())
    }

    fn touch(&self) -> Touch {
        self.touch
    }

    fn event(ev: &PluginEvent) -> Option<WebEvent> {
        WebEvent::parse(ev)
    }
}

/// What a web view tells the app (`App::on_host`): `if let Some(e) = WebEvent::parse(&ev) { .. }`.
#[derive(Clone, Debug, PartialEq)]
pub enum WebEvent {
    /// The page called `window.rustcanvas.postMessage(data)`; `data` is the JSON value it passed.
    Message { id: String, data: Value },
    /// The page finished loading.
    Loaded { id: String },
    /// A navigation to an origin that is not allowed was refused.
    Blocked { id: String, url: String },
}

impl WebEvent {
    /// `None` for events of other plugins and for events this plugin does not know.
    pub fn parse(ev: &PluginEvent) -> Option<WebEvent> {
        if ev.ns != NS || ev.name != rustcanvas::plugin::EV_EVENT {
            return None;
        }
        let id = ev.native_id();
        let data = ev.data();
        match ev.native_name().as_str() {
            "message" => Some(WebEvent::Message { id, data }),
            "loaded" => Some(WebEvent::Loaded { id }),
            "blocked" => Some(WebEvent::Blocked {
                id,
                url: data["url"].as_str().unwrap_or_default().to_string(),
            }),
            _ => None,
        }
    }

    /// The view this event came from.
    pub fn id(&self) -> &str {
        match self {
            WebEvent::Message { id, .. }
            | WebEvent::Loaded { id }
            | WebEvent::Blocked { id, .. } => id,
        }
    }
}

/// The plugin. Register it in the app: `Plugins::builtin().with(rustcanvas_webview::Webview::new())`.
#[derive(Default)]
pub struct Webview {
    /// Views the fake native half "created".
    created: usize,
    /// Views it destroyed.
    destroyed: usize,
}

impl Webview {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Plugin for Webview {
    fn ns(&self) -> &'static str {
        NS
    }

    fn api(&self) -> u32 {
        API
    }

    fn widgets(&self) -> &'static [&'static str] {
        &[KIND]
    }

    /// The native half, headless: a page "loads" and says so.
    fn fake(&mut self, call: &PluginCall, fx: &mut Fake) {
        match call.op.as_str() {
            OP_PROPS => {
                self.created += 1;
                let id = call.id();
                fx.native_ready(call, json!({ "source": "fake", "props": call.props() }));
                fx.emit_native(&id, "loaded", Value::Null);
            }
            OP_DESTROY => self.destroyed += 1,
            _ => {}
        }
    }

    fn state(&self) -> Value {
        json!({ "created": self.created, "destroyed": self.destroyed })
    }

    /// Reflex `plugin webview message {"id":"w","data":{"tap":1}}`: the page posted a message. Any other op
    /// becomes the event of that name (`loaded`, `blocked`) for the view in `id`.
    fn agent(&mut self, op: &str, args: &Value, fx: &mut Fake) -> Value {
        let id = args["id"].as_str().unwrap_or_default().to_string();
        fx.emit_native(&id, op, args["data"].clone());
        json!({ "ok": true, "emitted": op, "id": id })
    }

    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}
