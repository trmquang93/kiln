//! Immediate-mode UI. A widget draws and registers its tappable region in one call, so what is
//! drawn and what can be tapped cannot disagree.
use crate::draw::{Argb, DrawCmd, TextAlign};
use crate::geom::{Insets, Rect};
use crate::theme::{with_alpha, Theme};

pub const LINE_HEIGHT: f32 = 1.35;
const GLYPH_WIDTH: f32 = 0.5;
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

/// A tappable region and what tapping it does.
#[derive(Clone, Debug)]
pub struct Hit<A> {
    pub rect: Rect,
    pub action: A,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Danger,
}

/// Builds one frame. `A` is the app's action type.
pub struct Ui<A> {
    pub cmds: Vec<DrawCmd>,
    pub hits: Vec<Hit<A>>,
    pub theme: Theme,
    /// Whole view, including areas under the notch and home indicator.
    pub viewport: Rect,
    /// View minus the system insets.
    pub safe: Rect,
    /// Milliseconds on the app clock; drive animations from this.
    pub now: u64,
    /// Latest time at which something is still moving (see `animate_until`).
    pub busy_until: u64,
    /// The action under the finger right now (drives the pressed look).
    pub pressed: Option<A>,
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
        Ui { cmds: Vec::with_capacity(64), hits: Vec::new(), theme, viewport, safe, now, busy_until: 0, pressed }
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
    pub fn hit(&mut self, r: Rect, action: A) {
        self.hits.push(Hit { rect: r, action });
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
            }
        }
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
        self.hit(r, action);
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
        self.hit(r, action);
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
            self.hit(r, action.clone());
        }
        Rect::new(self.safe.x, self.safe.y, self.safe.w, (bar.y - self.safe.y).max(0.0)).inset(16.0)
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
}
