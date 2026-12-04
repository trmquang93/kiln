//! The third rustcanvas example: 2048, ported from `rust-core-demo`. The rules (`game`) came over
//! unchanged; the animation approach is the same: the rules report where every tile moved, and
//! the view interpolates from the Rust clock (slide, then merge pop and spawn grow-in, a score
//! count-up, a floating "+N" and a game-over fade), so hosts only paint.
pub mod game;

use game::{Direction, SlideInfo, State};
use rustcanvas::anim::{clamp01, ease_out, ease_out_back, lerp, progress};
use rustcanvas::theme::with_alpha;
use rustcanvas::{App, Argb, ButtonKind, Cx, Dir, Env, Rect, TextAlign, Ui};
use serde_json::{json, Value};

pub const SLIDE_MS: f32 = 110.0;
pub const POP_MS: f32 = 160.0;
const SCORE_MS: f32 = 300.0;
const POPUP_MS: f32 = 900.0;
const OVERLAY_MS: f32 = 350.0;
/// The first game is seeded so demos and screenshots are reproducible; later games are random.
const FIRST_SEED: u64 = 42;

const BOARD_PADDING: f32 = 8.0;
const TILE_GAP: f32 = 8.0;
const MAX_BOARD: f32 = 420.0;
const HEADER_H: f32 = 60.0;
const SUBTITLE_H: f32 = 20.0;
const BUTTON_H: f32 = 52.0;
const STAT_W: f32 = 84.0;
const STAT_GAP: f32 = 8.0;
const GAPS: [f32; 3] = [6.0, 16.0, 24.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    NewGame,
}

/// The last slide, being played back.
struct SlideAnim {
    start: u64,
    info: SlideInfo,
}

struct Popup {
    start: u64,
    text: String,
}

pub struct Game2048 {
    pub game: State,
    best: u32,
    data_dir: String,
    games_started: u64,
    anim: Option<SlideAnim>,
    popups: Vec<Popup>,
    /// (score shown when the count-up began, when).
    score_anim: Option<(u32, u64)>,
    /// When the game-over overlay starts fading in (after the last slide).
    over_since: Option<u64>,
}

impl Game2048 {
    fn best_path(&self) -> Option<std::path::PathBuf> {
        (!self.data_dir.is_empty())
            .then(|| std::path::Path::new(&self.data_dir).join("best2048.txt"))
    }

    fn display_score(&self, now: u64) -> u32 {
        match self.score_anim {
            Some((from, start)) => lerp(
                from as f32,
                self.game.score as f32,
                ease_out(progress(now, start, SCORE_MS)),
            )
            .round() as u32,
            None => self.game.score,
        }
    }

    fn overlay_alpha(&self, now: u64) -> f32 {
        match self.over_since {
            Some(t0) if now >= t0 => clamp01((now - t0) as f32 / OVERLAY_MS),
            _ => 0.0,
        }
    }

    fn slide(&mut self, dir: Direction, cx: &mut Cx) -> bool {
        let (before, shown) = (self.game.score, self.display_score(cx.now));
        let moved = self.game.slide(dir);
        if !moved {
            return false;
        }
        self.anim = Some(SlideAnim {
            start: cx.now,
            info: self.game.last.clone(),
        });
        cx.animate(SLIDE_MS + POP_MS);
        let gain = self.game.score - before;
        if gain > 0 {
            self.popups
                .retain(|p| cx.now.saturating_sub(p.start) < POPUP_MS as u64);
            self.popups.push(Popup {
                start: cx.now,
                text: format!("+{gain}"),
            });
            self.score_anim = Some((shown, cx.now));
            cx.animate(POPUP_MS);
            if self.game.score > self.best {
                self.best = self.game.score;
                if let Some(p) = self.best_path() {
                    let _ = std::fs::write(p, self.best.to_string());
                }
            }
        }
        if self.game.is_over() {
            // The overlay waits for the slide to finish.
            self.over_since = Some(cx.now + (SLIDE_MS + POP_MS) as u64);
            cx.animate(SLIDE_MS + POP_MS + OVERLAY_MS);
        }
        true
    }

    fn new_game(&mut self, cx: &mut Cx) {
        self.games_started += 1;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        self.game = State::new(nanos ^ self.games_started.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        self.anim = None;
        self.popups.clear();
        self.score_anim = Some((self.display_score(cx.now), cx.now));
        self.over_since = None;
        cx.animate(SCORE_MS);
    }
}

fn direction(d: Dir) -> Direction {
    match d {
        Dir::Up => Direction::Up,
        Dir::Down => Direction::Down,
        Dir::Left => Direction::Left,
        Dir::Right => Direction::Right,
    }
}

/// The classic palette (and a dark variant) for the board and tiles.
struct Palette {
    board: Argb,
    empty: Argb,
    label: Argb,
}

impl Palette {
    fn new(dark: bool) -> Self {
        if dark {
            Palette {
                board: 0xFF3B_3731,
                empty: 0xFF4A_453D,
                label: 0xFFB8_AE9F,
            }
        } else {
            Palette {
                board: 0xFFBB_ADA0,
                empty: 0xFFCD_C1B4,
                label: 0xFFEE_E4DA,
            }
        }
    }

    fn tile(value: u32) -> Argb {
        match value {
            2 => 0xFFEE_E4DA,
            4 => 0xFFED_E0C8,
            8 => 0xFFF2_B179,
            16 => 0xFFF5_9563,
            32 => 0xFFF6_7C5F,
            64 => 0xFFF6_5E3B,
            128 => 0xFFED_CF72,
            256 => 0xFFED_CC61,
            512 => 0xFFED_C850,
            1024 => 0xFFED_C53F,
            2048 => 0xFFED_C22E,
            _ => 0xFF3C_3A32,
        }
    }

    fn tile_text(value: u32) -> Argb {
        if value <= 4 {
            0xFF77_6E65
        } else {
            0xFFFF_FFFF
        }
    }
}

/// Positions of the 16 tiles inside a board rect.
fn tile_rects(board: Rect) -> [Rect; 16] {
    let inner = board.inset(BOARD_PADDING);
    let tile = ((inner.w - 3.0 * TILE_GAP) / 4.0).max(0.0);
    let mut tiles = [Rect::default(); 16];
    for (i, t) in tiles.iter_mut().enumerate() {
        let (r, c) = ((i / 4) as f32, (i % 4) as f32);
        *t = Rect::new(
            inner.x + c * (tile + TILE_GAP),
            inner.y + r * (tile + TILE_GAP),
            tile,
            tile,
        );
    }
    tiles
}

/// Bigger numbers get smaller type so they always fit the tile.
fn tile_font_size(tile: f32, value: u32) -> f32 {
    tile * match value.to_string().len() {
        0..=2 => 0.45,
        3 => 0.36,
        4 => 0.30,
        _ => 0.24,
    }
}

struct Layout {
    title: Rect,
    score_card: Rect,
    best_card: Rect,
    subtitle: Rect,
    board: Rect,
    button: Rect,
}

/// Rows stacked in a vertically centered column; the board stays square and takes what is left.
fn layout(area: Rect) -> Layout {
    let fixed = HEADER_H + SUBTITLE_H + BUTTON_H + GAPS.iter().sum::<f32>();
    let side = area.w.min(MAX_BOARD).min((area.h - fixed).max(0.0));
    let y = area.y + (area.h - (fixed + side)).max(0.0) / 2.0;
    let (cx, _) = area.center();
    let col_w = side.max(area.w.min(300.0));
    let col = Rect::new(cx - col_w / 2.0, 0.0, col_w, 0.0);
    let board = Rect::new(
        cx - side / 2.0,
        y + HEADER_H + GAPS[0] + SUBTITLE_H + GAPS[1],
        side,
        side,
    );
    let stat_w = STAT_W.min(((col.w - 128.0) / 2.0).max(0.0));
    let best_card = Rect::new(col.right() - stat_w, y, stat_w, HEADER_H);
    let score_card = Rect::new(best_card.x - STAT_GAP - stat_w, y, stat_w, HEADER_H);
    let button_w = 200.0f32.min(area.w);
    Layout {
        title: Rect::new(
            col.x,
            y,
            (score_card.x - STAT_GAP - col.x).max(0.0),
            HEADER_H,
        ),
        score_card,
        best_card,
        subtitle: Rect::new(col.x, y + HEADER_H + GAPS[0], col.w, SUBTITLE_H),
        board,
        button: Rect::new(
            cx - button_w / 2.0,
            board.bottom() + GAPS[2],
            button_w,
            BUTTON_H,
        ),
    }
}

fn shadow(ui: &mut Ui<Action>, r: Rect, radius: f32) {
    for (grow, alpha) in [(7.0, 0x07u32), (4.0, 0x0A), (1.5, 0x10)] {
        ui.fill(
            Rect::new(
                r.x - grow,
                r.y - grow + 3.0,
                r.w + 2.0 * grow,
                r.h + 2.0 * grow,
            ),
            radius + grow,
            alpha << 24,
        );
    }
}

fn tile(ui: &mut Ui<Action>, r: Rect, value: u32) {
    if r.w < 1.0 {
        return;
    }
    ui.fill(r, 8.0, Palette::tile(value));
    ui.text(
        value.to_string(),
        r,
        tile_font_size(r.w, value),
        true,
        Palette::tile_text(value),
        TextAlign::Center,
    );
}

fn stat_card(ui: &mut Ui<Action>, p: &Palette, r: Rect, label: &str, value: &str) {
    ui.fill(r, 10.0, p.board);
    ui.text(
        label,
        Rect::new(r.x, r.y + 7.0, r.w, 14.0),
        11.0,
        true,
        p.label,
        TextAlign::Center,
    );
    let size = if value.len() > 5 { 18.0 } else { 22.0 };
    ui.text(
        value,
        Rect::new(r.x, r.y + 22.0, r.w, r.h - 26.0),
        size,
        true,
        0xFFFF_FFFF,
        TextAlign::Center,
    );
}

impl App for Game2048 {
    type Action = Action;

    fn new(env: &Env) -> Self {
        let mut app = Game2048 {
            game: State::new(FIRST_SEED),
            best: 0,
            data_dir: env.data_dir.clone(),
            games_started: 0,
            anim: None,
            popups: Vec::new(),
            score_anim: None,
            over_since: None,
        };
        app.best = app
            .best_path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        app
    }

    fn view(&self, ui: &mut Ui<Action>) {
        let l = layout(ui.safe.inset(16.0));
        let (now, text, muted, accent) = (ui.now, ui.theme.text, ui.theme.muted, ui.theme.accent);
        let p = Palette::new(ui.theme.dark);

        ui.text("2048", l.title, 48.0, true, text, TextAlign::Left);
        let shown = self.display_score(now);
        stat_card(ui, &p, l.score_card, "SCORE", &shown.to_string());
        stat_card(
            ui,
            &p,
            l.best_card,
            "BEST",
            &self.best.max(shown).to_string(),
        );
        ui.text(
            "Join the tiles, reach 2048!",
            l.subtitle,
            15.0,
            false,
            muted,
            TextAlign::Left,
        );

        // "+N" floats up from the score card and fades out.
        for pop in &self.popups {
            let age = now.saturating_sub(pop.start) as f32;
            if age >= POPUP_MS {
                continue;
            }
            let k = age / POPUP_MS;
            let r = Rect::new(
                l.score_card.x,
                l.score_card.y - 6.0 - 30.0 * ease_out(k),
                l.score_card.w,
                22.0,
            );
            ui.text(
                pop.text.clone(),
                r,
                18.0,
                true,
                with_alpha(accent, 1.0 - k * k),
                TextAlign::Center,
            );
        }

        // Board with empty slots, then the tiles: gliding, then merged ones pop and the new one grows in.
        shadow(ui, l.board, 14.0);
        ui.fill(l.board, 14.0, p.board);
        let rects = tile_rects(l.board);
        for r in rects {
            ui.fill(r, 8.0, p.empty);
        }
        let anim = self
            .anim
            .as_ref()
            .map(|a| (&a.info, now.saturating_sub(a.start) as f32));
        match anim {
            Some((info, age)) if age < SLIDE_MS => {
                let k = ease_out(age / SLIDE_MS);
                for m in &info.moves {
                    let (a, b) = (rects[m.from], rects[m.to]);
                    tile(
                        ui,
                        Rect::new(lerp(a.x, b.x, k), lerp(a.y, b.y, k), a.w, a.h),
                        info.prev[m.from],
                    );
                }
            }
            _ => {
                let t = anim.map_or(1.0, |(_, age)| clamp01((age - SLIDE_MS) / POP_MS));
                for (i, (&value, &r)) in self.game.cells.iter().zip(rects.iter()).enumerate() {
                    if value == 0 {
                        continue;
                    }
                    let scale = match anim {
                        Some((info, _)) if info.spawned == Some(i) => ease_out_back(t),
                        Some((info, _)) if info.moves.iter().any(|m| m.to == i && m.merged) => {
                            1.0 + 0.18 * (std::f32::consts::PI * t).sin()
                        }
                        _ => 1.0,
                    };
                    let (cx, cy) = r.center();
                    tile(
                        ui,
                        Rect::new(
                            cx - r.w * scale / 2.0,
                            cy - r.h * scale / 2.0,
                            r.w * scale,
                            r.h * scale,
                        ),
                        value,
                    );
                }
            }
        }

        let over = self.overlay_alpha(now);
        if over > 0.3 {
            let mark = ui.mark();
            let bg = ui.theme.bg;
            ui.fill(l.board, 14.0, with_alpha(bg, 0.82));
            let (cx, cy) = l.board.center();
            ui.text(
                "Game over",
                Rect::new(l.board.x, cy - 56.0, l.board.w, 44.0),
                34.0,
                true,
                text,
                TextAlign::Center,
            );
            ui.button(
                Rect::new(cx - 80.0, cy + 6.0, 160.0, 48.0),
                "Try again",
                ButtonKind::Primary,
                Action::NewGame,
            );
            ui.transform_since(mark, 0.0, 0.0, over);
        }
        ui.button(l.button, "New game", ButtonKind::Primary, Action::NewGame);
    }

    fn update(&mut self, action: Action, cx: &mut Cx) {
        match action {
            Action::NewGame => self.new_game(cx),
        }
    }

    fn on_swipe(&mut self, dir: Dir, cx: &mut Cx) -> bool {
        self.slide(direction(dir), cx)
    }

    fn handles_swipes() -> bool {
        true
    }

    fn action_id(_: &Action) -> String {
        "NewGame".into()
    }

    fn parse_action(id: &str) -> Option<Action> {
        matches!(
            id.trim().to_lowercase().as_str(),
            "newgame" | "new" | "restart"
        )
        .then_some(Action::NewGame)
    }

    fn screen(&self) -> String {
        "Play".into()
    }

    fn state(&self) -> Value {
        let rows: Vec<Vec<u32>> = self.game.cells.chunks(4).map(|r| r.to_vec()).collect();
        json!({
            "board": rows,
            "score": self.game.score,
            "best": self.best.max(self.game.score),
            "max_tile": self.game.max_tile(),
            "over": self.game.is_over(),
        })
    }

    /// `-autoplay N`: N scripted slides (for screenshots).
    fn autoplay(&mut self, n: u32, _cx: &mut Cx) {
        let order = [
            Direction::Left,
            Direction::Up,
            Direction::Right,
            Direction::Down,
        ];
        for step in 0..n as usize {
            self.game.slide(order[step % 4]);
        }
        self.anim = None;
        self.popups.clear();
        self.score_anim = None;
        self.over_since = self.game.is_over().then_some(0);
    }
}

rustcanvas::host!(Game2048);
