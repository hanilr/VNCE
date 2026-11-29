# 5. Tile maps, camera and collision

## Tile maps

Levels are grids of tiles. `TileMap::from_text` reads one row per line and one tile per
character; the legend turns characters into tile numbers (`None` for empty cells). A
`Tileset` holds the tile images (a `SpriteSheet`, frame `n` is tile `n`) and says which
tiles are solid.

```rust
use vnce::vnce_game::{SpriteSheet, TileMap, Tileset};
use vnce::vnce_raster::{Canvas, Rgba};

const TILE: u32 = 8;

let level = "\
##########
#........#
#..o.....#
#....##..#
##########";
let map = TileMap::from_text(level, TILE, |c| match c {
    '#' => Some(0),
    _ => Some(1),
});
let tiles = Tileset::new(SpriteSheet::from_frames(&[
    Canvas::filled(TILE, TILE, Rgba::rgb(90, 80, 100)), // 0: wall
    Canvas::filled(TILE, TILE, Rgba::rgb(30, 26, 38)),  // 1: floor
]))
.with_solid([0]);

let start = TileMap::find_in_text(level, 'o'); // where the player starts
assert_eq!(start, [(3, 2)]);
assert!(map.is_solid(&tiles, 0, 0));
assert!(!map.is_solid(&tiles, 3, 2));
assert!(map.is_solid(&tiles, -1, 0)); // outside the map counts as solid
```

Maps can have more layers (`add_layer`, then `set`), for example decorations over the
floor. `map.draw(&tiles, &mut canvas, offset)` draws only the visible tiles.

## Moving against walls

Objects are boxes (`Aabb`: x, y, width, height in world pixels). `move_and_collide` moves
a box through the tiles and stops it at solid ones, first along x, then along y; even very
fast objects never pass through a wall. `hit` tells which sides touched something, for
example `hit.bottom` means "standing on the ground".

```rust
use vnce::vnce_game::{Aabb, move_and_collide};

// A wall in column 5 (tiles of 8 pixels).
let solid = |column: i32, _row: i32| column == 5;
let player = Aabb::new(20.0, 8.0, 6.0, 6.0);
let moved = move_and_collide(player, 30.0, 0.0, 8.0, solid);
assert!(moved.hit.right);
assert_eq!(moved.aabb.right(), 40.0); // stopped at the wall
```

With a tile map: `move_and_collide(player, dx, dy, 8.0, |c, r| map.is_solid(&tiles, c, r))`.

## The camera

A `Camera` shows part of a larger world. It follows a target, stays inside the world
bounds and can smooth its movement, ignore small moves (a dead zone) and shake.

```rust
use std::time::Duration;
use vnce::vnce_game::{Aabb, Camera};
use vnce::vnce_raster::Canvas;

let world = Aabb::new(0.0, 0.0, 800.0, 200.0);
let mut camera = Camera::new(160.0, 90.0)
    .with_bounds(world)
    .with_smoothing(0.2) // cover 20 % of the distance every 1/60 s
    .with_dead_zone(24.0, 16.0);

// In `update`: follow the player.
let player = (400.0, 100.0);
for _ in 0..120 {
    camera.update(Duration::from_millis(16), Some(player));
}
// Centered would be (320, 55); the dead zone lets the player stay 12 × 8 pixels off
// center, so the camera stops a little earlier.
assert_eq!(camera.offset(1.0), (308, 47));
camera.shake(3.0, Duration::from_millis(300)); // when the player is hit

// In `render`: draw the world shifted by the camera offset.
let alpha = 1.0; // `ctx.alpha()` in a game
let (ox, oy) = camera.offset(alpha);
let mut view = Canvas::new(160, 90);
// map.draw(&tiles, &mut view, (ox, oy));
// view.blit(&hero, player_x - ox, player_y - oy, BlitOptions::default());
assert_eq!((ox, oy, view.width()), (308, 47, 160)); // the shake starts next update
```

When the terminal is resized, call `camera.set_viewport(width, height)` with the new view
size. `screen_to_world` turns a mouse position into world coordinates.

## Many objects

Checking every enemy against every bullet gets slow. A `SpatialGrid` finds the objects
near a box quickly. Rebuild it every update (clear, insert), then query:

```rust
use vnce::vnce_game::{Aabb, SpatialGrid};

let bats = [Aabb::new(10.0, 10.0, 6.0, 4.0), Aabb::new(300.0, 40.0, 6.0, 4.0)];
let mut grid = SpatialGrid::new(16.0); // about the size of an object
for (index, bat) in bats.iter().enumerate() {
    grid.insert(index, *bat);
}
let player = Aabb::new(12.0, 8.0, 6.0, 6.0);
assert_eq!(grid.query(&player), [0]); // only the first bat touches the player
```

`grid.pairs()` returns every pair of objects that touch, for collisions among objects.

## Random levels

`Rng` is a small seeded random generator: the same seed gives the same numbers, so a level
can be generated again from its seed (and bugs can be reproduced).

```rust
use vnce::vnce_game::Rng;

let mut rng = Rng::new(2024);
let width = 20;
let mut level = String::new();
for _row in 0..5 {
    for _column in 0..width {
        level.push(if rng.chance(0.2) { '#' } else { '.' });
    }
    level.push('\n');
}
assert_eq!(level.lines().count(), 5);

let damage = rng.range(3..7); // 3, 4, 5 or 6
let mut loot = ["gem", "key", "coin"];
rng.shuffle(&mut loot);
let reward = rng.pick(&loot);
assert!((3..7).contains(&damage) && reward.is_some());

// Different numbers on every run:
let _ = Rng::from_time();
```

## Finding the way

Enemies that chase the player and units sent by a click need the shortest way around the
walls. `find_on_tilemap` finds it on a tile map with A*; `Pathfinder` does the same on
any grid, with a cost for every step, so mud can be slower than grass and cliffs can be
one way.

```rust
use vnce::vnce_game::path::{Neighbors, Pathfinder, find_on_tilemap};
use vnce::vnce_game::{SpriteSheet, TileMap, Tileset};
use vnce::vnce_raster::Canvas;

let text = "\
.........
....#....
....#....
.........";
let map = TileMap::from_text(text, 8, |c| (c == '#').then_some(0));
let tileset = Tileset::new(SpriteSheet::new(Canvas::new(8, 8), 8, 8)).with_solid([0]);
let path = find_on_tilemap(&map, &tileset, (2, 2), (6, 2), Neighbors::Four).unwrap();
assert_eq!(path.cells.first(), Some(&(2, 2)));
assert_eq!(path.cost, 6); // around the wall

// Any grid: `step(from, to)` is the cost of a step, or `None` where it is not allowed.
let mud = |(x, _y): (usize, usize)| x == 4;
let path = Pathfinder::new(9, 4)
    .neighbors(Neighbors::Eight)
    .max_cost(40) // give up on far goals (keeps big maps fast)
    .find((0, 0), (8, 0), |_, to| Some(if mud(to) { 5 } else { 1 }))
    .unwrap();
assert_eq!(path.cost, 12); // straight through the mud: cheaper than around it here
```

## Isometric worlds

An isometric view draws the same grid as diamonds seen from above at an angle, the look
of many strategy and city games. A tile `(x, y)` lands half a tile width right and half a
tile height down for every step in `x`, and the same left and down for every step in `y`;
heights lift it up. Draw back to front (by `x + y`, lowest first), so nearer tiles cover
farther ones. Going back from a screen point to a tile is the same formula solved for
`x` and `y`:

```rust
use vnce::vnce_raster::{Canvas, Rgba};

const TILE_WIDTH: f32 = 24.0;
const TILE_HEIGHT: f32 = 12.0;
const LEVEL_HEIGHT: f32 = 6.0;

/// The screen point of the tile corner `(x, y)` at height `level`.
fn to_screen(x: f32, y: f32, level: f32, origin: (f32, f32)) -> (f32, f32) {
    (
        origin.0 + (x - y) * TILE_WIDTH / 2.0,
        origin.1 + (x + y) * TILE_HEIGHT / 2.0 - level * LEVEL_HEIGHT,
    )
}

/// The tile position under a screen point, at height `level`.
fn to_tile(sx: f32, sy: f32, level: f32, origin: (f32, f32)) -> (f32, f32) {
    let a = (sx - origin.0) / (TILE_WIDTH / 2.0);
    let b = (sy - origin.1 + level * LEVEL_HEIGHT) / (TILE_HEIGHT / 2.0);
    ((a + b) / 2.0, (b - a) / 2.0)
}

let origin = (96.0, 20.0);
let heights = [[0, 0, 1], [0, 1, 2], [0, 0, 1]];
let mut canvas = Canvas::new(192, 96);
// Back to front: tiles with a smaller x + y first.
let mut tiles: Vec<(usize, usize)> = (0..3).flat_map(|y| (0..3).map(move |x| (x, y))).collect();
tiles.sort_by_key(|&(x, y)| x + y);
for (x, y) in tiles {
    let level = heights[y][x] as f32;
    let corner = |dx: f32, dy: f32| to_screen(x as f32 + dx, y as f32 + dy, level, origin);
    let (top, right, bottom, left) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0));
    let grass = Rgba::rgb(90, 160 + 30 * heights[y][x] as u8, 80);
    canvas.fill_triangle(top, right, bottom, grass);
    canvas.fill_triangle(top, bottom, left, grass);
}

// Picking: the middle of tile (2, 1), which is 2 levels high, maps back to it.
let (sx, sy) = to_screen(2.5, 1.5, 2.0, origin);
let (tx, ty) = to_tile(sx, sy, 2.0, origin);
assert_eq!((tx as usize, ty as usize), (2, 1));
```

With heights, a screen point can hit several tiles: try the levels from the highest down
and keep the first tile whose height matches. Use `ctx.mouse_in` (chapter 2) to get the
screen point in the picture's pixels. The `isle` showcase goes further: the camera turns
around the island, the terrain is drawn once per direction and reused, cliff sides are
shaded by the sun, and props cast shadows (`cargo run --release --example isle`).

Next: [Scenes, UI and saving](06-scenes-and-ui.md).
