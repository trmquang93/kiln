//! Smallest rustcanvas app: a counter, a settings tab and a details screen pushed on a `Nav` stack.
//! No platform code at all.
use rustcanvas::layout::{column, item, row, Align, Justify};
use rustcanvas::{App, BackDrag, ButtonKind, Cx, Env, Nav, TextAlign, Ui};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Counter,
    Settings,
}

/// The screens on the navigation stack: the tabbed home, and a details screen pushed over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Home,
    Details,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Tab(Tab),
    /// Push the details screen (from Settings).
    ShowDetails,
    /// Pop it: the on-screen button and the system back (Android back press, iOS edge swipe).
    Back,
    Increment,
    Decrement,
    Reset,
    ToggleDark,
}

pub struct Counter {
    nav: Nav<Screen>,
    tab: Tab,
    count: i64,
    dark: bool,
}

impl App for Counter {
    type Action = Action;

    fn new(_env: &Env) -> Self {
        Counter {
            nav: Nav::new(Screen::Home),
            tab: Tab::Counter,
            count: 0,
            dark: false,
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        self.nav.show(ui, |ui, screen| match screen {
            Screen::Home => self.home(ui),
            Screen::Details => self.details(ui),
        });
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Tab(t) => self.tab = t,
            Action::ShowDetails => self.nav.push(Screen::Details, cx),
            Action::Back => {
                self.nav.pop(cx);
            }
            Action::Increment => self.count += 1,
            Action::Decrement => self.count -= 1,
            Action::Reset => self.count = 0,
            Action::ToggleDark => self.dark = !self.dark,
        }
    }

    fn back(&self) -> Option<Action> {
        self.nav.can_pop().then_some(Action::Back)
    }

    /// The swipe back from the left edge: the Details screen follows the finger, then pops or springs back.
    fn back_drag(&mut self, event: BackDrag, cx: &mut Cx) -> bool {
        self.nav.back_drag(event, cx)
    }

    fn action_id(a: &Action) -> String {
        match a {
            Action::Tab(Tab::Counter) => "Tab:Counter".into(),
            Action::Tab(Tab::Settings) => "Tab:Settings".into(),
            Action::ShowDetails => "Details".into(),
            Action::Back => "Back".into(),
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
            "details" => Action::ShowDetails,
            "back" => Action::Back,
            "increment" => Action::Increment,
            "decrement" => Action::Decrement,
            "reset" => Action::Reset,
            "toggledark" => Action::ToggleDark,
            _ => return None,
        })
    }

    fn screen(&self) -> String {
        match self.nav.top() {
            Screen::Home => format!("{:?}", self.tab),
            Screen::Details => "Details".into(),
        }
    }

    fn state(&self) -> Value {
        json!({ "count": self.count, "depth": self.nav.depth() })
    }

    fn dark(&self) -> bool {
        self.dark
    }

    fn autoplay(&mut self, n: u32, _cx: &mut Cx) {
        self.count += n as i64;
    }
}

impl Counter {
    fn home(&self, ui: &mut Ui<Action>) {
        let content = ui.tab_bar(&[
            (
                "Counter",
                Action::Tab(Tab::Counter),
                self.tab == Tab::Counter,
            ),
            (
                "Settings",
                Action::Tab(Tab::Settings),
                self.tab == Tab::Settings,
            ),
        ]);
        match self.tab {
            Tab::Counter => {
                // The count and its buttons, centered in the space below the header.
                let buttons = row()
                    .h(52.0)
                    .gap(20.0)
                    .justify(Justify::Center)
                    .child(item("dec").w(120.0))
                    .child(item("inc").w(120.0));
                let body = column()
                    .grow(1.0)
                    .gap(12.0)
                    .justify(Justify::Center)
                    .child(item("count").h(120.0))
                    .child(buttons)
                    .child(item("reset").size(200.0, 48.0).align_self(Align::Center));
                let l = column()
                    .child(item("title").h(40.0))
                    .child(item("subtitle").h(24.0))
                    .child(body)
                    .solve(content);
                ui.label("Counter", l["title"], 28.0, true);
                ui.muted("Drawn and driven by Rust", l["subtitle"], 15.0);
                let text = ui.theme.text;
                ui.text(
                    self.count.to_string(),
                    l["count"],
                    96.0,
                    true,
                    text,
                    TextAlign::Center,
                );
                ui.button(l["dec"], "−", ButtonKind::Secondary, Action::Decrement);
                ui.button(l["inc"], "+", ButtonKind::Primary, Action::Increment);
                ui.button(l["reset"], "Reset", ButtonKind::Secondary, Action::Reset);
            }
            Tab::Settings => {
                let l = column()
                    .gap(24.0)
                    .child(item("title").h(40.0))
                    .child(item("dark").h(56.0))
                    .child(item("details").h(56.0))
                    .solve(content);
                ui.label("Settings", l["title"], 28.0, true);
                ui.toggle_row(l["dark"], "Dark mode", self.dark, Action::ToggleDark);
                ui.button(
                    l["details"],
                    "Details",
                    ButtonKind::Secondary,
                    Action::ShowDetails,
                );
            }
        }
    }

    /// Pushed over the home screen: the count in big type and a way back.
    fn details(&self, ui: &mut Ui<Action>) {
        let area = ui.safe.inset(16.0);
        let l = column()
            .gap(12.0)
            .child(row().h(44.0).child(item("back").w(96.0)))
            .child(item("title").h(40.0))
            .child(item("count").h(32.0))
            .child(item("theme").h(32.0))
            .solve(area);
        ui.button(l["back"], "‹ Back", ButtonKind::Secondary, Action::Back);
        ui.label("Details", l["title"], 28.0, true);
        ui.label(&format!("Count: {}", self.count), l["count"], 20.0, false);
        ui.muted(
            if self.dark {
                "Dark mode: on"
            } else {
                "Dark mode: off"
            },
            l["theme"],
            17.0,
        );
    }
}

rustcanvas::host!(Counter);
