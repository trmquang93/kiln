//! A second, different kiln app: a todo list with filters and an animated check-off/removal.
//! (No text entry yet: "Add" creates "Task N". Text input is on the framework roadmap.)
use kiln::anim::{ease_out, progress};
use kiln::theme::with_alpha;
use kiln::{App, ButtonKind, Cx, Env, Rect, Stack, TextAlign, Ui};
use serde_json::{json, Value};

const ROW_H: f32 = 56.0;
const FADE_MS: f32 = 220.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Active,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Add,
    Toggle(u32),
    Delete(u32),
    ClearDone,
    Filter(Filter),
}

struct Task {
    id: u32,
    title: String,
    done: bool,
    /// When it was last toggled, to animate the check mark.
    toggled_at: u64,
}

pub struct Todo {
    tasks: Vec<Task>,
    next_id: u32,
    filter: Filter,
}

impl Todo {
    fn visible(&self) -> impl Iterator<Item = &Task> {
        self.tasks.iter().filter(move |t| match self.filter {
            Filter::All => true,
            Filter::Active => !t.done,
            Filter::Done => t.done,
        })
    }
}

impl App for Todo {
    type Action = Action;

    fn new(_env: &Env) -> Self {
        let tasks = ["Buy milk", "Write the framework", "Ship it"]
            .iter()
            .enumerate()
            .map(|(i, t)| Task { id: i as u32 + 1, title: t.to_string(), done: false, toggled_at: 0 })
            .collect();
        Todo { tasks, next_id: 4, filter: Filter::All }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let content = ui.safe.inset(16.0);
        let mut col = Stack::new(content);
        let left = self.tasks.iter().filter(|t| !t.done).count();
        ui.label("Todo", col.row(40.0), 28.0, true);
        ui.muted(&format!("{left} left"), col.row(22.0), 15.0);
        col.gap(12.0);

        // Filter chips.
        let chips = col.row(40.0).columns(3, 8.0);
        for (r, (label, f)) in chips.into_iter().zip([("All", Filter::All), ("Active", Filter::Active), ("Done", Filter::Done)]) {
            let kind = if self.filter == f { ButtonKind::Primary } else { ButtonKind::Secondary };
            ui.button(r, label, kind, Action::Filter(f));
        }
        col.gap(12.0);

        // Rows.
        for t in self.visible() {
            if col.remaining() < ROW_H + 80.0 {
                break;
            }
            let row = col.row(ROW_H);
            col.gap(8.0);
            ui.card(row);
            let (theme_text, theme_muted, accent) = (ui.theme.text, ui.theme.muted, ui.theme.accent);

            // Check box; the fill grows in when toggled.
            let boxr = Rect::new(row.x + 14.0, row.y + (ROW_H - 26.0) / 2.0, 26.0, 26.0);
            ui.fill(boxr, 8.0, with_alpha(theme_muted, 0.35));
            let p = ease_out(progress(ui.now, t.toggled_at, FADE_MS));
            if p < 1.0 {
                ui.animate_until(t.toggled_at + FADE_MS as u64);
            }
            let fill = if t.done { p } else { 1.0 - p };
            if fill > 0.0 {
                let s = 26.0 * fill;
                ui.fill(Rect::new(boxr.x + (26.0 - s) / 2.0, boxr.y + (26.0 - s) / 2.0, s, s), 8.0, accent);
            }
            ui.hit(Rect::new(row.x, row.y, row.w - 64.0, row.h), Action::Toggle(t.id));

            let color = if t.done { with_alpha(theme_text, 0.45) } else { theme_text };
            ui.text(t.title.clone(), Rect::new(boxr.right() + 14.0, row.y, row.w - 120.0, row.h), 17.0, false, color, TextAlign::Left);
            let del = Rect::new(row.right() - 56.0, row.y, 56.0, row.h);
            ui.text("✕", del, 16.0, false, theme_muted, TextAlign::Center);
            ui.hit(del, Action::Delete(t.id));
        }
        if self.visible().next().is_none() {
            ui.muted("Nothing here.", col.row(24.0), 16.0);
        }

        // Footer actions pinned to the bottom of the safe area.
        let footer = Rect::new(content.x, content.bottom() - 52.0, content.w, 52.0).columns(2, 8.0);
        ui.button(footer[0], "Add task", ButtonKind::Primary, Action::Add);
        if self.tasks.iter().any(|t| t.done) {
            ui.button(footer[1], "Clear done", ButtonKind::Secondary, Action::ClearDone);
        }
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Add => {
                let id = self.next_id;
                self.next_id += 1;
                self.tasks.push(Task { id, title: format!("Task {id}"), done: false, toggled_at: 0 });
            }
            Action::Toggle(id) => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.done = !t.done;
                    t.toggled_at = cx.now;
                    cx.animate(FADE_MS);
                }
            }
            Action::Delete(id) => self.tasks.retain(|t| t.id != id),
            Action::ClearDone => self.tasks.retain(|t| !t.done),
            Action::Filter(f) => self.filter = f,
        }
    }

    fn action_id(a: &Action) -> String {
        match a {
            Action::Add => "Add".into(),
            Action::Toggle(id) => format!("Toggle:{id}"),
            Action::Delete(id) => format!("Delete:{id}"),
            Action::ClearDone => "ClearDone".into(),
            Action::Filter(f) => format!("Filter:{f:?}"),
        }
    }

    fn parse_action(id: &str) -> Option<Action> {
        let id = id.trim().to_lowercase();
        let (head, arg) = id.split_once(':').map_or((id.as_str(), ""), |(h, a)| (h, a));
        Some(match head {
            "add" => Action::Add,
            "clear" | "cleardone" => Action::ClearDone,
            "toggle" => Action::Toggle(arg.parse().ok()?),
            "delete" => Action::Delete(arg.parse().ok()?),
            "filter" => Action::Filter(match arg {
                "all" => Filter::All,
                "active" => Filter::Active,
                "done" => Filter::Done,
                _ => return None,
            }),
            _ => return None,
        })
    }

    fn screen(&self) -> String {
        "Todo".into()
    }

    fn state(&self) -> Value {
        json!({
            "filter": format!("{:?}", self.filter),
            "left": self.tasks.iter().filter(|t| !t.done).count(),
            "tasks": self.tasks.iter().map(|t| json!({ "id": t.id, "title": t.title, "done": t.done })).collect::<Vec<_>>(),
        })
    }
}

kiln::host!(Todo);
