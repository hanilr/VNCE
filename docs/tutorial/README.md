# Tutorial

This tutorial builds up a small game step by step, from an empty screen to sprites,
scrolling worlds, menus and sound (chapters 1–8), then goes further: the GPU, 3D, a game
in its own window, gamepads and text in every language (chapters 9–13). Every chapter
is short and every code block compiles: the blocks are tested together with the engine
(`cargo test --doc -p vnce --all-features`; blocks that open a window or need a GPU are
compiled but not run).

You need Rust (1.87 or newer) and a terminal. Windows Terminal, WezTerm, Kitty, iTerm2,
foot and most Linux terminals work; the engine picks the best way to draw pixels in each.

## Chapters

1. [First window](01-first-window.md): the `Game` trait, `run`, drawing text.
2. [Game loop and input](02-game-loop-and-input.md): fixed updates, held keys, actions.
3. [Pixel graphics](03-pixel-graphics.md): the canvas, shapes, text and display methods.
4. [Sprites and animation](04-sprites-and-animation.md): art in code, sprite sheets,
   animators, tweens, particles.
5. [Tile maps, camera and collision](05-tilemaps-camera-collision.md): worlds bigger than
   the screen, walls, many objects, random levels, path finding, isometric worlds.
6. [Scenes, UI and saving](06-scenes-and-ui.md): title, pause and settings screens,
   widgets, text fields, the mouse, save files.
7. [Sound](07-sound.md): effects and music generated in code.
8. [Performance tips](08-performance.md): display methods, frame rates and release builds.
9. [The GPU](09-gpu.md): render targets, full-screen shaders, choosing the GPU,
   reading pictures back.
10. [3D](10-3d.md): vectors, matrices and cameras, meshes, light, fog, and 3D without a
    GPU.
11. [A game in a window](11-window.md): the `window` feature, window options and
    settings, the icon, screenshots.
12. [Gamepads and mouse look](12-gamepads-and-mouse-look.md): buttons, sticks and dead
    zones, actions for every device, rumble, touch screens and on-screen controls, a
    grabbed pointer for 3D cameras.
13. [Text in every language](13-every-language.md): graphemes and wide characters, pixel
    fonts for any script, typing with input methods.

## Setting up

Create a new project and add the engine:

```sh
cargo new my-game
cd my-game
cargo add vnce
```

`use vnce::prelude::*` brings in what almost every game uses. Every part of the engine is
a module of `vnce`: `vnce::core` (colors, styles, geometry, math), `vnce::term` (frames
and input events), `vnce::runtime` (the game loop), `vnce::raster` (pixels),
`vnce::game` (game building blocks), `vnce::ui` (widgets), `vnce::assets` (assets by
name) and, with features, `vnce::audio` (`audio`), `vnce::gpu` (`gpu`) and
`vnce::window` (`window`, a native window for releases, see
[Shipping a game](../SHIPPING-GAMES.md)).

The API is stable from 1.0 on: code from this tutorial keeps building with every 1.x
version ([Stability](../STABILITY.md)).

The finished examples in the repository show everything together:

```sh
cargo run --release --example stars       # chapter 2 as a game
cargo run --release --example platformer  # sprites, tiles, camera, scenes
cargo run --release --example lantern     # the whole engine
```
