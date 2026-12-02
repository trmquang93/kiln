//! Smallest kiln app: a counter and a settings tab. ~60 lines of app code, no platform code at all.
use kiln::layout::{column, item, row, Align, Justify};
use kiln::{App, ButtonKind, Cx, Env, TextAlign, Ui};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Counter,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    Increment,
    Decrement,
    Reset,
    ToggleDark,
}

pub struct Counter {
    tab: Tab,
    count: i64,
    dark: bool,
}

impl App for Counter {
    type Action = Action;

    fn new(_env: &Env) -> Self {
        Counter { tab: Tab::Counter, count: 0, dark: false }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let content = ui.tab_bar(&[
            ("Counter", Action::Tab(Tab::Counter), self.tab == Tab::Counter),
            ("Settings", Action::Tab(Tab::Settings), self.tab == Tab::Settings),
        ]);
        match self.tab {
            Tab::Counter => {
                // The count and its buttons, centered in the space below the header.
                let buttons = row().h(52.0).gap(20.0).justify(Justify::Center).child(item("dec").w(120.0)).child(item("inc").w(120.0));
                let body = column()
                    .grow(1.0)
                    .gap(12.0)
                    .justify(Justify::Center)
                    .child(item("count").h(120.0))
                    .child(buttons)
                    .child(item("reset").size(200.0, 48.0).align_self(Align::Center));
                let l = column().child(item("title").h(40.0)).child(item("subtitle").h(24.0)).child(body).solve(content);
                ui.label("Counter", l["title"], 28.0, true);
                ui.muted("Drawn and driven by Rust", l["subtitle"], 15.0);
                let text = ui.theme.text;
                ui.text(self.count.to_string(), l["count"], 96.0, true, text, TextAlign::Center);
                ui.button(l["dec"], "−", ButtonKind::Secondary, Action::Decrement);
                ui.button(l["inc"], "+", ButtonKind::Primary, Action::Increment);
                ui.button(l["reset"], "Reset", ButtonKind::Secondary, Action::Reset);
            }
            Tab::Settings => {
                let l = column().gap(24.0).child(item("title").h(40.0)).child(item("dark").h(56.0)).solve(content);
                ui.label("Settings", l["title"], 28.0, true);
                ui.toggle_row(l["dark"], "Dark mode", self.dark, Action::ToggleDark);
            }
        }
    }

    fn update(&mut self, action: Action, _cx: &mut Cx) {
        match action {
            Action::Tab(t) => self.tab = t,
            Action::Increment => self.count += 1,
            Action::Decrement => self.count -= 1,
            Action::Reset => self.count = 0,
            Action::ToggleDark => self.dark = !self.dark,
        }
    }

    fn action_id(a: &Action) -> String {
        match a {
            Action::Tab(Tab::Counter) => "Tab:Counter".into(),
            Action::Tab(Tab::Settings) => "Tab:Settings".into(),
            Action::Increment => "Increment".into(),
            Action::Decrement => "Decrement".into(),
            Action::Reset => "Reset".into(),
            Action::ToggleDark => "ToggleDark".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Action> {
        Some(match id.trim().to_lowercase().as_str() {
            "tab:counter" => Action::Tab(Tab::Counter),
            "tab:settings" => Action::Tab(Tab::Settings),
            "increment" => Action::Increment,
            "decrement" => Action::Decrement,
            "reset" => Action::Reset,
            "toggledark" => Action::ToggleDark,
            _ => return None,
        })
    }

    fn screen(&self) -> String {
        format!("{:?}", self.tab)
    }

    fn state(&self) -> Value {
        json!({ "count": self.count })
    }

    fn dark(&self) -> bool {
        self.dark
    }

    fn autoplay(&mut self, n: u32, _cx: &mut Cx) {
        self.count += n as i64;
    }
}

kiln::host!(Counter);
