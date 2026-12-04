//! Flow tests: a test-only app shows the battery, through the same `Runtime` a device runs, on the fake native half.
use rustcanvas::layout::{column, item};
use rustcanvas::{App, ButtonKind, Cx, Env, Insets, PluginEvent, Plugins, Runtime, Ui};
use rustcanvas_plugin_battery::{level, Battery, BatteryEvent, Reading};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Refresh,
}

/// The smallest app that uses the plugin: a line with the battery, a warning when it is low, and a refresh button.
struct Probe {
    waiting: Option<u64>,
    reading: Option<Reading>,
    changes: u32,
}

impl App for Probe {
    type Action = Action;

    fn new(_: &Env) -> Self {
        Probe {
            waiting: None,
            reading: None,
            changes: 0,
        }
    }

    fn plugins() -> Plugins {
        Plugins::builtin().with(Battery::new())
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let l = column()
            .gap(12.0)
            .child(item("level").h(32.0))
            .child(item("warn").h(24.0))
            .child(item("refresh").h(48.0))
            .solve(ui.safe.inset(16.0));
        let text = match &self.reading {
            Some(r) => format!("Battery {} ({})", r.label(), r.source),
            None => "Battery: asking".to_string(),
        };
        ui.label(&text, l["level"], 20.0, true);
        if self.reading.as_ref().is_some_and(Reading::low) {
            ui.muted("Battery low", l["warn"], 15.0);
        }
        ui.button(
            l["refresh"],
            "Refresh",
            ButtonKind::Primary,
            Action::Refresh,
        );
    }

    fn update(&mut self, a: Action, cx: &mut Cx) {
        match a {
            Action::Refresh => self.waiting = Some(level(cx)),
        }
    }

    fn on_host(&mut self, ev: PluginEvent, _cx: &mut Cx) -> bool {
        match BatteryEvent::parse(&ev) {
            Some(BatteryEvent::Level { token, reading }) if Some(token) == self.waiting => {
                self.waiting = None;
                self.reading = Some(reading);
                true
            }
            Some(BatteryEvent::Changed(reading)) => {
                self.changes += 1;
                self.reading = Some(reading);
                true
            }
            _ => false,
        }
    }

    fn state(&self) -> Value {
        serde_json::json!({ "reading": self.reading.as_ref().map(Reading::label), "changes": self.changes })
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        (id == "Refresh").then_some(Action::Refresh)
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

fn texts(d: &Value) -> Vec<String> {
    d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect()
}

fn command(rt: &mut Runtime<Probe>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap()
}

#[test]
fn battery_the_fake_reports_80_percent_labelled_as_fake_at_every_size() {
    for size in 0..3 {
        let mut rt = app(size);
        assert!(texts(&ls(&mut rt)).contains(&"Battery: asking".to_string()));
        assert_eq!(command(&mut rt, "do Refresh")["ok"], true);
        let d = ls(&mut rt); // describe() runs the next frame, which delivers the reply
        assert!(texts(&d).contains(&"Battery 80% (fake)".to_string()), "{d}");
        assert!(!texts(&d).contains(&"Battery low".to_string()));
        let plugin = d["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["ns"] == "battery")
            .unwrap()
            .clone();
        assert_eq!(
            (
                plugin["status"].clone(),
                plugin["state"]["last"]["percent"].clone()
            ),
            ("fake".into(), 80.into())
        );
    }
}

#[test]
fn battery_a_change_the_platform_reports_reaches_the_app_without_asking() {
    let mut rt = app(0);
    let r = command(
        &mut rt,
        r#"plugin battery set {"percent":15,"charging":false}"#,
    );
    assert_eq!(r["ok"], true, "{r}");
    let d = ls(&mut rt);
    assert!(texts(&d).contains(&"Battery 15% (fake)".to_string()), "{d}");
    assert!(
        texts(&d).contains(&"Battery low".to_string()),
        "low battery warning"
    );
    assert_eq!(d["state"]["changes"], 1);
    // charging clears the warning
    command(
        &mut rt,
        r#"plugin battery set {"percent":15,"charging":true}"#,
    );
    let d = ls(&mut rt);
    assert!(
        texts(&d).contains(&"Battery 15% (charging) (fake)".to_string())
            && !texts(&d).contains(&"Battery low".to_string()),
        "{d}"
    );
}

#[test]
fn battery_a_refresh_after_a_change_reads_the_new_value() {
    let mut rt = app(1);
    command(
        &mut rt,
        r#"plugin battery set {"percent":42,"charging":false}"#,
    );
    command(&mut rt, "do Refresh");
    assert!(texts(&ls(&mut rt)).contains(&"Battery 42% (fake)".to_string()));
}

#[test]
fn battery_unknown_percent_is_shown_as_unknown_not_as_zero() {
    let mut rt = app(2);
    command(&mut rt, r#"plugin battery set {"charging":false}"#);
    let d = ls(&mut rt);
    assert!(
        texts(&d).contains(&"Battery unknown (fake)".to_string()),
        "{d}"
    );
    assert!(!texts(&d).contains(&"Battery low".to_string()));
}

#[test]
fn battery_typed_events_ignore_other_plugins_and_unknown_names() {
    assert_eq!(
        BatteryEvent::parse(&PluginEvent::new(
            "clipboard",
            "reply",
            &serde_json::json!({ "token": 1 })
        )),
        None
    );
    assert_eq!(
        BatteryEvent::parse(&PluginEvent::new(
            "battery",
            "mystery",
            &serde_json::json!({})
        )),
        None
    );
    let ev = PluginEvent::new(
        "battery",
        "changed",
        &serde_json::json!({ "percent": 7, "charging": true, "source": "ios" }),
    );
    assert_eq!(
        BatteryEvent::parse(&ev),
        Some(BatteryEvent::Changed(Reading {
            percent: Some(7),
            charging: true,
            source: "ios".into()
        }))
    );
}

#[test]
fn battery_the_refresh_button_is_tappable_at_every_size() {
    for (size, dims) in SIZES.iter().enumerate() {
        let mut rt = app(size);
        let d = ls(&mut rt);
        let a = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "Refresh")
            .unwrap()
            .clone();
        let r: Vec<f32> = a["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap() as f32)
            .collect();
        let &(w, h) = dims;
        assert!(
            r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h && r[3] >= 44.0,
            "{r:?} at {w}x{h}"
        );
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer(rustcanvas::Phase::Down, x, y);
        rt.pointer(rustcanvas::Phase::Up, x, y);
        assert!(texts(&ls(&mut rt)).contains(&"Battery 80% (fake)".to_string()));
    }
}
