//! Flow tests: a test-only app places the widget through the same `Runtime` a device runs, on the fake native half.
//! Covers the builder's props, the slot at three sizes, a tap reaching app state (the agent path and the queue transport
//! a host uses), props that change only when the app changes them, and the events the plugin ignores.
use __CRATE_IDENT__::{__WIDGET__, __WIDGET__Event, __TYPE__};
use rustcanvas::layout::{column, item};
use rustcanvas::native::{Touch, Widget};
use rustcanvas::plugin::{PluginCall, Transport, EV_EVENT};
use rustcanvas::{App, ButtonKind, Cx, Env, Insets, Plugin, PluginEvent, Plugins, Runtime, Ui};
use serde_json::{json, Value};

const SIZES: [(f32, f32); 3] = [(393.0, 852.0), (320.0, 480.0), (852.0, 393.0)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    /// Changes the text the view shows: the one thing that must produce a new `native.props`.
    Rename,
}

/// The smallest app that uses the plugin: the view and what it reported.
struct Probe {
    text: String,
    taps: Vec<u32>,
}

impl App for Probe {
    type Action = Action;

    fn new(_: &Env) -> Self {
        Probe { text: "Tap me".into(), taps: Vec::new() }
    }

    fn plugins() -> Plugins {
        Plugins::none().with(__TYPE__::new())
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let l = column().gap(12.0).child(item("rename").h(48.0)).child(item("view").h(120.0)).solve(ui.safe.inset(16.0));
        ui.button(l["rename"], "Rename", ButtonKind::Primary, Action::Rename);
        ui.widget(&__WIDGET__::new("v").text(&self.text), l["view"]);
    }

    fn update(&mut self, a: Action, _: &mut Cx) {
        match a {
            Action::Rename => self.text = "Renamed".into(),
        }
    }

    fn on_host(&mut self, ev: PluginEvent, _: &mut Cx) -> bool {
        match __WIDGET__::event(&ev) {
            Some(__WIDGET__Event::Tapped { count, .. }) => self.taps.push(count),
            None => return false,
        }
        true
    }

    fn state(&self) -> Value {
        json!({ "taps": self.taps })
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        match id {
            "Rename" => Some(Action::Rename),
            _ => None,
        }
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
fn the_builder_sends_the_text_as_props_and_labels_the_placeholder() {
    assert_eq!(__WIDGET__::new("a").text("Hi").props(), json!({ "text": "Hi" }));
    assert_eq!(__WIDGET__::new("a").text("Hi").label(), "Hi");
    assert_eq!(__WIDGET__::new("a").text("Hi").named("Greeting").label(), "Greeting");
    assert_eq!(__WIDGET__::new("a").touch(), Touch::Native);
    assert_eq!(__WIDGET__::new("a").touch_mode(Touch::Pass).touch(), Touch::Pass);
}

#[test]
fn the_view_is_one_slot_of_the_plugins_kind_at_every_size() {
    for size in 0..3 {
        let mut rt = app(size);
        let d = ls(&mut rt);
        assert_eq!(d["natives"].as_array().unwrap().len(), 1, "size {size}: {d}");
        let n = &d["natives"][0];
        assert_eq!((n["ns"].as_str(), n["kind"].as_str(), n["status"].as_str()), (Some(__CRATE_IDENT__::NS), Some(__CRATE_IDENT__::KIND), Some("ok")), "size {size}: {n}");
        assert_eq!(n["props"], json!({ "text": "Tap me" }));
        assert_eq!(n["interactive"], true, "a widget owns its touches by default");
        assert_eq!(rt.plugin::<__TYPE__>().unwrap().state()["props_calls"], 1);
    }
}

#[test]
fn a_tap_reaches_the_app_through_the_agent_command() {
    let mut rt = app(0);
    ls(&mut rt);
    let out = rt.run_command(r#"plugin __NS__ tapped {"id":"v"}"#);
    assert!(out.contains("\"ok\":true"), "{out}");
    let d = ls(&mut rt);
    assert_eq!(d["state"]["taps"], json!([1]));
    rt.run_command(r#"plugin __NS__ tapped {"id":"v"}"#);
    assert_eq!(ls(&mut rt)["state"]["taps"], json!([1, 2]));
}

#[test]
fn props_are_sent_once_and_again_only_when_the_app_changes_them() {
    let mut rt = app(0);
    rt.set_transport(Transport::Queue);
    rt.register_native(vec![rustcanvas::NativeDecl { ns: "__NS__".into(), api: 1 }]);
    rt.frame();
    let calls = rt.take_calls();
    let names: Vec<String> = calls.iter().map(|c: &PluginCall| format!("{}.{}", c.ns, c.op)).collect();
    assert_eq!(names, ["__NS__.native.props"], "{names:?}");
    let first: Value = serde_json::from_str(&calls[0].json).unwrap();
    assert_eq!((first["id"].as_str(), first["kind"].as_str()), (Some("v"), Some("__KIND__")));
    assert_eq!(first["props"], json!({ "text": "Tap me" }));
    for _ in 0..5 {
        rt.frame();
    }
    assert!(rt.take_calls().is_empty(), "unchanged props cost no further call");
    rt.perform("Rename");
    rt.frame();
    let again = rt.take_calls();
    assert_eq!(again.len(), 1, "one changed prop, one call");
    assert_eq!(again[0].props(), json!({ "text": "Renamed" }));
    // the view was tapped: the host delivers one `native.event`
    rt.deliver(vec![PluginEvent { ns: "__NS__".into(), name: EV_EVENT.into(), json: r#"{"id":"v","event":"tapped","data":{"count":3}}"#.into(), bytes: vec![] }]);
    rt.frame();
    assert_eq!(rt.app.taps, [3]);
}

#[test]
fn events_of_other_plugins_and_unknown_names_are_ignored() {
    let ev = |ns: &str, name: &str, event: &str| PluginEvent { ns: ns.into(), name: name.into(), json: format!(r#"{{"id":"v","event":"{event}","data":{{"count":1}}}}"#), bytes: vec![] };
    assert_eq!(__WIDGET__Event::parse(&ev("other", EV_EVENT, "tapped")), None);
    assert_eq!(__WIDGET__Event::parse(&ev("__NS__", "reply", "tapped")), None);
    assert_eq!(__WIDGET__Event::parse(&ev("__NS__", EV_EVENT, "zoomed")), None);
    assert_eq!(__WIDGET__Event::parse(&ev("__NS__", EV_EVENT, "tapped")), Some(__WIDGET__Event::Tapped { id: "v".into(), count: 1 }));
}
