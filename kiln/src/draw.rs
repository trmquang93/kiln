//! What hosts paint and what they forward. This is the whole host contract.

/// Colors are 0xAARRGGBB.
pub type Argb = u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    /// Centered in the box, horizontally and vertically.
    Center,
    /// Starts at the box's left edge, vertically centered.
    Left,
    /// Ends at the box's right edge, vertically centered.
    Right,
}

/// One thing to paint, back to front. The host never wraps, measures or lays out.
#[derive(Clone, Debug, PartialEq)]
pub enum DrawCmd {
    RoundRect { x: f32, y: f32, w: f32, h: f32, radius: f32, color: Argb },
    Text { text: String, x: f32, y: f32, w: f32, h: f32, size: f32, bold: bool, color: Argb, align: TextAlign },
    /// A bundled PNG scaled into the box; the host keeps its alpha and paints it with `tint`.
    Image { name: String, x: f32, y: f32, w: f32, h: f32, tint: Argb },
}

/// A bundled PNG the host decodes once (white glyph on transparent).
#[derive(Clone, Debug, PartialEq)]
pub struct ImageAsset {
    pub name: String,
    pub png: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::Up, Dir::Down, Dir::Left, Dir::Right];
    pub fn name(self) -> &'static str {
        match self {
            Dir::Up => "Up",
            Dir::Down => "Down",
            Dir::Left => "Left",
            Dir::Right => "Right",
        }
    }
    pub fn parse(s: &str) -> Option<Dir> {
        Dir::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(s.trim()))
    }
}
