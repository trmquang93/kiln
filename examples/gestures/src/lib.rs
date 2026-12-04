//! Two-finger gestures in one screen: a card you zoom and turn with a pinch, above a list you scroll
//! and tap. It shows what `ui.gesture(.., Kinds::PINCH)` and `App::on_gesture` give an app, and is the
//! app the device pinch tests drive. No platform code at all.
use rustcanvas::{App, ButtonKind, Cx, Env, GestureEvent, Kinds, PinchPhase, Rect, Ui};
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A row of the list was tapped.
    Row(u32),
    /// Back to scale 1, no rotation.
    Reset,
}

pub struct Gestures {
    /// Zoom and turn (radians) of the card.
    scale: f32,
    rotation: f32,
    /// The values when the current pinch began: pinch events are cumulative since then.
    base: (f32, f32),
    /// Pinches begun, rows tapped, and the last tapped row.
    pinches: u32,
    taps: u32,
    last_row: Option<u32>,
}

const MIN_SCALE: f32 = 0.4;
const MAX_SCALE: f32 = 2.2;
const CARD_H: f32 = 240.0;
const ROWS: u32 = 14;

impl App for Gestures {
    type Action = Action;

    fn new(_env: &Env) -> Self {
        Gestures {
            scale: 1.0,
            rotation: 0.0,
            base: (1.0, 0.0),
            pinches: 0,
            taps: 0,
            last_row: None,
        }
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let (card, accent, muted) = (ui.theme.card, ui.theme.accent, ui.theme.muted);
        ui.scroll_area(
            "page",
            ui.safe.inset(16.0),
            44.0 + CARD_H + 16.0 + ROWS as f32 * 60.0,
            |ui, c| {
                ui.label(
                    "Pinch the card",
                    Rect::new(c.x, c.y, c.w - 100.0, 32.0),
                    24.0,
                    true,
                );
                ui.button(
                    Rect::new(c.x + c.w - 90.0, c.y, 90.0, 32.0),
                    "Reset",
                    ButtonKind::Secondary,
                    Action::Reset,
                );
                let area = Rect::new(c.x, c.y + 44.0, c.w, CARD_H);
                ui.fill(area, 14.0, card);
                let mid = area.center();
                let side = 100.0 * self.scale;
                ui.fill(
                    Rect::new(mid.0 - side / 2.0, mid.1 - side / 2.0, side, side),
                    16.0 * self.scale.max(0.5),
                    accent,
                );
                // A row of dots from the centre in the turned direction: rotation you can see without a rotating draw call.
                let (sin, cos) = self.rotation.sin_cos();
                for k in 1..=7 {
                    let d = 12.0 * k as f32 + side / 2.0 - 12.0;
                    ui.fill(
                        Rect::new(mid.0 + cos * d - 4.0, mid.1 + sin * d - 4.0, 8.0, 8.0),
                        4.0,
                        muted,
                    );
                }
                // The readout sits in the card's top strip: a screen reader (and a UI test) finds the card by it.
                ui.muted(
                    &format!(
                        "Zoom {:.2}x  Turn {:.0}°  Taps {}",
                        self.scale,
                        self.rotation.to_degrees(),
                        self.taps
                    ),
                    Rect::new(area.x, area.y, area.w, 36.0),
                    16.0,
                );
                ui.gesture("zoom", area, Kinds::PINCH);
                for i in 0..ROWS {
                    let r = Rect::new(c.x, c.y + 44.0 + CARD_H + 16.0 + i as f32 * 60.0, c.w, 52.0);
                    ui.button(
                        r,
                        &format!("Row {i}"),
                        ButtonKind::Secondary,
                        Action::Row(i),
                    );
                }
            },
        );
    }

    fn update(&mut self, action: Action, _cx: &mut Cx) {
        match action {
            Action::Row(i) => {
                self.taps += 1;
                self.last_row = Some(i);
            }
            Action::Reset => (self.scale, self.rotation) = (1.0, 0.0),
        }
    }

    fn on_gesture(&mut self, id: &str, event: GestureEvent, _cx: &mut Cx) -> bool {
        let GestureEvent::Pinch {
            phase,
            scale,
            rotation,
            ..
        } = event
        else {
            return false;
        };
        if id != "zoom" {
            return false;
        }
        match phase {
            PinchPhase::Begin => {
                self.pinches += 1;
                self.base = (self.scale, self.rotation);
            }
            PinchPhase::Change | PinchPhase::End => {
                self.scale = (self.base.0 * scale).clamp(MIN_SCALE, MAX_SCALE);
                self.rotation = self.base.1 + rotation;
            }
        }
        true
    }

    fn action_id(a: &Action) -> String {
        match a {
            Action::Row(i) => format!("Row:{i}"),
            Action::Reset => "Reset".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Action> {
        let id = id.trim().to_lowercase();
        if id == "reset" {
            return Some(Action::Reset);
        }
        id.strip_prefix("row:")?.parse().ok().map(Action::Row)
    }

    fn state(&self) -> Value {
        json!({ "scale": self.scale, "rotation_deg": self.rotation.to_degrees(), "pinches": self.pinches, "taps": self.taps, "last_row": self.last_row })
    }
}

rustcanvas::host!(Gestures);
