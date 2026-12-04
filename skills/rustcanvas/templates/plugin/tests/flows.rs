//! Flow tests: a test-only app uses the plugin through the same `Runtime` a device runs, on the fake native half.
use __CRATE_IDENT__::{ping, __TYPE__, __TYPE__Event};
use rustcanvas::layout::{column, item};
use rustcanvas::{App, ButtonKind, Cx, Env, Insets, PluginEvent, Plugins, Runtime, Ui};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Ping,
    /// An op the plugin does not have: the answer is a failure, not a hang.
    Nope,
}

/// The smallest app that uses the plugin: a button and a line with the answer.
struct Probe {
    waiting: Option<u64>,
    shown: String,
}

impl App for Probe {
    type Action = Action;

    fn new(_: &Env) -> Self {
        Probe { waiting: None, shown: "no answer yet".into() }
    }

    fn plugins() -> Plugins {
        Plugins::builtin().with(__TYPE__::new())
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let l = column().gap(12.0).child(item("answer").h(32.0)).child(item("ping").h(48.0)).solve(ui.safe.inset(16.0));
        ui.label(&self.shown, l["answer"], 17.0, false);
        ui.button(l["ping"], "Ping", ButtonKind::Primary, Action::Ping);
    }

    fn update(&mut self, a: Action, cx: &mut Cx) {
        match a {
            Action::Ping => self.waiting = Some(ping(cx, "hello")),
            Action::Nope => self.waiting = Some(cx.plugin(__CRATE_IDENT__::NS).call("nope", serde_json::json!({}))),
        }
    }

    fn on_host(&mut self, ev: PluginEvent, _cx: &mut Cx) -> bool {
        if ev.is_fail() && ev.token() == self.waiting {
            self.waiting = None;
            self.shown = ev.error().unwrap_or_default();
            return true;
        }
        match __TYPE__Event::parse(&ev) {
            Some(__TYPE__Event::Pong { token, text, platform }) if Some(token) == self.waiting => {
                self.waiting = None;
                self.shown = format!("{text} ({platform})");
                true
            }
            _ => false,
        }
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        match id {
            "Ping" => Some(Action::Ping),
            "Nope" => Some(Action::Nope),
            _ => None,
        }
    }
}

const SIZES: [(f32, f32); 3] = [(393.0, 852.0), (320.0, 480.0), (852.0, 393.0)];

fn app(size: usize) -> Runtime<Probe> {
    let mut rt = Runtime::new("");
    rt.resize(SIZES[size].0, SIZES[size].1, Insets::default());
    rt
}

fn ls(rt: &mut Runtime<Probe>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

#[test]
fn the_plugin_answers_through_its_fake_at_every_size() {
    for size in 0..3 {
        let mut rt = app(size);
        let r: Value = serde_json::from_str(&rt.perform("Ping")).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        let d = ls(&mut rt); // describe() runs the next frame, which delivers the reply
        assert!(d["texts"].as_array().unwrap().iter().any(|t| t == "hello (fake)"), "{d}");
        let plugin = d["plugins"].as_array().unwrap().iter().find(|p| p["ns"] == "__NS__").unwrap().clone();
        assert_eq!(plugin["status"], "fake");
        assert_eq!(plugin["state"]["pings"], 1);
    }
}

#[test]
fn an_unknown_op_fails_instead_of_hanging() {
    let mut rt = app(0);
    rt.dispatch(Action::Nope);
    let d = ls(&mut rt);
    assert!(d["texts"].as_array().unwrap().iter().any(|t| t == "unknown op 'nope'"), "{d}");
}
