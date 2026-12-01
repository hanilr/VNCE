# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.0.1] - 2026-12-01

### Added

- Two more showcases (Phase 30): **Spire**, a platformer in which a wizard escapes a
  tower, and **Cascade**, a falling-block puzzle with pieces of three to five cells
  (`cargo run --release --example spire` / `cascade`, with `--features gpu,audio` for
  the GPU and sound). With the `gpu` feature a fragment shader paints Spire's tower wall
  (moonbeams, dust, torch light) and Cascade's cave light; without a GPU the CPU does,
  and `V` switches between them. Both began as games other AI agents wrote with only the
  published crate, and were then given their own story, rules, art and music.

## [1.0.0] - 2026-11-30

The first stable release (Phase 29): the public API was reviewed once so that it can
follow Semantic Versioning from 1.0.0 on.

### Added

- `docs/STABILITY.md`: what SemVer covers from 1.0.0 on (and what it does not), the
  minimum Rust version policy and the tested platforms. CI checks every change with
  `cargo-semver-checks` against the last release.
- `vnce::prelude`, `Backend`, `Backends` and `DeviceKind` in `vnce_gpu`, `with_*` builder
  methods on option structs, `Fog::new`, `kitty::Placement::new`, `KeyEvent::new`,
  `FrameView::new`, `GamepadId::new` / `get` (see below).
- docs.rs documents every optional feature and shows which feature an item needs.
- The README, the front page, the tutorial, the shipping guide and every crate's front
  page use the short paths and the prelude; each crate's page says which `vnce` module it
  is.

### Changed (breaking)

- Fewer internals in the public API (Phase 29, the road to 1.0.0): the modules
  `vnce_term::{ansi, tmux, query}` and `vnce_raster::protocol::base64` are private
  (`TerminalInfo` stays at the crate root); `TerminalInfo::{REQUEST, query,
  tmux_request}` are private.
- `ImageError` no longer converts from `png::DecodingError`, so `png` is not part of the
  API.
- `GamepadId`, `ParseNoteError` and `WindowError` keep their inside private:
  `GamepadId::new` / `get`, `ParseNoteError::note`, `WindowError::message`.
- Enums that may get more variants are `#[non_exhaustive]`, so a `match` on them needs a
  `_` arm: `Group`, `Wave`, `Preset`, `ColorDepth`, `Wheel`, `Spread`, `Neighbors`,
  `Playback`, `Power`, `Readback`, `ScaleQuality`, `BlendMode`, `ImageError`,
  `PixelMode`, `Quality`, `kitty::Compression`, `FpsLimit`, `ConfigError`, `RunError`,
  `GraphicsProtocol`, `GraphicsMode`, `KeyCode`, `KeyEventKind`, `ImageView`,
  `BorderType`, `Constraint` and `WindowSize`.
- One name for one thing: the 3D perspective camera `vnce_core::math::Camera` is
  `Camera3d` (`vnce_game::Camera` stays the 2D camera), the path finder's grid cell
  `vnce_game::path::Cell` is `GridPos` (also at the crate root), and the `vnce_gpu::math`
  module is gone: the math lives in `vnce_core::math`, and `vnce_gpu` re-exports
  `Camera3d`, `Mat4` and `Vec3`.
- `wgpu` is no longer part of the API, so its new major versions come with minor vnce
  releases: the `vnce_gpu::wgpu` re-export and `color::clear_color` are gone;
  `GpuOptions::backends` is vnce's own `Backends` set of `Backend`s, and `GpuInfo` has
  `backend: Backend` and `kind: DeviceKind` (was `device_type`); `Gpu::{instance,
  adapter, device, queue, from_wgpu, set_presenting}` and `RenderTarget::{FORMAT,
  texture, view}` are hidden, for the native window only, and `Gpu::sample_count` is
  private. Your own `wgpu` render passes are no longer possible; `ShaderQuad` and
  `MeshRenderer` stay.
- Option, configuration and report structs are `#[non_exhaustive]`, so new settings are
  not breaking changes: they can no longer be written as struct literals outside their
  crate. Settings games fill in have `with_*` methods instead
  (`RunConfig::default().with_fps(FpsLimit::Fixed(120))`), and fields stay public to
  read and to change on a `let mut` value: `PlayOptions`, `Synth`, `GpuOptions`,
  `MeshRendererOptions`, `MeshScene`, `Light`, `BlitOptions`, `RenderOptions`,
  `kitty::Options`, `SixelOptions`, `RunConfig`, `Capabilities`, `TerminalOptions`,
  `TerminalInfo`, `WindowState` and `WindowOptions`. New constructors: `Fog::new`,
  `kitty::Placement::new` (with `with_z_index`), `KeyEvent::new`, `FrameView::new`.
  Also `#[non_exhaustive]`: `Melody`, `Camera3d`, `Particle`, `GpuInfo`, `MeshDraw`,
  `GlyphBitmap`, `LineMetrics`, `GamepadEvent`.
- Shorter paths in `vnce`: the crates are the modules `vnce::core`, `vnce::term`,
  `vnce::runtime`, `vnce::raster`, `vnce::gpu`, `vnce::ui`, `vnce::game`,
  `vnce::assets`, `vnce::audio` and `vnce::window` (was `vnce::vnce_core`, ...). New:
  `vnce::prelude` with what almost every game uses (`use vnce::prelude::*;`), and
  `MouseEvent`, `MouseEventKind` and `MouseButton` at the root of `vnce_term`.

## [0.6.0] - 2026-11-29

### Added

- Android (Phase 24): `vnce::android::run` and `vnce_window::android::{run, open}` run a
  game from an app's `android_main` (winit's native activity, for Android targets only);
  the GPU surface is dropped in the background and made again when the app returns;
  save files go to the app's folder (`vnce_game::set_data_root`).
- Touch: `Event::Touch` (`TouchEvent`, `TouchPhase`), `InputState::touches` / `touch`
  (`Touch`); on phones the first finger also acts as the left mouse button.
- `vnce_ui::TouchControls`: a d-pad and buttons drawn over the game that act as a
  gamepad (`TOUCH_PAD`); `Context::feed_event` gives their events to the input state.
- `mobile/android`: a small game packed as an Android app (Gradle, `cargo-ndk`), built
  into a debug APK by CI; a "Phones and tablets" section in the shipping guide; touch in
  the tutorial's chapter 12. The platformer shows on-screen controls at the first touch.
- CI checks the Android and iOS builds.

### Changed

- On iOS the engine compiles, and opening a window returns an error (iOS needs an event
  loop that never returns, which the engine does not use yet).

## [0.5.1] - 2026-11-29

### Added

- Documentation (Phase 28): tutorial chapters 9 (the GPU), 10 (3D), 11 (a game in a
  window), 12 (gamepads and mouse look) and 13 (text in every language), isometric
  worlds in chapter 5, hover and the wheel in chapter 6; every code block is compiled
  with the features it needs.
- A front page (`docs/index.md`) with pictures of the showcases, the features, how to
  start, the tutorial and every example; the README shows the pictures too.

### Fixed

- `Gpu::new` creates the process's GPU once when threads ask at the same time (creating
  several devices at once crashed the software Vulkan driver on the CI once).

### Changed

- The crate docs of `vnce`, `vnce_window`, `vnce_ui` and `vnce_game` describe the mouse,
  gamepads, hover and the icon of the latest phases, and point to the tutorial.

## [0.5.0] - 2026-11-29

### Added

- A precise mouse (Phase 27): `MouseEvent::pixel`, the pointer in pixels of the text
  area: always in a native window, in terminals with SGR-Pixels (kitty, `WezTerm`, foot,
  Ghostty, xterm; asked with DECRQM), and the middle of the cell in other terminals that
  tell their cell size. `InputState::mouse_pixel`.
- `MouseButton::Back` and `Forward`, `MouseEventKind::ScrollBy` (smooth scrolling in
  1/120 steps), `Motion` (raw motion while the pointer is grabbed), `Entered` and `Left`,
  all from the native window, which now also reports horizontal scrolling.
- `InputState::click_count`, `was_double_clicked`, `drag` (`Drag`: start, cells and
  pixels moved), `scroll_exact`, `mouse_motion` and `mouse_inside`; `CLICK_INTERVAL`.
- `Context::set_cursor_icon` (`CursorIcon`: in the window, and through OSC 22 in
  terminals that know it), `Context::set_cursor_grab` (locked, else confined) and
  `Context::mouse_in`, the pointer in the pixels of a picture drawn into an area.
- `Binding::Wheel` (`mouse:wheelup`, ...) and `mouse:back` / `mouse:forward` in
  `ActionMap`.
- Widgets: `ListState::hover` / `hovered` and `scroll_selection` (also `TableState`),
  `List::hover_style`, `Table::hover_style`, `Tabs::hover` and `Tabs::hover_style`.
- `TerminalInfo::sgr_pixels`; the terminal query asks for it.
- Examples: Isle picks tiles with `ctx.mouse_in`; Glide's camera turns by the pixel and
  with mouse look on the right button; the `ui` example shows hover, the wheel, slider
  dragging, double clicks and cursor shapes.

### Changed

- **Breaking:** `MouseEvent`, `MouseEventKind` and `MouseButton` are `#[non_exhaustive]`;
  build events with `MouseEvent::new(kind, column, row, modifiers)` and `with_pixel`, and
  give `match`es on kinds and buttons a `_` arm. `WindowRequest` has `CursorIcon` and
  `CursorGrab`, `TerminalInfo` a new field.
- The window sends a mouse event on every move (not only when the cell changes).
- A native window's `Context::terminal_info` follows its cell size as it changes.

## [0.4.2] - 2026-11-29

### Added

- The VNCE icon (Phase 26): windows that set no icon of their own show a white V with a
  red, a green and a blue pixel (on Windows 16 pixels in the title bar, 48 in the
  taskbar); `vnce_window::vnce_icon` gives the picture. The logo tool writes it at 16,
  24, 32 and 48 pixels, drawn sharp at each size because the logo's thin lines vanish
  that small, and `assets/logo/vnce-icon.ico` for games' `.exe` files.
- The shipping guide explains icons for the `.exe` on Windows, macOS app bundles and
  Linux `.desktop` files.

### Changed

- The logo tool gives the same pictures on every run (ties between colors no longer
  depend on a hash map's order); the logo and banner changed in a few pixel blocks.

## [0.4.1] - 2026-11-29

### Added

- Higher bit depths and sample rates (Phase 25): a research report
  (`docs/plans/2026-11-25-phase-25-high-resolution-audio.md`) measured the `f32` mixer
  more than 140 dB below the signal (no `f64` mixer needed) and found the audible weak
  points, fixed below.
- `Sound::resampled(rate, looping)`: sample rate conversion with a windowed sinc. A 10 kHz
  tone converted from 44.1 to 48 kHz keeps distortion and noise 110 dB below it (with
  the mixer's linear interpolation: 20 dB), and sounds above the new Nyquist frequency
  are removed instead of folding back into the audible range.
- `Audio::prepare(&sound, looping)`: converts a sound to the device's rate once and keeps
  the result while the sound exists; `Audio::play` and `play_with` use it, so files of
  any rate play cleanly.
- 64-bit float WAV files decode.

### Changed

- The mixer interpolates speed changes (and rates it still converts) on a cubic
  Catmull-Rom curve instead of a line; at speed 1 and the mixer's rate it copies samples
  and mixes about 10 % faster than before.

### Fixed

- Long fades end on time: voice levels are kept in `f64` (a 60 s fade ended about a
  second early in `f32`).

## [0.4.0] - 2026-11-29

### Added

- Assets and sounds (Phase 23): the new crate `vnce-assets` (`vnce_assets`, feature
  `assets` of `vnce`, on by default). `Assets` loads pictures, sounds (feature `audio`)
  and text by name once and shares them; `AssetError` says which asset failed, where it
  came from and why.
- Asset sources: a folder (`Assets::folder`), a pack file (`Assets::open_pack`,
  `Assets::from_pack`) and a pack in the binary (`embed!` with `build::embed_folder` in a
  build script); `Assets::discover` takes `VNCE_ASSETS`, then a folder or a pack in the
  working directory or next to the executable. `PackWriter` writes packs (deflated when
  smaller, CRC-32 checked, the same bytes for the same files).
- Hot reload: `Assets::reload_changed` loads again the files changed in the folder (on by
  default in debug builds) and reports them in `Reloaded`; a file that fails to load
  keeps the old asset.
- QOI pictures: `Canvas::from_qoi` and `Canvas::to_qoi`, without a dependency.
- Examples `assets` (a room whose files reload while it runs, from a folder or a pack) and
  `pack` (packs a folder). Relay's engine page in the archive and the Prism Hall's sprite
  are assets now.

### Changed

- `vnce_raster::ImageError` is available without the `png` feature.

## [0.3.2] - 2026-11-29

### Added

- Text in every language (Phase 22): tests run every major script, emoji sequences and
  combining marks through the buffer, the diff, the terminal output and the widgets.
- The native window draws symbols its bundled font lacks from the fonts installed on the
  system (`fontdb`, `skrifa`), lays out combining marks on their letter, shows
  right-to-left text right to left (`unicode-bidi`) and shapes Arabic, Hebrew, Indic,
  Thai and similar scripts (`harfrust`). Emoji are drawn in one color.
- Input methods: `Event::Ime` with `ImeEvent::Preedit` and `ImeEvent::Commit`,
  `WindowRequest::Ime` and `Context::set_ime`; `TextInputState` shows composed text
  underlined at the cursor (`preedit`) and reports the cursor's cell (`cursor_cell`).
- The window sends the characters a key typed through dead keys or compose, and releases
  exactly the keys a press sent.
- The built-in pixel font has Latin-1, Latin Extended-A, Greek and Cyrillic (375 new
  glyphs). `Font::from_bdf` loads BDF bitmap fonts; `Font::from_ttf` (new feature `ttf`
  of `vnce-raster` and `vnce`) rasterizes TrueType / OpenType fonts; fonts can have wide
  glyphs over two cells (`Font::is_wide`). `FontError`.
- Example `scripts`: a line in many scripts and a text field, in a terminal or a window.

- `vnce_raster::TtfFace` (feature `ttf`): a TrueType / OpenType face with character
  lookup, metrics and glyph pictures at any size (`GlyphBitmap`, `LineMetrics`).

### Changed

- Fonts are read with `skrifa` and drawn with `ab_glyph_rasterizer` instead of `fontdue`
  (whose `ttf-parser` RustSec marked unmaintained), in the window and in
  `Font::from_ttf`; a font now loads without parsing it up front (a 20 MB CJK font: 207 ms
  before, well under a millisecond now, plus reading the file).

### Fixed

- `TextInputState::insert` no longer leaves the cursor inside a grapheme when the typed
  character joins the next one (a letter before a lone combining mark).

## [0.3.1] - 2026-11-29

### Changed

- Faster Kitty and iTerm2 images (Phase 21): pixels become bytes and base64 without a
  push per byte, and Kitty encodes each chunk straight into the output. A full-screen
  showcase frame with Kitty: 11.8 → 9.0 ms; Relay with Kitty: 7.3 → 6.2 ms per frame.
  The output is byte for byte the same.
- The window looks glyphs up without a new `String` per cell: a full screen of text
  0.58 → 0.45 ms per frame.
- `MeshRenderer` binds a mesh's buffers only when the next draw uses another mesh:
  2000 draws of one mesh 0.84 → 0.55 ms.
- `Mixer::render` mixes voice by voice in blocks of 256 frames, with the same samples:
  32 voices 5.1 → 3.7 ms per second of sound.
- `Paragraph` wraps only the rows it draws: a 2000-line log 6.9 → 0.38 ms per frame
  (`Paragraph::line_count` still counts every row).
- The `perf` example measures the game toolkit, widgets, sound (`audio`) and the GPU
  (`gpu`); `vnce-window` has an ignored measurement test of its renderer.

## [0.3.0] - 2026-11-26

### Added

- Gamepads: `Event::Gamepad` with `GamepadEvent` (connected, disconnected, buttons,
  axes) in a standard layout (`GamepadButton`, `GamepadAxis`); `InputState` tracks pads,
  buttons, axes with a dead zone (`DEAD_ZONE`) and stick directions (`STICK_PRESS`);
  `Binding::Button` and `Binding::Stick` bind them to actions (saved as `pad:South`,
  `pad:LeftX-`), `ActionMap::value` and a smooth `axis` for sticks,
  `ActionMap::rebind_device` and `replace_bindings` to change keys and pad buttons
  separately.
- `vnce-window` reads gamepads with `gilrs` (feature `gamepad`, on by default; Linux
  builds need `libudev-dev`) and rumbles them. On Windows it ignores controllers that
  need a Nintendo handshake (Switch Pro, Joy-Cons, pads in "Switch" mode), which send
  made-up presses without it.
- Window control from the game: `Context::set_fullscreen`, `set_cursor_visible`,
  `set_title`, `set_vsync`, `set_smooth_scaling`, `rumble`, `request_window`,
  `window_state` and `is_windowed`, through `Backend::window` and
  `Backend::window_state` (`WindowRequest`, `WindowState`); terminals ignore them.
- The window uploads only the rows of a picture that changed, and scales pictures sharp
  or smooth.
- The examples are playable with a controller; their controls screens take pad buttons.
  Isle and Glide have fullscreen and vsync settings, Glide hides the cursor while flying
  and rumbles on crashes and rings.

### Changed

- **Breaking:** `Event` and `Binding` are `#[non_exhaustive]` and have new variants
  (`Event::Gamepad`, `Binding::Button`, `Binding::Stick`): a `match` on them needs a `_`
  arm. `Backend` has two new methods with default implementations.
- `ActionMap::axis` returns values between `-1.0` and `1.0` for sticks (keys still give
  whole steps).

## [0.2.0] - 2026-11-26

### Added

- `vnce_core::math`: `Vec2` / `Vec3` helpers for arrays of any length (`add`, `sub`,
  `scale`, `dot`, `length`, `distance`, `normalize`, `lerp`; `cross`, `rotate`,
  `rotate2`, `direction`), `Mat4` (with `basis`, `heading`, `look_to`, `apply`, `point`,
  `transform_direction`) and a perspective `Camera` (`project`, `ray`, `with_lens`), so
  game code and CPU renderers share the GPU's types without the `gpu` feature.
- `vnce_game::Tween` and `Lerp`: values that run from a start to an end over a time along
  an easing curve, with `retarget`; `ease` gains sine, back (in, in-out), elastic and
  bounce curves.
- `vnce_game::particles`: `Emitter` for sparks, debris, smoke and rain (bursts or a
  steady rate; circle, arc, sphere or cone spread; gravity, drag, colors and size over
  life, fading; drawn through any projection) and `Particle` for hand-made shapes.
- `vnce_game::path`: A* path finding (`Pathfinder` with step costs, 4 or 8 neighbors, a
  cost limit; `find_on_tilemap`).
- `vnce_ui`: `TextInput` / `TextInputState` (a text field with cursor, editing keys,
  paste, filter and length limit), `Table` / `TableState`, `Tabs`, `Slider`, `Checkbox`
  and `Button`; mouse hit testing with `List::item_at`, `Table::row_at`, `Tabs::tab_at`,
  `Slider::value_at` and `Button::contains`; `ListState::set_offset`.
- The `ui` example has a controls page and a high-score table, works with the mouse and
  has a smoke test.

### Changed

- `vnce_gpu::Mat4` and `Vec3` are re-exports of `vnce_core::math` (same paths, same
  layout); `Mat4` no longer implements `bytemuck::Pod` (use `Mat4::cols` in uniforms).
- `vnce-ui` depends on `vnce-term` (for key and paste events).
- The showcases use the new tools: Glide's math, the sparks of Relay, Isle and Glide,
  Isle's camera turn and path finding, and the code entry and volume rows of Isle and
  Glide. Relay's sparks slow down per second instead of per frame, so they look the same
  at every frame rate.

## [0.1.0] - 2026-11-26

### Added

- The VNCE logo (`assets/logo`: SVG and 16 to 512 px PNGs) and a 1280 x 640 banner for
  the repository's social preview, in the dark style of the Variation ecosystem: the
  variation-ui horse in front of a farm, turning from pixels into a smooth drawing,
  generated by `tools/gen-logo`.
- The `window` feature of `vnce`: `vnce::run` opens a game in a native window when built
  with it (`--terminal` or `VNCE_TERMINAL=1` keep the terminal), and in the terminal
  otherwise; `vnce::window` gives full control. Every example runs through
  `vnce::run`; games keep the display method of the window and of the terminal apart in
  their save files.
- GPU pictures in a window without a readback: a process has one GPU device
  (`Gpu::shared`, `Gpu::share`, `Gpu::from_wgpu`, `Gpu::instance`); a window that draws
  with it marks it (`Gpu::set_presenting`, `Gpu::presents`), and
  `RenderTarget::show(gpu, frame, area, canvas)` then hands the texture itself to the
  window (`RenderTarget::image`), else reads it back and draws it. `gpu_cube` and
  `gpu_shader` use it; Glide draws its sky straight into the picture on the GPU and lays
  the meshes over it in a window, with only the instruments drawn on the CPU.
  `ShaderQuad::set_params` passes four `vec4` of the program's own values
  (`globals.params`), and `ExternalImage::premultiplied` marks textures drawn on a
  transparent background.
- `vnce-window` (`vnce_window`): games in a native window. `winit` for the window and
  its events (pumped from the engine's own loop), `wgpu` to draw: every cell in one
  instanced draw from a glyph atlas of the bundled JetBrains Mono (SIL Open Font
  License 1.1, with fake bold and italic); block elements, quadrants, sextants, octants,
  braille and box drawing drawn by code, so pixel modes and borders line up exactly.
  Images are textures uploaded only when they change. Keys with presses and releases,
  the mouse in cells, the close button, resizing and scale factors; F11 / Alt+Enter for
  fullscreen; title, size, icon, font size and vsync options; `VNCE_WINDOW_SCREENSHOT`
  saves a frame as PNG. `vnce_window::run` runs a game in a window; the `hello` example
  tours it.
- `vnce_raster::block_pattern` gives the grid of a quadrant, sextant or octant symbol,
  for renderers that draw them themselves.
- Frames for native windows (`vnce_term`): `Backend::present` receives a finished frame
  (`FrameView`: the cell buffer and the images in drawing order, each marked when it
  changed) and the terminal then writes no escape sequences. `GraphicsMode::Native`
  ("window") shows images in the window's real pixels; `Frame::draw_texture` shows an
  `ExternalImage` (for example a GPU texture) without copying it, when
  `Frame::accepts_textures` says so. `TerminalInfo::native_window` marks such a backend.
  `Event::Closed` (a window's close button) reaches the game, then the runtime quits.
- `vnce_gpu` lighting and fog: `MeshRenderer::set_scene` takes a `MeshScene` with a sun
  and ambient light (`Light`) and distance fog (`Fog`, whose alpha can fade far meshes
  out over a sky behind the image). Vertices with a normal are lit (normals are turned
  into world space with the inverse transpose of the model matrix); vertices without one
  keep their colors, so the default scene draws as before. `Vertex::lit` builds a vertex
  with a normal, `flat_shaded` gives every triangle its own face normal, and `math`
  exposes `sub`, `dot`, `cross` and `normalize`. `gpu_cube` (`L` toggles light and fog)
  and Relay's reactor core use them.
- `glide --bench --window` measures the course in a native window (no frame limit), next
  to the terminal bench; `docs/SHIPPING-GAMES.md` explains releasing a game in a window
  (console, platforms, save files, the font's license).
- `relay` example: the showcase game. Five wings of a dark station show the GPU shader
  and mesh renderer (with CPU fallbacks), every pixel mode next to real pixels and fast /
  exact scaling, synthesized music and a pad puzzle, and the widgets with Unicode text;
  light sprites are added into a layer that multiplies the scene. `--bench` measures it
  without a screen; a smoke test plays it.
- `isle` example: the 2.5D showcase. An isometric island generated from a six-letter code,
  with height levels, stairs, cliffs, forests and beaches; collect seven light crystals
  and light the beacon before night falls. The camera turns in eased quarter turns and
  zooms; the terrain is cached per direction and only tiles in front of moving things are
  drawn again, so trees and cliffs hide what is behind them, with an x-ray outline of the
  hidden player. Click a tile to walk there (A*), with a path preview. Crabs and wisps,
  rain with lightning, cloud shadows, fireflies, foam, the lantern and other lights in a
  multiplied light layer, a minimap, gauges, menus, rebindable keys and a save file; an
  ocean from a GPU shader (`gpu`) or the CPU; sound with `audio`. `--bench` and a smoke
  test that goes through the menus.
- `glide` example: the 3D showcase. Fly a small craft over endless low-poly land
  generated from a six-letter code (seas, beaches, valleys, snowy ridges, trees and
  rocks), built in chunks ahead of the craft. A ring course against the clock with
  checkpoints, or free flight where every ring adds time; bank to turn, dive to gain
  speed, rings give a boost. With `gpu` the meshes are lit and fogged by `MeshRenderer`
  over a `ShaderQuad` sky with clouds, read back pipelined; without a GPU the CPU clips,
  lights, fogs and sorts the triangles at lower detail. The day runs from sunrise towards
  sunset. Chase, cockpit and orbit cameras (mouse drag), photo mode, exhaust trail,
  sparks, speed lines, compass, radar, gauges, a blob shadow; an engine hum that follows
  the speed with `audio`; menus, settings (renderer, MSAA, render resolution,
  upscaling), rebindable keys and a save file. `--bench` and smoke tests.
- `perf` example: full-screen Kitty and Sixel image scenarios (a still picture and a
  moving sprite), timing `draw_image` and the flush separately.
- Initial Cargo workspace with the `vnce` crate (imported as `vnce`).
- Project documentation, license and tooling configuration.
- `vnce-core` (`vnce_core`): geometry (`Position`, `Size`, `Rect`), `Color` with hex/name
  parsing and downsampling to 256 / 16 colors, `Style` and `Modifiers`, `Cell`, and a
  Unicode-aware `Buffer` with wide-character handling and diffing.
- `vnce-term` (`vnce_term`): own ANSI escape sequence writer with minimal SGR updates,
  double-buffered `Terminal` that writes only changed cells in a single write with
  synchronized output, `CrosstermBackend` (raw mode, alternate screen, restore on drop and
  on panic) and an in-memory `TestBackend` that emulates the screen.
- `vnce_term::input`: engine-owned `Event`, `KeyEvent`, `KeyCode`, `KeyModifiers` and
  `MouseEvent` types with `poll(timeout)` and `read()`.
- `Capabilities::detect()`: color depth from `VNCE_COLOR_DEPTH`, `NO_COLOR`, `COLORTERM`,
  `TERM`, `TERM_PROGRAM` and Windows Terminal; synchronized output disabled where
  unsupported.
- `hello` example: styled and Unicode text, truecolor gradient, animation, resize and
  input events.
- `TerminalOptions::keyboard_enhancement` and `Capabilities::key_release_events`: the kitty
  keyboard protocol is enabled where supported so key releases are reported (always
  available on Windows); it is popped again on restore and on panic.
- `vnce-runtime` (`vnce_runtime`): `Game` trait and `run` with fixed-timestep updates,
  configurable frame limit (`FpsLimit::Fixed(1..=1000)` or `Unlimited`, changeable at run
  time), spiral-of-death protection, interpolation `alpha`, measured FPS / UPS, pause,
  `InputState` (held keys with release events or a timeout fallback, case-insensitive
  letters, mouse) and a deterministic `ScriptedDriver` for tests.
- `stars` example: a small game with held-key movement, interpolation, a fading trail and
  live FPS limit changes.
- `vnce-raster` (`vnce_raster`): `Rgba` pixels with `Replace`, `Alpha`, `Add` and
  `Multiply` blending; `Canvas` with clipping, Bresenham and anti-aliased (Wu) lines,
  rectangles, circles, triangles with top-left fill rule and per-vertex gradients, sprite
  blitting (regions, flips, color key, opacity) and text-art sprites.
- Pixel modes (`vnce_raster::PixelMode`): `HalfBlock`, `Quadrant`, `Sextant`, `Octant`,
  `Braille` and `Ascii`, with best two-color reduction per cell, ordered dithering, pixel
  aspect ratios, transparency-aware rendering and `PixelMode::detect` (compatible
  everywhere; `VNCE_PIXEL_MODE` override). Block tables are generated from the Unicode
  character database by `tools/gen-block-tables`.
- PNG loading: `Canvas::from_png` and `Canvas::load_png` (feature `png`, enabled by
  default) for every PNG color type and bit depth.
- `raster` example: plasma (or a PNG given on the command line), gradient triangle,
  anti-aliased cube and ring, bouncing sprite; `M` cycles pixel modes, `D` toggles
  dithering, `--bench` prints conversion timings.
- `PixelMode::available` lists the pixel modes expected to display correctly on the current
  terminal; `PixelMode::detect` always returns one of them.
- Terminal queries (`vnce_term::query`, `Terminal::info`): XTVERSION (name and version),
  Kitty graphics and keyboard protocol support, Sixel support, color registers and maximum
  size, cell and window size in pixels; DA1 marks the end of the answers. Raw input is read
  with `rustix` (Unix) and `windows-sys` (Windows). `TerminalOptions::query_terminal`
  (enabled by default); keyboard enhancement now uses the query answer.
- Graphics protocol encoders (`vnce_raster::protocol`): Kitty (chunked base64 RGBA, ids,
  placement in cells, deletion), Sixel (median-cut palette up to 256 colors, optional
  Floyd–Steinberg dithering, run-length encoding, transparency) and iTerm2 (inline PNG).
  `Canvas::scaled` (bilinear / area averaging with premultiplied alpha) and
  `Canvas::to_png`.
- Images in frames: `Frame::draw_image(area, &canvas)` shows real pixels with Kitty, Sixel
  or iTerm2, or cells with a pixel mode. `GraphicsMode::detect` picks Kitty → Sixel →
  iTerm2 → cells from the terminal's answers (`VNCE_GRAPHICS` override; tmux / screen use
  cells). Unchanged images are not sent again, text under Sixel / iTerm2 images is not
  rewritten, removed images are deleted or their cells redrawn, and Sixel / iTerm2 images
  never touch the last row. `Context::terminal_info`, `Context::graphics_mode` and
  `Context::set_graphics_mode` in the runtime.
- `image` example: shows a PNG (or a generated test image) with the best method; `G` cycles
  through Kitty / Sixel / iTerm2 / cell modes; the status line shows the terminal, its
  protocol support, the cell size and the encoding time and size.
- `vnce-gpu` (`vnce_gpu`, feature `gpu` of `vnce`): GPU rendering with `wgpu` 30.
  `Gpu` connects to a hardware adapter with a software fallback (WARP, llvmpipe);
  `VNCE_GPU_BACKEND` and `VNCE_GPU_POWER` overrides. `RenderTarget` renders offscreen in sRGB
  and reads back into a `Canvas`, immediately or pipelined. `ShaderQuad` turns one WGSL
  `shade` function into a full-screen shader (errors with line numbers); `MeshRenderer`
  draws colored meshes with depth testing and MSAA; `Mat4` for transforms and cameras.
- `Frame::image_pixel_size`, `Frame::image_pixel_aspect` and `Frame::cell_pixels`: the
  exact pixel size and pixel shape an image is shown with, for rendering at the right
  resolution.
- `gpu_shader` (raymarched scene) and `gpu_cube` (3D cubes with anti-aliasing) examples
  with `--bench` timings.
- `vnce-ui` (`vnce_ui`, feature `ui` of `vnce`, on by default): `Widget` /
  `StatefulWidget`, `Layout` with `Length` / `Percentage` / `Ratio` / `Min` / `Max` / `Fill`
  constraints, `Span` / `Line` / `Text` and `Paragraph` (alignment, word wrapping, `…`,
  scrolling), `Block` (five border sets, titles, padding), `Gauge` (1/8-cell precision),
  `List` / `ListState` (menus), `FpsOverlay` (with a sparkline) and `Clear`.
  `Rect::centered` in `vnce_core`.
- `ui` example: a dashboard with a menu, gauges, a pixel chart, scrolling text, a popup
  and an FPS overlay.
- Every crate package contains `LICENSE` and `NOTICE`, and links to the repository and its
  docs.rs page; docs.rs documents all features.
- Randomized robustness tests for buffers, frames on the emulated screen, the terminal
  answer parser, drawing, pixel modes, the graphics protocol encoders, layouts and widgets.
- CI (GitHub Actions) on Windows, Linux and macOS, a Rust 1.87 check, `cargo-deny`
  (`deny.toml`) and a check of the per-crate license files.
- `vnce-game` (`vnce_game`, feature `game` of `vnce`, on by default): `ActionMap` key
  bindings; `Aabb`, `move_and_collide` (through solid tiles, no tunnelling) and
  `SpatialGrid`; `SpriteSheet`, `Animation` (loop, once, ping-pong) and `Animator`;
  `TileMap` (layers, loaded from text) with `Tileset`; `Camera` (follow, smoothing, dead
  zone, bounds, shake, interpolation); `Scene` / `SceneStack` (push, pop, switch, overlays,
  shared data); `Timer` and easing curves.
- `platformer` example: an original platformer with a text level, an animated player,
  coins, a goal, a following camera and title, play, pause and finish scenes.
- `vnce-audio` (`vnce_audio`, feature `audio` of `vnce`, off by default): `Mixer` (32 voices,
  volume, pan, speed, looping, fades, groups, master volume, mute, soft limiter), `Audio`
  playback with `cpal` on any sample format, `Sound` with an own WAV decoder and encoder,
  OGG Vorbis with `lewton` (feature `ogg`), `Synth` sound effects with seeded `Preset`s,
  `note` and `Melody` for tunes.
- `platformer` plays generated sound effects and music with `--features audio`; `sfx`
  example: pick, tweak, hear, see and save sound effects.
- Faster graphics protocols: Kitty images as compressed PNG (`kitty::Options`,
  `transmit_and_place_with`), Sixel encoding about 17 times faster with a palette kept
  across frames (`sixel::Encoder`), and only the changed parts of images sent again
  (Sixel and iTerm2 patches, Kitty tiles).
- Graphics inside tmux and zellij: Sixel when the multiplexer draws it, Kitty in tmux
  through passthrough with Unicode placeholders (`vnce_term::tmux`,
  `kitty::transmit_virtual`, `kitty::placeholder`, `Terminal::set_tmux_passthrough`).
- `lantern` example: an original top-down cave game (generated caves, a lantern light,
  gems, chasing bats, deeper levels) with title, settings (volumes, frame rate, display
  method), pause and game over scenes.
- Sixel `pixel_aspect` (`"2;1`): half-height images with tall rows, used in Windows Terminal
  (`Terminal::set_sixel_tall_pixels`, `VNCE_SIXEL_ASPECT`); elsewhere changed images wait
  a few frames when the terminal falls behind.
- `vnce_game::Rng`: a seeded random generator (xorshift64*) with `below`, `range`, `unit`,
  `chance`, `pick`, `shuffle` and saving / restoring the state; the `lantern` and `stars`
  examples use it instead of their own copies (`stars` now needs the `game` feature).
- `vnce_raster::Font`: bitmap text on a canvas (`Canvas::text`, `Canvas::text_scaled`) with
  a built-in 5×7 font (printable ASCII and the Turkish letters), custom fonts from text
  art and `Font::measure`; `lantern` draws its title and a heads-up display with it.
- Text names for keys and bindings: `KeyCode` and `vnce_game::Binding` implement `Display`
  and `FromStr` (`w`, `Space`, `Esc`, `F5`, `mouse:left`, ...), so controls can be saved.
- `vnce_game::SaveFile`: plain-text `key = value` save files in the user's data folder
  (`data_dir`: `%APPDATA%`, `~/Library/Application Support`, `$XDG_DATA_HOME` or
  `~/.local/share`) with typed values, key bindings and safe writes through a temporary
  file; missing or broken files start empty.
- `lantern` keeps the best score, volumes, frame rate, display method and controls in its
  save file between runs.
- `lantern` controls screen (Settings → Controls): change the key of every action, reset
  one or all to the defaults; keys used twice are marked.
- Tutorial in `docs/tutorial/` (eight chapters, from the first window to sound and
  performance); its code blocks are compiled and run as doc-tests of `vnce`.
- `perf` example: timings of the per-frame work (terminal output, diffing, canvas
  drawing, scaling) without screen output.
- `Buffer::diff_iter` (and the `Diff` iterator): the changed cells without collecting
  them.
- `ansi::move_right` (`CSI n C`); `TestBackend` understands `CSI n C` and `CSI n G`.
- The repository is on GitHub (`https://github.com/hanilr/VNCE`) with CI on Windows,
  Linux and macOS.
- `ScaleQuality` (`Fast`, `Exact`), `Canvas::scaled_with`, `Terminal::scale_quality` /
  `set_scale_quality` and the `VNCE_SCALE_QUALITY` environment variable.

### Changed

- Licensing: `NOTICE` adds a permission to the Apache License 2.0 for games and other
  applications that use vnce as a library: a visible "Made with VNCE" credit is enough,
  and `NOTICE` and the license text do not have to ship with them. Redistributing vnce
  itself still keeps `NOTICE`. The README and the shipping guide explain it.
- `Gpu::new` returns the process's GPU when there already is one (one device for the
  game and its window). In a native window, images are drawn under the cells: text,
  menus and popups stay visible over a picture, and cells with the default background let
  it through.
- **Breaking:** `Event` has a `Closed` variant, `GraphicsMode` a `Native` variant and
  `TerminalInfo` a `native_window` field; exhaustive matches and struct literals must
  add them.
- **Breaking:** `vnce_gpu::Vertex` has a `normal` field (between `position` and `color`)
  and `MeshDraw` a `model` matrix (model to world space, for light and fog). Code that
  builds them as struct literals must add the field; `Vertex::new` (unlit) still works and
  `MeshDraw::new(mesh, view_projection, model)` fills both transforms.
- Images with graphics protocols are cheaper every frame (Phase 15): `Frame::draw_image`
  compares the image with the one on the screen instead of hashing it, copies changed
  images into reused memory, and Sixel images that already fit their cells are not
  copied. Relay's `render` with Kitty or Sixel dropped from about 9 ms to 1 ms per frame
  (whole frame: Kitty 15.1 → 6.8 ms, Sixel 23.3 → 13.8 ms).
- `Canvas` implements `Clone::clone_from` by copying into its existing pixel memory.
- Faster per-frame work (Phase 12, measured with the `perf` example): a full-screen
  truecolor frame is written twice as fast, an empty frame or a mostly unchanged text
  screen 2.5 times as fast; cell widths are cached, diffing does not allocate and escape
  sequences are written without `write!`. Downsampling to 256 colors uses a table.
- The terminal moves the cursor with `CSI n C` for jumps on the same row (9 % fewer bytes
  for scattered changes).
- Canvas: spans and blits are drawn row by row (opaque rectangles 11 times faster, blits
  1.5 times), triangles search the ends of each row (1.6 times faster). The same pixels
  are drawn as before.
- `Canvas::scaled` uses two passes on several threads (4 times faster when enlarging to
  1600 × 880); channels can differ by one from before, which `ScaleQuality::Exact` keeps.
- Windows: `input::poll` (and so the game loop) ends its wait within about a millisecond
  instead of on the system timer's 15.6 ms steps, so frames keep an even pace.
- `Context::quit`, `set_paused`, `set_fps_limit`, `set_update_rate` and
  `set_graphics_mode` take `&self`, so they can be called while the input from
  `Context::input` is still borrowed. `Context` is no longer `Sync`.
- `lantern`: the cave floor uses four randomly placed tile variants (specks, a pebble, a
  crack) instead of one repeating tile.
- Minimum supported Rust version raised from 1.85 to 1.87 (required by `wgpu` 30).

### Fixed

- `relay`: going back to the title from the pause menu no longer leaves the station on
  the scene stack (a `Transition::Switch` from the menu replaced only the menu, so every
  game played added a scene). The menu now asks the station to switch.
- `cargo test --no-default-features` no longer fails on the tutorial: its doc-tests are
  compiled only with the `game` and `ui` features.
- The core robustness test builds with Rust 1.87 again, and the `input::poll` timing test
  no longer depends on how precisely the machine sleeps (it failed on macOS CI).
- `hello` example: frames are paced by the clock; input events (for example mouse
  movement) no longer trigger extra frames and speed up the animation.
- `raster` example: `M` only cycles through available modes. Octant mode showed question
  marks because almost no font contains the Unicode 16 octant characters; it is now only
  reachable with `Shift+M` / `--all-modes`, with a warning on the status line.
- `TestBackend` no longer loops forever on escape sequences other than CSI.
- Terminal queries: an unterminated APC, DCS or OSC answer (or a broken CSI) no longer
  hides the answers after it; an `ESC` inside a sequence cancels it, as in xterm.
- The raster robustness tests build without the `png` feature.

[Unreleased]: https://github.com/hanilr/VNCE/compare/v1.0.1...HEAD
[1.0.1]: https://github.com/hanilr/VNCE/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/hanilr/VNCE/compare/v0.6.0...v1.0.0
[0.6.0]: https://github.com/hanilr/VNCE/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/hanilr/VNCE/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/hanilr/VNCE/compare/v0.4.2...v0.5.0
[0.4.2]: https://github.com/hanilr/VNCE/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/hanilr/VNCE/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/hanilr/VNCE/compare/v0.3.2...v0.4.0
[0.3.2]: https://github.com/hanilr/VNCE/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/hanilr/VNCE/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/hanilr/VNCE/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/hanilr/VNCE/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/hanilr/VNCE/releases/tag/v0.1.0
