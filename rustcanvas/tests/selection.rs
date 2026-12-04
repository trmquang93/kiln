//! Flow tests for paragraph accessibility elements (`Ui::paragraph`) and screen-reader announcements
//! (`Ui::live_region`, `Cx::announce`, `Cx::announce_assertive`, `describe()["announcements"]`).
//! Test-only app `Reader`: a title, one long paragraph, a "card" button that holds a paragraph, a
//! scroll area with a paragraph far below the fold, two live regions and buttons that change them.
//! Everything goes through `describe` / `perform` / pointer events / the reflex commands, at a normal,
//! a small and a landscape size. The phase-3+ selection tests (long press, handles, copy) are not here.
use rustcanvas::plugin::A11y;
use rustcanvas::{App, ButtonKind, Cx, Env, Insets, Live, NativeDecl, Rect, Runtime, Ui};
use serde_json::{json, Value};

const BODY: &str = "Rust paints every pixel from Rust, so the words you read here wrap where the font says they do, \
and a screen reader should still hear them as one paragraph, not as a pile of lines cut wherever the width ended.";
const CARD: &str = "This note sits inside a tappable card, so the card's own label is what a screen reader speaks.";
const FAR: &str = "Far below the fold: this paragraph only exists for a reader once the list scrolls it into view.";

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Card,
    Say(&'static str),
    Shout(&'static str),
    Clear,
    Copy,
    Many,
}

#[derive(Default)]
pub struct Reader {
    pub status: String,
    pub alert: String,
    pub taps: u32,
}

impl App for Reader {
    type Action = Act;

    fn new(_: &Env) -> Self {
        Reader::default()
    }

    fn view(&self, ui: &mut Ui<Act>) {
        let c = ui.theme.text;
        let area = ui.safe.inset(16.0);
        // Controls and live regions stay above the fold, so every size can reach them.
        let w = (area.w - 5.0 * 4.0) / 6.0;
        let row = [
            ("Saved", Act::Say("Saved")),
            ("Failed", Act::Say("Failed")),
            ("Shout", Act::Shout("Disk full")),
            ("Clear", Act::Clear),
            ("Copy", Act::Copy),
            ("Many", Act::Many),
        ];
        for (i, (label, act)) in row.into_iter().enumerate() {
            ui.button(
                Rect::new(area.x + i as f32 * (w + 4.0), area.y, w, 36.0),
                label,
                ButtonKind::Secondary,
                act,
            );
        }
        ui.live_region(
            "status",
            Rect::new(area.x, area.y + 40.0, area.w, 20.0),
            &self.status,
            Live::Polite,
        );
        ui.live_region(
            "alert",
            Rect::new(area.x, area.y + 62.0, area.w, 20.0),
            &self.alert,
            Live::Assertive,
        );
        ui.scroll_area(
            "page",
            Rect::new(area.x, area.y + 86.0, area.w, area.h - 86.0),
            1500.0,
            |ui, col| {
                ui.label("Heading", Rect::new(col.x, col.y, col.w, 30.0), 24.0, true);
                let h = ui.paragraph(BODY, Rect::new(col.x, col.y + 40.0, col.w, 400.0), 16.0, c);
                let y = col.y + 40.0 + h + 12.0;
                // A card the user can tap; the paragraph inside it belongs to the card's label.
                let inner = Rect::new(col.x + 12.0, y + 12.0, col.w - 24.0, 400.0);
                let lh = rustcanvas::ui::paragraph_height(CARD, inner.w, 15.0);
                let card = Rect::new(col.x, y, col.w, lh + 24.0);
                ui.card(card);
                ui.paragraph(CARD, inner, 15.0, c);
                ui.hit(card, Act::Card);
                ui.paragraph(FAR, Rect::new(col.x, col.y + 1300.0, col.w, 400.0), 16.0, c);
            },
        );
    }

    fn update(&mut self, a: Act, cx: &mut Cx) {
        match a {
            Act::Card => self.taps += 1,
            Act::Say(s) => self.status = s.to_string(),
            Act::Shout(s) => self.alert = s.to_string(),
            Act::Clear => {
                self.status.clear();
                self.alert.clear();
            }
            Act::Copy => {
                cx.announce("Copied");
                cx.announce_assertive("Copy failed");
            }
            Act::Many => {
                for t in ["one", "two", "three", "four", "five"] {
                    cx.announce(t);
                }
            }
        }
    }

    fn action_id(a: &Act) -> String {
        match a {
            Act::Card => "Card".into(),
            Act::Say(s) => format!("Say:{s}"),
            Act::Shout(s) => format!("Shout:{s}"),
            Act::Clear => "Clear".into(),
            Act::Copy => "Copy".into(),
            Act::Many => "Many".into(),
        }
    }

    fn parse_action(id: &str) -> Option<Act> {
        match id {
            "Card" => Some(Act::Card),
            "Say:Saved" => Some(Act::Say("Saved")),
            "Say:Failed" => Some(Act::Say("Failed")),
            "Shout:Disk full" => Some(Act::Shout("Disk full")),
            "Clear" => Some(Act::Clear),
            "Copy" => Some(Act::Copy),
            "Many" => Some(Act::Many),
            _ => None,
        }
    }
}

const SIZES: [(f32, f32, Insets); 3] = [
    (
        393.0,
        852.0,
        Insets {
            top: 59.0,
            left: 0.0,
            bottom: 34.0,
            right: 0.0,
        },
    ),
    (
        320.0,
        568.0,
        Insets {
            top: 20.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        },
    ),
    (
        844.0,
        390.0,
        Insets {
            top: 0.0,
            left: 47.0,
            bottom: 21.0,
            right: 47.0,
        },
    ),
];

fn at(size: usize) -> Runtime<Reader> {
    let (w, h, i) = SIZES[size];
    let mut rt = Runtime::<Reader>::new("");
    rt.resize(w, h, i);
    rt.frame();
    rt
}

fn ls(rt: &mut Runtime<Reader>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn ok(rt: &mut Runtime<Reader>, id: &str) {
    let r: Value = serde_json::from_str(&rt.perform(id)).unwrap();
    assert_eq!(r["ok"], true, "{id}: {r}");
}

fn cmd(rt: &mut Runtime<Reader>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap_or_else(|e| panic!("{line}: {e}"))
}

fn nodes<'a>(d: &'a Value, role: &str) -> Vec<&'a Value> {
    d["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["role"] == role)
        .collect()
}

fn paragraph(d: &Value) -> Vec<&Value> {
    nodes(d, "text")
        .into_iter()
        .filter(|n| n["label"] == BODY)
        .collect()
}

fn texts(d: &Value) -> Vec<&str> {
    d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap())
        .collect()
}

fn announcements(rt: &mut Runtime<Reader>) -> Vec<(String, String)> {
    ls(rt)["announcements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["text"].as_str().unwrap().into(),
                a["priority"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[test]
fn a_paragraph_is_one_node_with_the_full_label_at_every_size() {
    let mut line_counts = Vec::new();
    let mut text_node_counts = Vec::new();
    for (size, dims) in SIZES.iter().enumerate() {
        let mut rt = at(size);
        let d = ls(&mut rt);
        let p = paragraph(&d);
        assert_eq!(
            p.len(),
            1,
            "one node for the paragraph at {:?}: {:?}",
            dims.0,
            nodes(&d, "text")
        );
        let lines = p[0]["lines"].as_u64().unwrap();
        assert!(
            lines >= 2,
            "the body must wrap at every size, got {lines} at {}",
            dims.0
        );
        // `texts` stays per drawn line (the pixels), and the lines are exactly what the node's `lines` counts.
        let drawn: Vec<&str> = texts(&d)
            .into_iter()
            .filter(|t| BODY.contains(t) && t.len() > 12)
            .collect();
        assert_eq!(drawn.len() as u64, lines, "{drawn:?}");
        assert!(
            drawn.join(" ") == BODY,
            "the lines are the paragraph: {drawn:?}"
        );
        // No per-line node remains: no text node's label is one of the lines.
        for n in nodes(&d, "text") {
            assert!(
                !drawn.contains(&n["label"].as_str().unwrap()),
                "stray per-line node {n}"
            );
        }
        // The node's rect is the union of the lines.
        let r: Vec<f64> = p[0]["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert!(
            (r[3] - lines as f64 * 16.0 * rustcanvas::ui::LINE_HEIGHT as f64).abs() < 0.2,
            "{r:?}"
        );
        line_counts.push(lines);
        text_node_counts.push(nodes(&d, "text").len());
    }
    // Wrapping differs between sizes; the node count does not.
    assert!(
        line_counts[1] > line_counts[0] && line_counts[2] < line_counts[1],
        "wrapping differs: {line_counts:?}"
    );
    assert!(
        text_node_counts.windows(2).all(|w| w[0] == w[1]),
        "{text_node_counts:?}"
    );
}

#[test]
fn a_paragraph_inside_a_button_is_dropped_and_the_button_keeps_its_label() {
    for size in 0..3 {
        let mut rt = at(size);
        let d = ls(&mut rt);
        assert!(
            nodes(&d, "text").iter().all(|n| n["label"] != CARD),
            "the card's paragraph is not a node of its own at size {size}"
        );
        let card = nodes(&d, "button")
            .into_iter()
            .find(|n| n["action"] == "Card")
            .expect("card button");
        // Same label as before the change: the text drawn inside it, joined.
        let label = card["label"].as_str().unwrap();
        assert!(label.contains("This note sits inside"), "{label}");
        // A button's own text (Saved) is still its label, and the tap still works.
        assert!(nodes(&d, "button").iter().any(|n| n["label"] == "Saved"));
        ok(&mut rt, "Card");
        assert_eq!(rt.app.taps, 1);
    }
}

#[test]
fn a_paragraph_scrolled_out_of_view_has_no_node_and_scrolling_brings_it_back() {
    for size in 0..3 {
        let mut rt = at(size);
        assert!(
            nodes(&ls(&mut rt), "text")
                .iter()
                .all(|n| n["label"] != FAR),
            "below the fold at size {size}"
        );
        cmd(&mut rt, "scroll page bottom");
        let d = ls(&mut rt);
        let far: Vec<&Value> = nodes(&d, "text")
            .into_iter()
            .filter(|n| n["label"] == FAR)
            .collect();
        assert_eq!(far.len(), 1, "size {size}: {:?}", nodes(&d, "text"));
        // Every text node is inside the scroll area it is read in.
        let area = d["scrolls"][0]["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        let r: Vec<f64> = far[0]["rect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert!(
            r[1] >= area[1] - 0.5 && r[1] + r[3] <= area[1] + area[3] + 0.5,
            "{r:?} in {area:?}"
        );
    }
}

#[test]
fn a_live_region_change_gives_exactly_one_announcement() {
    let mut rt = at(0);
    assert!(
        announcements(&mut rt).is_empty(),
        "nothing is said before anything changes"
    );
    ok(&mut rt, "Say:Saved");
    // Asking again, in any way, does not announce again: describe, frame, a11y.
    for _ in 0..3 {
        ls(&mut rt);
        rt.frame();
        rt.accessibility();
    }
    assert_eq!(
        announcements(&mut rt),
        [("Saved".to_string(), "polite".to_string())]
    );
    assert_eq!(rt.plugin::<A11y>().unwrap().announced, ["Saved"]);
    let calls: Vec<Value> = ls(&mut rt)["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["ns"] == "a11y")
        .unwrap()["calls"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["name"], "announce");
    assert_eq!(
        calls[0]["json"],
        json!({ "text": "Saved", "priority": "polite" })
    );
    // The live node itself is in the tree, with its level.
    let live: Vec<Value> = nodes(&ls(&mut rt), "text")
        .into_iter()
        .filter(|n| n["live"] == "polite")
        .cloned()
        .collect();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0]["label"], "Saved");
    assert_eq!(live[0]["id"], "status");
}

#[test]
fn the_same_live_text_twice_announces_once_and_a_new_text_announces_again() {
    let mut rt = at(1);
    ok(&mut rt, "Say:Saved");
    ok(&mut rt, "Say:Saved");
    assert_eq!(announcements(&mut rt).len(), 1);
    ok(&mut rt, "Say:Failed");
    assert_eq!(
        announcements(&mut rt)
            .iter()
            .map(|a| a.0.as_str())
            .collect::<Vec<_>>(),
        ["Saved", "Failed"]
    );
    // Clearing a region speaks nothing; the text coming back later does.
    ok(&mut rt, "Clear");
    assert_eq!(announcements(&mut rt).len(), 2);
    ok(&mut rt, "Say:Failed");
    assert_eq!(announcements(&mut rt).len(), 3);
}

#[test]
fn an_assertive_live_region_and_cx_announce_carry_their_priority_and_the_rust_clock() {
    let mut rt = at(2);
    rt.clock.set(5_000);
    ok(&mut rt, "Shout:Disk full");
    rt.clock.set(7_500);
    ok(&mut rt, "Copy");
    let d = ls(&mut rt);
    let a = d["announcements"].as_array().unwrap();
    let got: Vec<(u64, &str, &str)> = a
        .iter()
        .map(|a| {
            (
                a["t"].as_u64().unwrap(),
                a["text"].as_str().unwrap(),
                a["priority"].as_str().unwrap(),
            )
        })
        .collect();
    // `perform` settles the clock before it runs, so compare the order and the gaps, not the absolute time.
    assert_eq!(
        got.iter().map(|g| (g.1, g.2)).collect::<Vec<_>>(),
        [
            ("Disk full", "assertive"),
            ("Copied", "polite"),
            ("Copy failed", "assertive")
        ]
    );
    assert!(
        got[0].0 > 0 && got[1].0 >= got[0].0 && got[2].0 == got[1].0,
        "{got:?}"
    );
    // The reflex command shows the same list.
    let r = cmd(&mut rt, "announcements");
    assert_eq!(r["ok"], true);
    assert_eq!(r["announcements"], d["announcements"]);
}

#[test]
fn the_announcement_list_keeps_the_last_twenty() {
    let mut rt = at(0);
    for _ in 0..13 {
        ok(&mut rt, "Say:Saved");
        ok(&mut rt, "Say:Failed");
    }
    let all = announcements(&mut rt);
    assert_eq!(all.len(), 20);
    assert_eq!(all.last().unwrap().0, "Failed");
}

#[test]
fn on_a_device_at_most_three_polite_announcements_wait_and_assertive_ones_are_kept() {
    let mut rt = at(0);
    // A real host: the queue transport, with an `a11y` native half (the other built-ins are optional here).
    let problems = rt.register_native(
        [
            "haptics",
            "clipboard",
            "a11y",
            "open_url",
            "share",
            "lifecycle",
        ]
        .map(|ns| NativeDecl {
            ns: ns.into(),
            api: 1,
        })
        .to_vec(),
    );
    assert!(problems.is_empty(), "{problems:?}");
    ok(&mut rt, "Say:Saved");
    ok(&mut rt, "Say:Failed");
    ok(&mut rt, "Clear"); // clearing is silent
    ok(&mut rt, "Say:Saved");
    ok(&mut rt, "Say:Failed");
    ok(&mut rt, "Shout:Disk full");
    rt.frame();
    let calls = rt.take_calls();
    let said: Vec<(String, String)> = calls
        .iter()
        .filter(|c| c.ns == "a11y")
        .map(|c| {
            let v = c.value();
            (
                v["text"].as_str().unwrap().to_string(),
                v["priority"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    // Polite: Saved, Failed, Saved, Failed -> repeats of a waiting one are dropped, so the queue holds two.
    assert_eq!(
        said,
        [
            ("Saved".into(), "polite".into()),
            ("Failed".into(), "polite".into()),
            ("Disk full".into(), "assertive".into())
        ]
    );
    // Five different polite texts: only the newest three are kept.
    ok(&mut rt, "Many");
    let said: Vec<String> = rt
        .take_calls()
        .iter()
        .map(|c| c.value()["text"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(said, ["three", "four", "five"]);
}
