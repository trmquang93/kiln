//! Smallest kiln app: a counter and a settings tab. ~60 lines of app code, no platform code at all.
use kiln::{App, ButtonKind, Cx, Env, Rect, TextAlign, Ui};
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
        let title = Rect::new(content.x, content.y, content.w, 40.0);
        match self.tab {
            Tab::Counter => {
                ui.label("Counter", title, 28.0, true);
                ui.muted("Drawn and driven by Rust", Rect::new(content.x, content.y + 40.0, content.w, 24.0), 15.0);
                let (cx, mid) = (content.x + content.w / 2.0, content.y + content.h / 2.0);
                let text = ui.theme.text;
                ui.text(self.count.to_string(), Rect::new(content.x, mid - 120.0, content.w, 120.0), 96.0, true, text, TextAlign::Center);
                ui.button(Rect::new(cx - 130.0, mid + 10.0, 120.0, 52.0), "−", ButtonKind::Secondary, Action::Decrement);
                ui.button(Rect::new(cx + 10.0, mid + 10.0, 120.0, 52.0), "+", ButtonKind::Primary, Action::Increment);
                ui.button(Rect::new(cx - 100.0, mid + 78.0, 200.0, 48.0), "Reset", ButtonKind::Secondary, Action::Reset);
            }
            Tab::Settings => {
                ui.label("Settings", title, 28.0, true);
                ui.toggle_row(Rect::new(content.x, content.y + 64.0, content.w, 56.0), "Dark mode", self.dark, Action::ToggleDark);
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
