//! 2048 rules. Pure Rust, no UI and no FFI types.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// One tile's journey during a slide, as cell indices into the flat board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: usize,
    pub to: usize,
    /// The tile merged into another one at `to` (the result is double the value).
    pub merged: bool,
}

/// What the last slide did, so the UI can animate it.
#[derive(Clone, Debug, Default)]
pub struct SlideInfo {
    /// Board before the slide.
    pub prev: [u32; 16],
    /// Every tile that was on the board, with where it ended up.
    pub moves: Vec<Move>,
    /// Cell of the tile spawned after the slide.
    pub spawned: Option<usize>,
}

/// Slide one line toward index 0, merging equal neighbours once.
/// Returns (line, points, [(from pos, to pos, merged)] for every tile).
fn slide_line_moves(line: [u32; 4]) -> ([u32; 4], u32, Vec<(usize, usize, bool)>) {
    let mut out = [0u32; 4];
    let mut n = 0;
    let mut points = 0;
    let mut last_merged = false;
    let mut moves = Vec::with_capacity(4);
    for (from, v) in line.into_iter().enumerate().filter(|(_, v)| *v != 0) {
        if n > 0 && out[n - 1] == v && !last_merged {
            out[n - 1] *= 2;
            points += out[n - 1];
            last_merged = true;
            moves.push((from, n - 1, true));
        } else {
            out[n] = v;
            moves.push((from, n, false));
            n += 1;
            last_merged = false;
        }
    }
    (out, points, moves)
}

/// Slide one line toward index 0, merging equal neighbours once. Returns (line, points).
fn slide_line(line: [u32; 4]) -> ([u32; 4], u32) {
    let (out, points, _) = slide_line_moves(line);
    (out, points)
}

/// A spot inside a line, as seen when sliding in `dir`.
#[derive(Clone, Copy)]
struct LinePos {
    dir: Direction,
    /// Which row (Left/Right) or column (Up/Down), 0..4.
    line: usize,
    /// Distance from the edge the tiles slide toward, 0..4.
    pos: usize,
}

/// A cell's coordinates on the board.
#[derive(Clone, Copy)]
struct CellPos {
    row: usize,
    col: usize,
}

impl CellPos {
    /// Index into the flat, row-major `cells` array.
    fn index(self) -> usize {
        self.row * 4 + self.col
    }
}

/// Board cell that a line spot refers to.
fn cell_of(p: LinePos) -> CellPos {
    let LinePos { dir, line, pos } = p;
    match dir {
        Direction::Left => CellPos {
            row: line,
            col: pos,
        },
        Direction::Right => CellPos {
            row: line,
            col: 3 - pos,
        },
        Direction::Up => CellPos {
            row: pos,
            col: line,
        },
        Direction::Down => CellPos {
            row: 3 - pos,
            col: line,
        },
    }
}

pub struct State {
    pub cells: [u32; 16],
    pub score: u32,
    rng: u64,
    pub last: SlideInfo,
}

impl State {
    /// A board with the given tiles and no randomness needed.
    pub fn with_cells(cells: [u32; 16]) -> Self {
        State {
            cells,
            score: 0,
            rng: 1,
            last: SlideInfo::default(),
        }
    }

    pub fn max_tile(&self) -> u32 {
        self.cells.iter().copied().max().unwrap_or(0)
    }

    /// A fresh board with two tiles. The same seed gives the same game on every platform.
    pub fn new(seed: u64) -> Self {
        let mut s = State {
            cells: [0; 16],
            score: 0,
            rng: seed | 1,
            last: SlideInfo::default(),
        };
        s.spawn();
        s.spawn();
        s
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*: deterministic, so the same seed gives the same game on every platform.
        self.rng ^= self.rng >> 12;
        self.rng ^= self.rng << 25;
        self.rng ^= self.rng >> 27;
        self.rng.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn spawn(&mut self) -> Option<usize> {
        let empty: Vec<usize> = (0..16).filter(|&i| self.cells[i] == 0).collect();
        if empty.is_empty() {
            return None;
        }
        let r = self.next_rand();
        let cell = empty[(r % empty.len() as u64) as usize];
        self.cells[cell] = if (r >> 32).is_multiple_of(10) { 4 } else { 2 };
        Some(cell)
    }

    /// The 4 values of one line, read in the direction tiles slide.
    fn line(&self, dir: Direction, line: usize) -> [u32; 4] {
        [0, 1, 2, 3].map(|pos| self.cells[cell_of(LinePos { dir, line, pos }).index()])
    }

    pub fn slide(&mut self, dir: Direction) -> bool {
        self.slide_with(dir, true)
    }

    /// Slide, optionally without spawning a new tile (the tutorial needs a predictable board).
    pub fn slide_with(&mut self, dir: Direction, spawn: bool) -> bool {
        let mut moved = false;
        let mut info = SlideInfo {
            prev: self.cells,
            ..SlideInfo::default()
        };
        for i in 0..4 {
            let line = self.line(dir, i);
            let (new, points, moves) = slide_line_moves(line);
            if new != line {
                moved = true;
            }
            self.score += points;
            for j in 0..4 {
                self.cells[cell_of(LinePos {
                    dir,
                    line: i,
                    pos: j,
                })
                .index()] = new[j];
            }
            for (from, to, merged) in moves {
                info.moves.push(Move {
                    from: cell_of(LinePos {
                        dir,
                        line: i,
                        pos: from,
                    })
                    .index(),
                    to: cell_of(LinePos {
                        dir,
                        line: i,
                        pos: to,
                    })
                    .index(),
                    merged,
                });
            }
        }
        if moved && spawn {
            info.spawned = self.spawn();
        }
        if moved {
            self.last = info;
        }
        moved
    }

    pub fn is_over(&self) -> bool {
        if self.cells.contains(&0) {
            return false;
        }
        [Direction::Left, Direction::Up]
            .iter()
            .all(|&d| (0..4).all(|i| slide_line(self.line(d, i)).0 == self.line(d, i)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_each_pair_once() {
        assert_eq!(slide_line([2, 2, 2, 2]), ([4, 4, 0, 0], 8));
        assert_eq!(slide_line([2, 2, 4, 0]), ([4, 4, 0, 0], 4));
        assert_eq!(slide_line([4, 2, 2, 0]), ([4, 4, 0, 0], 4));
    }

    #[test]
    fn right_slide_moves_tiles_to_the_right_edge() {
        let mut s = State::with_cells([0; 16]);
        s.cells[0] = 2;
        s.cells[1] = 2;
        assert!(s.slide(Direction::Right));
        assert_eq!(s.cells[3], 4);
        assert_eq!(s.score, 4);
    }

    #[test]
    fn same_seed_same_game() {
        let (mut a, mut b) = (State::new(42), State::new(42));
        for d in [
            Direction::Left,
            Direction::Up,
            Direction::Right,
            Direction::Down,
        ] {
            a.slide(d);
            b.slide(d);
        }
        assert_eq!(a.cells, b.cells);
    }

    #[test]
    fn full_board_without_merges_is_over() {
        let s = State::with_cells([2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]);
        assert!(s.is_over());
    }

    #[test]
    fn slide_reports_where_every_tile_went() {
        let mut s = State::with_cells([0; 16]);
        s.cells[0] = 2;
        s.cells[1] = 2;
        s.cells[3] = 4;
        assert!(s.slide_with(Direction::Right, false));
        let m = &s.last.moves;
        assert_eq!(m.len(), 3);
        // 4 stays put at the right edge, the pair merges into cell 2.
        assert!(m.contains(&Move {
            from: 3,
            to: 3,
            merged: false
        }));
        assert!(m.contains(&Move {
            from: 1,
            to: 2,
            merged: false
        }));
        assert!(m.contains(&Move {
            from: 0,
            to: 2,
            merged: true
        }));
        assert_eq!(s.last.prev[0], 2);
        assert_eq!(s.last.spawned, None);
    }

    #[test]
    fn spawned_tile_is_reported_and_noop_keeps_old_info() {
        let mut s = State::new(7);
        let moved = [
            Direction::Left,
            Direction::Up,
            Direction::Right,
            Direction::Down,
        ]
        .into_iter()
        .any(|d| s.slide(d));
        assert!(moved);
        let spawned = s.last.spawned.expect("spawn after a real move");
        assert_ne!(s.cells[spawned], 0);
        let info_before = s.last.moves.clone();
        // A full, stuck board: slide is a no-op and must not overwrite the info.
        let mut stuck = State::with_cells([2, 4, 2, 4, 4, 2, 4, 2, 2, 4, 2, 4, 4, 2, 4, 2]);
        assert!(!stuck.slide(Direction::Left));
        assert!(stuck.last.moves.is_empty());
        let _ = info_before;
    }
}
