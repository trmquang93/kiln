//! Text selection: the state the runtime keeps (`Selection`), what a selectable widget reports each
//! frame (`SelectableInfo`) and the two actions of the Rust-drawn bubble (`SelOp`).
//!
//! A text becomes selectable with `Ui::selectable_paragraph` / `Ui::selectable_label` and a stable id.
//! The runtime owns the one selection there can be (per widget, never across widgets) and checks it
//! against every frame: the widget gone, or its text changed, clears it. Offsets are byte offsets into
//! the widget's text on character (grapheme cluster) boundaries.
use crate::geom::Rect;
use std::ops::Range;

/// What the bubble's two buttons do; also the ids of the actions an agent sees while a selection exists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelOp {
    /// Copy the selected text to the clipboard (`cx.copy`) and clear the selection.
    Copy,
    /// Select the whole text of the widget.
    SelectAll,
}

impl SelOp {
    /// `Selection:Copy` / `Selection:SelectAll`.
    pub fn id(self) -> &'static str {
        match self {
            SelOp::Copy => "Selection:Copy",
            SelOp::SelectAll => "Selection:SelectAll",
        }
    }

    pub fn parse(id: &str) -> Option<SelOp> {
        [SelOp::Copy, SelOp::SelectAll].into_iter().find(|o| o.id().eq_ignore_ascii_case(id.trim()))
    }

    pub fn label(self) -> &'static str {
        match self {
            SelOp::Copy => "Copy",
            SelOp::SelectAll => "Select All",
        }
    }
}

/// The selected part of one selectable text. `anchor` is where it started, `focus` the end that moves
/// (equal order is not required: `focus < anchor` is a selection made backwards).
#[derive(Clone, Debug, PartialEq)]
pub struct Selection {
    /// The widget's id.
    pub id: String,
    /// The widget's whole text when the selection was made (a changed text clears the selection).
    pub text: String,
    pub anchor: usize,
    pub focus: usize,
}

impl Selection {
    /// The selected bytes of `text`, start before end.
    pub fn range(&self) -> Range<usize> {
        self.anchor.min(self.focus)..self.anchor.max(self.focus)
    }

    /// The selected text.
    pub fn selected(&self) -> &str {
        &self.text[self.range()]
    }
}

/// A selectable text that was built this frame (`Ui::selectables`), with what it drew for the selection.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectableInfo {
    pub id: String,
    pub text: String,
    /// Union of the lines (clipped by scroll areas it sits in only through `visible`).
    pub rect: Rect,
    /// Byte range of each drawn line.
    pub lines: Vec<Range<usize>>,
    /// False once a scroll area or the view clips it away completely: it cannot be acted on then.
    pub visible: bool,
    /// The highlight rectangles drawn for the selection (empty when this text is not selected).
    pub sel_rects: Vec<Rect>,
    /// The bubble drawn above (or below) the selection, if any.
    pub bubble: Option<Rect>,
}

impl SelectableInfo {
    pub(crate) fn shift(&mut self, dx: f32) {
        self.rect.x += dx;
        for r in &mut self.sel_rects {
            r.x += dx;
        }
        if let Some(b) = &mut self.bubble {
            b.x += dx;
        }
    }
}
