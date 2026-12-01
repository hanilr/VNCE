<p align="center">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/assets/logo/vnce-logo-256.png" alt="The VNCE logo: the Variation horse on a dark badge, turning from pixels into a smooth drawing" width="200">
</p>

# Variation CLI Engine (vnce)

[![CI](https://github.com/hanilr/VNCE/actions/workflows/ci.yml/badge.svg)](https://github.com/hanilr/VNCE/actions/workflows/ci.yml)

`vnce` is a Rust library for building graphics, animations and games that run in the
terminal, rendered on the **CPU** or the **GPU**.

It is part of the **Variation** ecosystem. The [front page](docs/index.md) has an
overview, the showcases and every example.

<p align="center">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/docs/images/glide.png" alt="Glide: a glider over a low-poly island" width="32%">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/docs/images/isle.png" alt="Isle: an isometric island at dusk" width="32%">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/docs/images/relay.png" alt="Relay: a dark station with a 3D reactor core" width="32%">
</p>
<p align="center">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/docs/images/spire.png" alt="Spire: a wizard casting a spell at an imp in a tower hall" width="32%">
  <img src="https://raw.githubusercontent.com/hanilr/VNCE/main/docs/images/cascade.png" alt="Cascade: gem pieces falling into a teal well" width="32%">
</p>
<p align="center"><em>The showcases: Glide (3D), Isle (2.5D), Relay (2D), Spire (platformer)
and Cascade (puzzle).</em></p>

> **Status:** stable. From version 1.0 on, the API follows Semantic Versioning: a game
> written for 1.0 builds with every later 1.x version (see
> [`docs/STABILITY.md`](docs/STABILITY.md)).

## Usage

```toml
[dependencies]
vnce = "1"
```

```rust,no_run
use vnce::prelude::*;

struct Hello;

impl Game for Hello {
    fn update(&mut self, ctx: &mut Context) {
        if ctx.input().was_pressed(KeyCode::Char('q')) {
            ctx.quit();
        }
    }

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        let style = Style::new().fg(Color::Green).bold();
        frame.buffer_mut().set_string(0, 0, "Hello! (q quits)", style);
    }
}

fn main() -> Result<(), RunError> {
    vnce::run(&mut Hello, RunConfig::default())
}
```

New to the engine? The [tutorial](docs/tutorial/README.md) builds a game step by step,
from the first window to sprites, tile maps, scenes, saving and sound, then the GPU, 3D,
a game in its own window, gamepads and text in every language.

## What is in it

`use vnce::prelude::*` brings in what almost every game uses. Everything else is in one
module per part of the engine:

- **The game loop** (`vnce::runtime`): implement `Game` and call `vnce::run`. Updates run
  at a fixed rate, frames at a configurable limit, and `ctx.input()` tells which keys,
  buttons and gamepad sticks are held down.
- **Cells and text** (`vnce::core`, `vnce::term`): a double-buffered terminal that only
  sends the cells that changed, colors lowered to what the terminal supports, Unicode
  with wide characters, keyboard, mouse, paste and focus events.
- **Pixel graphics** (`vnce::raster`): draw on a `Canvas` (lines, shapes, triangles,
  sprites, PNG and QOI images, text with `canvas.text(Font::builtin(), x, y, "SCORE",
  color)`) and turn it into cells with `canvas.render(buffer, area, mode, &options)`;
  `PixelMode::detect` picks a mode that works on the current terminal.
- **Real pixels:** `frame.draw_image(area, &canvas)` uses the Kitty, Sixel or iTerm2
  graphics protocol when the terminal supports one (detected automatically) and falls
  back to cells everywhere else. Only the parts of an image that changed are sent again,
  so moving sprites stay cheap. Inside tmux, Sixel works when tmux draws it (tmux 3.4 or
  newer built with Sixel), and Kitty images work with `set -g allow-passthrough on`;
  without it, starting takes about 300 ms longer while the query waits for the outer
  terminal.
- **Widgets** (`vnce::ui`, feature `ui`, on by default): `Layout`, `Paragraph` (wrapping,
  alignment, `…`), `Block` (borders and titles), `Gauge`, `List` (menus), `Table`,
  `Tabs`, `TextInput` (names and codes), `Slider`, `Checkbox`, `Button`, `FpsOverlay`,
  `Clear` (popups) and `TouchControls`, with mouse hit testing and hover styles. They
  draw into `frame.buffer_mut()` next to pixel graphics.
- **Game building blocks** (`vnce::game`, feature `game`, on by default): key bindings
  (`ActionMap`), collision (`Aabb`, `move_and_collide` through solid tiles,
  `SpatialGrid`), sprite sheets and animation, tile maps loaded from text, a following
  `Camera`, scenes (`SceneStack`: title, play, pause …), timers, easing and tweens,
  particles (`Emitter`), A* path finding (`Pathfinder`), a seeded random generator
  (`Rng`) and save files (`SaveFile`) for best scores, settings and key bindings.
  `vnce::core::math` has vectors, a 4×4 matrix and a perspective camera (`Camera3d`) for
  3D on the CPU or the GPU.
- **Assets** (`vnce::assets`, feature `assets`, on by default): `Assets` loads pictures
  (PNG, QOI), sounds (WAV, OGG, with the `audio` feature) and text by name, once, and
  shares them: `assets.image("hero")` finds `hero.png` or `hero.qoi`. The same game reads
  them from a folder while it is developed (with hot reload: files changed on disk load
  again while it runs), from a pack file next to it, or from the binary itself
  (`vnce::assets::embed!()` with a build script); `Assets::discover("assets")` picks the
  folder or the pack without code changes.
- **Sound** (`vnce::audio`, feature `audio`): a mixer (volume, pan, speed, looping, fades,
  music and effects groups), WAV (and OGG Vorbis with the `ogg` feature), retro sound
  effects and tunes made in code (`Synth`, `Preset`, `Melody`), played on the default
  device with `cpal`. Without a device, games stay silent instead of failing.
- **The GPU** (`vnce::gpu`, feature `gpu`): renders with `wgpu` (Vulkan, DX12, Metal or
  OpenGL, with a software fallback) into a `RenderTarget` that is shown like any other
  image, with a full-screen shader helper (`ShaderQuad`) and a 3D mesh renderer
  (`MeshRenderer`, with sun and ambient light and distance fog).
- **A native window** (`vnce::window`, feature `window`): to release a game, `vnce::run`
  opens the same game in its own window (`winit` and `wgpu`), with cells drawn on the GPU
  from the bundled JetBrains Mono font, images in real pixels, GPU pictures shown without
  a readback, gamepads (with rumble), F11 / Alt+Enter for fullscreen and window settings
  the game can change (fullscreen, vsync, cursor, sharp or smooth scaling); the window
  shows the VNCE icon until the game sets its own. `--terminal` keeps the terminal. It
  also runs on Android phones and tablets, with touch. See
  [`docs/SHIPPING-GAMES.md`](docs/SHIPPING-GAMES.md).

## Examples

Run the bundled examples (press `q` or `Esc` to quit):

```sh
cargo run --example hello             # styles, colors, Unicode, input events
cargo run --example stars             # a small game: arrows/WASD, +/- to change the FPS
cargo run --example ui                # widgets: menu, tabs, table, text field, slider, mouse
cargo run --example scripts           # text in every language; add --features window for the window
cargo run --example assets            # assets by name: edit examples/assets/files while it runs
cargo run --example pack -- crates/vnce/examples/assets/files game.pack   # pack a folder
cargo run --release --example platformer   # a small platformer: arrows/WASD, Space, P
cargo run --release --example platformer --features audio   # … with sound and music
cargo run --release --example sfx --features audio          # sound effect workshop
cargo run --release --example lantern      # a cave game: arrows/WASD, P, settings menu
cargo run --release --example relay --features gpu,audio   # the showcase: every feature in one game
cargo run --release --example isle --features gpu,audio    # the 2.5D showcase: an isometric island
cargo run --release --example glide --features gpu,audio   # the 3D showcase: a flight through rings
cargo run --release --example glide --features gpu,window,audio   # … in a native window, with a gamepad
cargo run --release --example spire --features audio       # the platformer showcase: a wizard's escape
cargo run --release --example cascade --features audio     # the puzzle showcase: falling gems
cargo run --release --example raster  # pixel graphics; M: pixel mode, D: dithering
cargo run --release --example raster -- image.png   # show a PNG image
cargo run --release --example image   # real pixels (Kitty / Sixel / iTerm2); G: method
cargo run --release --example image -- photo.png
cargo run --release --features gpu --example gpu_shader   # GPU raymarching; G: method
cargo run --release --features gpu --example gpu_cube     # GPU 3D cubes; M: anti-aliasing
cargo run --release --example perf    # timings of the per-frame work (no screen output)
```

Environment overrides:

- `VNCE_COLOR_DEPTH`: `truecolor`, `256`, `16` or `none`.
- `VNCE_PIXEL_MODE`: `halfblock`, `quadrant`, `sextant`, `octant`, `braille` or `ascii`.
- `VNCE_GRAPHICS`: `kitty`, `sixel`, `iterm2`, `cells` or a pixel mode name.
- `VNCE_SIXEL_ASPECT`: `2` sends Sixel images at half height with rows two pixels tall
  (on by default in Windows Terminal, which supports it), `1` turns it off.
- `VNCE_SCALE_QUALITY`: `fast` (default: two passes on several threads, a channel can be
  off by one) or `exact` (the reference result, slower) for scaling images to their area.
- `VNCE_GPU_BACKEND`: `vulkan`, `dx12`, `metal` or `gl` (comma-separated list).
- `VNCE_GPU_POWER`: `high` (fastest GPU, default) or `low` (most power-efficient GPU).
- `VNCE_ASSETS`: a folder or a pack file that `Assets::discover` reads instead of the
  game's own assets.
- `VNCE_TERMINAL`: `1` keeps a game built with the `window` feature in the terminal (like
  `--terminal`).
- `VNCE_WINDOW_SCREENSHOT`: a `.png` path; the window saves one frame there (frame 30, or
  the one set with `VNCE_WINDOW_SCREENSHOT_FRAME`).

## Supported platforms

| Platform | Terminals                                                       | GPU backends         | Native window                          |
| -------- | --------------------------------------------------------------- | -------------------- | -------------------------------------- |
| Windows  | Windows Terminal, classic console (conhost)                     | DX12, Vulkan, OpenGL | Yes                                    |
| Linux    | Kitty, WezTerm, foot, Ghostty, Alacritty, GNOME, Konsole, xterm | Vulkan, OpenGL       | X11 and Wayland (needs `libxkbcommon`) |
| macOS    | Terminal.app, iTerm2, Kitty, WezTerm, Ghostty                   | Metal                | Yes                                    |

Every feature falls back gracefully: cells instead of graphics protocols, half blocks or
ASCII instead of finer pixel modes, 256 or 16 colors instead of truecolor, and a software
GPU adapter (or the CPU renderer) without a GPU. The CI workflow
(`.github/workflows/ci.yml`) tests all three platforms.

## Building

Requires Rust 1.87 or newer. On Linux the `audio` feature needs the ALSA development files
(`libasound2-dev` on Debian / Ubuntu, `alsa-lib-devel` on Fedora), and the `window`
feature the udev ones for gamepads (`libudev-dev` on Debian / Ubuntu, `systemd-devel` on
Fedora).

```sh
cargo build
cargo test
cargo clippy --all-targets --all-features
cargo fmt --all --check
```

## Project layout

| Path                      | Contents                                      |
| ------------------------- | --------------------------------------------- |
| `crates/vnce/`            | The main library crate (`vnce`).              |
| `crates/vnce-core/`       | Core types (`vnce_core`).                     |
| `crates/vnce-term/`       | Terminal layer (`vnce_term`).                 |
| `crates/vnce-runtime/`    | Game loop and input state (`vnce_runtime`).   |
| `crates/vnce-raster/`     | Pixel canvas and pixel modes (`vnce_raster`). |
| `crates/vnce-gpu/`        | GPU rendering with `wgpu` (`vnce_gpu`).       |
| `crates/vnce-ui/`         | Widgets (`vnce_ui`).                          |
| `crates/vnce-game/`       | Game building blocks (`vnce_game`).           |
| `crates/vnce-audio/`      | Sound (`vnce_audio`).                         |
| `crates/vnce-assets/`     | Assets by name, packs, hot reload (`vnce_assets`). |
| `crates/vnce-window/`     | Native window (`vnce_window`).                |
| `tools/gen-block-tables/` | Generates block-character tables.             |
| `docs/index.md`           | The front page: overview, showcases, examples. |
| `docs/ARCHITECTURE.md`    | High-level design.                            |
| `docs/SHIPPING-GAMES.md`  | Releasing a game in a native window.          |
| `docs/STABILITY.md`       | What SemVer covers from 1.0 on, the MSRV, tested platforms. |
| `docs/RELEASING.md`       | Releasing the engine's crates.                |
| `docs/tutorial/`          | Step-by-step tutorial (tested as doc-tests).  |
| `docs/plans/`             | Approved implementation plans.                |
| `CHANGELOG.md`            | Release history.                              |

## License and attribution

Copyright 2026 Hakkı Anıl Ragıboğlu (hanilr).

Licensed under the [Apache License, Version 2.0](LICENSE).

If you use, modify or redistribute this project, you must keep the [`NOTICE`](NOTICE) file
and credit the original author, **Hakkı Anıl Ragıboğlu (hanilr)**, as required by the
license.

**Games made with vnce:** if you release a game or another application that uses vnce as
a library, a visible credit such as "Made with VNCE" (in the credits, on the title screen,
on the store page or in the documentation) is enough; you do not have to ship `NOTICE` or
the license text with it. This additional permission is written in [`NOTICE`](NOTICE). It
does not cover redistributing vnce itself, and third-party parts of a game keep their own
licenses (see [`docs/SHIPPING-GAMES.md`](docs/SHIPPING-GAMES.md)).
