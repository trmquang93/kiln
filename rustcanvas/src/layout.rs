//! Declarative flex layout: describe the screen as nested `row` / `column` / `spacer` / `item`
//! nodes (constraints down, sizes up), `solve` it into the area you give, and read plain `Rect`s
//! back by key. The rects then go to the same `Ui` widget calls as hand-written ones, so what is
//! drawn is still what is tappable and what `describe()` lists; layout never registers hits.
//!
//! ```
//! use rustcanvas::layout::{column, item, row, spacer};
//! use rustcanvas::Rect;
//! let l = column().pad(16.0).gap(12.0)
//!     .child(item("title").h(40.0))
//!     .child(row().h(48.0).gap(8.0).child(item("field").grow(1.0)).child(item("add").w(80.0)))
//!     .child(spacer())
//!     .child(item("footer").h(52.0))
//!     .solve(Rect::new(0.0, 0.0, 400.0, 800.0));
//! assert_eq!(l["title"], Rect::new(16.0, 16.0, 368.0, 40.0));
//! assert_eq!(l["add"], Rect::new(304.0, 68.0, 80.0, 48.0));
//! assert_eq!(l["footer"].bottom(), 784.0);
//! ```
//!
//! Model (CSS flexbox, in points): a container lays children along its main axis (`row` = x,
//! `column` = y). Each child has an optional fixed size (`w`, `h`), a `grow` share of the leftover
//! main-axis space (like CSS `flex: n`, basis 0) and min/max limits. Children do NOT shrink by
//! default: when they do not fit they overflow, so fixed controls keep a tappable size and a
//! `grow` item simply gets 0. Across the axis children stretch unless you set `align`. Text
//! nodes (`text(s, size)`) size and wrap with the app's text engine (`text` module).
//! Rects are not rounded to whole points, so they equal the hand-computed ones.
use crate::geom::{Insets, Rect};
use crate::text;
use crate::ui::LINE_HEIGHT;
use std::ops::Index;
use taffy::prelude::{auto, length, zero};
use taffy::{AvailableSpace, Display, FlexDirection, NodeId, Size, Style, TaffyTree};

/// Cross-axis alignment of children (`Node::align`, `Node::align_self`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    /// Fill the cross axis (the default), unless the child has a fixed cross size.
    Stretch,
    Start,
    Center,
    End,
}

/// Main-axis distribution of leftover space between children (`Node::justify`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone)]
enum Kind {
    Container,
    Text { text: String, size: f32 },
}

/// One node of a layout tree. Build with `row()`, `column()`, `spacer()`, `item(key)`, `text(..)`.
#[derive(Clone)]
pub struct Node {
    key: Option<String>,
    kind: Kind,
    vertical: bool,
    w: Option<f32>,
    h: Option<f32>,
    min_w: Option<f32>,
    min_h: Option<f32>,
    max_w: Option<f32>,
    max_h: Option<f32>,
    grow: f32,
    shrink: f32,
    gap: f32,
    pad: Insets,
    align: Align,
    align_self: Option<Align>,
    justify: Justify,
    children: Vec<Node>,
}

impl Node {
    fn new(vertical: bool, kind: Kind) -> Self {
        let shrink = if matches!(kind, Kind::Text { .. }) {
            1.0
        } else {
            0.0
        };
        Node {
            key: None,
            kind,
            vertical,
            w: None,
            h: None,
            min_w: None,
            min_h: None,
            max_w: None,
            max_h: None,
            grow: 0.0,
            shrink,
            gap: 0.0,
            pad: Insets::default(),
            align: Align::Stretch,
            align_self: None,
            justify: Justify::Start,
            children: Vec::new(),
        }
    }

    /// Names this node: its solved rect is `layout[key]`. Keys must be unique within one tree.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn w(mut self, w: f32) -> Self {
        self.w = Some(w);
        self
    }
    pub fn h(mut self, h: f32) -> Self {
        self.h = Some(h);
        self
    }
    pub fn size(self, w: f32, h: f32) -> Self {
        self.w(w).h(h)
    }
    pub fn min_w(mut self, v: f32) -> Self {
        self.min_w = Some(v);
        self
    }
    pub fn min_h(mut self, v: f32) -> Self {
        self.min_h = Some(v);
        self
    }
    pub fn max_w(mut self, v: f32) -> Self {
        self.max_w = Some(v);
        self
    }
    pub fn max_h(mut self, v: f32) -> Self {
        self.max_h = Some(v);
        self
    }
    /// Takes a share of the leftover main-axis space (`grow(1.0)` everywhere = equal split;
    /// `grow(2.0)` gets twice as much). Like CSS `flex: n`: the share is on top of a basis of 0.
    pub fn grow(mut self, share: f32) -> Self {
        self.grow = share;
        self
    }
    /// Lets this node give up space when its siblings do not fit (default 0; text defaults to 1).
    pub fn shrink(mut self, share: f32) -> Self {
        self.shrink = share;
        self
    }
    /// Space between children, along the main axis.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
    /// Inner padding on every side.
    pub fn pad(self, p: f32) -> Self {
        self.insets(Insets {
            top: p,
            left: p,
            bottom: p,
            right: p,
        })
    }
    /// Inner padding, horizontal and vertical.
    pub fn pad_xy(self, x: f32, y: f32) -> Self {
        self.insets(Insets {
            top: y,
            left: x,
            bottom: y,
            right: x,
        })
    }
    /// Per-edge inner padding, e.g. `ui.insets` on a full-bleed root so content clears the bars.
    pub fn insets(mut self, i: Insets) -> Self {
        self.pad = i;
        self
    }
    /// How children sit across the axis (default `Stretch`).
    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }
    /// Overrides the parent's `align` for this node.
    pub fn align_self(mut self, a: Align) -> Self {
        self.align_self = Some(a);
        self
    }
    /// How leftover main-axis space is spread (default `Start`). Has no effect once a child grows.
    pub fn justify(mut self, j: Justify) -> Self {
        self.justify = j;
        self
    }
    pub fn child(mut self, c: Node) -> Self {
        self.children.push(c);
        self
    }
    pub fn children(mut self, cs: impl IntoIterator<Item = Node>) -> Self {
        self.children.extend(cs);
        self
    }

    /// Lays the tree out inside `area` (the root fills it) and returns the keyed rects.
    /// Pass `ui.safe` (or `ui.viewport` plus `.insets(ui.insets)` on the root).
    pub fn solve(&self, area: Rect) -> Layout {
        let mut tree: TaffyTree<Measure> = TaffyTree::new();
        tree.disable_rounding();
        let mut keys = Vec::new();
        let mut root = self.clone();
        root.w = Some(area.w);
        root.h = Some(area.h);
        let id = root.build(&mut tree, &mut keys, false);
        let avail = Size {
            width: AvailableSpace::Definite(area.w),
            height: AvailableSpace::Definite(area.h),
        };
        let measure =
            |input: taffy::LayoutInput, _id: NodeId, ctx: Option<&mut Measure>, style: &Style| {
                taffy::compute_leaf_layout(
                    input,
                    style,
                    |_, _| 0.0,
                    |known, avail| match ctx {
                        Some(m) => m.measure(known, avail),
                        None => Size::ZERO,
                    },
                )
            };
        tree.compute_layout_with_measure(id, avail, measure)
            .expect("layout");
        let mut rects: Vec<(String, Rect)> = Vec::with_capacity(keys.len());
        collect(&tree, id, (area.x, area.y), &keys, &mut rects);
        for (i, (k, _)) in rects.iter().enumerate() {
            assert!(
                !rects[..i].iter().any(|(o, _)| o == k),
                "layout key {k:?} used twice"
            );
        }
        Layout { rects }
    }

    fn build(
        &self,
        tree: &mut TaffyTree<Measure>,
        keys: &mut Vec<(NodeId, String)>,
        parent_vertical: bool,
    ) -> NodeId {
        let dim = |v: Option<f32>| v.map_or_else(auto, length);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: if self.vertical {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            size: Size {
                width: dim(self.w),
                height: dim(self.h),
            },
            min_size: Size {
                width: self.min_w.map_or_else(auto, length),
                height: self.min_h.map_or_else(auto, length),
            },
            max_size: Size {
                width: self.max_w.map_or_else(auto, length),
                height: self.max_h.map_or_else(auto, length),
            },
            flex_grow: self.grow,
            flex_shrink: self.shrink,
            gap: Size {
                width: length(self.gap),
                height: length(self.gap),
            },
            padding: taffy::Rect {
                left: length(self.pad.left),
                right: length(self.pad.right),
                top: length(self.pad.top),
                bottom: length(self.pad.bottom),
            },
            align_items: align_items(self.align),
            align_self: self.align_self.map(align_items),
            justify_content: justify(self.justify),
            ..Style::default()
        };
        // `flex: n` semantics: a growing node starts from basis 0 unless it has a size of its own.
        let own_main = if parent_vertical { self.h } else { self.w };
        if self.grow > 0.0 && own_main.is_none() {
            style.flex_basis = zero();
        }
        let id = match &self.kind {
            Kind::Text { text, size } => tree
                .new_leaf_with_context(
                    style,
                    Measure {
                        text: text.clone(),
                        size: *size,
                    },
                )
                .expect("leaf"),
            Kind::Container => {
                let kids: Vec<NodeId> = self
                    .children
                    .iter()
                    .map(|c| c.build(tree, keys, self.vertical))
                    .collect();
                tree.new_with_children(style, &kids).expect("node")
            }
        };
        if let Some(k) = &self.key {
            keys.push((id, k.clone()));
        }
        id
    }
}

fn align_items(a: Align) -> taffy::AlignItems {
    match a {
        Align::Stretch => taffy::AlignItems::STRETCH,
        Align::Start => taffy::AlignItems::FLEX_START,
        Align::Center => taffy::AlignItems::CENTER,
        Align::End => taffy::AlignItems::FLEX_END,
    }
}

fn justify(j: Justify) -> taffy::JustifyContent {
    match j {
        Justify::Start => taffy::JustifyContent::FLEX_START,
        Justify::Center => taffy::JustifyContent::CENTER,
        Justify::End => taffy::JustifyContent::FLEX_END,
        Justify::SpaceBetween => taffy::JustifyContent::SPACE_BETWEEN,
        Justify::SpaceAround => taffy::JustifyContent::SPACE_AROUND,
        Justify::SpaceEvenly => taffy::JustifyContent::SPACE_EVENLY,
    }
}

fn collect(
    tree: &TaffyTree<Measure>,
    id: NodeId,
    origin: (f32, f32),
    keys: &[(NodeId, String)],
    out: &mut Vec<(String, Rect)>,
) {
    let l = tree.layout(id).expect("layout");
    let (x, y) = (origin.0 + l.location.x, origin.1 + l.location.y);
    if let Some((_, k)) = keys.iter().find(|(n, _)| *n == id) {
        out.push((k.clone(), Rect::new(x, y, l.size.width, l.size.height)));
    }
    for c in tree.children(id).expect("children") {
        collect(tree, c, (x, y), keys, out);
    }
}

/// Text size from the app's text engine (real glyph metrics with a font, else the approximation).
struct Measure {
    text: String,
    size: f32,
}

impl Measure {
    fn measure(&self, known: Size<Option<f32>>, avail: Size<AvailableSpace>) -> Size<f32> {
        let width = known.width.unwrap_or_else(|| match avail.width {
            AvailableSpace::Definite(w) => text::measure(&self.text, self.size, false).min(w),
            AvailableSpace::MinContent => text::min_content(&self.text, self.size, false),
            AvailableSpace::MaxContent => text::measure(&self.text, self.size, false),
        });
        let height = known.height.unwrap_or_else(|| {
            text::wrap(&self.text, width, self.size, false).len() as f32 * self.size * LINE_HEIGHT
        });
        Size { width, height }
    }
}

/// Solved rects by key.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    rects: Vec<(String, Rect)>,
}

impl Layout {
    pub fn get(&self, key: &str) -> Option<Rect> {
        self.rects.iter().find(|(k, _)| k == key).map(|(_, r)| *r)
    }
    /// Every keyed rect, parents before children.
    pub fn iter(&self) -> impl Iterator<Item = (&str, Rect)> {
        self.rects.iter().map(|(k, r)| (k.as_str(), *r))
    }
}

/// `layout["key"]`; panics (listing the known keys) when the key does not exist: that is a typo
/// in the view, and every flow test would hit it.
impl Index<&str> for Layout {
    type Output = Rect;
    fn index(&self, key: &str) -> &Rect {
        match self.rects.iter().find(|(k, _)| k == key) {
            Some((_, r)) => r,
            None => panic!(
                "no layout key {key:?}; keys: {:?}",
                self.rects
                    .iter()
                    .map(|(k, _)| k.as_str())
                    .collect::<Vec<_>>()
            ),
        }
    }
}

/// A container that lays children out left to right.
pub fn row() -> Node {
    Node::new(false, Kind::Container)
}

/// A container that lays children out top to bottom.
pub fn column() -> Node {
    Node::new(true, Kind::Container)
}

/// A named leaf: reserve space and read its rect back as `layout[key]`.
pub fn item(key: impl Into<String>) -> Node {
    Node::new(false, Kind::Container).key(key)
}

/// Empty space that takes the leftover main-axis space (`grow(1.0)`).
pub fn spacer() -> Node {
    Node::new(false, Kind::Container).grow(1.0)
}

/// A text leaf sized from the text (wraps to the available width). Name it with `.key(..)`.
pub fn text(s: impl Into<String>, size: f32) -> Node {
    Node::new(
        false,
        Kind::Text {
            text: s.into(),
            size,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 300.0,
        h: 500.0,
    };

    #[test]
    fn column_stacks_fixed_children_from_the_area_origin() {
        let l = column()
            .child(item("a").h(40.0))
            .child(item("b").h(60.0))
            .solve(AREA);
        assert_eq!(l["a"], Rect::new(10.0, 20.0, 300.0, 40.0));
        assert_eq!(l["b"], Rect::new(10.0, 60.0, 300.0, 60.0));
    }

    #[test]
    fn row_places_children_left_to_right_and_stretches_across() {
        let l = row()
            .child(item("a").w(100.0))
            .child(item("b").w(50.0))
            .solve(AREA);
        assert_eq!(l["a"], Rect::new(10.0, 20.0, 100.0, 500.0));
        assert_eq!(l["b"], Rect::new(110.0, 20.0, 50.0, 500.0));
    }

    #[test]
    fn spacer_pushes_siblings_to_the_ends() {
        let l = column()
            .child(item("top").h(40.0))
            .child(spacer())
            .child(item("bottom").h(52.0))
            .solve(AREA);
        assert_eq!(l["top"].y, 20.0);
        assert_eq!(l["bottom"].bottom(), AREA.bottom());
        let l = row()
            .child(item("l").w(30.0))
            .child(spacer())
            .child(item("r").w(30.0))
            .solve(AREA);
        assert_eq!((l["l"].x, l["r"].right()), (AREA.x, AREA.right()));
    }

    #[test]
    fn grow_shares_leftover_space_by_weight() {
        let l = row()
            .gap(10.0)
            .child(item("fixed").w(50.0))
            .child(item("one").grow(1.0))
            .child(item("two").grow(2.0))
            .solve(AREA);
        // 300 - 50 - 2 gaps of 10 = 230 to share 1:2.
        assert!((l["one"].w - 230.0 / 3.0).abs() < 0.01);
        assert!((l["two"].w - 460.0 / 3.0).abs() < 0.01);
        assert_eq!(l["two"].right(), AREA.right());
    }

    #[test]
    fn equal_columns_match_rect_columns() {
        let area = Rect::new(16.0, 0.0, 361.0, 40.0);
        let l = row()
            .gap(8.0)
            .children((0..3).map(|i| item(format!("c{i}")).grow(1.0)))
            .solve(area);
        for (i, r) in area.columns(3, 8.0).into_iter().enumerate() {
            assert_eq!(l[&format!("c{i}")], r);
        }
    }

    #[test]
    fn grow_with_its_own_size_keeps_that_size_as_the_basis() {
        let l = row()
            .child(item("a").w(100.0).grow(1.0))
            .child(item("b").grow(1.0))
            .solve(AREA);
        assert_eq!(l["a"].w, 200.0, "100 basis + half of the 200 left");
        assert_eq!(l["b"].w, 100.0);
    }

    #[test]
    fn gap_and_padding_inset_the_children() {
        let l = column()
            .pad(16.0)
            .gap(12.0)
            .child(item("a").h(40.0))
            .child(item("b").h(40.0))
            .solve(AREA);
        assert_eq!(l["a"], Rect::new(26.0, 36.0, 268.0, 40.0));
        assert_eq!(l["b"].y, 36.0 + 40.0 + 12.0);
        let l = column()
            .pad_xy(5.0, 7.0)
            .child(item("a").grow(1.0))
            .solve(AREA);
        assert_eq!(l["a"], Rect::new(15.0, 27.0, 290.0, 486.0));
        let i = Insets {
            top: 1.0,
            left: 2.0,
            bottom: 3.0,
            right: 4.0,
        };
        assert_eq!(
            column().insets(i).child(item("a").grow(1.0)).solve(AREA)["a"],
            Rect::new(12.0, 21.0, 294.0, 496.0)
        );
    }

    #[test]
    fn align_places_children_across_the_axis() {
        let kids = || {
            [
                item("s").size(40.0, 20.0).align_self(Align::Start),
                item("c").size(40.0, 20.0).align_self(Align::Center),
                item("e").size(40.0, 20.0).align_self(Align::End),
            ]
        };
        let l = column().children(kids()).solve(AREA);
        assert_eq!(
            (l["s"].x, l["c"].x, l["e"].x),
            (10.0, 10.0 + 130.0, 10.0 + 260.0)
        );
        let l = column()
            .align(Align::Center)
            .child(item("a").size(100.0, 10.0))
            .solve(AREA);
        assert_eq!(l["a"].x, 110.0);
        let l = row()
            .align(Align::End)
            .child(item("a").size(10.0, 100.0))
            .solve(AREA);
        assert_eq!(l["a"].bottom(), AREA.bottom());
        // Stretch (the default) fills the cross axis only when no cross size is set.
        assert_eq!(column().child(item("a").h(10.0)).solve(AREA)["a"].w, 300.0);
    }

    #[test]
    fn justify_spreads_the_main_axis() {
        let l = column()
            .justify(Justify::Center)
            .child(item("a").h(100.0))
            .solve(AREA);
        assert_eq!(l["a"].y, 20.0 + 200.0);
        let l = column()
            .justify(Justify::End)
            .child(item("a").h(100.0))
            .solve(AREA);
        assert_eq!(l["a"].bottom(), AREA.bottom());
        let l = row()
            .justify(Justify::SpaceBetween)
            .child(item("a").w(50.0))
            .child(item("b").w(50.0))
            .solve(AREA);
        assert_eq!((l["a"].x, l["b"].right()), (10.0, 310.0));
    }

    #[test]
    fn min_and_max_limit_a_growing_item() {
        let l = row()
            .child(item("a").grow(1.0).max_w(120.0))
            .child(item("b").grow(1.0).min_w(200.0))
            .solve(AREA);
        assert!(l["a"].w <= 120.0 && l["b"].w >= 200.0);
        assert!((l["a"].w + l["b"].w - 300.0).abs() < 0.01);
    }

    #[test]
    fn fixed_children_overflow_instead_of_shrinking_and_growers_get_nothing() {
        let l = column()
            .child(item("a").h(300.0))
            .child(item("b").h(300.0))
            .child(item("list").grow(1.0))
            .solve(AREA);
        assert_eq!((l["a"].h, l["b"].h), (300.0, 300.0));
        assert_eq!(l["list"].h, 0.0);
        assert!(l["b"].bottom() > AREA.bottom());
    }

    #[test]
    fn nested_containers_report_absolute_rects() {
        let l = column()
            .pad(10.0)
            .child(
                row()
                    .key("bar")
                    .h(50.0)
                    .gap(5.0)
                    .child(item("l").grow(1.0))
                    .child(item("r").w(40.0)),
            )
            .child(item("rest").grow(1.0))
            .solve(AREA);
        assert_eq!(l["bar"], Rect::new(20.0, 30.0, 280.0, 50.0));
        assert_eq!(l["l"], Rect::new(20.0, 30.0, 235.0, 50.0));
        assert_eq!(l["r"], Rect::new(260.0, 30.0, 40.0, 50.0));
        assert_eq!(l["rest"], Rect::new(20.0, 80.0, 280.0, 430.0));
    }

    #[test]
    fn text_is_sized_from_the_approximate_measure_and_wraps() {
        // 5 glyphs of size 20 = 50 wide, one line of 27.
        let l = column()
            .align(Align::Start)
            .child(text("hello", 20.0).key("t"))
            .solve(AREA);
        assert_eq!(l["t"], Rect::new(10.0, 20.0, 50.0, 27.0));
        // Stretched to a narrow column it wraps: "aaa bbb ccc" at 16pt, 7 glyphs wide.
        let narrow = Rect::new(0.0, 0.0, 7.0 * 8.0, 500.0);
        let l = column()
            .child(text("aaa bbb ccc", 16.0).key("t"))
            .solve(narrow);
        assert_eq!(l["t"].h, 2.0 * 16.0 * 1.35);
        // A growing text in a row takes the leftover width, beside a fixed sibling.
        let l = row()
            .child(text("title", 17.0).key("t").grow(1.0))
            .child(item("x").w(56.0))
            .solve(AREA);
        assert_eq!(l["x"].right(), AREA.right());
        assert_eq!(l["t"].w, 300.0 - 56.0);
    }

    #[test]
    fn solving_is_deterministic_and_does_not_round() {
        let area = Rect::new(0.5, 0.25, 100.0, 10.0);
        let a = row()
            .child(item("a").grow(1.0))
            .child(item("b").grow(1.0))
            .child(item("c").grow(1.0))
            .solve(area);
        assert!(
            (a["a"].w - 100.0 / 3.0).abs() < 1e-4,
            "no rounding to whole points"
        );
        assert_eq!(a["a"].x, 0.5);
        let b = row()
            .child(item("a").grow(1.0))
            .child(item("b").grow(1.0))
            .child(item("c").grow(1.0))
            .solve(area);
        assert_eq!(a["c"], b["c"]);
    }

    #[test]
    fn a_zero_sized_area_does_not_panic() {
        let l = column()
            .pad(16.0)
            .child(item("a").h(40.0))
            .child(item("b").grow(1.0))
            .solve(Rect::new(0.0, 0.0, 0.0, 0.0));
        assert_eq!(l["b"].h, 0.0);
    }

    #[test]
    #[should_panic(expected = "used twice")]
    fn duplicate_keys_are_rejected() {
        column().child(item("a")).child(item("a")).solve(AREA);
    }

    #[test]
    #[should_panic(expected = "no layout key")]
    fn unknown_keys_panic_with_the_known_ones() {
        let l = column().child(item("a")).solve(AREA);
        let _ = l["b"];
    }

    #[test]
    fn layout_respects_per_edge_safe_area_insets() {
        use crate::theme::Theme;
        use crate::ui::Ui;
        let insets = Insets {
            top: 0.0,
            left: 59.0,
            bottom: 21.0,
            right: 59.0,
        }; // landscape notch
        let ui = Ui::<u8>::new(852.0, 393.0, insets, Theme::new(false), 0, None);
        let via_safe = column().child(item("a").grow(1.0)).solve(ui.safe);
        let via_padding = column()
            .insets(ui.insets)
            .child(item("a").grow(1.0))
            .solve(ui.viewport);
        assert_eq!(via_safe["a"], via_padding["a"]);
        assert_eq!(via_safe["a"], Rect::new(59.0, 0.0, 734.0, 372.0));
        let top_only = column()
            .insets(ui.insets.only(crate::geom::Edges::TOP))
            .child(item("a").grow(1.0))
            .solve(ui.viewport);
        assert_eq!(top_only["a"], ui.safe_edges(crate::geom::Edges::TOP));
    }
}
