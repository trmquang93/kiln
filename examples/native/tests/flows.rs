//! The native-widget device app, driven the way a host drives it: through the generated `UiApp` surface
//! (`scene`, `status`, `register_native`, `take_calls`, `deliver`). Every claim a device screenshot makes is
//! checked here first, at three sizes: the web view's slot is the layout rect and rides at the end of
//! `scene()`, it follows a scroll, a page message changes app state, and a push hides the old view and
//! places the new one.
use native_app::rustcanvas_host::{DrawCmd, Insets, NativeDecl, PluginCall, PluginEvent, UiApp};
use serde_json::{json, Value};

/// Safe-area insets as (top, left, bottom, right).
type Safe = (f32, f32, f32, f32);

const SIZES: [(f32, f32, Safe); 3] = [
    (393.0, 852.0, (59.0, 0.0, 34.0, 0.0)),
    (320.0, 568.0, (20.0, 0.0, 0.0, 0.0)),
    (852.0, 393.0, (0.0, 59.0, 21.0, 59.0)),
];

fn app(size: usize) -> UiApp {
    let (w, h, (top, left, bottom, right)) = SIZES[size];
    let a = UiApp::new(String::new());
    a.resize(
        w,
        h,
        Insets {
            top,
            left,
            bottom,
            right,
        },
    );
    a
}

fn ls(app: &UiApp) -> Value {
    serde_json::from_str(&app.describe()).unwrap()
}

/// A host that linked the built-ins and the webview plugin's native half (what `RustCanvasPlugins.swift` lists).
fn host(size: usize) -> UiApp {
    let a = app(size);
    let decls = [
        "haptics",
        "clipboard",
        "a11y",
        "open_url",
        "share",
        "lifecycle",
        "webview",
    ]
    .map(|ns| NativeDecl {
        ns: ns.into(),
        api: 1,
    });
    let problems = a.register_native(decls.to_vec());
    assert!(problems.is_empty(), "{problems:?}");
    a
}

/// (id, rect, visible rect, and two flags) of a `Native` entry.
type Slot = (String, [f32; 4], [f32; 4], bool, bool);

/// The `Native` entries a host places: they come last in `scene()`, in z-order.
fn slots(a: &UiApp) -> Vec<Slot> {
    a.scene()
        .into_iter()
        .filter_map(|c| match c {
            DrawCmd::Native {
                id,
                x,
                y,
                w,
                h,
                vx,
                vy,
                vw,
                vh,
                live,
                interactive,
                ..
            } => Some((id, [x, y, w, h], [vx, vy, vw, vh], live, interactive)),
            _ => None,
        })
        .collect()
}

fn ops(calls: &[PluginCall]) -> Vec<String> {
    calls.iter().map(|c| format!("{}.{}", c.ns, c.op)).collect()
}

fn rect(v: &Value) -> [f32; 4] {
    let a = v.as_array().unwrap();
    [0, 1, 2, 3].map(|i| a[i].as_f64().unwrap() as f32)
}

fn page_message(a: &UiApp) {
    a.deliver(vec![PluginEvent {
        ns: "webview".into(),
        name: "native.event".into(),
        json: json!({ "id": "web", "event": "message", "data": { "tap": true } }).to_string(),
        bytes: vec![],
    }]);
}

#[test]
fn the_web_view_slot_is_the_layout_rect_and_scene_carries_it_after_every_draw_command() {
    for size in 0..3 {
        let a = host(size);
        let d = ls(&a);
        let n = &d["natives"][0];
        assert_eq!(
            (n["id"].as_str(), n["ns"].as_str(), n["kind"].as_str()),
            (Some("web"), Some("webview"), Some("web"))
        );
        let s = slots(&a);
        assert_eq!(
            s.len(),
            1,
            "size {size}: one web view on the home page (a pushed one is not drawn)"
        );
        assert_eq!(
            s[0].1,
            rect(&n["rect"]),
            "size {size}: scene slot == describe rect"
        );
        assert!(s[0].3 && s[0].4, "live and interactive");
        // Slots are last: a host reads them from the tail and the commands before them already drew the placeholder.
        let scene = a.scene();
        let first = scene
            .iter()
            .position(|c| matches!(c, DrawCmd::Native { .. }))
            .unwrap();
        assert!(
            scene[first..]
                .iter()
                .all(|c| matches!(c, DrawCmd::Native { .. })),
            "size {size}: slots come last"
        );
    }
}

#[test]
fn scrolling_the_page_moves_the_slot_and_clips_its_visible_part() {
    let a = host(0);
    let before = slots(&a)[0].clone();
    a.run_command("scroll page by 120".into());
    let after = slots(&a)[0].clone();
    assert_eq!(
        after.1[1],
        before.1[1] - 120.0,
        "the whole view moved up by the scroll offset"
    );
    assert_eq!(after.1[3], before.1[3], "and kept its size");
    // Far enough that the header edge clips it: the visible part is smaller than the view.
    a.run_command("scroll page by 200".into());
    let clipped = slots(&a);
    let c = &clipped[0];
    assert!(
        c.2[3] < c.1[3] || c.2[1] > c.1[1],
        "the part under the page's top edge is not visible: {c:?}"
    );
}

#[test]
fn a_tap_in_the_page_is_a_message_that_changes_app_state_and_the_view_is_created_once() {
    for size in 0..3 {
        let a = host(size);
        a.scene();
        let calls = a.take_calls();
        assert_eq!(
            ops(&calls),
            ["webview.native.props"],
            "size {size}: created once"
        );
        let props: Value = serde_json::from_str(&calls[0].json).unwrap();
        assert!(
            props["props"]["html"]
                .as_str()
                .unwrap()
                .contains("rustcanvas.postMessage"),
            "the page is the one under test"
        );
        for _ in 0..5 {
            a.scene();
        }
        assert_eq!(a.status().calls, 0, "an idle page costs no call");
        assert_eq!(ls(&a)["state"]["taps"], 0);
        page_message(&a);
        assert_eq!(
            ls(&a)["state"]["taps"],
            1,
            "size {size}: the page's message changed app state"
        );
        page_message(&a);
        assert_eq!(ls(&a)["state"]["taps"], 2);
    }
}

#[test]
fn pushing_the_detail_screen_swaps_the_visible_view_and_popping_brings_the_first_back() {
    let a = host(0);
    a.scene();
    a.take_calls();
    assert!(a.perform("Open").contains("\"ok\":true"));
    let s = slots(&a);
    assert_eq!(
        s.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["web2"],
        "the old screen's view is no longer placed"
    );
    assert_eq!(
        ops(&a.take_calls()),
        ["webview.native.props"],
        "the new view is created"
    );
    assert!(a.perform("Back").contains("\"ok\":true"));
    assert_eq!(
        slots(&a).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
        ["web"]
    );
    // The settled clock lets the 500 ms destroy timer run out for the view that left.
    let _ = ls(&a);
    let more = ops(&a.take_calls());
    assert!(
        more.iter()
            .all(|o| o == "webview.native.props" || o == "webview.native.destroy"),
        "{more:?}"
    );
}

#[test]
fn the_text_field_and_the_page_do_not_disturb_each_other() {
    let a = host(1);
    a.scene();
    page_message(&a);
    assert_eq!(ls(&a)["state"]["taps"], 1);
    assert!(a.run_command("focus note".into()).contains("\"ok\":true"));
    assert!(a.status().keyboard, "a field asks for the keyboard");
    a.run_command("type hi".into());
    let d = ls(&a);
    assert_eq!(d["state"]["note"], "hi");
    assert_eq!(d["state"]["taps"], 1);
}

#[test]
fn hiding_the_web_view_removes_the_slot_and_destroys_the_view_and_showing_it_creates_it_again() {
    let a = host(0);
    a.scene();
    assert_eq!(ops(&a.take_calls()), ["webview.native.props"]);
    assert!(a.perform("Web").contains("\"ok\":true"));
    assert!(
        slots(&a).is_empty(),
        "no slot, no view: the baseline page has no native view at all"
    );
    // describe() settles the Rust clock, so the 500 ms destroy timer is due.
    let d = ls(&a);
    assert_eq!(d["natives"].as_array().unwrap().len(), 0);
    assert_eq!(ops(&a.take_calls()), ["webview.native.destroy"]);
    assert!(a.perform("Web").contains("\"ok\":true"));
    a.scene();
    assert_eq!(
        ops(&a.take_calls()),
        ["webview.native.props"],
        "a new view for the returning slot"
    );
}

/// The focus ring of a text field must be fully visible: the field spans the page's whole width, so a ring
/// drawn outside the field would be clipped away at the scroll viewport's left and right edges.
#[test]
fn the_focused_fields_ring_is_not_cut_off_by_the_scroll_viewport_at_every_size() {
    for size in 0..3 {
        let a = host(size);
        // The theme accent is the colour of the primary button; read it before focusing (the page may scroll to the field).
        let before = ls(&a);
        let open = rect(
            &before["actions"]
                .as_array()
                .unwrap()
                .iter()
                .find(|x| x["id"] == "Open")
                .unwrap()["rect"],
        );
        let accent = a
            .scene()
            .iter()
            .find_map(|c| match c {
                DrawCmd::RoundRect {
                    x, y, w, h, color, ..
                } if [*x, *y, *w, *h]
                    .iter()
                    .zip(open)
                    .all(|(a, b)| (a - b).abs() < 0.1) =>
                {
                    Some(*color)
                }
                _ => None,
            })
            .unwrap_or_else(|| {
                panic!(
                    "the Open button {open:?} is drawn: {:?}",
                    a.scene()
                        .iter()
                        .filter(|c| matches!(c, DrawCmd::RoundRect { .. }))
                        .take(6)
                        .collect::<Vec<_>>()
                )
            });
        assert!(
            a.run_command("focus note".into()).contains("\"ok\":true"),
            "size {size}"
        );
        let d = ls(&a);
        let field = rect(&d["fields"][0]["rect"]);
        let page = rect(
            &d["scrolls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == "page")
                .unwrap()["rect"],
        );
        let rounds: Vec<(f32, f32, f32, f32, u32)> = a
            .scene()
            .iter()
            .filter_map(|c| match c {
                DrawCmd::RoundRect {
                    x, y, w, h, color, ..
                } => Some((*x, *y, *w, *h, *color)),
                _ => None,
            })
            .collect();
        let ring = rounds
            .iter()
            .find(|r| {
                r.4 == accent
                    && r.0 <= field[0] + 0.01
                    && r.1 <= field[1] + 0.01
                    && r.0 + r.2 >= field[0] + field[2] - 0.01
                    && r.1 + r.3 >= field[1] + field[3] - 0.01
            })
            .unwrap_or_else(|| {
                panic!("size {size}: a focused field draws an accent ring around itself")
            });
        assert!(
            ring.0 >= page[0] - 0.01 && ring.0 + ring.2 <= page[0] + page[2] + 0.01,
            "size {size}: ring x {}..{} must lie inside the page {}..{}",
            ring.0,
            ring.0 + ring.2,
            page[0],
            page[0] + page[2]
        );
    }
}

/// The page paints its own red frame; the slot clips the view to its corner radius, so the page's frame must
/// use the same radius or its square inner corners show white inside the rounded border.
#[test]
fn the_pages_frame_uses_the_slots_corner_radius() {
    let a = host(0);
    let d = ls(&a);
    let radius = d["natives"][0]["radius"].as_f64().unwrap();
    let html = d["natives"][0]["props"]["html"].as_str().unwrap();
    assert!(radius > 0.0, "the slot is rounded");
    // The rule that draws the red frame (from its colour to the closing brace).
    let frame = &html[html
        .find("#e00000")
        .expect("the page draws the red probe frame")..];
    let frame = &frame[..frame.find('}').unwrap()];
    assert!(
        frame.contains(&format!("border-radius:{radius}px")),
        "the frame rule needs border-radius:{radius}px to follow the slot clip: {frame}"
    );
}
