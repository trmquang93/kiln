//! A second, different rustcanvas app: a todo list with a text field, filters and an animated
//! check-off/removal.
use rustcanvas::anim::{ease_out, progress};
use rustcanvas::layout::{column, item, row, Align};
use rustcanvas::theme::with_alpha;
use rustcanvas::{App, ButtonKind, Cx, Edit, Env, Input, Insets, Rect, TextAlign, Ui};
use serde_json::{json, Value};

const ROW_H: f32 = 56.0;
const FADE_MS: f32 = 220.0;
const CHIP_MIN_W: f32 = 104.0;
const CHIPS: [(&str, Filter); 3] = [
    ("All", Filter::All),
    ("Active", Filter::Active),
    ("Done", Filter::Done),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    All,
    Active,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Adds the title typed so far (only offered when there is one).
    Add,
    Toggle(u32),
    Delete(u32),
    ClearDone,
    Filter(Filter),
    /// Long press on a row: pin it (marked with an accent bar) or unpin it.
    Pin(u32),
}

struct Task {
    id: u32,
    title: String,
    done: bool,
    /// When it was last toggled, to animate the check mark.
    toggled_at: u64,
    pinned: bool,
}

pub struct Todo {
    tasks: Vec<Task>,
    next_id: u32,
    filter: Filter,
    /// What the "new task" field holds.
    draft: String,
}

const NEW_TASK: &str = "new_task";

impl Todo {
    /// A list with `n` open tasks titled "Task 0001", "Task 0002", ... (benchmarks and tests).
    pub fn seeded(n: usize) -> Self {
        let tasks = (1..=n)
            .map(|i| Task {
                id: i as u32,
                title: format!("Task {i:04}"),
                done: false,
                toggled_at: 0,
                pinned: false,
            })
            .collect();
        Todo {
            tasks,
            next_id: n as u32 + 1,
            filter: Filter::All,
            draft: String::new(),
        }
    }

    fn add_draft(&mut self) -> bool {
        let title = self.draft.trim().to_string();
        if title.is_empty() {
            return false;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            title,
            done: false,
            toggled_at: 0,
            pinned: false,
        });
        self.draft.clear();
        true
    }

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

    fn new(env: &Env) -> Self {
        // Benchmarks: a `bench_rows.txt` in the data dir starts the app with that many tasks.
        let rows =
            std::fs::read_to_string(std::path::Path::new(&env.data_dir).join("bench_rows.txt"))
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok());
        if let Some(n) = rows.filter(|&n| n > 0 && !env.data_dir.is_empty()) {
            return Todo::seeded(n);
        }
        let tasks = ["Buy milk", "Write the framework", "Ship it"]
            .iter()
            .enumerate()
            .map(|(i, t)| Task {
                id: i as u32 + 1,
                title: t.to_string(),
                done: false,
                toggled_at: 0,
                pinned: false,
            })
            .collect();
        Todo {
            tasks,
            next_id: 4,
            filter: Filter::All,
            draft: String::new(),
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let left = self.tasks.iter().filter(|t| !t.done).count();
        let l = column()
            .pad(16.0)
            .gap(12.0)
            .child(
                column()
                    .child(item("title").h(40.0))
                    .child(item("left").h(22.0)),
            )
            .child(
                row()
                    .h(48.0)
                    .gap(8.0)
                    .child(item("field").grow(1.0))
                    .child(item("add").w(80.0)),
            )
            .child(item("chips").h(40.0))
            .child(item("list").grow(1.0))
            .child(item("footer").h(52.0)) // always reserved, so the list does not jump when it appears
            .solve(ui.safe);
        ui.label("Todo", l["title"], 28.0, true);
        ui.muted(&format!("{left} left"), l["left"], 15.0);

        // New task: a text field and an Add button (offered only once there is a title).
        ui.text_field(NEW_TASK, l["field"], &self.draft, "What needs doing?");
        if self.draft.trim().is_empty() {
            ui.disabled_button(l["add"], "Add");
        } else {
            ui.button(l["add"], "Add", ButtonKind::Primary, Action::Add);
        }

        // Filter chips.
        // They share the row on a normal phone and scroll sideways when the screen is too narrow.
        let strip = l["chips"];
        let chip_w = ((strip.w - 16.0) / 3.0).max(CHIP_MIN_W);
        ui.hscroll_area("filters", strip, chip_w * 3.0 + 16.0, |ui, c| {
            for (i, (label, f)) in CHIPS.into_iter().enumerate() {
                let kind = if self.filter == f {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                };
                ui.button(
                    Rect::new(c.x + i as f32 * (chip_w + 8.0), c.y, chip_w, c.h),
                    label,
                    kind,
                    Action::Filter(f),
                );
            }
        });

        // Rows: a scrolling, virtualized list between the chips and the footer.
        let rows: Vec<&Task> = self.visible().collect();
        let list = l["list"];
        if rows.is_empty() {
            ui.muted(
                "Nothing here.",
                Rect::new(list.x, list.y, list.w, 24.0),
                16.0,
            );
        }
        ui.list("tasks", list, ROW_H + 8.0, rows.len(), |ui, i, slot| {
            let t = rows[i];
            let card = Rect::new(slot.x, slot.y, slot.w, ROW_H);
            ui.card(card);
            let (theme_text, theme_muted, accent) =
                (ui.theme.text, ui.theme.muted, ui.theme.accent);
            let r = row()
                .align(Align::Center)
                .insets(Insets {
                    left: 14.0,
                    ..Insets::default()
                })
                .gap(14.0)
                .child(item("check").size(26.0, 26.0))
                .child(item("title").grow(1.0).align_self(Align::Stretch))
                .child(item("delete").w(56.0).align_self(Align::Stretch))
                .solve(card);

            // Check box; the fill grows in when toggled.
            let boxr = r["check"];
            ui.fill(boxr, 8.0, with_alpha(theme_muted, 0.35));
            // `toggled_at == 0` means "never toggled": nothing to animate (tasks present at launch).
            let p = if t.toggled_at == 0 {
                1.0
            } else {
                ease_out(progress(ui.now, t.toggled_at, FADE_MS))
            };
            if p < 1.0 {
                ui.animate_until(t.toggled_at + FADE_MS as u64);
            }
            let fill = if t.done { p } else { 1.0 - p };
            if fill > 0.0 {
                let s = 26.0 * fill;
                ui.fill(
                    Rect::new(boxr.x + (26.0 - s) / 2.0, boxr.y + (26.0 - s) / 2.0, s, s),
                    8.0,
                    accent,
                );
            }
            if t.pinned {
                ui.fill(
                    Rect::new(card.x, card.y + 10.0, 5.0, card.h - 20.0),
                    2.5,
                    accent,
                );
            }
            // Tap checks it off; a long press pins it.
            ui.hit_checkbox_long(
                Rect::new(card.x, card.y, card.w - 64.0, card.h),
                &t.title,
                t.done,
                Action::Toggle(t.id),
                Action::Pin(t.id),
            );

            let color = if t.done {
                with_alpha(theme_text, 0.45)
            } else {
                theme_text
            };
            ui.text(
                t.title.clone(),
                r["title"],
                17.0,
                false,
                color,
                TextAlign::Left,
            );
            ui.text(
                "✕",
                r["delete"],
                16.0,
                false,
                theme_muted,
                TextAlign::Center,
            );
            ui.hit_labeled(
                r["delete"],
                &format!("Delete {}", t.title),
                Action::Delete(t.id),
            );
        });

        // Footer action, pinned to the bottom of the safe area.
        if self.tasks.iter().any(|t| t.done) {
            ui.button(
                l["footer"],
                "Clear done",
                ButtonKind::Secondary,
                Action::ClearDone,
            );
        }
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::Add => {
                self.add_draft();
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
            Action::Pin(id) => {
                if let Some(t) = self.tasks.iter_mut().find(|t| t.id == id) {
                    t.pinned = !t.pinned;
                }
            }
        }
    }

    fn on_input(&mut self, field: &str, input: Input, _cx: &mut Cx) -> bool {
        if field != NEW_TASK {
            return false;
        }
        match input {
            Input::Submit => self.add_draft(),
            edit => edit.apply(&mut self.draft),
        }
    }

    // The new-task field is edited at the caret: tap to move it, long press to select, Cut / Copy / Paste.
    fn caret_editing() -> bool {
        true
    }

    fn on_edit(&mut self, field: &str, edit: Edit, _cx: &mut Cx) -> bool {
        field == NEW_TASK && edit.apply(&mut self.draft)
    }

    fn action_id(a: &Action) -> String {
        match a {
            Action::Add => "Add".into(),
            Action::Toggle(id) => format!("Toggle:{id}"),
            Action::Delete(id) => format!("Delete:{id}"),
            Action::ClearDone => "ClearDone".into(),
            Action::Filter(f) => format!("Filter:{f:?}"),
            Action::Pin(id) => format!("Pin:{id}"),
        }
    }

    fn parse_action(id: &str) -> Option<Action> {
        let id = id.trim().to_lowercase();
        let (head, arg) = id
            .split_once(':')
            .map_or((id.as_str(), ""), |(h, a)| (h, a));
        Some(match head {
            "add" => Action::Add,
            "clear" | "cleardone" => Action::ClearDone,
            "toggle" => Action::Toggle(arg.parse().ok()?),
            "delete" => Action::Delete(arg.parse().ok()?),
            "pin" => Action::Pin(arg.parse().ok()?),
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
            "draft": self.draft,
            "left": self.tasks.iter().filter(|t| !t.done).count(),
            "tasks": self.tasks.iter().map(|t| json!({ "id": t.id, "title": t.title, "done": t.done, "pinned": t.pinned })).collect::<Vec<_>>(),
        })
    }
}

rustcanvas::host!(Todo);
