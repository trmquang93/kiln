//! Flow tests: a test-only app places a web view through the same `Runtime` a device runs, on the fake native half.
//! Covers the builder's props, the slot at three sizes, a page message changing app state (the agent path and the
//! queue transport a host uses), and the events the plugin ignores.
use rustcanvas::layout::{column, item};
use rustcanvas::native::Touch;
use rustcanvas::plugin::{PluginCall, Transport, EV_EVENT};
use rustcanvas::{App, Cx, Env, Insets, Plugin, PluginEvent, Plugins, Runtime, Ui};
use rustcanvas_webview::{Web, WebEvent, Webview};
use serde_json::{json, Value};

const SIZES: [(f32, f32); 3] = [(393.0, 852.0), (320.0, 480.0), (852.0, 393.0)];
const HTML: &str = "<p>hi</p><button onclick='rustcanvas.postMessage({n:1})'>go</button>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {}

/// The smallest app that uses the plugin: a web view and what the page told it.
struct Probe {
    messages: Vec<Value>,
    loaded: u32,
    blocked: Vec<String>,
}

impl App for Probe {
    type Action = Action;

    fn new(_: &Env) -> Self {
        Probe {
            messages: Vec::new(),
            loaded: 0,
            blocked: Vec::new(),
        }
    }

    fn plugins() -> Plugins {
        Plugins::none().with(Webview::new())
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let l = column()
            .gap(12.0)
            .child(item("title").h(32.0))
            .child(item("web").h(200.0))
            .solve(ui.safe.inset(16.0));
        ui.label("Web", l["title"], 20.0, true);
        ui.widget(&Web::new("w").html(HTML).named("A page"), l["web"]);
    }

    fn update(&mut self, a: Action, _: &mut Cx) {
        match a {}
    }

    fn on_host(&mut self, ev: PluginEvent, _: &mut Cx) -> bool {
        match WebEvent::parse(&ev) {
            Some(WebEvent::Message { data, .. }) => self.messages.push(data),
            Some(WebEvent::Loaded { .. }) => self.loaded += 1,
            Some(WebEvent::Blocked { url, .. }) => self.blocked.push(url),
            None => return false,
        }
        true
    }

    fn state(&self) -> Value {
        json!({ "messages": self.messages, "loaded": self.loaded, "blocked": self.blocked })
    }

    fn action_id(a: &Action) -> String {
        match *a {}
    }

    fn parse_action(_: &str) -> Option<Action> {
        None
    }
}

fn app(size: usize) -> Runtime<Probe> {
    let mut rt = Runtime::new("");
    rt.resize(SIZES[size].0, SIZES[size].1, Insets::default());
    rt
}

fn ls(rt: &mut Runtime<Probe>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

#[test]
fn the_builder_sends_html_url_and_allowed_origins_as_props_and_nothing_else() {
    use rustcanvas::native::Widget;
    assert_eq!(
        Web::new("a").html("<b>x</b>").props(),
        json!({ "html": "<b>x</b>" })
    );
    let p = Web::new("a")
        .url("https://example.com/x")
        .allow(&["https://example.com"])
        .props();
    assert_eq!(
        p,
        json!({ "url": "https://example.com/x", "allow": ["https://example.com"] })
    );
    assert_eq!(
        Web::new("a").props(),
        json!({}),
        "an empty view sends no keys"
    );
    assert_eq!(Web::new("a").touch_mode(Touch::Pass).touch(), Touch::Pass);
    assert_eq!(Web::new("a").label(), "Web page");
    assert_eq!(Web::new("a").named("Terms").label(), "Terms");
}

#[test]
fn a_web_view_is_one_slot_of_kind_web_and_the_fake_page_loads_at_every_size() {
    for size in 0..3 {
        let mut rt = app(size);
        let d = ls(&mut rt);
        let n = &d["natives"][0];
        assert_eq!(
            (n["ns"].as_str(), n["kind"].as_str(), n["status"].as_str()),
            (Some("webview"), Some("web"), Some("ok")),
            "size {size}: {n}"
        );
        assert_eq!(n["props"], json!({ "html": HTML }));
        assert_eq!(
            n["interactive"], true,
            "a web view owns its touches by default"
        );
        assert_eq!(
            d["state"]["loaded"], 1,
            "size {size}: the fake native half reported `loaded`"
        );
        assert_eq!(rt.plugin::<Webview>().unwrap().state()["created"], 1);
    }
}

#[test]
fn a_page_message_reaches_the_app_through_the_agent_command() {
    let mut rt = app(0);
    ls(&mut rt);
    let out = rt.run_command(r#"plugin webview message {"id":"w","data":{"n":1}}"#);
    assert!(out.contains("\"ok\":true"), "{out}");
    let d = ls(&mut rt);
    assert_eq!(d["state"]["messages"], json!([{ "n": 1 }]));
    let out = rt
        .run_command(r#"plugin webview blocked {"id":"w","data":{"url":"https://evil.example"}}"#);
    assert!(out.contains("blocked"), "{out}");
    assert_eq!(
        ls(&mut rt)["state"]["blocked"],
        json!(["https://evil.example"])
    );
}

#[test]
fn on_a_host_the_view_is_created_once_by_native_props_and_a_message_comes_back_as_a_native_event() {
    let mut rt = app(0);
    rt.set_transport(Transport::Queue);
    rt.register_native(vec![rustcanvas::NativeDecl {
        ns: "webview".into(),
        api: 1,
    }]);
    rt.frame();
    let calls = rt.take_calls();
    let names: Vec<String> = calls
        .iter()
        .map(|c: &PluginCall| format!("{}.{}", c.ns, c.op))
        .collect();
    assert_eq!(names, ["webview.native.props"], "{names:?}");
    let props: Value = serde_json::from_str(&calls[0].json).unwrap();
    assert_eq!(
        (props["id"].as_str(), props["kind"].as_str()),
        (Some("w"), Some("web"))
    );
    assert_eq!(props["props"]["html"], HTML);
    for _ in 0..5 {
        rt.frame();
    }
    assert!(
        rt.take_calls().is_empty(),
        "an unchanged page costs no further call"
    );
    // The page posts a message: the host delivers one `native.event`.
    rt.deliver(vec![PluginEvent {
        ns: "webview".into(),
        name: EV_EVENT.into(),
        json: r#"{"id":"w","event":"message","data":{"tap":true}}"#.into(),
        bytes: vec![],
    }]);
    rt.frame();
    assert_eq!(rt.app.messages, [json!({ "tap": true })]);
}

#[test]
fn events_of_other_plugins_and_unknown_names_are_ignored() {
    let ev = |ns: &str, name: &str, event: &str| PluginEvent {
        ns: ns.into(),
        name: name.into(),
        json: format!(r#"{{"id":"w","event":"{event}","data":null}}"#),
        bytes: vec![],
    };
    assert_eq!(WebEvent::parse(&ev("maps", EV_EVENT, "message")), None);
    assert_eq!(WebEvent::parse(&ev("webview", "reply", "message")), None);
    assert_eq!(WebEvent::parse(&ev("webview", EV_EVENT, "zoomed")), None);
    assert_eq!(
        WebEvent::parse(&ev("webview", EV_EVENT, "loaded")),
        Some(WebEvent::Loaded { id: "w".into() })
    );
}
