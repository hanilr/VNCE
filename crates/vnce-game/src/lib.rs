//! # `vnce_game`
//!
//! Building blocks for 2D games in the terminal:
//!
//! - [`ActionMap`]: binds keys, mouse buttons, the wheel and gamepad buttons and sticks
//!   to your own actions.
//! - [`Aabb`], [`move_and_collide`] and [`SpatialGrid`]: collision between boxes, against
//!   solid tiles and among many objects.
//! - [`SpriteSheet`], [`Animation`] and [`Animator`]: animated sprites.
//! - [`TileMap`] and [`Tileset`]: grid worlds loaded from text, with solid tiles.
//! - [`Pathfinder`]: shortest paths on a grid with A* (tile maps, height maps, costs).
//! - [`Camera`]: a scrolling view that follows a target, smoothly and inside the world.
//! - [`Scene`] and [`SceneStack`]: title, game, pause and game-over screens.
//! - [`Timer`] and [`ease`]: cooldowns, repeating events and easing curves.
//! - [`Tween`] and [`Lerp`]: values that run smoothly from a start to an end over time.
//! - [`Emitter`]: particles (sparks, debris, smoke, rain) for 2D, isometric and 3D views.
//! - [`Rng`]: seeded random numbers for level generation and gameplay.
//! - [`SaveFile`]: best scores, settings and key bindings kept between runs.
//!
//! Everything draws on a [`vnce_raster::Canvas`], so games work with every display method
//! of the engine (cells, Kitty, Sixel, iTerm2) and with the GPU renderer. Nothing here
//! imposes a game architecture: use the pieces you need.
//!
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::game`.
//!
//! This crate is part of the **Variation** ecosystem.

pub mod actions;
pub mod camera;
pub mod collision;
pub mod particles;
pub mod path;
pub mod random;
pub mod save;
pub mod scene;
pub mod sprite;
pub mod tilemap;
pub mod timer;
pub mod tween;

pub use actions::{ActionMap, Binding, ParseBindingError, Wheel};
pub use camera::Camera;
pub use collision::{Aabb, Movement, Sides, SpatialGrid, move_and_collide};
pub use particles::{Emitter, Particle, Spread};
pub use path::{GridPos, Neighbors, Path, Pathfinder};
pub use random::Rng;
pub use save::{SaveFile, data_dir, set_data_root};
pub use scene::{Scene, SceneStack, Transition};
pub use sprite::{Animation, Animator, Playback, SpriteSheet};
pub use tilemap::{TileId, TileMap, Tileset};
pub use timer::{Timer, ease};
pub use tween::{Lerp, Tween};
