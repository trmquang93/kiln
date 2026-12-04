//! Flow tests for multi-touch: a pinch on the card zooms and turns it, a scroll in progress is not
//! disturbed by a second finger, and a host that only sends one pointer keeps working. Everything
//! goes through `describe` / touch events / the reflex `pinch` command at a normal, a small and a
//! landscape size.
use gestures::Gestures;
use rustcanvas::{Insets, Phase, Rect, Runtime};
use serde_json::Value;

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
        480.0,
        Insets {
            top: 20.0,
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
        },
    ),
    (
        852.0,
        393.0,
        Insets {
            top: 0.0,
            left: 59.0,
            bottom: 21.0,
            right: 59.0,
        },
    ),
];

fn at(w: f32, h: f32, i: Insets) -> Runtime<Gestures> {
    let mut rt = Runtime::<Gestures>::new("");
    rt.resize(w, h, i);
    rt.frame();
    rt
}

fn ls(rt: &mut Runtime<Gestures>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn cmd(rt: &mut Runtime<Gestures>, c: &str) -> Value {
    serde_json::from_str(&rt.run_command(c)).unwrap()
}

fn rect(v: &Value) -> Rect {
    let r: Vec<f32> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_f64().unwrap() as f32)
        .collect();
    Rect::new(r[0], r[1], r[2], r[3])
}

/// The card's pinch region, from `describe`.
fn card(rt: &mut Runtime<Gestures>) -> Rect {
    let d = ls(rt);
    let g = d["gestures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "zoom")
        .unwrap_or_else(|| panic!("no zoom region: {}", d["gestures"]));
    assert_eq!(g["kinds"], serde_json::json!(["pinch"]));
    rect(&g["rect"])
}

fn state(rt: &mut Runtime<Gestures>) -> Value {
    ls(rt)["state"].clone()
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap() as f32
}

fn near(a: f32, b: f32, tol: f32, what: &str) {
    assert!((a - b).abs() <= tol, "{what}: {a} vs {b}");
}

fn page_offset(rt: &mut Runtime<Gestures>) -> f32 {
    rt.scroll_offset("page")
}

#[test]
fn pinch_out_zooms_and_turns_the_card() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        let r = cmd(&mut rt, &format!("pinch {} {} 1.5 30", c.0, c.1));
        assert_eq!(r["began"], true, "{w}x{h}: {r}");
        let s = state(&mut rt);
        near(num(&s["scale"]), 1.5, 0.01, "scale");
        near(num(&s["rotation_deg"]), 30.0, 0.5, "rotation");
        assert_eq!(s["pinches"], 1);
        assert_eq!(
            page_offset(&mut rt),
            0.0,
            "{w}x{h}: the page did not scroll"
        );
    }
}

#[test]
fn pinch_in_shrinks_and_the_next_pinch_continues_from_there() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        cmd(&mut rt, &format!("pinch {} {} 0.5 -20", c.0, c.1));
        let s = state(&mut rt);
        near(num(&s["scale"]), 0.5, 0.01, "scale after the first pinch");
        near(num(&s["rotation_deg"]), -20.0, 0.5, "rotation");
        cmd(&mut rt, &format!("pinch {} {} 2 50", c.0, c.1));
        let s = state(&mut rt);
        near(num(&s["scale"]), 1.0, 0.01, "0.5 x 2");
        near(num(&s["rotation_deg"]), 30.0, 0.5, "-20 + 50");
        assert_eq!(s["pinches"], 2, "{w}x{h}");
        // The zoom stops at its limit.
        cmd(&mut rt, &format!("pinch {} {} 9 0", c.0, c.1));
        near(num(&state(&mut rt)["scale"]), 2.2, 0.001, "clamped");
    }
}

#[test]
fn pinch_values_are_cumulative_and_end_carries_the_last_ones() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        rt.touch(0, Phase::Down, c.0 - 40.0, c.1);
        rt.touch(1, Phase::Down, c.0 + 40.0, c.1);
        assert_eq!(state(&mut rt)["pinches"], 1, "the second finger begins it");
        near(
            num(&state(&mut rt)["scale"]),
            1.0,
            0.001,
            "begin is scale 1",
        );
        // Spread to twice the distance, then back to 1.25.
        rt.touch(1, Phase::Move, c.0 + 120.0, c.1);
        near(
            num(&state(&mut rt)["scale"]),
            2.0,
            0.001,
            "mid pinch (120 / 80 ... 160 wide)",
        );
        rt.touch(1, Phase::Move, c.0 + 60.0, c.1);
        near(num(&state(&mut rt)["scale"]), 1.25, 0.001, "100 / 80");
        rt.touch(1, Phase::Up, c.0 + 60.0, c.1);
        near(
            num(&state(&mut rt)["scale"]),
            1.25,
            0.001,
            "end keeps the last scale",
        );
        rt.touch(0, Phase::Up, c.0 - 40.0, c.1);
        assert_eq!(state(&mut rt)["taps"], 0, "no tap came out of it");
    }
}

#[test]
fn pinch_rotation_follows_the_short_way_round_past_180_degrees() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        // Turn the line 200 degrees clockwise in 50 degree steps; a naive angle would jump at 180.
        rt.touch(0, Phase::Down, c.0 - 40.0, c.1);
        rt.touch(1, Phase::Down, c.0 + 40.0, c.1);
        for k in 1..=4 {
            let a = (50.0 * k as f32).to_radians();
            rt.touch(0, Phase::Move, c.0 - 40.0 * a.cos(), c.1 - 40.0 * a.sin());
            rt.touch(1, Phase::Move, c.0 + 40.0 * a.cos(), c.1 + 40.0 * a.sin());
        }
        near(
            num(&state(&mut rt)["rotation_deg"]),
            200.0,
            0.5,
            &format!("{w}x{h}"),
        );
        rt.touch(1, Phase::Up, c.0, c.1);
        rt.touch(0, Phase::Up, c.0, c.1);
    }
}

#[test]
fn pinch_ends_when_either_finger_lifts_and_the_other_does_nothing() {
    for (w, h, i) in SIZES {
        for lifts_first in [0u32, 1] {
            let mut rt = at(w, h, i);
            let c = card(&mut rt).center();
            rt.touch(0, Phase::Down, c.0 - 40.0, c.1);
            rt.touch(1, Phase::Down, c.0 + 40.0, c.1);
            rt.touch(1, Phase::Move, c.0 + 80.0, c.1); // 120 / 80 = 1.5
            let (first, other) = (lifts_first, 1 - lifts_first);
            rt.touch(first, Phase::Up, c.0, c.1);
            near(num(&state(&mut rt)["scale"]), 1.5, 0.001, "kept");
            // The finger that is left moves and lifts: nothing changes, no tap, no scroll.
            rt.touch(other, Phase::Move, c.0 + 200.0, c.1 - 80.0);
            rt.touch(other, Phase::Up, c.0 + 200.0, c.1 - 80.0);
            let s = state(&mut rt);
            near(
                num(&s["scale"]),
                1.5,
                0.001,
                &format!("{w}x{h} lifting {first} first"),
            );
            assert_eq!(
                (s["pinches"].as_u64(), s["taps"].as_u64()),
                (Some(1), Some(0))
            );
            assert_eq!(page_offset(&mut rt), 0.0);
            // A new touch afterwards works normally: a drag scrolls the page.
            rt.touch(0, Phase::Down, c.0, c.1);
            rt.touch(0, Phase::Move, c.0, c.1 - 60.0);
            rt.touch(0, Phase::Up, c.0, c.1 - 60.0);
            assert!(page_offset(&mut rt) > 0.0, "{w}x{h}");
        }
    }
}

#[test]
fn pinch_cancel_ends_it() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        rt.touch(0, Phase::Down, c.0 - 40.0, c.1);
        rt.touch(1, Phase::Down, c.0 + 40.0, c.1);
        rt.touch(1, Phase::Move, c.0 + 60.0, c.1);
        rt.touch(0, Phase::Cancel, 0.0, 0.0);
        let s = state(&mut rt);
        near(num(&s["scale"]), 1.25, 0.001, "kept");
        // The runtime is free again: the second finger's late events are ignored and a new touch starts clean.
        rt.touch(1, Phase::Move, c.0 + 90.0, c.1);
        rt.touch(1, Phase::Up, c.0 + 90.0, c.1);
        near(
            num(&state(&mut rt)["scale"]),
            1.25,
            0.001,
            &format!("{w}x{h}"),
        );
    }
}

#[test]
fn scroll_in_progress_is_not_disturbed_by_a_second_finger() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        // One finger on the card drags the page: the scroll area owns the touch.
        rt.touch(0, Phase::Down, c.0, c.1);
        rt.touch(0, Phase::Move, c.0, c.1 - 30.0);
        rt.touch(0, Phase::Move, c.0, c.1 - 60.0);
        let before = page_offset(&mut rt);
        assert!(before > 0.0, "{w}x{h}: scrolling");
        // A second finger comes down on the card (the midpoint is on it too): ignored.
        let d = card(&mut rt); // the card moved up with the page: aim at where it is now
        let p = (d.center().0 + 30.0, d.center().1);
        rt.touch(1, Phase::Down, p.0, p.1);
        rt.touch(1, Phase::Move, p.0 + 60.0, p.1);
        rt.touch(0, Phase::Move, c.0, c.1 - 90.0);
        assert!(
            page_offset(&mut rt) > before,
            "{w}x{h}: the first finger keeps scrolling"
        );
        rt.touch(1, Phase::Up, p.0 + 60.0, p.1);
        rt.touch(0, Phase::Up, c.0, c.1 - 90.0);
        let s = state(&mut rt);
        assert_eq!(
            (s["pinches"].as_u64(), num(&s["scale"])),
            (Some(0), 1.0),
            "no pinch came out of it"
        );
    }
}

#[test]
fn a_second_finger_outside_every_pinch_region_is_ignored() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let d = ls(&mut rt);
        let row = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"].as_str().is_some_and(|id| id.starts_with("Row:")))
            .map(|a| rect(&a["rect"]).center());
        // The rows start below the card; on the small screens the first row may be off screen: scroll to it.
        let (x, y) = match row {
            Some(p) => p,
            None => {
                rt.scroll_to("page", 330.0);
                let d = ls(&mut rt);
                rect(
                    &d["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|a| a["id"].as_str().is_some_and(|id| id.starts_with("Row:")))
                        .unwrap()["rect"],
                )
                .center()
            }
        };
        rt.touch(0, Phase::Down, x, y);
        rt.touch(1, Phase::Down, x + 10.0, y + 4.0); // no pinch region under the midpoint
        rt.touch(1, Phase::Up, x + 10.0, y + 4.0);
        rt.touch(0, Phase::Up, x, y);
        let s = state(&mut rt);
        assert_eq!(
            (s["pinches"].as_u64(), s["taps"].as_u64()),
            (Some(0), Some(1)),
            "{w}x{h}: the row is still tapped once"
        );
    }
}

#[test]
fn single_pointer_hosts_keep_working() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        // `pointer` is touch id 0: a drag scrolls, and a tap on the card does nothing.
        rt.pointer(Phase::Down, c.0, c.1);
        rt.pointer(Phase::Move, c.0, c.1 - 40.0);
        rt.pointer(Phase::Move, c.0, c.1 - 80.0);
        rt.pointer(Phase::Up, c.0, c.1 - 80.0);
        assert!(page_offset(&mut rt) > 0.0, "{w}x{h}: one finger scrolls");
        let s = state(&mut rt);
        assert_eq!((s["pinches"].as_u64(), num(&s["scale"])), (Some(0), 1.0));
        // `pointer` and `touch(0, ..)` are the same thing.
        let mut a = at(w, h, i);
        let mut b = at(w, h, i);
        for (x, y, p) in [
            (c.0, c.1, Phase::Down),
            (c.0, c.1 - 50.0, Phase::Move),
            (c.0, c.1 - 50.0, Phase::Up),
        ] {
            a.pointer(p, x, y);
            b.touch(0, p, x, y);
        }
        assert_eq!(page_offset(&mut a), page_offset(&mut b));
        // Another id alone (no id 0 around) is simply the first finger.
        let mut c2 = at(w, h, i);
        c2.touch(7, Phase::Down, c.0, c.1);
        c2.touch(7, Phase::Move, c.0, c.1 - 50.0);
        c2.touch(7, Phase::Up, c.0, c.1 - 50.0);
        assert_eq!(page_offset(&mut c2), page_offset(&mut a), "{w}x{h}");
    }
}

#[test]
fn a_tap_on_a_row_still_works_and_reset_undoes_the_pinch() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let c = card(&mut rt).center();
        cmd(&mut rt, &format!("pinch {} {} 1.8 45", c.0, c.1));
        assert!(num(&state(&mut rt)["scale"]) > 1.7);
        let d = ls(&mut rt);
        let reset = d["actions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["id"] == "Reset")
            .map(|a| rect(&a["rect"]).center())
            .expect("Reset is on screen");
        let r = cmd(&mut rt, &format!("tap {} {}", reset.0, reset.1));
        assert_eq!(r["ok"], true);
        let s = state(&mut rt);
        assert_eq!(
            (num(&s["scale"]), num(&s["rotation_deg"])),
            (1.0, 0.0),
            "{w}x{h}"
        );
    }
}

#[test]
fn reflex_pinch_off_the_card_does_not_begin_one_and_describe_lists_the_region() {
    for (w, h, i) in SIZES {
        let mut rt = at(w, h, i);
        let r = card(&mut rt);
        // The centre just above the card (in the header): the midpoint is outside the region.
        let r = cmd(
            &mut rt,
            &format!("pinch {} {} 2 0", r.x + r.w / 2.0, r.y - 30.0),
        );
        assert_eq!(
            (r["ok"].as_bool(), r["began"].as_bool()),
            (Some(true), Some(false)),
            "{w}x{h}: {r}"
        );
        assert_eq!(num(&state(&mut rt)["scale"]), 1.0);
        let bad = cmd(&mut rt, "pinch 10 10");
        assert_eq!(bad["ok"], false);
    }
}
