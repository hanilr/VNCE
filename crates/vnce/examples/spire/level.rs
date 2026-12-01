//! The tower's lowest hall, from the stairwell where the wizard lands to the gate.
//!
//! The level is built in code from a few pieces (floor, spike pits, pillars, ledges,
//! stairs) into a text grid, which `TileMap::from_text` turns into tiles; the same text
//! marks where the wizard, enemies, sparks and torches start.

use std::collections::HashMap;

use vnce::game::{Aabb, TileMap};

use crate::art::{TILE, tile_id};

/// Width of the hall in tiles.
pub const WIDTH: usize = 170;
/// Height of the hall in tiles.
pub const HEIGHT: usize = 15;
/// The first row of the floor.
pub const FLOOR_ROW: usize = 11;

/// What a rune stone gives when it is struck from below.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gift {
    /// A mana spark.
    Spark,
    /// A ward potion.
    Potion,
}

/// The two kinds of enemy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    /// Soft: a stomp or a bolt ends it.
    Slime,
    /// Wears a spiked helmet: only a bolt ends it.
    Imp,
}

/// Where an enemy starts.
#[derive(Debug, Clone, Copy)]
pub struct EnemySpawn {
    /// Which enemy.
    pub kind: EnemyKind,
    /// Left edge in pixels.
    pub x: f32,
    /// Top edge in pixels.
    pub y: f32,
}

/// The parsed hall.
pub struct Level {
    /// The solid and decorative tiles.
    pub map: TileMap,
    /// The wizard's start, in pixels.
    pub start: (f32, f32),
    /// The sparks floating in the air.
    pub sparks: Vec<Aabb>,
    /// The enemies.
    pub enemies: Vec<EnemySpawn>,
    /// What each rune stone holds.
    pub runes: HashMap<(i64, i64), Gift>,
    /// The doorway of the gate: reaching it ends the level.
    pub gate: Aabb,
    /// The top left of the gate picture.
    pub gate_pos: (f32, f32),
    /// Wall torches (their top left).
    pub torches: Vec<(f32, f32)>,
}

/// A grid of characters the level is drawn into.
struct Grid(Vec<Vec<char>>);

impl Grid {
    fn fill(&mut self, x: usize, y: usize, width: usize, height: usize, ch: char) {
        for row in self.0.iter_mut().skip(y).take(height) {
            for cell in row.iter_mut().skip(x).take(width) {
                *cell = ch;
            }
        }
    }

    fn put(&mut self, x: usize, y: usize, ch: char) {
        self.fill(x, y, 1, 1, ch);
    }

    /// Writes `text` from `(x, y)` to the right; spaces leave cells alone.
    fn row(&mut self, x: usize, y: usize, text: &str) {
        for (index, ch) in text.chars().enumerate() {
            if ch != ' ' {
                self.put(x + index, y, ch);
            }
        }
    }

    /// A spike pit `width` tiles wide: three rows deep, spikes on a stone bottom.
    fn pit(&mut self, x: usize, width: usize) {
        self.fill(x, FLOOR_ROW, width, HEIGHT - FLOOR_ROW, '.');
        self.fill(x, HEIGHT - 2, width, 1, '^');
        self.fill(x, HEIGHT - 1, width, 1, '#');
    }

    /// A pillar `height` tiles tall standing on the floor.
    fn pillar(&mut self, x: usize, height: usize) {
        let top = FLOOR_ROW - height;
        self.put(x, top, 'P');
        self.fill(x, top + 1, 1, height - 1, 'I');
    }

    /// Stairs rising to the right from `x`: one more block per step.
    fn stairs_up(&mut self, x: usize, steps: usize) {
        for step in 0..steps {
            self.fill(x + step, FLOOR_ROW - 1 - step, 1, step + 1, 'S');
        }
    }

    /// Stairs falling to the right from `x`.
    fn stairs_down(&mut self, x: usize, steps: usize) {
        for step in 0..steps {
            let height = steps - step;
            self.fill(x + step, FLOOR_ROW - height, 1, height, 'S');
        }
    }

    fn text(&self) -> String {
        self.0
            .iter()
            .map(|row| row.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// The hall as text: `#` floor, `S` wall block, `c` cracked block, `r` / `R` rune stone
/// with a spark / a potion, `P` / `I` pillar top / shaft, `^` spikes; markers: `@` start,
/// `*` spark, `s` slime, `i` imp, `t` torch, `G` gate.
pub fn text() -> String {
    let mut g = Grid(vec![vec!['.'; WIDTH]; HEIGHT]);
    // The shell of the hall: ceiling, floor and the stairwell wall behind the start.
    g.fill(0, 0, WIDTH, 1, 'S');
    g.fill(0, FLOOR_ROW, WIDTH, HEIGHT - FLOOR_ROW, '#');
    g.fill(0, 1, 1, FLOOR_ROW - 1, 'S');

    // The landing: a first row of runes and a slime to stomp.
    g.put(3, 10, '@');
    g.row(9, 7, "crcRc");
    g.row(18, 9, "* * *");
    g.put(21, 10, 's');
    g.pillar(25, 2);
    g.put(30, 10, 's');

    // The first pit, with sparks over it and a ledge behind.
    g.pit(33, 3);
    g.row(33, 8, "***");
    g.fill(38, 8, 6, 1, 'S');
    g.row(39, 7, "****");
    g.put(45, 10, 'i');
    g.pillar(48, 3);
    g.put(52, 10, 's');

    // Up to the gallery and down again.
    g.stairs_up(55, 3);
    g.fill(58, 7, 10, 1, 'S');
    g.fill(58, 8, 10, FLOOR_ROW - 8, 'S');
    g.row(59, 6, "* * * * *");
    g.stairs_down(68, 3);

    // A wide pit with one stepping stone.
    g.pit(73, 4);
    g.fill(74, 8, 2, 1, 'S');
    g.row(81, 7, "crcrc");
    g.put(83, 10, 's');
    g.put(87, 10, 's');

    // The pillar hall, guarded by an imp.
    g.pillar(91, 2);
    g.put(95, 10, 'i');
    g.pillar(99, 3);

    // The long pit: a single stone in the middle.
    g.pit(103, 5);
    g.put(105, 9, 'S');
    g.row(103, 7, "*****");

    // The armory: a platform under a hidden potion, imps and a slime.
    g.fill(113, 8, 7, 1, 'S');
    g.row(115, 4, "cRc");
    g.row(114, 7, "*   *");
    g.put(122, 10, 'i');
    g.put(126, 10, 's');
    g.put(130, 10, 'i');
    g.pillar(134, 2);

    // The last climb, one more pit and the gate.
    g.stairs_up(137, 3);
    g.fill(140, 8, 3, FLOOR_ROW - 8, 'S');
    g.row(140, 7, "***");
    g.pit(144, 2);
    g.put(152, 8, 'G');
    g.fill(158, 1, WIDTH - 158, FLOOR_ROW - 1, 'S');

    for (x, y) in [
        (5, 5),
        (23, 5),
        (46, 5),
        (63, 3),
        (89, 5),
        (110, 5),
        (128, 5),
        (149, 4),
        (156, 4),
    ] {
        g.put(x, y, 't');
    }
    g.text()
}

/// Builds the hall.
pub fn parse() -> Level {
    let text = text();
    let tile = TILE as f32;
    let map = TileMap::from_text(&text, TILE, |c| match c {
        '#' => Some(tile_id::FLOOR),
        'S' => Some(tile_id::BLOCK),
        'c' => Some(tile_id::CRACKED),
        'r' | 'R' => Some(tile_id::RUNE),
        'P' => Some(tile_id::CAPITAL),
        'I' => Some(tile_id::SHAFT),
        '^' => Some(tile_id::SPIKES),
        _ => None,
    });
    let at = |c: char| TileMap::find_in_text(&text, c);

    let start = at('@').first().copied().unwrap_or((3, 10));
    let start = (start.0 as f32 * tile + 2.0, start.1 as f32 * tile);

    let sparks = at('*')
        .into_iter()
        .map(|(c, r)| Aabb::new(c as f32 * tile + 2.0, r as f32 * tile + 2.0, 12.0, 12.0))
        .collect();

    let mut enemies = Vec::new();
    for (ch, kind) in [('s', EnemyKind::Slime), ('i', EnemyKind::Imp)] {
        for (c, r) in at(ch) {
            enemies.push(EnemySpawn {
                kind,
                x: c as f32 * tile + 1.0,
                y: r as f32 * tile + 2.0,
            });
        }
    }

    let mut runes = HashMap::new();
    for (ch, gift) in [('r', Gift::Spark), ('R', Gift::Potion)] {
        for (c, r) in at(ch) {
            runes.insert((i64::from(c), i64::from(r)), gift);
        }
    }

    let gate = at('G').first().copied().unwrap_or((152, 8));
    let gate_pos = (gate.0 as f32 * tile, gate.1 as f32 * tile);
    let doorway = Aabb::new(gate_pos.0 + 10.0, gate_pos.1 + 8.0, 12.0, 40.0);

    let torches = at('t')
        .into_iter()
        .map(|(c, r)| (c as f32 * tile + 4.0, r as f32 * tile))
        .collect();

    Level {
        map,
        start,
        sparks,
        enemies,
        runes,
        gate: doorway,
        gate_pos,
        torches,
    }
}
