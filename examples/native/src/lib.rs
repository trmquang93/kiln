//! A real native view on screen: a web view (`webview`, the Rust half of the community plugin `rustcanvas-webview`) placed by `ui.widget`, in a scrolling page, with a
//! text field (the keyboard), a pushed screen (navigation) and a counter that only the web view can change.
//!
//! This is the phase-3 device app of the native widgets (`docs/plugins.md`, "Plugins with a native widget"):
//!
//! * the web view paints a 4 px red frame, so a screenshot and `describe()["natives"][i]["rect"]` can be
//!   compared pixel for pixel (`docs/testing-guide.md`);
//! * the page's "Tap me" button posts a message, the app counts it (`state()["taps"]`): a touch inside a native
//!   view reached the app as an event that changed app state;
//! * scroll, push / pop, the keyboard and rotation all move the slot, and the view follows.
//!
//! The Rust half of the plugin is the in-example module `webview` (a copy of the community plugin `rustcanvas-webview`,
//! github.com/trmquang93/rustcanvas-webview). On a device, `bench/scripts/make-rustcanvas-host.sh native` replaces it with
//! the real plugin (Rust + Swift + Kotlin) through `rustcanvas plugin add`.
use rustcanvas::layout::{column, item, row};
use rustcanvas::{App, ButtonKind, Cx, Env, Input, Nav, PluginEvent, Plugins, Ui};
use serde_json::{json, Value};
use webview::{Web, WebEvent};

pub mod webview;

/// The page the web view shows: a red frame (the alignment probe; its radius is the slot's, 12, so the frame
/// stays even where the slot clips the view's corners) and one button that posts a message.
pub const PAGE: &str = "<!doctype html><meta name=viewport content='width=device-width,initial-scale=1'>\
<style>html,body{margin:0;height:100%}\
body{box-sizing:border-box;border:4px solid #e00000;border-radius:12px;background:#fff;font:600 17px -apple-system,Roboto,sans-serif;\
display:flex;flex-direction:column;align-items:center;justify-content:center;gap:14px}\
button{font:inherit;padding:14px 28px;border:0;border-radius:12px;background:#1a73e8;color:#fff}</style>\
<p style='margin:0'>Web view</p><button onclick='rustcanvas.postMessage({tap:true})'>Tap me</button>";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Detail,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Push the detail screen (a second web view on it).
    Open,
    Back,
    /// What a tap in the web view does, without a finger (agents and tests).
    Tap,
    Reset,
    /// Show or hide the web view on the home page (the view is destroyed 500 ms after it leaves, created again when it returns).
    Web,
}

pub struct NativeApp {
    nav: Nav<Screen>,
    /// Taps the web view reported.
    pub taps: u32,
    /// The text field (the keyboard test).
    pub note: String,
    /// Is the web view part of the home page? (off = the same page with no native view: the frame-cost baseline).
    pub web: bool,
    /// Every `webview` event the app heard, `id:event`.
    pub seen: Vec<String>,
}

const NOTE: &str = "note";

impl App for NativeApp {
    type Action = Action;

    fn new(_: &Env) -> Self {
        NativeApp {
            nav: Nav::new(Screen::Home),
            taps: 0,
            note: String::new(),
            web: true,
            seen: Vec::new(),
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        self.nav.show(ui, |ui, screen| match screen {
            Screen::Home => self.home(ui),
            Screen::Detail => self.detail(ui),
        });
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Open => self.nav.push(Screen::Detail, cx),
            Action::Back => {
                self.nav.pop(cx);
            }
            Action::Tap => self.taps += 1,
            Action::Reset => self.taps = 0,
            Action::Web => self.web = !self.web,
        }
    }

    fn on_host(&mut self, ev: PluginEvent, _cx: &mut Cx) -> bool {
        match WebEvent::parse(&ev) {
            Some(WebEvent::Message { id, data }) => {
                self.seen.push(format!("{id}:message"));
                if data["tap"] == true {
                    self.taps += 1;
                }
                true
            }
            Some(e) => {
                self.seen.push(format!(
                    "{}:{}",
                    e.id(),
                    if matches!(e, WebEvent::Loaded { .. }) {
                        "loaded"
                    } else {
                        "blocked"
                    }
                ));
                true
            }
            None => false,
        }
    }

    fn on_input(&mut self, field: &str, input: Input, _cx: &mut Cx) -> bool {
        field == NOTE && !matches!(input, Input::Submit) && input.apply(&mut self.note)
    }

    fn back(&self) -> Option<Action> {
        self.nav.can_pop().then_some(Action::Back)
    }

    fn plugins() -> Plugins {
        Plugins::builtin().with(webview::Webview::new())
        // rustcanvas:plugins
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        Some(match id.trim().to_lowercase().as_str() {
            "open" => Action::Open,
            "back" => Action::Back,
            "tap" => Action::Tap,
            "reset" => Action::Reset,
            "web" => Action::Web,
            _ => return None,
        })
    }

    fn screen(&self) -> String {
        match self.nav.top() {
            Screen::Home => "Home".into(),
            Screen::Detail => "Detail".into(),
        }
    }

    fn state(&self) -> Value {
        json!({ "taps": self.taps, "note": self.note, "web": self.web, "depth": self.nav.depth(), "seen": self.seen })
    }
}

impl NativeApp {
    fn home(&self, ui: &mut Ui<Action>) {
        let area = ui.safe.inset(16.0);
        ui.scroll_area("page", area, 1200.0, |ui, content| {
            let mut col = column()
                .gap(12.0)
                .child(item("title").h(36.0))
                .child(item("count").h(32.0))
                .child(
                    row()
                        .h(48.0)
                        .gap(10.0)
                        .child(item("open").grow(1.0))
                        .child(item("reset").grow(1.0))
                        .child(item("web_btn").grow(1.0)),
                )
                .child(item("note").h(48.0))
                // Tall on purpose: with the keyboard up the page's visible area ends above the view's bottom edge, so the
                // view must be clipped there (the evidence for "follows the keyboard").
                .child(item("web").h(380.0));
            for i in 0..5 {
                col = col.child(item(format!("row{i}")).h(56.0));
            }
            let l = col.solve(content);
            ui.label("Native web view", l["title"], 24.0, true);
            ui.label(&format!("Taps: {}", self.taps), l["count"], 20.0, true);
            ui.button(l["open"], "Open", ButtonKind::Primary, Action::Open);
            ui.button(l["reset"], "Reset", ButtonKind::Secondary, Action::Reset);
            ui.button(
                l["web_btn"],
                if self.web { "Hide web" } else { "Show web" },
                ButtonKind::Secondary,
                Action::Web,
            );
            ui.text_field(NOTE, l["note"], &self.note, "Type here");
            if self.web {
                ui.widget(
                    &Web::new("web").html(PAGE).named("Web view: counter"),
                    l["web"],
                );
            }
            let muted = ui.theme.muted;
            for i in 0..5 {
                ui.muted(
                    &format!("Row {i}: below the web view, scrolls with it"),
                    l[format!("row{i}").as_str()],
                    15.0,
                );
                let _ = muted;
            }
        });
    }

    fn detail(&self, ui: &mut Ui<Action>) {
        let area = ui.safe.inset(16.0);
        let l = column()
            .gap(12.0)
            .child(item("back").h(48.0))
            .child(item("title").h(36.0))
            .child(item("count").h(32.0))
            .child(item("web").h(240.0))
            .solve(area);
        ui.button(l["back"], "Back", ButtonKind::Secondary, Action::Back);
        ui.label("Detail", l["title"], 24.0, true);
        ui.label(&format!("Taps: {}", self.taps), l["count"], 20.0, true);
        ui.widget(
            &Web::new("web2").html(PAGE).named("Web view: detail"),
            l["web"],
        );
    }
}

rustcanvas::host!(NativeApp);
