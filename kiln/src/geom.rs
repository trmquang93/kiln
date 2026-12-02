//! Geometry in logical points (iOS pt / Android dp). Hosts only scale.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }
    /// The overlap of two rects, or None when they do not overlap.
    pub fn intersect(&self, o: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (r, b) = (self.right().min(o.right()), self.bottom().min(o.bottom()));
        (r > x && b > y).then(|| Rect::new(x, y, r - x, b - y))
    }
    /// Shrink by `d` on every side (never below zero size).
    pub fn inset(&self, d: f32) -> Rect {
        let (w, h) = ((self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0));
        Rect::new(self.x + (self.w - w) / 2.0, self.y + (self.h - h) / 2.0, w, h)
    }
    /// Split into `n` equal columns separated by `gap`.
    pub fn columns(&self, n: usize, gap: f32) -> Vec<Rect> {
        let w = ((self.w - gap * (n as f32 - 1.0)) / n as f32).max(0.0);
        (0..n).map(|i| Rect::new(self.x + i as f32 * (w + gap), self.y, w, self.h)).collect()
    }
    /// A rect of width `w` centered horizontally in this one, at this one's top.
    pub fn centered_w(&self, w: f32) -> Rect {
        let w = w.min(self.w);
        Rect::new(self.x + (self.w - w) / 2.0, self.y, w, self.h)
    }
}

/// Space the system covers (notch, home indicator, system bars).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
}

/// Hands out full-width rows top to bottom.
pub struct Stack {
    area: Rect,
    y: f32,
}

impl Stack {
    pub fn new(area: Rect) -> Self {
        Self { area, y: area.y }
    }
    pub fn row(&mut self, h: f32) -> Rect {
        let r = Rect::new(self.area.x, self.y, self.area.w, h);
        self.y += h;
        r
    }
    pub fn gap(&mut self, g: f32) {
        self.y += g;
    }
    /// Top of the next row.
    pub fn y(&self) -> f32 {
        self.y
    }
    pub fn remaining(&self) -> f32 {
        (self.area.bottom() - self.y).max(0.0)
    }
}
