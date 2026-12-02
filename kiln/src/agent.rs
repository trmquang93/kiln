//! Agent API, generic over any `App`: inspect and drive the app by meaning instead of by pixels.
//! Everything is derived from the same frame the user sees, so an action is only listed if its
//! widget is really on screen and tappable.
use crate::app::App;
use crate::draw::{Dir, DrawCmd, Phase};
use crate::runtime::Runtime;
use serde_json::{json, Value};

pub const HELP: &str = "commands: ls | do <id> | swipe <dir> | tap <x> <y> | drag <x1> <y1> <x2> <y2> | quit";

impl<A: App> Runtime<A> {
    /// JSON: `screen`, `dark`, visible `texts`, available `actions` (id, label, rect) and `state`.
    pub fn describe(&mut self) -> String {
        self.settle();
        let frame = self.frame();
        // Only text the user can actually see (nearly transparent text counts as gone; dimmed text, e.g. a done task, still counts).
        let texts: Vec<&str> = frame
            .cmds
            .iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, color, .. } if color >> 24 >= 0x30 => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let actions: Vec<Value> = frame
            .hits
            .iter()
            .map(|hit| {
                let r = hit.rect;
                let id = A::action_id(&hit.action);
                let label = frame
                    .cmds
                    .iter()
                    .find_map(|c| match c {
                        DrawCmd::Text { text, x, y, w, h, .. } if r.contains(x + w / 2.0, y + h / 2.0) => Some(text.clone()),
                        _ => None,
                    })
                    .unwrap_or_else(|| id.clone());
                let rect: Vec<f64> = [r.x, r.y, r.w, r.h].iter().map(|v| (*v as f64 * 10.0).round() / 10.0).collect();
                json!({ "id": id, "label": label, "rect": rect })
            })
            .collect();
        let mut out = json!({
            "screen": self.app.screen(),
            "dark": self.app.dark(),
            "texts": texts,
            "actions": actions,
            "state": self.app.state(),
        });
        // Swipes work wherever the app reacts to them; list them so agents discover them.
        if self.accepts_swipes() {
            let list = out["actions"].as_array_mut().unwrap();
            for d in Dir::ALL {
                list.push(json!({ "id": format!("Swipe:{}", d.name()), "label": format!("swipe {}", d.name().to_lowercase()) }));
            }
        }
        out.to_string()
    }

    /// Probes whether the app reacts to swipes (without changing anything the user keeps).
    fn accepts_swipes(&self) -> bool {
        A::handles_swipes()
    }

    /// Performs an action by id; refuses actions that are not available right now.
    pub fn perform(&mut self, id: &str) -> String {
        self.settle();
        let available: Vec<String> = self.frame().hits.iter().map(|h| A::action_id(&h.action)).collect();
        if let Some(dir) = id.trim().strip_prefix("Swipe:").or_else(|| id.trim().strip_prefix("swipe:")).and_then(Dir::parse) {
            if !self.accepts_swipes() {
                return json!({ "ok": false, "error": format!("swiping does nothing on the {} screen", self.app.screen()), "available": available }).to_string();
            }
            let changed = self.swipe(dir);
            self.settle();
            return json!({ "ok": true, "changed": changed, "screen": self.app.screen() }).to_string();
        }
        let Some(action) = A::parse_action(id) else {
            return json!({ "ok": false, "error": format!("unknown action '{id}'"), "available": available }).to_string();
        };
        let wanted = A::action_id(&action);
        if !available.contains(&wanted) {
            return json!({ "ok": false, "error": format!("'{wanted}' is not available on the {} screen right now", self.app.screen()), "available": available }).to_string();
        }
        self.dispatch(action);
        self.settle();
        json!({ "ok": true, "screen": self.app.screen() }).to_string()
    }

    /// Runs one command line and returns its JSON reply ("" for blank lines and comments).
    pub fn run_command(&mut self, line: &str) -> String {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            return String::new();
        }
        let mut parts = line.split_whitespace();
        let cmd = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();
        match cmd {
            "ls" | "state" => self.describe(),
            "do" => self.perform(&rest.join(" ")),
            "swipe" => self.perform(&format!("Swipe:{}", rest.first().unwrap_or(&""))),
            "tap" | "drag" => self.pointer_command(cmd, &rest),
            "help" => HELP.to_string(),
            other => json!({ "ok": false, "error": format!("unknown command '{other}'") }).to_string(),
        }
    }

    /// Real pointer events, so hit-testing and gesture recognition are exercised too.
    fn pointer_command(&mut self, cmd: &str, args: &[&str]) -> String {
        let n: Vec<f32> = args.iter().filter_map(|a| a.parse().ok()).collect();
        let (from, to) = match (cmd, n.as_slice()) {
            ("tap", [x, y]) => ((*x, *y), (*x, *y)),
            ("drag", [x1, y1, x2, y2]) => ((*x1, *y1), (*x2, *y2)),
            _ => return json!({ "ok": false, "error": "usage: tap <x> <y> | drag <x1> <y1> <x2> <y2>" }).to_string(),
        };
        let mut changed = self.pointer(Phase::Down, from.0, from.1);
        if from != to {
            changed |= self.pointer(Phase::Move, (from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
        }
        changed |= self.pointer(Phase::Up, to.0, to.1);
        self.settle();
        json!({ "ok": true, "changed": changed }).to_string()
    }

    /// File inbox for a running app: runs `<data_dir>/agent-in.txt` (commands separated by `;` or
    /// newlines), writes the replies to `agent-out.txt`, deletes the input. True = repaint.
    pub fn pump(&mut self) -> bool {
        if self.data_dir.is_empty() {
            return false;
        }
        let dir = std::path::Path::new(&self.data_dir);
        let (input, output) = (dir.join("agent-in.txt"), dir.join("agent-out.txt"));
        let Ok(text) = std::fs::read_to_string(&input) else { return false };
        let _ = std::fs::remove_file(&input);
        let replies: Vec<String> = text.split([';', '\n']).map(|l| self.run_command(l)).filter(|r| !r.is_empty()).collect();
        let _ = std::fs::write(&output, replies.join("\n") + "\n");
        true
    }
}
