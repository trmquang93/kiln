//! Flow tests for plugins (`rustcanvas::plugin`): calls made from `update`, replies and native events
//! arriving in `App::on_host` at the next frame, the log and `describe()["plugins"]`, redaction, the
//! reflex commands, and the same flow on the headless and the queue transport. Everything goes
//! through `describe` / `perform` / pointer events / `run_command`, at a normal, a small and a
//! landscape size.
#[path = "../../examples/plugin_demo/src/app.rs"]
#[allow(dead_code)]
mod demo;

use demo::Notes;
use rustcanvas::plugin::{A11y, Clipboard, Haptics, Lifecycle, LogDir, OpenUrl, Share, Transport};
use rustcanvas::{
    App, Cx, Env, Haptic, Insets, NativeDecl, Phase, Plugin, PluginCall, PluginEvent, Plugins,
    Requires, Runtime, Ui,
};
use serde_json::{json, Value};
use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};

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
        480.0,
        Insets {
            top: 20.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        },
    ),
    (
        852.0,
        393.0,
        Insets {
            top: 0.0,
            left: 59.0,
            bottom: 21.0,
            right: 59.0,
        },
    ),
];

fn notes(size: usize) -> Runtime<Notes> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::new("");
    rt.resize(w, h, i);
    rt
}

fn ls<A: App>(rt: &mut Runtime<A>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn cmd<A: App>(rt: &mut Runtime<A>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn ok(rt: &mut Runtime<Notes>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

/// A real tap in the middle of an action's listed rect.
fn tap(rt: &mut Runtime<Notes>, id: &str) {
    let d = ls(rt);
    let a = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == id)
        .unwrap_or_else(|| panic!("{id} not on screen"));
    let r: Vec<f32> = a["rect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
    rt.pointer(Phase::Down, x, y);
    rt.pointer(Phase::Up, x, y);
}

fn clip(rt: &mut Runtime<Notes>) -> Option<String> {
    rt.plugin::<Clipboard>().unwrap().text.clone()
}

#[test]
fn plugin_copy_buzz_and_paste_work_with_no_host_at_every_size() {
    for size in 0..3 {
        let mut rt = notes(size);
        // Every control is on screen and big enough to tap.
        let d = ls(&mut rt);
        let (w, h) = (SIZES[size].0 as f64, SIZES[size].1 as f64);
        for a in d["actions"].as_array().unwrap() {
            let v: Vec<f64> = a["rect"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_f64().unwrap())
                .collect();
            assert!(
                v[0] >= -0.5
                    && v[1] >= -0.5
                    && v[0] + v[2] <= w + 0.5
                    && v[1] + v[3] <= h + 0.5
                    && v[2] >= 28.0
                    && v[3] >= 28.0,
                "{} {v:?} at {w}x{h}",
                a["id"]
            );
        }
        // Copy: clipboard, a light haptic and an announcement all reach their (fake) native half.
        tap(&mut rt, "Copy");
        assert_eq!(clip(&mut rt).as_deref(), Some("Hello rust"));
        assert_eq!(rt.plugin::<Haptics>().unwrap().played, [Haptic::Light]);
        assert_eq!(rt.plugin::<A11y>().unwrap().announced, ["Copied"]);
        tap(&mut rt, "Buzz");
        assert_eq!(
            rt.plugin::<Haptics>().unwrap().played,
            [Haptic::Light, Haptic::Success]
        );
        tap(&mut rt, "Share");
        tap(&mut rt, "Open");
        assert_eq!(rt.plugin::<Share>().unwrap().shared, ["Hello rust"]);
        assert_eq!(
            rt.plugin::<OpenUrl>().unwrap().opened,
            ["https://example.com/rustcanvas"]
        );
        // Paste: the reply is an event, delivered at the next frame, never inside the tap.
        tap(&mut rt, "Clear");
        tap(&mut rt, "Paste");
        assert_eq!(rt.app.note, "", "the answer has not arrived yet");
        assert!(rt.app.waiting.is_some());
        assert!(rt.is_animating(), "a waiting event keeps the host drawing");
        rt.frame();
        assert_eq!(rt.app.note, "Hello rust");
        assert_eq!(rt.app.waiting, None);
        assert_eq!(rt.app.status, "Pasted");
        assert!(!rt.is_animating());
        // The app's reaction to the reply (a selection haptic) is a call of its own, answered by the same transport.
        assert_eq!(
            rt.plugin::<Haptics>().unwrap().played.last(),
            Some(&Haptic::Selection)
        );
    }
}

#[test]
fn plugin_describe_lists_every_builtin_with_status_state_and_recent_calls() {
    let mut rt = notes(0);
    ok(&mut rt, "Copy");
    let d = ls(&mut rt);
    let plugins = d["plugins"].as_array().unwrap();
    let ns: Vec<&str> = plugins.iter().map(|p| p["ns"].as_str().unwrap()).collect();
    assert_eq!(
        ns,
        [
            "haptics",
            "clipboard",
            "a11y",
            "open_url",
            "share",
            "lifecycle"
        ]
    );
    assert!(plugins
        .iter()
        .all(|p| p["status"] == "fake" && p["api"] == 1));
    let haptics = &plugins[0];
    assert_eq!(haptics["state"], json!({ "last": "Light", "count": 1 }));
    assert_eq!(haptics["calls"][0]["name"], "play");
    assert_eq!(haptics["calls"][0]["json"], json!({ "kind": "Light" }));
    assert_eq!(
        plugins[5]["state"],
        json!({ "foreground": true, "url": null })
    );
    // The log keeps only the last 20 entries per plugin.
    for _ in 0..30 {
        rt.dispatch(demo::Action::Buzz);
    }
    let d = ls(&mut rt);
    assert_eq!(d["plugins"][0]["calls"].as_array().unwrap().len(), 20);
    assert_eq!(d["plugins"][0]["state"]["count"], 31);
}

#[test]
fn plugin_logs_and_describe_hide_private_text_but_typed_access_is_raw() {
    let mut rt = notes(0);
    ok(&mut rt, "Copy");
    ok(&mut rt, "Share");
    ok(&mut rt, "Paste");
    let text = ls(&mut rt)["plugins"].to_string() + &rt.run_command("host");
    assert!(!text.contains("Hello rust"), "private text leaked: {text}");
    assert!(text.contains("<10 chars>"));
    let log = rt.host_log();
    let copy = log.iter().find(|e| e.name == "copy").unwrap();
    assert_eq!(
        (copy.dir, copy.ns.as_str(), copy.json.clone()),
        (LogDir::Call, "clipboard", json!({ "text": "<10 chars>" }))
    );
    let reply = log.iter().find(|e| e.name == "reply").unwrap();
    assert_eq!(
        (reply.dir, reply.token, reply.json["text"].clone()),
        (LogDir::Event, 1, json!("<10 chars>"))
    );
    assert_eq!(clip(&mut rt).as_deref(), Some("Hello rust"));
    assert_eq!(rt.plugin::<Share>().unwrap().shared, ["Hello rust"]);
}

#[test]
fn plugin_agent_reads_the_host_log_and_injects_native_events() {
    for size in 0..3 {
        let mut rt = notes(size);
        ok(&mut rt, "Buzz");
        let h = cmd(&mut rt, "host");
        assert_eq!(h["transport"], "headless");
        assert_eq!(
            h["log"][0],
            json!({ "seq": 1, "t": h["log"][0]["t"], "dir": "call", "ns": "haptics", "name": "play", "json": { "kind": "Success" } })
        );
        // The user copies something in another app, then the app asks for it.
        assert_eq!(
            cmd(
                &mut rt,
                "plugin clipboard set {\"text\": \"from elsewhere\"}"
            )["ok"],
            true
        );
        ok(&mut rt, "Paste");
        let s = ls(&mut rt)["state"].clone();
        assert_eq!(s["note"], "from elsewhere");
        // The OS sends the app to the background, then a deep link opens it.
        let r = cmd(&mut rt, "plugin lifecycle Background");
        assert_eq!(
            (r["ok"].clone(), r["state"]["foreground"].clone()),
            (json!(true), json!(false))
        );
        assert_eq!(ls(&mut rt)["state"]["background"], true);
        cmd(&mut rt, "plugin lifecycle Foreground");
        cmd(
            &mut rt,
            "plugin lifecycle Url {\"url\": \"rustcanvas://note/7\"}",
        );
        let s = ls(&mut rt);
        assert_eq!(s["state"]["background"], false);
        assert_eq!(s["state"]["status"], "Link: rustcanvas://note/7");
        assert_eq!(
            s["plugins"][5]["state"],
            json!({ "foreground": true, "url": "rustcanvas://note/7" })
        );
        assert!(rt.plugin::<Lifecycle>().unwrap().foreground);
        let seen = s["state"]["seen"].as_array().unwrap();
        assert!(
            seen.iter().any(|e| e == "lifecycle.Url")
                && seen.iter().any(|e| e == "clipboard.reply")
        );
        // Mistakes list what exists.
        let bad = cmd(&mut rt, "plugin nope go");
        assert_eq!(
            (bad["ok"].clone(), bad["plugins"][0].clone()),
            (json!(false), json!("haptics"))
        );
        assert_eq!(cmd(&mut rt, "plugin lifecycle Url {oops")["ok"], false);
        assert_eq!(cmd(&mut rt, "plugin")["ok"], false);
    }
}

#[test]
fn plugin_the_agent_can_hold_calls_then_answer_or_fail_them_by_token() {
    let mut rt = notes(0);
    cmd(&mut rt, "plugin clipboard set {\"text\": \"fresh\"}");
    assert_eq!(cmd(&mut rt, "host hold on")["hold"], true);
    ok(&mut rt, "Paste");
    let h = cmd(&mut rt, "host");
    assert_eq!(
        h["pending"],
        json!([{ "token": 1, "ns": "clipboard", "op": "paste" }])
    );
    assert_eq!(ls(&mut rt)["plugins"][1]["pending"], json!([1]));
    assert_eq!(ls(&mut rt)["state"]["status"], "Pasting", "nobody answered");
    // Answer with a value of our choosing.
    let r = cmd(&mut rt, "host reply 1 {\"text\": \"typed by the agent\"}");
    assert_eq!(r["ok"], true);
    assert_eq!(ls(&mut rt)["state"]["note"], "typed by the agent");
    assert_eq!(
        cmd(&mut rt, "host reply 1")["ok"],
        false,
        "already answered"
    );
    // A failure reaches the app as a `fail` event.
    ok(&mut rt, "Paste");
    assert_eq!(cmd(&mut rt, "host fail 2 permission denied")["ok"], true);
    let s = ls(&mut rt)["state"].clone();
    assert_eq!(
        (s["status"].clone(), s["waiting"].clone()),
        (json!("permission denied"), Value::Null)
    );
    // Releasing the hold lets the fakes answer what was held.
    ok(&mut rt, "Paste");
    assert_eq!(ls(&mut rt)["state"]["status"], "Pasting");
    let r = cmd(&mut rt, "host hold off");
    assert_eq!(
        (r["hold"].clone(), r["held"].clone()),
        (json!(false), json!(0))
    );
    assert_eq!(ls(&mut rt)["state"]["status"], "Pasted");
    assert_eq!(cmd(&mut rt, "host hold maybe")["ok"], false);
}

// ---- both transports ----------------------------------------------------------------------------

/// What a real host does on the queue transport, with the native half simulated here: runs every call
/// taken from the runtime and hands back the answers in one `deliver`.
fn native_pump(rt: &mut Runtime<Notes>, clipboard: &mut Option<String>) -> usize {
    let calls = rt.take_calls();
    let mut events = Vec::new();
    for c in &calls {
        match (c.ns.as_str(), c.op.as_str()) {
            ("clipboard", "copy") => *clipboard = c.value()["text"].as_str().map(str::to_string),
            ("clipboard", "paste") => events.push(PluginEvent::reply(
                "clipboard",
                c.token,
                json!({ "text": clipboard }),
            )),
            _ => {}
        }
    }
    rt.deliver(events);
    calls.len()
}

/// The flow both transports must agree on: copy, clear, paste, and the final app state and log shape.
fn run_flow(
    rt: &mut Runtime<Notes>,
    pump: &mut dyn FnMut(&mut Runtime<Notes>) -> usize,
) -> (Value, Vec<String>) {
    ok(rt, "Copy");
    pump(rt);
    ok(rt, "Clear");
    ok(rt, "Paste");
    pump(rt);
    rt.frame();
    let state = ls(rt)["state"].clone();
    let log = rt
        .host_log()
        .iter()
        .map(|e| format!("{:?} {}.{}", e.dir, e.ns, e.name))
        .collect();
    (state, log)
}

#[test]
fn plugin_same_flow_passes_on_both_transports() {
    for size in 0..3 {
        let mut headless = notes(size);
        let a = run_flow(&mut headless, &mut |_| 0);

        let mut queued = notes(size);
        queued.set_transport(Transport::Queue);
        let mut clipboard = None;
        let b = run_flow(&mut queued, &mut |rt| native_pump(rt, &mut clipboard));

        assert_eq!(a.0["note"], "Hello rust");
        assert_eq!(a, b, "headless and queue disagree at size {size}");
        assert_eq!(
            clipboard.as_deref(),
            Some("Hello rust"),
            "the simulated native half did the copy"
        );
        assert_eq!(
            queued.plugin::<Clipboard>().unwrap().text,
            None,
            "the fake is not used on the queue transport"
        );
        assert_eq!(ls(&mut queued)["plugins"][1]["status"], "native");
    }
}

#[test]
fn plugin_queue_transport_batches_a_burst_into_one_take_and_answers_arrive_next_frame() {
    let mut rt = notes(0);
    rt.set_transport(Transport::Queue);
    assert_eq!(rt.transport(), Transport::Queue);
    ok(&mut rt, "Copy"); // clipboard copy + haptic + announcement from one tap
    ok(&mut rt, "Buzz");
    assert_eq!(rt.pending_calls(), 4);
    let calls = rt.take_calls();
    let names: Vec<String> = calls.iter().map(|c| format!("{}.{}", c.ns, c.op)).collect();
    assert_eq!(
        names,
        [
            "clipboard.copy",
            "haptics.play",
            "a11y.announce",
            "haptics.play"
        ]
    );
    assert_eq!(
        (rt.pending_calls(), rt.take_calls().len()),
        (0, 0),
        "one drain empties the queue"
    );
    assert!(
        calls.iter().all(|c| c.token == 0),
        "notifications expect no answer"
    );
    // A call with an answer waits, pending, until the native side delivers.
    ok(&mut rt, "Paste");
    let paste = rt.take_calls().remove(0);
    assert_eq!(
        (paste.ns.as_str(), paste.op.as_str(), paste.token),
        ("clipboard", "paste", 1)
    );
    assert_eq!(cmd(&mut rt, "host")["pending"][0]["token"], 1);
    rt.deliver(vec![PluginEvent::reply(
        "clipboard",
        1,
        json!({ "text": "native text" }),
    )]);
    assert!(rt.is_animating(), "delivered events ask for a frame");
    assert_eq!(rt.app.note, "Hello rust");
    rt.frame();
    assert_eq!(rt.app.note, "native text");
    assert_eq!(cmd(&mut rt, "host")["pending"], json!([]));
    // The envelope carries bytes too.
    let mut ev = PluginEvent::new("lifecycle", "Url", &json!({ "url": "rustcanvas://x" }));
    ev.bytes = vec![1, 2, 3];
    rt.deliver(vec![ev]);
    rt.frame();
    assert_eq!(
        rt.plugin::<Lifecycle>().unwrap().url.as_deref(),
        Some("rustcanvas://x")
    );
}

// ---- registration: third-party plugins, missing plugins --------------------------------------------

static STARTED: AtomicBool = AtomicBool::new(false);
static STOPPED: AtomicBool = AtomicBool::new(false);

/// A third-party plugin: keeps a secret, answers `get`, reports `leak` events, hides the secret in logs.
struct Vault {
    secret: String,
}

impl Plugin for Vault {
    fn ns(&self) -> &'static str {
        "vault"
    }
    fn api(&self) -> u32 {
        3
    }
    fn start(&mut self, _env: &Env) {
        STARTED.store(true, Ordering::SeqCst);
    }
    fn stop(&mut self) {
        STOPPED.store(true, Ordering::SeqCst);
    }
    fn fake(&mut self, call: &PluginCall, fx: &mut rustcanvas::plugin::Fake) {
        match call.op.as_str() {
            "put" => {
                self.secret = call.value()["secret"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            }
            "get" => fx.reply(call.token, json!({ "secret": self.secret })),
            _ => fx.fail(call.token, "unknown op"),
        }
    }
    fn state(&self) -> Value {
        json!({ "stored": !self.secret.is_empty() })
    }
    fn redact(&self, _name: &str, json: &Value) -> Value {
        let mut v = json.clone();
        if v.get("secret").is_some() {
            v["secret"] = json!("***");
        }
        v
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Probe {
    Put,
    Get,
    Missing,
    Ping,
}

/// Uses the built-ins plus `Vault`.
struct WithVault {
    got: Vec<String>,
}

impl App for WithVault {
    type Action = Probe;
    fn new(_: &Env) -> Self {
        WithVault { got: vec![] }
    }
    fn plugins() -> Plugins {
        Plugins::builtin().with(Vault {
            secret: String::new(),
        })
    }
    fn view(&self, _: &mut Ui<Probe>) {}
    fn update(&mut self, a: Probe, cx: &mut Cx) {
        match a {
            Probe::Put => cx
                .plugin("vault")
                .notify("put", json!({ "secret": "hunter2" })),
            Probe::Get => {
                cx.plugin("vault").call("get", json!({}));
            }
            Probe::Missing => {
                cx.plugin("ghost").call("boo", json!({}));
                cx.plugin("ghost").notify("boo", json!({}));
            }
            Probe::Ping => {}
        }
    }
    fn on_host(&mut self, ev: PluginEvent, _: &mut Cx) -> bool {
        self.got.push(format!(
            "{}.{}:{}",
            ev.ns,
            ev.name,
            ev.error().or(ev.str("secret")).unwrap_or_default()
        ));
        true
    }
    fn action_id(a: &Probe) -> String {
        format!("{a:?}")
    }
    fn parse_action(_: &str) -> Option<Probe> {
        None
    }
}

#[test]
fn plugin_a_third_party_plugin_registers_with_one_line_and_gets_the_same_machinery() {
    let mut rt = Runtime::<WithVault>::new("");
    rt.resize(393.0, 852.0, Insets::default());
    assert!(
        STARTED.load(Ordering::SeqCst),
        "start runs when the runtime is created"
    );
    rt.dispatch(Probe::Put);
    rt.dispatch(Probe::Get);
    rt.frame();
    assert_eq!(rt.app.got, ["vault.reply:hunter2"]);
    assert_eq!(rt.plugin::<Vault>().unwrap().secret, "hunter2");
    // Its own redaction applies to describe, the log and the reflex `host` command.
    let shown = ls(&mut rt).to_string() + &rt.run_command("host");
    assert!(
        !shown.contains("hunter2") && shown.contains("***"),
        "{shown}"
    );
    let d = ls(&mut rt);
    let vault = d["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["ns"] == "vault")
        .unwrap()
        .clone();
    assert_eq!(
        (vault["api"].clone(), vault["state"].clone()),
        (json!(3), json!({ "stored": true }))
    );
    assert_eq!(
        d["plugins"].as_array().unwrap().len(),
        7,
        "built-ins plus one"
    );
    // The default `agent` hook turns `plugin <ns> <op> <json>` into a native event named `op`.
    cmd(&mut rt, "plugin vault leaked {\"secret\": \"abc\"}");
    assert_eq!(rt.app.got.last().unwrap(), "vault.leaked:abc");
    drop(rt);
    assert!(
        STOPPED.load(Ordering::SeqCst),
        "stop runs when the runtime is dropped"
    );
}

#[test]
fn plugin_a_call_to_a_plugin_that_is_not_registered_is_logged_and_answered_with_a_failure() {
    let mut rt = Runtime::<WithVault>::new("");
    rt.dispatch(Probe::Missing);
    rt.frame();
    assert_eq!(
        rt.app.got.len(),
        1,
        "only the call that wanted an answer gets one"
    );
    assert!(
        rt.app.got[0].starts_with("ghost.fail:no plugin 'ghost'"),
        "{:?}",
        rt.app.got
    );
    let log = rt.host_log();
    let dropped: Vec<&str> = log
        .iter()
        .filter(|e| e.dropped)
        .map(|e| e.name.as_str())
        .collect();
    assert_eq!(dropped, ["boo", "boo"]);
    assert!(ls(&mut rt)["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["ns"] != "ghost"));
    assert_eq!(rt.pending_calls(), 0);
}

/// An app that opted out of every plugin, even the built-ins.
struct Bare;

impl App for Bare {
    type Action = Probe;
    fn new(_: &Env) -> Self {
        Bare
    }
    fn plugins() -> Plugins {
        Plugins::none()
    }
    fn view(&self, _: &mut Ui<Probe>) {}
    fn update(&mut self, _: Probe, cx: &mut Cx) {
        cx.haptic(Haptic::Heavy);
        cx.copy("x");
    }
    fn action_id(a: &Probe) -> String {
        format!("{a:?}")
    }
    fn parse_action(_: &str) -> Option<Probe> {
        None
    }
}

#[test]
fn plugin_an_app_without_plugins_drops_sugar_calls_without_crashing() {
    let mut rt = Runtime::<Bare>::new("");
    rt.resize(320.0, 480.0, Insets::default());
    rt.dispatch(Probe::Ping);
    let d = ls(&mut rt);
    assert_eq!(d["plugins"], json!([]));
    assert!(rt.host_log().iter().all(|e| e.dropped) && rt.host_log().len() == 2);
    assert!(rt.plugin::<Haptics>().is_none());
}

// ---- the startup handshake: register_native, error screen, optional plugins -----------------------------

/// A plugin a host may not link: optional, so a missing native half only marks it `missing`.
struct Gps;

impl Plugin for Gps {
    fn ns(&self) -> &'static str {
        "gps"
    }
    fn requires(&self) -> Requires {
        Requires {
            rustcanvas_api: 1,
            required: false,
        }
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

/// Needs a newer rustcanvas than this one.
struct FromTheFuture;

impl Plugin for FromTheFuture {
    fn ns(&self) -> &'static str {
        "future"
    }
    fn requires(&self) -> Requires {
        Requires {
            rustcanvas_api: 99,
            required: true,
        }
    }
    fn as_any(&mut self) -> &mut dyn Any {
        self
    }
}

/// Built-ins, the required `Vault` (api 3) and the optional `Gps`; draws one label so the error screen
/// visibly replaces it.
struct Wired {
    got: Vec<String>,
}

impl App for Wired {
    type Action = Probe;
    fn new(_: &Env) -> Self {
        Wired { got: vec![] }
    }
    fn plugins() -> Plugins {
        Plugins::builtin()
            .with(Vault {
                secret: String::new(),
            })
            .with(Gps)
    }
    fn view(&self, ui: &mut Ui<Probe>) {
        ui.label("app screen", ui.safe, 20.0, false);
    }
    fn update(&mut self, a: Probe, cx: &mut Cx) {
        match a {
            Probe::Get => {
                cx.plugin("gps").call("locate", json!({}));
                cx.haptic(Haptic::Light);
            }
            _ => {}
        }
    }
    fn on_host(&mut self, ev: PluginEvent, _: &mut Cx) -> bool {
        self.got.push(format!(
            "{}.{}:{}",
            ev.ns,
            ev.name,
            ev.error().unwrap_or_default()
        ));
        true
    }
    fn action_id(a: &Probe) -> String {
        format!("{a:?}")
    }
    fn parse_action(_: &str) -> Option<Probe> {
        None
    }
}

/// What a reference host declares: the six built-in native halves, plus `extra`.
fn natives(extra: &[(&str, u32)]) -> Vec<NativeDecl> {
    [
        "haptics",
        "clipboard",
        "a11y",
        "open_url",
        "share",
        "lifecycle",
    ]
    .into_iter()
    .map(|ns| NativeDecl {
        ns: ns.into(),
        api: 1,
    })
    .chain(extra.iter().map(|(ns, api)| NativeDecl {
        ns: (*ns).into(),
        api: *api,
    }))
    .collect()
}

fn wired(size: usize) -> Runtime<Wired> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::<Wired>::new("");
    rt.resize(w, h, i);
    rt
}

fn texts(d: &Value) -> String {
    d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn plugin_register_native_with_every_required_half_present_runs_the_app_on_the_queue() {
    for size in 0..3 {
        let mut rt = wired(size);
        assert_eq!(
            rt.transport(),
            Transport::Headless,
            "no handshake yet: the fakes answer"
        );
        let problems = rt.register_native(natives(&[("vault", 3), ("gps", 1)]));
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(rt.transport(), Transport::Queue, "a host is present");
        let d = ls(&mut rt);
        assert_eq!(
            (d["screen"].as_str(), texts(&d).as_str()),
            (Some("Main"), "app screen")
        );
        assert!(d.get("plugin_problems").is_none());
        assert!(
            d["plugins"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["status"] == "native"),
            "{}",
            d["plugins"]
        );
    }
}

#[test]
fn plugin_a_required_plugin_without_a_native_half_shows_the_error_screen_at_every_size() {
    for size in 0..3 {
        let mut rt = wired(size);
        let (w, h, _) = SIZES[size];
        let problems = rt.register_native(natives(&[("gps", 1)])); // no "vault"
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("plugin 'vault': native half missing."),
            "{problems:?}"
        );
        let d = ls(&mut rt);
        assert_eq!(d["screen"], "PluginError");
        assert_eq!(d["plugin_problems"], json!(problems));
        assert_eq!(
            d["actions"],
            json!([]),
            "nothing tappable on the error screen"
        );
        let shown = texts(&d).replace(" | ", " "); // long lines wrap into several text runs
        assert!(
            shown.contains("Plugin setup problem")
                && shown.contains("vault")
                && shown.contains("native half missing"),
            "{shown}"
        );
        assert!(
            !shown.contains("app screen"),
            "the app is replaced, not overdrawn"
        );
        // Every line of it fits the view (it wraps, in points, like any text).
        for c in rt.frame().cmds {
            if let rustcanvas::DrawCmd::Text {
                x, y, w: tw, h: th, ..
            } = c
            {
                assert!(
                    x >= 0.0 && x + tw <= w + 0.5 && y >= 0.0 && y + th <= h + 0.5,
                    "text outside the view at {w}x{h}: {x} {y} {tw} {th}"
                );
            }
        }
        assert_eq!(
            ls(&mut rt)["plugins"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["ns"] == "vault")
                .unwrap()["status"],
            "missing"
        );
        // The host fixes it and registers again: the app is back.
        assert!(rt
            .register_native(natives(&[("vault", 3), ("gps", 1)]))
            .is_empty());
        assert_eq!(texts(&ls(&mut rt)), "app screen");
    }
}

#[test]
fn plugin_register_native_reports_api_mismatch_and_a_rustcanvas_that_is_too_old() {
    let mut rt = wired(0);
    let problems = rt.register_native(natives(&[("vault", 2), ("gps", 1)]));
    assert_eq!(
        problems,
        ["plugin 'vault': api mismatch: rust 3, native 2: update the native half"]
    );
    assert_eq!(ls(&mut rt)["screen"], "PluginError");

    // A plugin that needs a newer rustcanvas is a problem even when its native half is linked.
    struct Newer;
    impl App for Newer {
        type Action = Probe;
        fn new(_: &Env) -> Self {
            Newer
        }
        fn plugins() -> Plugins {
            Plugins::none().with(FromTheFuture)
        }
        fn view(&self, _: &mut Ui<Probe>) {}
        fn update(&mut self, _: Probe, _: &mut Cx) {}
        fn action_id(a: &Probe) -> String {
            format!("{a:?}")
        }
        fn parse_action(_: &str) -> Option<Probe> {
            None
        }
    }
    let mut rt = Runtime::<Newer>::new("");
    let problems = rt.register_native(vec![NativeDecl {
        ns: "future".into(),
        api: 1,
    }]);
    assert_eq!(problems, ["plugin 'future': needs rustcanvas plugin api 99, this rustcanvas has 1: upgrade rustcanvas"]);
}

#[test]
fn plugin_an_optional_plugin_without_a_native_half_is_marked_missing_and_its_calls_are_dropped() {
    for size in 0..3 {
        let mut rt = wired(size);
        let problems = rt.register_native(natives(&[("vault", 3)])); // no "gps"
        assert_eq!(problems.len(), 1);
        assert!(
            problems[0].starts_with("plugin 'gps': native half missing.")
                && problems[0].ends_with("(optional: its calls are dropped)"),
            "{problems:?}"
        );
        let d = ls(&mut rt);
        assert_eq!(
            (d["screen"].as_str(), texts(&d).as_str()),
            (Some("Main"), "app screen"),
            "optional: the app still runs"
        );
        let gps = d["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["ns"] == "gps")
            .unwrap()
            .clone();
        assert_eq!(
            (gps["status"].clone(), gps["required"].clone()),
            (json!("missing"), json!(false))
        );
        // A call that wants an answer is failed at once; a haptic still reaches the queue.
        rt.dispatch(Probe::Get);
        assert_eq!(
            rt.take_calls()
                .iter()
                .map(|c| format!("{}.{}", c.ns, c.op))
                .collect::<Vec<_>>(),
            ["haptics.play"]
        );
        rt.frame();
        assert_eq!(rt.app.got.len(), 1);
        assert!(
            rt.app.got[0].starts_with("gps.fail:plugin 'gps' is unavailable: native half missing"),
            "{:?}",
            rt.app.got
        );
        let dropped: Vec<String> = rt
            .host_log()
            .iter()
            .filter(|e| e.dropped)
            .map(|e| format!("{}.{}", e.ns, e.name))
            .collect();
        assert_eq!(dropped, ["gps.locate"]);
        assert_eq!(cmd(&mut rt, "host")["pending"], json!([]));
    }
}
