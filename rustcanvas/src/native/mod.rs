//! Native widgets: a plugin that also provides a *view kind* (a map, a video surface, a web view).
//!
//! Rust never draws the real view, and the host never decides where it goes. One `ui.native(..)` call
//! (or the typed `ui.widget(&w, rect)`) draws a **placeholder** - an ordinary round rect plus its label,
//! so `screenshot` and the accessibility tree show something honest - and registers one
//! [`NativeSlot`] in the frame. The host puts the real view at that slot, always above the canvas.
//!
//! The same call also registers a `Role::Native` node (what the screen reader is told) and a
//! [`NativeInfo`] in `describe()["natives"]` (what an agent and a test read). Placeholder, node and
//! slot are therefore built from the same rectangle and cannot drift apart.
//!
//! See `docs/plugins.md` for the plugin side and `plan-native-widget.md` for the wire.
use crate::geom::Rect;
use serde_json::{json, Value};

/// Does a touch inside the view reach the app's canvas, or does the view keep it?
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    /// The view handles it (a map pans, a video scrubs). The canvas sees nothing. Default.
    Native,
    /// The view is not interactive here: the canvas keeps the touch, so an app that wants its own
    /// `ui.hit(..)` inside the rect still gets taps. A scroll area under it does **not** follow a
    /// drag that started here (decision 2 of the plan).
    Pass,
}

impl Touch {
    pub fn name(self) -> &'static str {
        match self {
            Touch::Native => "native",
            Touch::Pass => "pass",
        }
    }

    /// The `interactive` flag of a slot.
    pub fn interactive(self) -> bool {
        self == Touch::Native
    }
}

/// The typed half of a native widget: implemented by a plugin's builder (`Map::new("m").center(..)`).
///
/// Only the parts Rust owns live here: the slot's identity and properties, the accessibility label,
/// and who gets the touch. The Swift / Kotlin half is found by `KIND`.
pub trait Widget {
    /// The plugin namespace this widget belongs to ("maps"): the `ns` of every call and event.
    const NS: &'static str;
    /// The view kind inside that namespace ("map"). `RustCanvasWidgetProvider.makeWidget(kind:id:emit:)`
    /// receives it on the native side, and the host matches it to its own class.
    const KIND: &'static str;

    /// Stable instance id, unique on screen: the handle in `native.props` / `native.event`.
    fn id(&self) -> &str;

    /// What the view shows (center/zoom, a url, a video id). Compared by value: a slot whose props
    /// changed asks the host for one `native.props` call, unchanged props cost nothing.
    fn props(&self) -> Value {
        Value::Null
    }

    /// The placeholder text and the accessibility label ("Map: Da Nang").
    fn label(&self) -> String {
        format!("{} {}", Self::KIND, self.id())
    }

    /// Who gets a touch inside the rect. Default: the view.
    fn touch(&self) -> Touch {
        Touch::Native
    }

    /// The typed form of an incoming `native.event` (`App::on_host`): `Map::event(&ev)` is
    /// `Some(MapEvent::Moved{..})` when the event belongs to this widget's Rust half and `None`
    /// otherwise. The widget's own plugin implements it.
    fn event(ev: &crate::plugin::PluginEvent) -> Option<Self::Event>
    where
        Self: Sized,
    {
        let _ = ev;
        None
    }

    /// The event type [`Widget::event`] parses (see the plugin's own crate).
    type Event;
}

/// One native view placed by the frame: where it goes, what it shows and who owns its touches.
///
/// `x/y/w/h` is the layout rectangle; `vx/vy/vw/vh` is the part of it the user can actually see
/// (the scroll clips it sits in intersected, like a hit would be clipped). A host that cannot clip
/// per view uses `visible` as a mask or hides the view when it is empty.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeSlot {
    pub id: String,
    /// Plugin namespace (equal to the Rust half's `Plugin::ns`).
    pub ns: String,
    /// View kind inside the namespace.
    pub kind: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// The visible sub-rectangle (`x/y/w/h` intersected with every scroll clip). Empty when fully hidden.
    pub vx: f32,
    pub vy: f32,
    pub vw: f32,
    pub vh: f32,
    /// Corner radius in points.
    pub radius: f32,
    /// Opacity 0..1 (a navigation transition fades the incoming screen in).
    pub alpha: f32,
    /// False while the slot is not live (an outgoing screen, or a region a press made inert): the view
    /// is hidden and the placeholder shows.
    pub live: bool,
    /// Who gets a touch inside the view (see `Touch`).
    pub interactive: bool,
}

impl NativeSlot {
    /// The layout rectangle.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.w, self.h)
    }

    /// The visible sub-rectangle; empty when the slot is fully scrolled out.
    pub fn visible_rect(&self) -> Rect {
        Rect::new(self.vx, self.vy, self.vw, self.vh)
    }

    /// Is any part of the slot on screen?
    pub fn is_visible(&self) -> bool {
        self.vw > 0.0 && self.vh > 0.0
    }

    /// The wire shape (`describe()["natives"]`, and what a host reads from `scene`).
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "ns": self.ns,
            "kind": self.kind,
            "rect": rect_json(self.rect()),
            "visible": rect_json(self.visible_rect()),
            "radius": round1(self.radius),
            "alpha": round1(self.alpha),
            "live": self.live,
            "interactive": self.interactive,
        })
    }
}

/// What a native widget reports about itself every frame, next to `FieldInfo` and `SelectableInfo`.
/// The runtime hands it to `describe()`; the app never touches it.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeInfo {
    pub id: String,
    pub ns: String,
    pub kind: String,
    pub rect: Rect,
    /// The part of `rect` the user can see: intersected with every scroll clip the widget sits in,
    /// then moved along by `Ui::shift_since` (a navigation slide) and narrowed by a list's edge.
    pub visible: Rect,
    pub radius: f32,
    pub alpha: f32,
    pub live: bool,
    pub interactive: bool,
    /// The placeholder label: the accessibility label of the `Role::Native` node.
    pub label: String,
    /// The properties this frame drew the view with (the props of the last `native.props`).
    pub props: Value,
    /// Draw-command index just past the placeholder's own commands (its round rect and its labels).
    /// The overdraw check starts here, so the placeholder never flags itself.
    pub(crate) cmds_from: usize,
}

pub(crate) fn round1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

fn rect_json(r: Rect) -> Value {
    json!([round1(r.x), round1(r.y), round1(r.w), round1(r.h)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_reports_where_it_is_and_what_is_visible() {
        let s = NativeSlot {
            id: "m".into(),
            ns: "maps".into(),
            kind: "map".into(),
            x: 10.0,
            y: 20.0,
            w: 100.0,
            h: 50.0,
            vx: 10.0,
            vy: 20.0,
            vw: 100.0,
            vh: 25.0,
            radius: 12.0,
            alpha: 1.0,
            live: true,
            interactive: true,
        };
        assert_eq!(s.rect(), Rect::new(10.0, 20.0, 100.0, 50.0));
        assert_eq!(s.visible_rect(), Rect::new(10.0, 20.0, 100.0, 25.0));
        assert!(s.is_visible());
        assert_eq!(s.to_json()["rect"], json!([10.0, 20.0, 100.0, 50.0]));
    }

    #[test]
    fn touch_maps_to_the_interactive_flag() {
        assert!(Touch::Native.interactive());
        assert!(!Touch::Pass.interactive());
    }
}
