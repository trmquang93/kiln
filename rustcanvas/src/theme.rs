use crate::draw::Argb;

pub struct Theme {
    pub dark: bool,
    pub bg: Argb,
    pub card: Argb,
    pub text: Argb,
    pub muted: Argb,
    pub accent: Argb,
    pub danger: Argb,
}

impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Theme {
                dark,
                bg: 0xFF1B1A17,
                card: 0xFF2E2C28,
                text: 0xFFF2EEE6,
                muted: 0xFFA39B8F,
                accent: 0xFFF2784B,
                danger: 0xFFE5604F,
            }
        } else {
            Theme {
                dark,
                bg: 0xFFFAF8EF,
                card: 0xFFEAE4D6,
                text: 0xFF3C3A32,
                muted: 0xFF8A8478,
                accent: 0xFFE8663A,
                danger: 0xFFC8432F,
            }
        }
    }
}

/// Scales a color's alpha by `alpha` (0..1): the building block for fades.
pub fn with_alpha(color: Argb, alpha: f32) -> Argb {
    let a = ((color >> 24) as f32 * alpha.clamp(0.0, 1.0)).round() as u32;
    (a << 24) | (color & 0x00FF_FFFF)
}
