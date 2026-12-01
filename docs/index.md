<p align="center">
  <img src="../assets/logo/vnce-logo-256.png" alt="VNCE logo" width="128">
</p>

# vnce: the Variation CLI Engine

**vnce** is a Rust library for making games, graphics and animations that run in the
terminal, and the same games in their own window when you ship them. It draws on the CPU
or the GPU, in real pixels where the terminal can show them and in text cells everywhere
else. It is part of the **Variation** ecosystem.

It is **stable**: from 1.0 on, a game written for one 1.x version builds with every later
one ([what that covers](STABILITY.md)).

[Repository](https://github.com/hanilr/VNCE) ·
[crates.io](https://crates.io/crates/vnce) ·
[API docs](https://docs.rs/vnce) ·
[Tutorial](tutorial/README.md) ·
[Changelog](../CHANGELOG.md)

## The showcases

Five games in the repository show the engine as part of play.

| | |
| --- | --- |
| ![Glide: a glider over a low-poly island](images/glide.png) | **Glide**, 3D: fly a small craft through rings over endless low-poly land, from sunrise to sunset. GPU meshes with a sun, fog and a sky shader, or the CPU without a GPU; gamepads, mouse look, chase, cockpit and orbit cameras and a photo mode. `cargo run --release --example glide --features gpu,audio` |
| ![Isle: an isometric island at dusk](images/isle.png) | **Isle**, 2.5D: explore an isometric island, collect light crystals and light the beacon before night. A turning camera, heights and stairs, day and night, rain, path finding with a click. `cargo run --release --example isle --features gpu,audio` |
| ![Relay: a dark station with a 3D reactor core](images/relay.png) | **Relay**, 2D: bring the power cores of a dark signal station back to its relay. Each wing shows one part of the engine: tile maps and lighting, a GPU nebula, a 3D reactor, every pixel mode, a sound lab and an archive of widgets. `cargo run --release --example relay --features gpu,audio` |
| ![Spire: a wizard casting a spell at an imp in a tower hall](images/spire.png) | **Spire**, platformer: a young wizard escapes a tower past slimes, spiked imps and spike pits; spells cost mana sparks, rune stones hide sparks and a ward potion. A GPU shader paints the tower wall with moonbeams, dust and torch light (the CPU without a GPU); a tile map built in code, sprites drawn in code, a camera, collision, scenes, particles, an original theme and every pixel mode. `cargo run --release --example spire --features gpu,audio` |
| ![Cascade: gem pieces falling into a teal well](images/cascade.png) | **Cascade**, puzzle: gems of three, four and five cells fall into a 12 × 22 well; clear up to five rows at once. Drawn only with cells and widgets, so it looks the same in a terminal and a window; a GPU shader paints the cave light behind the well, one pixel per cell (the CPU without a GPU); settings, zoom and a save file. `cargo run --release --example cascade --features gpu,audio` |

Add `window` to the features to play them in a window (`--features gpu,window,audio`).

Spire and Cascade began as a test of how easy vnce is to pick up: other AI agents wrote
a platformer and a falling-block game with nothing but the published `vnce = "1"` crate
and its documentation. They were then given their own story, rules, art and music.

## What it does

- **Terminal output** that sends only the cells that changed, in one write per frame,
  with every color depth and a test backend for your tests.
- **Pixels** in the terminal: half blocks, quadrants, sextants, octants, braille or ASCII
  in cells, or real pixels with the Kitty, Sixel and iTerm2 protocols, picked for each
  terminal (also inside tmux).
- **A game loop** with fixed-rate updates, a frame limit, held keys and the mouse in
  pixels where the terminal reports them.
- **Game building blocks:** key, mouse and gamepad bindings, collision, sprites and
  animation, tile maps, cameras, scenes, timers, tweens, particles, path finding, random
  numbers, save files.
- **Widgets:** layout, text with wrapping, lists, tables, tabs, gauges, sliders,
  checkboxes, buttons, text fields, popups, an FPS overlay and touch controls, with the
  mouse.
- **The GPU** with `wgpu`: full-screen shaders, lit 3D meshes with fog; a software
  fallback without a GPU.
- **Sound:** a mixer with volume groups and fades, WAV and OGG files, sound effects and
  tunes generated in code, clean sample rate conversion.
- **Assets** by name from a folder, a pack file or the program itself, with hot reload.
- **A native window** for releases: the same game, drawn on the GPU, with gamepads,
  fullscreen, text in every language and the VNCE icon; also on Android phones and
  tablets, with touch.

## Start

```sh
cargo new my-game
cd my-game
cargo add vnce
```

```rust,ignore
use vnce::prelude::*;

struct Hello;

impl Game for Hello {
    fn update(&mut self, _ctx: &mut Context) {}

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        frame.buffer_mut().set_string(2, 1, "Hello, vnce! (Ctrl+C quits)", Style::new());
    }
}

fn main() -> Result<(), RunError> {
    vnce::run(&mut Hello, RunConfig::default())
}
```

`use vnce::prelude::*` brings in what almost every game uses; the rest is in one module
per part of the engine (`vnce::term`, `vnce::raster`, `vnce::game`, ...).

Then follow the [tutorial](tutorial/README.md):

1. [First window](tutorial/01-first-window.md)
2. [Game loop and input](tutorial/02-game-loop-and-input.md)
3. [Pixel graphics](tutorial/03-pixel-graphics.md)
4. [Sprites and animation](tutorial/04-sprites-and-animation.md)
5. [Tile maps, camera and collision](tutorial/05-tilemaps-camera-collision.md)
6. [Scenes, UI and saving](tutorial/06-scenes-and-ui.md)
7. [Sound](tutorial/07-sound.md)
8. [Performance tips](tutorial/08-performance.md)
9. [The GPU](tutorial/09-gpu.md)
10. [3D](tutorial/10-3d.md)
11. [A game in a window](tutorial/11-window.md)
12. [Gamepads and mouse look](tutorial/12-gamepads-and-mouse-look.md)
13. [Text in every language](tutorial/13-every-language.md)

## The examples

Clone the repository and run them (`q` or `Esc` quits):

| Example | Shows |
| --- | --- |
| `cargo run --example hello` | styles, colors, Unicode, input events |
| `cargo run --example stars` | a small game: held keys, a fixed update rate |
| `cargo run --example ui` | every widget, with the mouse |
| `cargo run --example scripts` | text in every language and a text field |
| `cargo run --example assets` | assets by name, hot reload, packs |
| `cargo run --release --example raster` | pixel graphics in every pixel mode |
| `cargo run --release --example image` | real pixels with Kitty, Sixel or iTerm2 |
| `cargo run --release --example platformer` | sprites, tiles, a camera, scenes |
| `cargo run --release --example lantern` | a cave game with light, settings and sound |
| `cargo run --release --example sfx --features audio` | a sound effect workshop |
| `cargo run --release --example gpu_shader --features gpu` | a raymarched GPU shader |
| `cargo run --release --example gpu_cube --features gpu` | lit 3D cubes |
| `cargo run --release --example relay --features gpu,audio` | the 2D showcase |
| `cargo run --release --example isle --features gpu,audio` | the 2.5D showcase |
| `cargo run --release --example glide --features gpu,audio` | the 3D showcase |
| `cargo run --release --example spire --features gpu,audio` | the platformer showcase |
| `cargo run --release --example cascade --features gpu,audio` | the puzzle showcase |

## More

- [Shipping a game](SHIPPING-GAMES.md): the window, icons, assets, builds for each
  system, phones and tablets, licenses.
- [Stability](STABILITY.md): what SemVer covers from 1.0 on, the minimum Rust version and
  the tested platforms.
- [Architecture](ARCHITECTURE.md): how the engine is built and why.
- [Plans](plans/): how every part was planned and what was measured.

vnce is licensed under the Apache License 2.0; see [`LICENSE`](../LICENSE) and
[`NOTICE`](../NOTICE). A game made with vnce may give a visible "Made with VNCE" credit
instead of shipping the NOTICE file.
