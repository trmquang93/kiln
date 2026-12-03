//! Accessibility tree: the semantic view of one frame, for VoiceOver / TalkBack and for agents.
//!
//! Widgets register a `Node` in the same call that draws and hit-tests them, and plain text is read
//! from the visible draw commands, so what is drawn, tappable, described and accessible cannot
//! drift apart. A plain struct instead of `accesskit`: accesskit is a large dependency with no
//! iOS adapter, and the hosts only need a flat list they can overlay with native elements.
use crate::app::App;
use crate::draw::DrawCmd;
use crate::geom::Rect;
use crate::runtime::Runtime;
use crate::ui::Target;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Tappable; `action` is its action id.
    Button,
    /// On/off row; `checked` says which.
    Switch,
    /// Check box row; `checked` says which.
    Checkbox,
    /// Visible text that does nothing.
    Text,
    /// Editable text; `value` is the content, `label` the placeholder, `action` is `Focus:<id>`.
    TextField,
    /// Scrollable region; `offset` / `max_offset` say where it is. Scroll it with `scroll <id> ..`.
    ScrollArea,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Button => "button",
            Role::Switch => "switch",
            Role::Checkbox => "checkbox",
            Role::Text => "text",
            Role::TextField => "textfield",
            Role::ScrollArea => "scrollarea",
        }
    }
}

/// What a widget registers while it draws (`A` is the app's action type).
#[derive(Clone, Debug)]
pub struct Node<A> {
    pub role: Role,
    /// None: use the visible text inside `rect` (set for raw `ui.hit`).
    pub label: Option<String>,
    pub rect: Rect,
    pub enabled: bool,
    pub focused: bool,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub value: Option<String>,
    /// Field or scroll-area id.
    pub id: Option<String>,
    pub target: Option<Target<A>>,
    pub scroll: Option<(f32, f32)>,
    /// What a long press on this node does (`Ui::hit_long`).
    pub long: Option<A>,
}

impl<A> Node<A> {
    pub fn new(role: Role, rect: Rect) -> Self {
        Node { role, label: None, rect, enabled: true, focused: false, checked: None, selected: None, value: None, id: None, target: None, scroll: None, long: None }
    }
}

/// One node of the resolved tree, in reading order (top to bottom, then left to right).
#[derive(Clone, Debug, PartialEq)]
pub struct A11yNode {
    pub role: Role,
    pub label: String,
    pub rect: Rect,
    pub enabled: bool,
    pub focused: bool,
    pub checked: Option<bool>,
    pub selected: Option<bool>,
    pub value: Option<String>,
    /// Field or scroll-area id.
    pub id: Option<String>,
    /// Action id to `perform` (buttons, switches, `Focus:<field>`); None when nothing can be done.
    pub action: Option<String>,
    pub offset: Option<f32>,
    pub max_offset: Option<f32>,
    /// Action id a long press runs (a custom action for VoiceOver / TalkBack); None when there is none.
    pub long_action: Option<String>,
}

fn round1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

impl A11yNode {
    pub fn to_json(&self) -> Value {
        let rect = [self.rect.x, self.rect.y, self.rect.w, self.rect.h].map(round1);
        let mut o = json!({
            "role": self.role.name(),
            "label": self.label,
            "rect": rect,
            "enabled": self.enabled,
            "focused": self.focused,
        });
        let m = o.as_object_mut().unwrap();
        if let Some(v) = self.checked {
            m.insert("checked".into(), json!(v));
        }
        if let Some(v) = self.selected {
            m.insert("selected".into(), json!(v));
        }
        if let Some(v) = &self.value {
            m.insert("value".into(), json!(v));
        }
        if let Some(v) = &self.id {
            m.insert("id".into(), json!(v));
        }
        if let Some(v) = &self.action {
            m.insert("action".into(), json!(v));
        }
        if let Some(v) = self.offset {
            m.insert("offset".into(), json!(round1(v)));
        }
        if let Some(v) = self.max_offset {
            m.insert("max_offset".into(), json!(round1(v)));
        }
        if let Some(v) = &self.long_action {
            m.insert("long_action".into(), json!(v));
        }
        o
    }
}

impl<A: App> Runtime<A> {
    /// The accessibility tree of the current frame. Text that is clipped away or nearly
    /// transparent is left out (as in `describe`), text drawn inside a button, switch or field
    /// belongs to that node's label, and the rest becomes `Text` nodes.
    pub fn accessibility(&mut self) -> Vec<A11yNode> {
        self.settle();
        let frame = self.frame();
        let texts: Vec<(&str, Rect)> = crate::agent::visible(&frame.cmds)
            .into_iter()
            .filter_map(|c| match c {
                DrawCmd::Text { text, x, y, w, h, color, .. } if color >> 24 >= 0x30 => Some((text.as_str(), Rect::new(*x, *y, *w, *h))),
                _ => None,
            })
            .collect();
        let inside = |r: &Rect, t: &Rect| r.contains(t.x + t.w / 2.0, t.y + t.h / 2.0);
        let mut out = Vec::new();
        for n in &frame.nodes {
            let action = n.target.as_ref().filter(|_| n.enabled).map(|t| match t {
                Target::Action(a) => A::action_id(a),
                Target::Focus(f) => format!("Focus:{f}"),
            });
            let label = n.label.clone().unwrap_or_else(|| {
                let joined = texts.iter().filter(|(_, t)| inside(&n.rect, t)).map(|(s, _)| *s).collect::<Vec<_>>().join(", ");
                if joined.is_empty() {
                    action.clone().or_else(|| n.id.clone()).unwrap_or_default()
                } else {
                    joined
                }
            });
            out.push(A11yNode {
                role: n.role,
                label,
                rect: n.rect,
                enabled: n.enabled,
                focused: n.focused,
                checked: n.checked,
                selected: n.selected,
                value: n.value.clone(),
                id: n.id.clone(),
                action,
                offset: n.scroll.map(|s| s.0),
                max_offset: n.scroll.map(|s| s.1),
                long_action: n.long.as_ref().filter(|_| n.enabled).map(A::action_id),
            });
        }
        // Text that no button, switch or field already speaks for.
        let leaves: Vec<Rect> = frame.nodes.iter().filter(|n| n.role != Role::ScrollArea).map(|n| n.rect).collect();
        for (s, t) in texts {
            if !leaves.iter().any(|r| inside(r, &t)) {
                out.push(A11yNode { role: Role::Text, label: s.to_string(), rect: t, enabled: true, focused: false, checked: None, selected: None, value: None, id: None, action: None, offset: None, max_offset: None, long_action: None });
            }
        }
        // Reading order; a scroll area comes before what is inside it.
        out.sort_by(|a, b| {
            let key = |n: &A11yNode| (n.rect.y.round() as i64, n.rect.x.round() as i64, n.role != Role::ScrollArea);
            key(a).cmp(&key(b))
        });
        out
    }
}
