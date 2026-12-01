//! Every picture in the game, drawn in code: the tower's tiles, the wizard, the slime and
//! the imp, sparks, the ward potion, the gate, torches and the tower wall behind it all.

use vnce::game::{SpriteSheet, Tileset, ease};
use vnce::raster::{Canvas, Rgba};

/// Size of one world tile in pixels.
pub const TILE: u32 = 16;

/// Tile ids in the tileset.
pub mod tile_id {
    /// The tower floor.
    pub const FLOOR: u16 = 0;
    /// A heavy wall block (walls, ceilings, ledges).
    pub const BLOCK: u16 = 1;
    /// A cracked block that breaks when hit from below.
    pub const CRACKED: u16 = 2;
    /// A rune stone that still holds something.
    pub const RUNE: u16 = 3;
    /// A rune stone that was used up.
    pub const SPENT: u16 = 4;
    /// The top of a pillar.
    pub const CAPITAL: u16 = 5;
    /// The shaft of a pillar.
    pub const SHAFT: u16 = 6;
    /// Iron spikes (not solid, they hurt).
    pub const SPIKES: u16 = 7;
}

// The tower's stone palette.
const STONE: Rgba = Rgba::rgb(78, 74, 102);
const STONE_LIGHT: Rgba = Rgba::rgb(116, 110, 146);
const STONE_DARK: Rgba = Rgba::rgb(44, 40, 62);
const MORTAR: Rgba = Rgba::rgb(30, 27, 44);
const RUNE_GLOW: Rgba = Rgba::rgb(110, 236, 226);

/// Builds the tower's 16 × 16 tileset.
pub fn tileset() -> Tileset {
    let tiles = vec![
        floor_tile(),
        block_tile(),
        cracked_tile(),
        rune_tile(true),
        rune_tile(false),
        capital_tile(),
        shaft_tile(),
        spikes_tile(),
    ];
    Tileset::new(SpriteSheet::from_frames(&tiles)).with_solid([
        tile_id::FLOOR,
        tile_id::BLOCK,
        tile_id::CRACKED,
        tile_id::RUNE,
        tile_id::SPENT,
        tile_id::CAPITAL,
        tile_id::SHAFT,
    ])
}

/// Flagstones: two rows of offset slabs with a worn top edge.
fn floor_tile() -> Canvas {
    let mut c = Canvas::filled(TILE, TILE, STONE);
    c.fill_rect(0, 0, TILE, 1, STONE_LIGHT);
    c.fill_rect(0, 7, TILE, 1, MORTAR);
    c.fill_rect(0, 15, TILE, 1, MORTAR);
    c.fill_rect(5, 1, 1, 6, MORTAR);
    c.fill_rect(12, 8, 1, 7, MORTAR);
    c.fill_rect(1, 8, 11, 1, STONE_LIGHT);
    c.fill_rect(13, 8, 3, 1, STONE_LIGHT);
    c.pixel(9, 4, STONE_DARK);
    c.pixel(3, 11, STONE_DARK);
    c
}

/// A big squared block with a bevel.
fn block_tile() -> Canvas {
    let mut c = Canvas::filled(TILE, TILE, STONE_DARK);
    c.fill_rect(1, 1, 14, 14, STONE);
    c.fill_rect(1, 1, 14, 1, STONE_LIGHT);
    c.fill_rect(1, 1, 1, 14, STONE_LIGHT);
    c.fill_rect(1, 14, 14, 1, STONE_DARK);
    c.fill_rect(14, 1, 1, 14, STONE_DARK);
    c.pixel(5, 6, STONE_DARK);
    c.pixel(10, 9, STONE_DARK);
    c
}

/// A block split by cracks.
fn cracked_tile() -> Canvas {
    let mut c = block_tile();
    for (x, y) in [
        (3, 2),
        (4, 3),
        (4, 4),
        (5, 5),
        (6, 6),
        (6, 7),
        (7, 8),
        (9, 8),
        (10, 9),
        (8, 8),
        (11, 10),
        (11, 11),
        (12, 12),
        (6, 9),
        (5, 10),
        (5, 11),
    ] {
        c.pixel(x, y, MORTAR);
    }
    c
}

/// A rune stone; a used one keeps only a faint mark.
fn rune_tile(charged: bool) -> Canvas {
    let mut c = Canvas::filled(TILE, TILE, STONE_DARK);
    let face = if charged {
        Rgba::rgb(64, 70, 112)
    } else {
        Rgba::rgb(58, 54, 76)
    };
    c.fill_rect(1, 1, 14, 14, face);
    c.fill_rect(1, 1, 14, 1, STONE_LIGHT);
    c.fill_rect(1, 1, 1, 14, STONE_LIGHT);
    let glyph = if charged {
        RUNE_GLOW
    } else {
        Rgba::rgb(86, 82, 108)
    };
    // An eye-shaped rune: a ring with a dot and two strokes.
    for (x, y) in [
        (6, 4),
        (7, 4),
        (8, 4),
        (9, 4),
        (5, 5),
        (10, 5),
        (4, 7),
        (11, 7),
        (4, 8),
        (11, 8),
        (5, 10),
        (10, 10),
        (6, 11),
        (7, 11),
        (8, 11),
        (9, 11),
        (7, 7),
        (8, 7),
        (7, 8),
        (8, 8),
        (7, 2),
        (8, 2),
        (7, 13),
        (8, 13),
    ] {
        c.pixel(x, y, glyph);
    }
    c
}

/// The top of a pillar: a wide slab with a molding.
fn capital_tile() -> Canvas {
    let mut c = Canvas::new(TILE, TILE);
    c.fill_rect(0, 0, TILE, 5, STONE_LIGHT);
    c.fill_rect(0, 4, TILE, 1, STONE_DARK);
    c.fill_rect(2, 5, 12, 3, STONE);
    c.fill_rect(2, 7, 12, 1, STONE_DARK);
    c.fill_rect(3, 8, 10, 8, STONE);
    c.fill_rect(3, 8, 2, 8, STONE_LIGHT);
    c.fill_rect(11, 8, 2, 8, STONE_DARK);
    c
}

/// The fluted shaft of a pillar.
fn shaft_tile() -> Canvas {
    let mut c = Canvas::new(TILE, TILE);
    c.fill_rect(3, 0, 10, TILE, STONE);
    c.fill_rect(3, 0, 2, TILE, STONE_LIGHT);
    c.fill_rect(11, 0, 2, TILE, STONE_DARK);
    c.fill_rect(7, 0, 1, TILE, STONE_DARK);
    c
}

/// A row of iron spikes on a dark base.
fn spikes_tile() -> Canvas {
    let mut c = Canvas::new(TILE, TILE);
    let iron = Rgba::rgb(150, 156, 172);
    let shade = Rgba::rgb(84, 88, 104);
    c.fill_rect(0, 13, TILE, 3, Rgba::rgb(36, 32, 46));
    for spike in 0..4 {
        let left = spike * 4;
        for row in 0..7 {
            let half = row / 3;
            let y = 6 + row;
            c.fill_rect(left + 2 - half, y, 1 + half as u32 * 2, 1, iron);
            c.pixel(left + 2 + half, y, shade);
        }
    }
    c
}

/// The wizard (16 × 16): 0 idle, 1..=3 run, 4 jump, 5 hurt, 6 cast.
#[allow(clippy::too_many_lines, reason = "seven frames of pixel art")]
pub fn wizard_sheet() -> SpriteSheet {
    let pal = [
        ('v', Rgba::rgb(92, 60, 178)),   // hat and robe
        ('d', Rgba::rgb(58, 36, 120)),   // robe folds
        ('y', Rgba::rgb(250, 210, 90)),  // hat star and belt
        ('s', Rgba::rgb(246, 196, 160)), // skin
        ('w', Rgba::rgb(236, 236, 244)), // beard
        ('k', Rgba::rgb(24, 20, 32)),    // eyes
        ('h', Rgba::rgb(128, 84, 44)),   // staff and boots
        ('c', Rgba::rgb(110, 236, 226)), // staff crystal
    ];
    let idle = [
        "......vv........",
        ".....vvvv.....c.",
        ".....vyvvv...ccc",
        "....vvvvvv....c.",
        "..vvvvvvvvvv..h.",
        "....sskssk....h.",
        "....swwwws....h.",
        ".....wwww....sh.",
        "....vvwwvvvvvvh.",
        "...vvvvvvvv...h.",
        "...vvyyyyvv...h.",
        "...vvdvvdvv...h.",
        "..vvvdvvdvvv..h.",
        "..vvvdvvdvvv..h.",
        "...hhh..hhh...h.",
        "................",
    ];
    let run1 = [
        "......vv........",
        ".....vvvv.....c.",
        ".....vyvvv...ccc",
        "....vvvvvv....c.",
        "..vvvvvvvvvv..h.",
        "....sskssk....h.",
        "....swwwws....h.",
        ".....wwww....sh.",
        "....vvwwvvvvvvh.",
        "...vvvvvvvv...h.",
        "...vvyyyyvv...h.",
        "..vvvdvvdvvv..h.",
        ".vvvvdvvdvvvv.h.",
        ".hhh......vv..h.",
        "..........hhh.h.",
        "................",
    ];
    let run2 = [
        "......vv........",
        ".....vvvv.....c.",
        ".....vyvvv...ccc",
        "....vvvvvv....c.",
        "..vvvvvvvvvv..h.",
        "....sskssk....h.",
        "....swwwws....h.",
        ".....wwww....sh.",
        "....vvwwvvvvvvh.",
        "...vvvvvvvv...h.",
        "...vvyyyyvv...h.",
        "...vvdvvdvv...h.",
        "...vvdvvdvv...h.",
        "....vv.hhh....h.",
        "....hhh.......h.",
        "................",
    ];
    let jump = [
        "......vv......c.",
        ".....vvvv....ccc",
        ".....vyvvv....c.",
        "....vvvvvv....h.",
        "..vvvvvvvvvv.sh.",
        "....sskssk..vvh.",
        "....swwwws.vv.h.",
        ".....wwwwvvv..h.",
        "...vvvwwvvv...h.",
        "..vvvvvvvvvv..h.",
        "..vvvyyyyvvv..h.",
        ".vvvvdvvdvvvv.h.",
        "vvv.vdvvdv.vvvh.",
        "....hhh.hhh...h.",
        "................",
        "................",
    ];
    let hurt = [
        "................",
        "......vv........",
        ".....vvvv.......",
        ".....vyvvv......",
        "..vvvvvvvvvv....",
        "....skkskk......",
        "....swwwws......",
        ".....wwww.......",
        "..ssvvwwvvss....",
        "...vvvvvvvv.....",
        "...vvyyyyvv.....",
        "...vvdvvdvv.....",
        "..vvvdvvdvvv....",
        "..vvvdvvdvvv....",
        "...hhh..hhh.....",
        "................",
    ];
    let cast = [
        "......vv........",
        ".....vvvv.......",
        ".....vyvvv....c.",
        "....vvvvvv...ccc",
        "..vvvvvvvvvvhhcc",
        "....sskssk.h..c.",
        "....swwwws.h....",
        ".....wwwwvsh....",
        "....vvwwvvvv....",
        "...vvvvvvvv.....",
        "...vvyyyyvv.....",
        "...vvdvvdvv.....",
        "..vvvdvvdvvv....",
        "..vvvdvvdvvv....",
        "...hhh..hhh.....",
        "................",
    ];
    let frames: [&[&str]; 7] = [&idle, &run1, &idle, &run2, &jump, &hurt, &cast];
    let canvases: Vec<Canvas> = frames
        .iter()
        .map(|rows| Canvas::from_art(rows, &pal))
        .collect();
    SpriteSheet::from_frames(&canvases)
}

/// The slime (16 × 16): 0 and 1 wobble, 2 splat.
pub fn slime_sheet() -> SpriteSheet {
    let pal = [
        ('g', Rgba::rgb(120, 210, 90)),
        ('G', Rgba::rgb(64, 140, 60)),
        ('w', Rgba::rgb(220, 255, 200)),
        ('k', Rgba::rgb(20, 40, 20)),
    ];
    let tall = [
        "................",
        "................",
        "................",
        "................",
        "......gggg......",
        "....gggggggg....",
        "...gwwgggggggg..",
        "...gwggggggggg..",
        "..ggggkggkggggg.",
        "..ggggkggkggggg.",
        "..ggggggggggggg.",
        "..gggggggggggGg.",
        ".ggggggggggggGGg",
        ".GgggggggggggGGG",
        "..GGGGGGGGGGGGG.",
        "................",
    ];
    let wide = [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        ".......gggg.....",
        ".....gggggggg...",
        "...gwwgggggggggg",
        "..gwgggkggkggggg",
        ".ggggggkggkggggg",
        ".ggggggggggggggG",
        "gggggggggggggGGG",
        "GggggggggggggGGG",
        ".GGGGGGGGGGGGGG.",
        "................",
    ];
    let splat = [
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "................",
        "...g........g...",
        "..gg.gggggg.gg..",
        ".gggggkgkggggggg",
        "gGggggggggggggGG",
        "GGGGGGGGGGGGGGGG",
        "................",
    ];
    let canvases: Vec<Canvas> = [&tall, &wide, &splat]
        .iter()
        .map(|rows| Canvas::from_art(*rows, &pal))
        .collect();
    SpriteSheet::from_frames(&canvases)
}

/// The imp in a spiked helmet (16 × 16): 0 and 1 walk.
pub fn imp_sheet() -> SpriteSheet {
    let pal = [
        ('m', Rgba::rgb(170, 176, 196)), // helmet
        ('M', Rgba::rgb(96, 100, 120)),  // helmet shade
        ('r', Rgba::rgb(214, 74, 92)),   // skin
        ('R', Rgba::rgb(140, 40, 60)),   // skin shade
        ('y', Rgba::rgb(255, 230, 110)), // eyes
        ('k', Rgba::rgb(30, 16, 24)),    // mouth and feet
    ];
    let a = [
        "...m...m...m....",
        "...m...m...m....",
        "..mmm.mmm.mmm...",
        "..mmmmmmmmmmmM..",
        ".mmmmmmmmmmmmMM.",
        ".MMMMMMMMMMMMMM.",
        "..rryyrrryyrrR..",
        "..rrykrrrykrrR..",
        "..rrrrrrrrrrrR..",
        "...rrkkkkkrrR...",
        "..rrrrrrrrrrrR..",
        ".rrRrrrrrrrrRrr.",
        ".rr.rrrrrrrr.rr.",
        "....rrR..rrR....",
        "...kkk....kkk...",
        "................",
    ];
    let b = [
        "...m...m...m....",
        "...m...m...m....",
        "..mmm.mmm.mmm...",
        "..mmmmmmmmmmmM..",
        ".mmmmmmmmmmmmMM.",
        ".MMMMMMMMMMMMMM.",
        "..rryyrrryyrrR..",
        "..rrykrrrykrrR..",
        "..rrrrrrrrrrrR..",
        "...rrkkkkkrrR...",
        "..rrrrrrrrrrrR..",
        "rrRrrrrrrrrrrRrr",
        "....rrrrrrrr....",
        "...rrR....rrR...",
        "..kkk......kkk..",
        "................",
    ];
    let canvases: Vec<Canvas> = [&a, &b]
        .iter()
        .map(|rows| Canvas::from_art(*rows, &pal))
        .collect();
    SpriteSheet::from_frames(&canvases)
}

/// A mana spark (12 × 12), four twinkle frames.
pub fn spark_sheet() -> SpriteSheet {
    let pal = [
        ('c', Rgba::rgb(110, 236, 226)),
        ('b', Rgba::rgb(60, 150, 220)),
        ('w', Rgba::rgb(240, 255, 255)),
    ];
    let big = [
        ".....c......",
        ".....c......",
        "....bcb.....",
        "...bcwcb....",
        "ccbcwwwcbcc.",
        "...bcwcb....",
        "....bcb.....",
        ".....c......",
        ".....c......",
        "............",
        "............",
        "............",
    ];
    let mid = [
        "............",
        ".....c......",
        ".....c......",
        "....cwc.....",
        "..ccwwwcc...",
        "....cwc.....",
        ".....c......",
        ".....c......",
        "............",
        "............",
        "............",
        "............",
    ];
    let small = [
        "............",
        "............",
        "............",
        ".....c......",
        "....cwc.....",
        ".....c......",
        "............",
        "............",
        "............",
        "............",
        "............",
        "............",
    ];
    let canvases: Vec<Canvas> = [&big, &mid, &small, &mid]
        .iter()
        .map(|rows| Canvas::from_art(*rows, &pal))
        .collect();
    SpriteSheet::from_frames(&canvases)
}

/// The ward potion (12 × 14): a round flask of glowing violet.
pub fn potion_canvas() -> Canvas {
    let pal = [
        ('h', Rgba::rgb(150, 100, 60)),
        ('g', Rgba::rgb(200, 220, 240)),
        ('p', Rgba::rgb(200, 110, 250)),
        ('P', Rgba::rgb(130, 60, 190)),
        ('w', Rgba::rgb(255, 240, 255)),
    ];
    Canvas::from_art(
        &[
            "....hhhh....",
            "....hhhh....",
            ".....gg.....",
            ".....gg.....",
            "....gppg....",
            "...gppppg...",
            "..gpwppppg..",
            ".gpwpppppPg.",
            ".gppppppPPg.",
            ".gppppppPPg.",
            ".gPpppppPPg.",
            "..gPPPPPPg..",
            "...gggggg...",
            "............",
        ],
        &pal,
    )
}

/// The wizard's spell bolt (8 × 8).
pub fn bolt_canvas() -> Canvas {
    let pal = [
        ('c', Rgba::rgb(110, 236, 226)),
        ('w', Rgba::rgb(240, 255, 255)),
        ('b', Rgba::rgb(60, 150, 220)),
    ];
    Canvas::from_art(
        &[
            "...bb...", ".bbccb..", "bccwwcc.", "ccwwwwcc", "ccwwwwcc", "bccwwcc.", ".bbccb..",
            "...bb...",
        ],
        &pal,
    )
}

/// The tower gate (32 × 48): a pointed arch with an iron portcullis that rises by
/// `open` (0 shut, 1 open), showing the night outside.
pub fn draw_gate(canvas: &mut Canvas, x: i32, y: i32, open: f32, time: f32) {
    // The night outside, with a few stars.
    canvas.fill_rect(x + 4, y + 8, 24, 40, Rgba::rgb(18, 24, 58));
    canvas.fill_rect(x + 8, y + 4, 16, 4, Rgba::rgb(18, 24, 58));
    canvas.fill_rect(x + 12, y + 2, 8, 2, Rgba::rgb(18, 24, 58));
    for (sx, sy) in [(9, 12), (20, 9), (15, 20), (23, 26), (8, 30)] {
        let twinkle = ((time * 2.0 + sx as f32).sin() * 0.5 + 0.5) * 160.0;
        let level = 90 + twinkle as u8;
        canvas.pixel(x + sx, y + sy, Rgba::rgb(level, level, 255));
    }
    canvas.fill_rect(x + 4, y + 40, 24, 8, Rgba::rgb(40, 70, 50));

    // The portcullis: iron bars that slide up into the arch.
    let lift = (ease::in_out_quad(open.clamp(0.0, 1.0)) * 40.0) as i32;
    let iron = Rgba::rgb(70, 72, 86);
    let iron_hi = Rgba::rgb(120, 124, 140);
    let bottom = y + 48 - lift;
    for bar in 0..5 {
        let bx = x + 6 + bar * 5;
        let top = y + 2;
        if bottom > top {
            canvas.fill_rect(bx, top, 2, (bottom - top) as u32, iron);
            canvas.fill_rect(bx, top, 1, (bottom - top) as u32, iron_hi);
        }
    }
    for rung in 0..4 {
        let ry = y + 12 + rung * 10 - lift;
        if ry > y && ry < bottom {
            canvas.fill_rect(x + 5, ry, 22, 2, iron);
        }
    }

    // The arch of carved stones around it.
    let frame = Rgba::rgb(136, 128, 166);
    let shade = Rgba::rgb(64, 58, 88);
    canvas.fill_rect(x, y + 8, 4, 40, frame);
    canvas.fill_rect(x + 28, y + 8, 4, 40, frame);
    canvas.fill_rect(x + 3, y + 4, 6, 4, frame);
    canvas.fill_rect(x + 23, y + 4, 6, 4, frame);
    canvas.fill_rect(x + 8, y, 16, 4, frame);
    canvas.fill_rect(x + 14, y - 2, 4, 3, RUNE_GLOW);
    for stone in 0..5 {
        canvas.fill_rect(x, y + 14 + stone * 8, 4, 1, shade);
        canvas.fill_rect(x + 28, y + 14 + stone * 8, 4, 1, shade);
    }
}

/// A wall torch at `(x, y)` (its bracket's top left), with a flickering flame and glow.
pub fn draw_torch(canvas: &mut Canvas, x: i32, y: i32, time: f32, seed: f32) {
    let flicker = (time * 11.0 + seed).sin() * 0.5 + (time * 17.0 + seed * 2.0).sin() * 0.5;
    // A warm glow on the wall.
    let radius = 22.0 + flicker * 2.0;
    glow(canvas, x + 4, y - 2, radius, (255, 150, 60), 0.16);
    // The bracket.
    canvas.fill_rect(x + 2, y + 4, 4, 10, Rgba::rgb(90, 60, 40));
    canvas.fill_rect(x, y + 3, 8, 2, Rgba::rgb(60, 56, 70));
    // The flame.
    let tall = 5 + (flicker * 1.5).round() as i32;
    canvas.fill_rect(x + 2, y + 3 - tall, 4, tall as u32, Rgba::rgb(255, 140, 40));
    canvas.fill_rect(
        x + 3,
        y + 3 - tall + 1,
        2,
        (tall - 1) as u32,
        Rgba::rgb(255, 230, 120),
    );
}

/// Adds a soft round light to the canvas.
pub fn glow(canvas: &mut Canvas, cx: i32, cy: i32, radius: f32, color: (u8, u8, u8), power: f32) {
    let reach = radius.ceil() as i32;
    let (w, h) = (canvas.width() as i32, canvas.height() as i32);
    for dy in -reach..=reach {
        let py = cy + dy;
        if py < 0 || py >= h {
            continue;
        }
        for dx in -reach..=reach {
            let px = cx + dx;
            if px < 0 || px >= w {
                continue;
            }
            let distance = ((dx * dx + dy * dy) as f32).sqrt() / radius;
            if distance >= 1.0 {
                continue;
            }
            let amount = (1.0 - distance) * (1.0 - distance) * power;
            if let Some(old) = canvas.get(px as u32, py as u32) {
                let mixed = Rgba::rgb(
                    ease::lerp(f32::from(old.r), f32::from(color.0), amount) as u8,
                    ease::lerp(f32::from(old.g), f32::from(color.1), amount) as u8,
                    ease::lerp(f32::from(old.b), f32::from(color.2), amount) as u8,
                );
                canvas.pixel(px, py, mixed);
            }
        }
    }
}

/// Draws the inside of the tower: dark brick walls with parallax, tall arched windows
/// with the moon outside, and hanging banners.
pub fn draw_background(canvas: &mut Canvas, offset: (i32, i32), time: f32) {
    draw_wall(canvas, offset, time);
    draw_banners(canvas, offset, time);
}

/// How far the far wall has scrolled: half as far as the camera.
pub fn far_offset(offset: (i32, i32)) -> (i32, i32) {
    (
        (offset.0 as f32 * 0.5) as i32,
        (offset.1 as f32 * 0.5) as i32,
    )
}

/// The far wall on the CPU: bricks and windows. The GPU paints the same wall with
/// moonbeams, dust and torch light added (see `crate::visuals`).
pub fn draw_wall(canvas: &mut Canvas, offset: (i32, i32), time: f32) {
    let w = canvas.width();
    let h = canvas.height();
    for y in 0..h {
        let t = y as f32 / h.max(1) as f32;
        let wall = Rgba::rgb(
            ease::lerp(34.0, 22.0, t) as u8,
            ease::lerp(30.0, 20.0, t) as u8,
            ease::lerp(52.0, 34.0, t) as u8,
        );
        canvas.fill_rect(0, y as i32, w, 1, wall);
    }

    // Far bricks, scrolling at half speed.
    let mortar = Rgba::rgb(18, 15, 28);
    let (px, py) = far_offset(offset);
    for y in 0..h as i32 {
        let wy = y + py;
        if wy.rem_euclid(12) == 0 {
            canvas.fill_rect(0, y, w, 1, mortar);
            continue;
        }
        let shift = if wy.div_euclid(12) % 2 == 0 { 0 } else { 12 };
        for x in 0..w as i32 {
            if (x + px + shift).rem_euclid(24) == 0 {
                canvas.pixel(x, y, mortar);
            }
        }
    }

    // Windows every 160 pixels of the far wall, with the moon in one of every three.
    let sky = Rgba::rgb(20, 28, 70);
    let sky_low = Rgba::rgb(46, 40, 96);
    let sill = Rgba::rgb(70, 64, 96);
    let first = (px - 80).div_euclid(160);
    for index in first..=first + (w as i32 / 160) + 2 {
        let wx = index * 160 + 60 - px;
        let wy = 34 - py;
        canvas.fill_rect(wx, wy + 8, 24, 44, sky);
        canvas.fill_rect(wx + 4, wy + 3, 16, 5, sky);
        canvas.fill_rect(wx + 8, wy, 8, 3, sky);
        canvas.fill_rect(wx, wy + 40, 24, 12, sky_low);
        if index.rem_euclid(3) == 0 {
            canvas.fill_circle(wx + 15, wy + 18, 5, Rgba::rgb(240, 236, 200));
            canvas.fill_circle(wx + 17, wy + 16, 4, sky);
        }
        let star = ((time * 1.5 + index as f32).sin() * 0.5 + 0.5) * 120.0;
        let level = 100 + star as u8;
        canvas.pixel(wx + 6, wy + 12, Rgba::rgb(level, level, 255));
        canvas.pixel(wx + 18, wy + 30, Rgba::rgb(level, level, 255));
        canvas.fill_rect(wx + 11, wy + 2, 2, 50, sill);
        canvas.fill_rect(wx, wy + 26, 24, 2, sill);
        canvas.fill_rect(wx - 2, wy + 52, 28, 3, sill);
    }
}

/// Banners between the windows, swaying a little.
pub fn draw_banners(canvas: &mut Canvas, offset: (i32, i32), time: f32) {
    let w = canvas.width();
    let (px, py) = far_offset(offset);
    let first = (px - 80).div_euclid(160);
    let cloth = Rgba::rgb(120, 40, 70);
    let trim = Rgba::rgb(220, 180, 80);
    for index in first..=first + (w as i32 / 160) + 2 {
        let bx = index * 160 + 140 - px;
        let by = 20 - py;
        let sway = ((time * 1.2 + index as f32).sin() * 1.5) as i32;
        canvas.fill_rect(bx, by, 14, 2, trim);
        canvas.fill_rect(bx + 1, by + 2, 12, 34, cloth);
        canvas.fill_rect(bx + 1 + sway, by + 36, 6, 4, cloth);
        canvas.fill_rect(bx + 7 + sway, by + 36, 6, 4, cloth);
        canvas.fill_rect(bx + 5, by + 12, 4, 4, trim);
    }
}
