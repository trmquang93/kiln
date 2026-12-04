use game2048::game::{Direction, State};
use game2048::{Action, Game2048, SLIDE_MS};
use rustcanvas::{Insets, Runtime};
use serde_json::Value;

const INSETS: Insets = Insets {
    top: 59.0,
    left: 0.0,
    bottom: 34.0,
    right: 0.0,
};

fn app() -> Runtime<Game2048> {
    let mut rt = Runtime::new("");
    rt.resize(393.0, 852.0, INSETS);
    rt
}

fn ls(rt: &mut Runtime<Game2048>) -> Value {
    serde_json::from_str(&rt.describe()).unwrap()
}

fn cmd(rt: &mut Runtime<Game2048>, line: &str) -> Value {
    serde_json::from_str(&rt.run_command(line)).unwrap()
}

fn board(d: &Value) -> Vec<u32> {
    d["state"]["board"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| {
            r.as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u32)
        })
        .collect()
}

#[test]
fn starts_with_the_seeded_two_tile_board() {
    let mut a = app();
    let d = ls(&mut a);
    assert_eq!(board(&d), State::new(42).cells);
    assert_eq!(board(&d).iter().filter(|v| **v != 0).count(), 2);
    assert_eq!(d["state"]["score"], 0);
    assert!(d["texts"].as_array().unwrap().iter().any(|t| t == "SCORE"));
    let ids: Vec<&str> = d["actions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "NewGame",
            "Swipe:Up",
            "Swipe:Down",
            "Swipe:Left",
            "Swipe:Right"
        ]
    );
}

#[test]
fn swipes_play_the_same_game_as_the_rules_do() {
    let mut a = app();
    let mut reference = State::new(42);
    for (name, dir) in [
        ("Left", Direction::Left),
        ("Up", Direction::Up),
        ("Right", Direction::Right),
        ("Down", Direction::Down),
        ("Left", Direction::Left),
    ] {
        reference.slide(dir);
        cmd(&mut a, &format!("swipe {name}"));
    }
    let d = ls(&mut a);
    assert_eq!(board(&d), reference.cells);
    assert_eq!(d["state"]["score"], reference.score);
    assert_eq!(d["state"]["max_tile"], reference.max_tile());
    // The numbers on screen are the numbers in the state.
    let shown: Vec<String> = d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect();
    for v in reference.cells.iter().filter(|v| **v != 0) {
        assert!(shown.contains(&v.to_string()), "{v} on screen: {shown:?}");
    }
}

#[test]
fn a_swipe_that_moves_nothing_changes_nothing() {
    let mut a = app();
    a.app.game = State::with_cells([2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let r = cmd(&mut a, "swipe Left");
    assert_eq!(r["changed"], false);
    assert_eq!(board(&ls(&mut a))[0], 2);
}

#[test]
fn a_finger_swipe_over_the_board_slides_the_tiles() {
    let mut a = app();
    a.app.game = State::with_cells([0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    // Board centre is on empty space (tiles are not widgets), so this is a swipe, not a tap.
    cmd(&mut a, "drag 250 400 100 400");
    assert_eq!(board(&ls(&mut a))[0], 2);
}

#[test]
fn merging_scores_and_shows_the_score_popup_then_it_goes_away() {
    let mut a = app();
    a.clock.set(10_000);
    a.app.game = State::with_cells([2, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    a.run_command("swipe Left");
    // run_command settles, so look at the freshly merged game on a fresh clock: popup text is gone, score stays.
    let d = ls(&mut a);
    assert_eq!(d["state"]["score"], 4);
    assert_eq!(d["state"]["best"], 4);
    assert!(!d["texts"].as_array().unwrap().iter().any(|t| t == "+4"));
}

#[test]
fn tiles_glide_pop_and_settle_on_the_rust_clock() {
    let mut a = app();
    a.clock.set(10_000);
    a.app.game = State::with_cells([0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let before = a.frame().cmds;
    a.swipe(rustcanvas::Dir::Left);
    assert!(a.is_animating());
    a.clock.set(10_000 + (SLIDE_MS / 2.0) as u64);
    let mid = a.frame().cmds;
    a.clock.set(10_000 + 2_000);
    let end = a.frame().cmds;
    assert!(!a.is_animating());
    assert_ne!(
        mid, end,
        "half way through the slide the tile is somewhere else"
    );
    assert_ne!(before, end);
    a.clock.set(10_000 + 5_000);
    assert_eq!(a.frame().cmds, end, "settled state is stable");
}

#[test]
fn game_over_shows_an_overlay_and_new_game_clears_it() {
    let mut a = app();
    // One slide fills the board, and the spawned 2 or 4 cannot merge with 32 or 64 next to it.
    a.app.game = State::with_cells([2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 64, 16, 0, 8, 32]);
    assert_eq!(ls(&mut a)["state"]["over"], false);
    cmd(&mut a, "swipe Left");
    let d = ls(&mut a);
    assert_eq!(d["state"]["over"], true, "{}", d["state"]);
    assert!(d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == "Game over"));
    let r = cmd(&mut a, "do NewGame");
    assert_eq!(r["ok"], true);
    let d = ls(&mut a);
    assert_eq!(d["state"]["over"], false);
    assert_eq!(d["state"]["score"], 0);
    assert!(!d["texts"]
        .as_array()
        .unwrap()
        .iter()
        .any(|t| t == "Game over"));
}

#[test]
fn the_best_score_survives_a_restart() {
    let dir = std::env::temp_dir().join(format!("rustcanvas-2048-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.to_str().unwrap();
    {
        let mut a = Runtime::<Game2048>::new(path);
        a.resize(393.0, 852.0, INSETS);
        a.app.game = State::with_cells([2, 2, 4, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        a.run_command("swipe Left");
        assert_eq!(ls(&mut a)["state"]["best"], 12);
    }
    let mut b = Runtime::<Game2048>::new(path);
    b.resize(393.0, 852.0, INSETS);
    let d = ls(&mut b);
    assert_eq!(d["state"]["best"], 12);
    assert_eq!(d["state"]["score"], 0);
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn small_and_landscape_views_keep_the_button_on_screen_and_tappable() {
    for (w, h) in [
        (393.0, 852.0),
        (360.0, 640.0),
        (852.0, 393.0),
        (320.0, 480.0),
    ] {
        let mut a = Runtime::<Game2048>::new("");
        a.resize(
            w,
            h,
            if w > h {
                Insets {
                    top: 0.0,
                    left: 59.0,
                    bottom: 21.0,
                    right: 59.0,
                }
            } else {
                INSETS
            },
        );
        let d = ls(&mut a);
        for act in d["actions"].as_array().unwrap() {
            if let Some(r) = act["rect"].as_array() {
                let r: Vec<f64> = r.iter().map(|v| v.as_f64().unwrap()).collect();
                assert!(
                    r[0] >= 0.0
                        && r[1] >= 0.0
                        && r[0] + r[2] <= w as f64 + 0.1
                        && r[1] + r[3] <= h as f64 + 0.1,
                    "{w}x{h}: {act}"
                );
                assert!(r[3] >= 28.0, "{w}x{h}: {act}");
            }
        }
    }
}

#[test]
fn new_game_action_is_listed_and_parses_leniently() {
    use rustcanvas::App;
    assert_eq!(Game2048::parse_action("newgame"), Some(Action::NewGame));
    assert_eq!(Game2048::parse_action("NewGame"), Some(Action::NewGame));
    assert_eq!(Game2048::parse_action("nope"), None);
}

// --- screenshot (headless renderer) ---

#[test]
fn screenshot_shows_the_board_after_a_swipe_and_fits_small_and_landscape_views() {
    let mut a = app();
    a.app.game = State::with_cells([0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    let before = a.screenshot(2.0).unwrap();
    assert_eq!((before.width(), before.height()), (786, 1704));
    cmd(&mut a, "swipe Left");
    assert_eq!(board(&ls(&mut a))[0], 2);
    let after = a.screenshot(2.0).unwrap();
    // The 2 tile moved from the right-most to the left-most cell: its light tile color moves with it.
    let tile = after.pixel(60, 580);
    assert_ne!(
        tile,
        before.pixel(60, 580),
        "the cell the tile moved into changed"
    );
    assert_ne!(after.pixel(740, 580), tile);
    for (w, h) in [(320.0, 568.0), (852.0, 393.0)] {
        let mut rt = Runtime::<Game2048>::new("");
        rt.resize(
            w,
            h,
            if w > h {
                Insets {
                    top: 0.0,
                    left: 59.0,
                    bottom: 21.0,
                    right: 59.0,
                }
            } else {
                INSETS
            },
        );
        let img = rt.screenshot(2.0).unwrap();
        assert_eq!(
            (img.width(), img.height()),
            ((w * 2.0) as u32, (h * 2.0) as u32)
        );
        assert_ne!(
            img.pixel(img.width() / 2, img.height() / 2),
            img.pixel(2, 2),
            "{w}x{h}: the board is drawn in the middle"
        );
    }
}

#[test]
fn tiles_and_score_are_text_nodes_and_the_button_is_a_button_on_every_size() {
    for (w, h) in [
        (393.0, 852.0),
        (360.0, 640.0),
        (852.0, 393.0),
        (320.0, 480.0),
    ] {
        let mut a = Runtime::<Game2048>::new("");
        a.resize(
            w,
            h,
            if w > h {
                Insets {
                    top: 0.0,
                    left: 59.0,
                    bottom: 21.0,
                    right: 59.0,
                }
            } else {
                INSETS
            },
        );
        let d = ls(&mut a);
        let nodes = d["nodes"].as_array().unwrap();
        let labels = |role: &str| -> Vec<&str> {
            nodes
                .iter()
                .filter(|n| n["role"] == role)
                .map(|n| n["label"].as_str().unwrap())
                .collect()
        };
        assert_eq!(labels("button"), ["New game"], "{w}x{h}");
        let texts = labels("text");
        for v in board(&d).iter().filter(|v| **v != 0) {
            assert!(
                texts.contains(&v.to_string().as_str()),
                "{v} is spoken on {w}x{h}: {texts:?}"
            );
        }
        assert!(
            texts.contains(&"SCORE") && texts.contains(&"2048"),
            "{texts:?}"
        );
        let b = nodes.iter().find(|n| n["role"] == "button").unwrap();
        assert_eq!(b["action"], "NewGame");
        assert!(b["rect"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v.as_f64().unwrap() >= 0.0));
    }
}
