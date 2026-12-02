//! Immediate-mode UI. A widget draws and registers its tappable region in one call, so what is
//! drawn and what can be tapped cannot disagree.
use crate::a11y::{Node, Role};
use crate::draw::{Argb, DrawCmd, TextAlign};
use crate::geom::{Edges, Insets, Rect};
use crate::theme::{with_alpha, Theme};
use std::collections::HashMap;

pub const LINE_HEIGHT: f32 = 1.35;
pub const GLYPH_WIDTH: f32 = 0.5;
pub const TAB_H: f32 = 56.0;

/// Greedy word wrap using an approximate glyph width (hosts never measure text).
pub fn wrap(text: &str, width: f32, size: f32) -> Vec<String> {
    let max_chars = ((width / (size * GLYPH_WIDTH)).floor() as usize).max(1);
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let len = line.chars().count() + word.chars().count() + usize::from(!line.is_empty());
            if !line.is_empty() && len > max_chars {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        lines.push(line);
    }
    lines
}

pub fn paragraph_height(text: &str, width: f32, size: f32) -> f32 {
    wrap(text, width, size).len() as f32 * size * LINE_HEIGHT
}

/// What a tappable region does.
#[derive(Clone, Debug, PartialEq)]
pub enum Target<A> {
    /// Run the app's action.
    Action(A),
    /// Give a text field keyboard focus (the field id).
    Focus(String),
}

/// A tappable region and what tapping it does.
#[derive(Clone, Debug)]
pub struct Hit<A> {
    pub rect: Rect,
    pub target: Target<A>,
}

impl<A> Hit<A> {
    pub fn action(&self) -> Option<&A> {
        match &self.target {
            Target::Action(a) => Some(a),
            Target::Focus(_) => None,
        }
    }
}

/// A text field that is on screen this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldInfo {
    pub id: String,
    pub rect: Rect,
    pub value: String,
}

/// Which way a scroll area moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

impl Axis {
    pub fn name(self) -> &'static str {
        match self {
            Axis::Vertical => "vertical",
            Axis::Horizontal => "horizontal",
        }
    }
}

/// A scroll area that is on screen this frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollInfo {
    pub id: String,
    pub axis: Axis,
    pub rect: Rect,
    /// Content size along the axis (height for vertical areas, width for horizontal ones), padding included.
    pub content_len: f32,
    /// Where the content is scrolled to (0 = start). Inside `0..=max_offset` at rest; a little
    /// outside while the user pulls past an end or the bounce settles (it matches the pixels).
    pub offset: f32,
}

impl ScrollInfo {
    /// Size of the visible window along the axis.
    pub fn viewport_len(&self) -> f32 {
        match self.axis {
            Axis::Vertical => self.rect.h,
            Axis::Horizontal => self.rect.w,
        }
    }
    pub fn max_offset(&self) -> f32 {
        (self.content_len - self.viewport_len()).max(0.0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
}

/// A point in a frame under construction: everything registered after it belongs to one screen
/// (see `Ui::snapshot`, `Ui::shift_since`, `Ui::inert_since`).
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// Index of the first draw command after the mark (for `transform_since`).
    pub cmds: usize,
    hits: usize,
    nodes: usize,
    fields: usize,
    scrolls: usize,
}

/// Builds one frame. `A` is the app's action type.
pub struct Ui<A> {
    pub cmds: Vec<DrawCmd>,
    pub hits: Vec<Hit<A>>,
    /// Accessibility nodes, registered by the same widget calls that draw and hit-test.
    pub nodes: Vec<Node<A>>,
    pub theme: Theme,
    /// Whole view, including areas under the notch and home indicator.
    pub viewport: Rect,
    /// View minus the system insets.
    pub safe: Rect,
    /// The raw system insets (notch, home indicator, keyboard, side cutouts).
    pub insets: Insets,
    /// Milliseconds on the app clock; drive animations from this.
    pub now: u64,
    /// Latest time at which something is still moving (see `animate_until`).
    pub busy_until: u64,
    /// The action under the finger right now (drives the pressed look).
    pub pressed: Option<A>,
    /// The focused text field, if any.
    pub focus: Option<String>,
    /// Scroll position of each scroll area by id (the runtime owns it; areas clamp it).
    pub scroll_offsets: HashMap<String, f32>,
    pub fields: Vec<FieldInfo>,
    pub scrolls: Vec<ScrollInfo>,
}

impl<A: Clone + PartialEq> Ui<A> {
    pub fn new(width: f32, height: f32, insets: Insets, theme: Theme, now: u64, pressed: Option<A>) -> Self {
        let viewport = Rect::new(0.0, 0.0, width, height);
        let safe = Rect::new(
            insets.left,
            insets.top,
            (width - insets.left - insets.right).max(0.0),
            (height - insets.top - insets.bottom).max(0.0),
        );
        Ui {
            cmds: Vec::with_capacity(64),
            hits: Vec::new(),
            nodes: Vec::new(),
            theme,
            viewport,
            safe,
            insets,
            now,
            busy_until: 0,
            pressed,
            focus: None,
            scroll_offsets: HashMap::new(),
            fields: Vec::new(),
            scrolls: Vec::new(),
        }
    }

    /// Declares that something animates until `time` (ms on the app clock).
    pub fn animate_until(&mut self, time: u64) {
        self.busy_until = self.busy_until.max(time);
    }

    // ---- primitives ---------------------------------------------------------------------------

    pub fn fill(&mut self, r: Rect, radius: f32, color: Argb) {
        self.cmds.push(DrawCmd::RoundRect { x: r.x, y: r.y, w: r.w, h: r.h, radius, color });
    }

    pub fn text(&mut self, s: impl Into<String>, r: Rect, size: f32, bold: bool, color: Argb, align: TextAlign) {
        self.cmds.push(DrawCmd::Text { text: s.into(), x: r.x, y: r.y, w: r.w, h: r.h, size, bold, color, align });
    }

    /// Wrapped multi-line text; returns the height used.
    pub fn paragraph(&mut self, s: &str, r: Rect, size: f32, color: Argb) -> f32 {
        let lh = size * LINE_HEIGHT;
        let lines = wrap(s, r.w, size);
        for (i, line) in lines.iter().enumerate() {
            self.text(line.clone(), Rect::new(r.x, r.y + i as f32 * lh, r.w, lh), size, false, color, TextAlign::Left);
        }
        lines.len() as f32 * lh
    }

    pub fn image(&mut self, name: &str, r: Rect, tint: Argb) {
        self.cmds.push(DrawCmd::Image { name: name.to_string(), x: r.x, y: r.y, w: r.w, h: r.h, tint });
    }

    /// Makes a region tappable. Later hits are on top and win.
    /// Its accessibility label is the text drawn inside it; use `hit_labeled` to say more.
    pub fn hit(&mut self, r: Rect, action: A) {
        self.interactive(Node::new(Role::Button, r), Target::Action(action));
    }

    /// `hit` with an explicit accessibility label (e.g. "Delete Buy milk" for a bare "✕").
    pub fn hit_labeled(&mut self, r: Rect, label: &str, action: A) {
        let mut n = Node::new(Role::Button, r);
        n.label = Some(label.to_string());
        self.interactive(n, Target::Action(action));
    }

    /// `hit` for a check box row: accessibility says "checkbox", the label, and whether it is checked.
    pub fn hit_checkbox(&mut self, r: Rect, label: &str, checked: bool, action: A) {
        let mut n = Node::new(Role::Checkbox, r);
        n.label = Some(label.to_string());
        n.checked = Some(checked);
        self.interactive(n, Target::Action(action));
    }

    /// Registers a tappable region and its accessibility node together.
    fn interactive(&mut self, mut node: Node<A>, target: Target<A>) {
        self.hits.push(Hit { rect: node.rect, target: target.clone() });
        node.target = Some(target);
        self.nodes.push(node);
    }

    pub fn is_pressed(&self, action: &A) -> bool {
        self.pressed.as_ref() == Some(action)
    }

    // ---- widgets ------------------------------------------------------------------------------

    /// Index of the next draw command, for `fade_since`.
    pub fn mark(&self) -> usize {
        self.cmds.len()
    }

    /// Fades everything drawn since `mark` (alpha 0..1) and shifts it by (dx, dy).
    pub fn transform_since(&mut self, mark: usize, dx: f32, dy: f32, alpha: f32) {
        for c in &mut self.cmds[mark..] {
            match c {
                DrawCmd::RoundRect { x, y, color, .. } => {
                    *x += dx;
                    *y += dy;
                    *color = with_alpha(*color, alpha);
                }
                DrawCmd::Text { x, y, color, .. } => {
                    *x += dx;
                    *y += dy;
                    *color = with_alpha(*color, alpha);
                }
                DrawCmd::Image { x, y, tint, .. } => {
                    *x += dx;
                    *y += dy;
                    *tint = with_alpha(*tint, alpha);
                }
                DrawCmd::PushClip { x, y, .. } => {
                    *x += dx;
                    *y += dy;
                }
                DrawCmd::PopClip => {}
            }
        }
    }

    /// Where everything drawn and registered so far ends: pass it to `shift_since` / `inert_since`.
    pub fn snapshot(&self) -> Mark {
        Mark { cmds: self.cmds.len(), hits: self.hits.len(), nodes: self.nodes.len(), fields: self.fields.len(), scrolls: self.scrolls.len() }
    }

    /// Moves everything added since `m` sideways by `dx`: pixels, taps, accessibility nodes, fields
    /// and scroll areas together, so they keep agreeing. What ends up fully outside the view stops
    /// being tappable and is dropped from the tree; the rest is clipped to the view.
    pub fn shift_since(&mut self, m: Mark, dx: f32) {
        self.transform_since(m.cmds, dx, 0.0, 1.0);
        let view = self.viewport;
        let place = |r: &mut Rect| {
            r.x += dx;
            match r.intersect(&view) {
                Some(c) => {
                    *r = c;
                    true
                }
                None => false,
            }
        };
        let hits: Vec<Hit<A>> = self.hits.drain(m.hits..).collect();
        self.hits.extend(hits.into_iter().filter_map(|mut h| place(&mut h.rect).then_some(h)));
        let nodes: Vec<Node<A>> = self.nodes.drain(m.nodes..).collect();
        self.nodes.extend(nodes.into_iter().filter_map(|mut n| place(&mut n.rect).then_some(n)));
        let fields: Vec<FieldInfo> = self.fields.drain(m.fields..).collect();
        self.fields.extend(fields.into_iter().filter_map(|mut f| place(&mut f.rect).then_some(f)));
        for s in &mut self.scrolls[m.scrolls..] {
            s.rect.x += dx;
        }
    }

    /// Keeps what was drawn since `m` but makes it untouchable: no taps, accessibility nodes,
    /// fields or scroll areas. For a screen that is only on its way out.
    pub fn inert_since(&mut self, m: Mark) {
        self.hits.truncate(m.hits);
        self.nodes.truncate(m.nodes);
        self.fields.truncate(m.fields);
        self.scrolls.truncate(m.scrolls);
    }

    pub fn label(&mut self, s: &str, r: Rect, size: f32, bold: bool) {
        let c = self.theme.text;
        self.text(s, r, size, bold, c, TextAlign::Left);
    }

    pub fn muted(&mut self, s: &str, r: Rect, size: f32) {
        let c = self.theme.muted;
        self.text(s, r, size, false, c, TextAlign::Left);
    }

    pub fn card(&mut self, r: Rect) {
        let c = self.theme.card;
        self.fill(r, 14.0, c);
    }

    /// A filled button with a centered label; dims while pressed.
    pub fn button(&mut self, r: Rect, label: &str, kind: ButtonKind, action: A) {
        let t = &self.theme;
        let (bg, fg) = match kind {
            ButtonKind::Primary => (t.accent, 0xFFFFFFFF),
            ButtonKind::Secondary => (t.card, t.text),
            ButtonKind::Danger => (t.danger, 0xFFFFFFFF),
        };
        let a = if self.is_pressed(&action) { 0.8 } else { 1.0 };
        self.fill(r, 14.0, with_alpha(bg, a));
        self.text(label, r, 17.0, true, fg, TextAlign::Center);
        self.hit_labeled(r, label, action);
    }

    /// A card row with a label on the left and an on/off switch on the right; tapping anywhere toggles.
    pub fn toggle_row(&mut self, r: Rect, label: &str, on: bool, action: A) {
        self.card(r);
        let t = &self.theme;
        let (track_off, track_on, text) = (t.muted, t.accent, t.text);
        self.text(label, Rect::new(r.x + 16.0, r.y, r.w - 90.0, r.h), 17.0, false, text, TextAlign::Left);
        let track = Rect::new(r.right() - 66.0, r.y + (r.h - 30.0) / 2.0, 50.0, 30.0);
        self.fill(track, 15.0, if on { track_on } else { with_alpha(track_off, 0.5) });
        let knob_x = if on { track.right() - 27.0 } else { track.x + 3.0 };
        self.fill(Rect::new(knob_x, track.y + 3.0, 24.0, 24.0), 12.0, 0xFFFFFFFF);
        let mut n = Node::new(Role::Switch, r);
        n.label = Some(label.to_string());
        n.checked = Some(on);
        self.interactive(n, Target::Action(action));
    }

    /// A disabled button: drawn dimmed and NOT tappable (so agents do not see it as an action).
    pub fn disabled_button(&mut self, r: Rect, label: &str) {
        let (card, muted) = (self.theme.card, self.theme.muted);
        self.fill(r, 14.0, with_alpha(card, 0.6));
        self.text(label, r, 17.0, true, with_alpha(muted, 0.7), TextAlign::Center);
        let mut n = Node::new(Role::Button, r);
        n.label = Some(label.to_string());
        n.enabled = false;
        self.nodes.push(n);
    }

    /// A single-line text field. The app owns `value` and edits it in `App::on_input`; the runtime
    /// owns focus. Tapping the field focuses it (and the host shows the keyboard). The caret is
    /// always at the end. `id` must be stable and unique on screen: it is the agent's handle too.
    pub fn text_field(&mut self, id: &str, r: Rect, value: &str, placeholder: &str) {
        let focused = self.focus.as_deref() == Some(id);
        let t = &self.theme;
        let (card, text, muted, accent) = (t.card, t.text, t.muted, t.accent);
        if focused {
            self.fill(r.inset(-2.0), 14.0, accent);
            let bg = self.theme.bg;
            self.fill(r, 12.0, bg);
        } else {
            self.fill(r, 12.0, card);
        }
        let size = 17.0;
        let inner = Rect::new(r.x + 14.0, r.y, (r.w - 28.0).max(0.0), r.h);
        if value.is_empty() {
            self.text(placeholder, inner, size, false, muted, TextAlign::Left);
        } else {
            // Show the tail when the value is wider than the field.
            let max_chars = ((inner.w / (size * GLYPH_WIDTH)).floor() as usize).max(1);
            let n = value.chars().count();
            let shown: String = if n > max_chars { value.chars().skip(n - max_chars).collect() } else { value.to_string() };
            self.text(shown, inner, size, false, text, TextAlign::Left);
        }
        if focused {
            let n = value.chars().count().min(((inner.w / (size * GLYPH_WIDTH)).floor() as usize).max(1));
            let cx = (inner.x + n as f32 * size * GLYPH_WIDTH + 1.0).min(inner.right());
            self.fill(Rect::new(cx, r.y + (r.h - size * 1.2) / 2.0, 2.0, size * 1.2), 1.0, accent);
        }
        self.fields.push(FieldInfo { id: id.to_string(), rect: r, value: value.to_string() });
        let mut n = Node::new(Role::TextField, r);
        n.label = Some(if placeholder.is_empty() { id } else { placeholder }.to_string());
        n.value = Some(value.to_string());
        n.focused = focused;
        n.id = Some(id.to_string());
        self.interactive(n, Target::Focus(id.to_string()));
    }

    /// A vertically scrolling, clipped area. Lay content out inside the rect handed to `content`
    /// (its top is shifted up by the scroll offset; its height is `content_h`). Hit regions inside
    /// are clipped to the area. Drag, fling and bounce are handled by the runtime. `id` must be stable.
    pub fn scroll_area(&mut self, id: &str, r: Rect, content_h: f32, content: impl FnOnce(&mut Self, Rect)) {
        self.scroll_area_padded(id, r, 0.0, 0.0, content_h, content);
    }

    /// Like `scroll_area`, with empty space of `pad_top` before and `pad_bottom` after the content.
    /// Give `r` the full-bleed area (e.g. under the status bar and home indicator) and pass the
    /// insets as padding: content scrolls under the bars but rests clear of them.
    pub fn scroll_area_padded(&mut self, id: &str, r: Rect, pad_top: f32, pad_bottom: f32, content_h: f32, content: impl FnOnce(&mut Self, Rect)) {
        self.scroll_area_axis(id, Axis::Vertical, r, pad_top, pad_bottom, content_h, content);
    }

    /// A horizontally scrolling, clipped area: `scroll_area` turned sideways. `content` gets a rect
    /// `content_w` wide whose left edge is shifted left by the scroll offset.
    pub fn hscroll_area(&mut self, id: &str, r: Rect, content_w: f32, content: impl FnOnce(&mut Self, Rect)) {
        self.scroll_area_axis(id, Axis::Horizontal, r, 0.0, 0.0, content_w, content);
    }

    /// The one scroll widget behind `scroll_area` and `hscroll_area`: `content_len` is measured along
    /// `axis`, with `pad_start` / `pad_end` of empty space before and after it.
    #[allow(clippy::too_many_arguments)]
    pub fn scroll_area_axis(&mut self, id: &str, axis: Axis, r: Rect, pad_start: f32, pad_end: f32, content_len: f32, content: impl FnOnce(&mut Self, Rect)) {
        let content_len = content_len + pad_start + pad_end;
        let view = match axis {
            Axis::Vertical => r.h,
            Axis::Horizontal => r.w,
        };
        let max = (content_len - view).max(0.0);
        // The runtime may hand over an offset past either end (rubber band): draw it as is.
        let offset = self.scroll_offsets.get(id).copied().unwrap_or(0.0).clamp(-view, max + view);
        self.cmds.push(DrawCmd::PushClip { x: r.x, y: r.y, w: r.w, h: r.h });
        let (hit_mark, node_mark) = (self.hits.len(), self.nodes.len());
        let body = content_len - pad_start - pad_end;
        content(
            self,
            match axis {
                Axis::Vertical => Rect::new(r.x, r.y + pad_start - offset, r.w, body),
                Axis::Horizontal => Rect::new(r.x + pad_start - offset, r.y, body, r.h),
            },
        );
        self.cmds.push(DrawCmd::PopClip);
        // Taps only count where the content is actually visible.
        let inner: Vec<Hit<A>> = self.hits.drain(hit_mark..).collect();
        for mut h in inner {
            if let Some(clipped) = h.rect.intersect(&r) {
                h.rect = clipped;
                self.hits.push(h);
            }
        }
        let inner: Vec<Node<A>> = self.nodes.drain(node_mark..).collect();
        for mut n in inner {
            if let Some(clipped) = n.rect.intersect(&r) {
                n.rect = clipped;
                self.nodes.push(n);
            }
        }
        if max > 0.0 {
            let (track_len, track) = match axis {
                Axis::Vertical => ((r.h - 4.0).max(0.0), Rect::new(r.right() - 5.0, r.y + 2.0, 3.0, (r.h - 4.0).max(0.0))),
                Axis::Horizontal => ((r.w - 4.0).max(0.0), Rect::new(r.x + 2.0, r.bottom() - 5.0, (r.w - 4.0).max(0.0), 3.0)),
            };
            let thumb_len = (track_len * view / content_len).max(24.0).min(track_len);
            let thumb_at = (track_len - thumb_len) * offset.clamp(0.0, max) / max;
            let muted = self.theme.muted;
            let thumb = match axis {
                Axis::Vertical => Rect::new(track.x, track.y + thumb_at, track.w, thumb_len),
                Axis::Horizontal => Rect::new(track.x + thumb_at, track.y, thumb_len, track.h),
            };
            self.fill(thumb, 1.5, with_alpha(muted, 0.6));
        }
        self.scrolls.push(ScrollInfo { id: id.to_string(), axis, rect: r, content_len, offset });
        let mut n = Node::new(Role::ScrollArea, r);
        n.label = Some(id.to_string());
        n.id = Some(id.to_string());
        n.scroll = Some((offset, max));
        self.nodes.push(n);
    }

    /// A scrolling list of `count` equal-height rows. Only the rows that are visible are built, so
    /// a long list costs the same as a short one. `row(ui, index, rect)` draws one row.
    pub fn list(&mut self, id: &str, r: Rect, row_h: f32, count: usize, row: impl FnMut(&mut Self, usize, Rect)) {
        self.list_padded(id, r, 0.0, 0.0, row_h, count, row);
    }

    /// `list` with padding before the first and after the last row (see `scroll_area_padded`).
    #[allow(clippy::too_many_arguments)]
    pub fn list_padded(&mut self, id: &str, r: Rect, pad_top: f32, pad_bottom: f32, row_h: f32, count: usize, mut row: impl FnMut(&mut Self, usize, Rect)) {
        self.scroll_area_padded(id, r, pad_top, pad_bottom, row_h * count as f32, |ui, content| {
            let top = r.y - content.y; // distance from the first row's top to the viewport's top
            let first = (top / row_h).floor().max(0.0) as usize;
            let last = (((top + r.h) / row_h).ceil() as usize).min(count);
            for i in first..last {
                row(ui, i, Rect::new(content.x, content.y + i as f32 * row_h, content.w, row_h));
            }
        });
    }

    /// A bottom tab bar (clears the home indicator). Returns the content area above it, inset by 16.
    pub fn tab_bar(&mut self, tabs: &[(&str, A, bool)]) -> Rect {
        let insets_bottom = self.viewport.bottom() - self.safe.bottom();
        let bar_h = TAB_H + insets_bottom;
        let bar = Rect::new(0.0, self.viewport.bottom() - bar_h, self.viewport.w, bar_h);
        let card = self.theme.card;
        self.fill(bar, 0.0, card);
        let strip = Rect::new(self.safe.x, bar.y, self.safe.w, TAB_H.min(bar_h));
        let (accent, muted) = (self.theme.accent, self.theme.muted);
        for (r, (label, action, selected)) in strip.columns(tabs.len().max(1), 0.0).into_iter().zip(tabs) {
            self.text(*label, r, 14.0, *selected, if *selected { accent } else { muted }, TextAlign::Center);
            let mut n = Node::new(Role::Button, r);
            n.label = Some(label.to_string());
            n.selected = Some(*selected);
            self.interactive(n, Target::Action(action.clone()));
        }
        Rect::new(self.safe.x, self.safe.y, self.safe.w, (bar.y - self.safe.y).max(0.0)).inset(16.0)
    }

    /// The view minus the system insets on only the given edges: `safe_edges(Edges::TOP)` keeps
    /// clear of the notch but runs under the home indicator.
    pub fn safe_edges(&self, edges: Edges) -> Rect {
        let i = self.insets.only(edges);
        Rect::new(i.left, i.top, (self.viewport.w - i.left - i.right).max(0.0), (self.viewport.h - i.top - i.bottom).max(0.0))
    }

    /// Paints the theme background over the whole view. Call first.
    pub fn background(&mut self) {
        let (v, bg) = (self.viewport, self.theme.bg);
        self.fill(v, 0.0, bg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_breaks_on_words_and_respects_newlines() {
        assert_eq!(wrap("aaa bbb ccc", 7.0 * 16.0 * GLYPH_WIDTH, 16.0), vec!["aaa bbb", "ccc"]);
        assert_eq!(wrap("a\nb", 1000.0, 16.0), vec!["a", "b"]);
    }

    #[test]
    fn tab_bar_clears_the_home_indicator_and_returns_the_content_area() {
        let mut ui = Ui::<u8>::new(400.0, 800.0, Insets { top: 50.0, left: 0.0, bottom: 34.0, right: 0.0 }, Theme::new(false), 0, None);
        let content = ui.tab_bar(&[("A", 1, true), ("B", 2, false)]);
        assert!(content.bottom() <= 800.0 - 34.0 - TAB_H);
        assert!(content.y >= 50.0);
        assert!(ui.hits.iter().all(|h| h.rect.bottom() <= 800.0 - 34.0 + 0.01));
    }

    #[test]
    fn safe_edges_respects_only_the_chosen_sides() {
        let ui = Ui::<u8>::new(400.0, 800.0, Insets { top: 50.0, left: 10.0, bottom: 34.0, right: 20.0 }, Theme::new(false), 0, None);
        assert_eq!(ui.safe_edges(Edges::ALL), ui.safe);
        assert_eq!(ui.safe_edges(Edges::NONE), ui.viewport);
        assert_eq!(ui.safe_edges(Edges::TOP), Rect::new(0.0, 50.0, 400.0, 750.0));
        assert_eq!(ui.safe_edges(Edges::TOP | Edges::RIGHT), Rect::new(0.0, 50.0, 380.0, 750.0));
        assert_eq!(ui.safe_edges(Edges::VERTICAL), Rect::new(0.0, 50.0, 400.0, 716.0));
        assert_eq!(ui.insets.bottom, 34.0);
    }

    #[test]
    fn padded_list_scrolls_under_the_bars_but_rests_clear_of_them() {
        let mut ui = Ui::<u8>::new(400.0, 800.0, Insets { top: 50.0, left: 0.0, bottom: 34.0, right: 0.0 }, Theme::new(false), 0, None);
        let mut rows = Vec::new();
        ui.list_padded("l", ui.viewport, 50.0, 34.0, 100.0, 20, |_, i, r| rows.push((i, r.y)));
        assert_eq!(rows[0], (0, 50.0), "first row starts below the status bar");
        ui.scroll_offsets.insert("l".into(), 1284.0); // the end: 20 rows of 100 + both paddings - 800
        let mut rows = Vec::new();
        ui.list_padded("l", ui.viewport, 50.0, 34.0, 100.0, 20, |_, i, r| rows.push((i, r.y)));
        let (last, y) = *rows.last().unwrap();
        assert_eq!(last, 19);
        assert_eq!(y + 100.0, 800.0 - 34.0, "last row rests above the home indicator");
        assert!(rows[0].1 < 0.0 || rows[0].0 > 0, "earlier rows scroll under the top bar");
    }
}
