//! A tiny notes app that uses the built-in plugins: buzz (haptics), copy / paste (clipboard),
//! share, open a link and a screen-reader announcement. The note is a text field, so a paste lands in
//! something you can see and edit. Runs headless (reflex, `rustcanvas/tests/plugin_flows.rs`) and on the
//! iOS / Android hosts (`lib.rs` generates the host surface; this is the device test of the plugin channel).
use rustcanvas::layout::{column, item, row};
use rustcanvas::plugin::Token;
use rustcanvas::{App, ButtonKind, Cx, Env, Haptic, Input, PluginEvent, Ui};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Buzz,
    Copy,
    Paste,
    Share,
    Open,
    Clear,
}

pub struct Notes {
    pub note: String,
    /// The paste we are waiting for.
    pub waiting: Option<Token>,
    pub status: String,
    /// Every plugin event the app has seen, `ns.name`.
    pub seen: Vec<String>,
    pub background: bool,
}

impl App for Notes {
    type Action = Action;

    fn new(_: &Env) -> Self {
        Notes {
            note: "Hello rust".into(),
            waiting: None,
            status: "Ready".into(),
            seen: Vec::new(),
            background: false,
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let btn = |n: &'static str| item(n).grow(1.0);
        let l = column()
            .gap(10.0)
            .child(item("title").h(36.0))
            .child(item("note").h(56.0))
            .child(item("status").h(24.0))
            .child(
                row()
                    .h(48.0)
                    .gap(10.0)
                    .child(btn("buzz"))
                    .child(btn("copy")),
            )
            .child(
                row()
                    .h(48.0)
                    .gap(10.0)
                    .child(btn("paste"))
                    .child(btn("share")),
            )
            .child(
                row()
                    .h(48.0)
                    .gap(10.0)
                    .child(btn("open"))
                    .child(btn("clear")),
            )
            .solve(ui.safe.inset(16.0));
        ui.label("Notes", l["title"], 26.0, true);
        ui.text_field("note", l["note"], &self.note, "Note");
        ui.muted(&self.status, l["status"], 15.0);
        ui.button(l["buzz"], "Buzz", ButtonKind::Secondary, Action::Buzz);
        ui.button(l["copy"], "Copy", ButtonKind::Primary, Action::Copy);
        ui.button(l["paste"], "Paste", ButtonKind::Primary, Action::Paste);
        ui.button(l["share"], "Share", ButtonKind::Secondary, Action::Share);
        ui.button(l["open"], "Open", ButtonKind::Secondary, Action::Open);
        ui.button(l["clear"], "Clear", ButtonKind::Secondary, Action::Clear);
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Buzz => cx.haptic(Haptic::Success),
            Action::Copy => {
                cx.copy(&self.note);
                cx.haptic(Haptic::Light);
                cx.announce("Copied");
                self.status = "Copied".into();
            }
            Action::Paste => {
                self.waiting = Some(cx.paste());
                self.status = "Pasting".into();
            }
            Action::Share => cx.share(&self.note),
            Action::Open => cx.open_url("https://example.com/rustcanvas"),
            Action::Clear => {
                self.note.clear();
                self.status = "Cleared".into();
            }
        }
    }

    fn on_input(&mut self, field: &str, input: Input, _cx: &mut Cx) -> bool {
        field == "note" && input.apply(&mut self.note)
    }

    fn on_host(&mut self, ev: PluginEvent, cx: &mut Cx) -> bool {
        self.seen.push(format!("{}.{}", ev.ns, ev.name));
        match (ev.ns.as_str(), ev.name.as_str()) {
            ("clipboard", "reply" | "fail") if ev.token() == self.waiting => {
                self.waiting = None;
                match ev.str("text") {
                    Some(t) => {
                        self.note = t;
                        self.status = "Pasted".into();
                        cx.haptic(Haptic::Selection);
                    }
                    None => self.status = ev.error().unwrap_or_else(|| "Clipboard is empty".into()),
                }
                true
            }
            ("lifecycle", "Background") => {
                self.background = true;
                true
            }
            ("lifecycle", "Foreground") => {
                self.background = false;
                true
            }
            ("lifecycle", "Url") => {
                self.status = format!("Link: {}", ev.str("url").unwrap_or_default());
                true
            }
            _ => false,
        }
    }

    fn action_id(a: &Action) -> String {
        format!("{a:?}")
    }

    fn parse_action(id: &str) -> Option<Action> {
        Some(match id.trim().to_lowercase().as_str() {
            "buzz" => Action::Buzz,
            "copy" => Action::Copy,
            "paste" => Action::Paste,
            "share" => Action::Share,
            "open" => Action::Open,
            "clear" => Action::Clear,
            _ => return None,
        })
    }

    fn state(&self) -> Value {
        json!({ "note": self.note, "status": self.status, "waiting": self.waiting, "background": self.background, "seen": self.seen })
    }
}
