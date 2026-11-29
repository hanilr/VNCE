# 11. A game in a window

A terminal is a fine place to make and share a game, but players expect a program they
can start with a double click. The `window` feature runs the same game in its own
window: cells are drawn on the GPU with a bundled font, pictures appear in the window's
real pixels, and the game code stays the same.

```toml
[dependencies]
vnce = { version = "0.5", features = ["window"] }   # add "gpu", "audio" as needed
```

## Starting

Every chapter so far started the game with `vnce::run`. Built without the `window`
feature it runs in the terminal; built with it, it opens a window. `--terminal` on the
command line (or `VNCE_TERMINAL=1`) keeps the terminal, so one build serves both while
you develop:

```sh
cargo run --release --features vnce/window                # the window
cargo run --release --features vnce/window -- --terminal  # the terminal
```

For a title, a size, a font size or fullscreen at start, open the window yourself:

```rust,no_run
use vnce::vnce_runtime::{Context, Game, RunConfig};
use vnce::vnce_term::Frame;
use vnce::vnce_window::{WindowOptions, WindowSize};

struct Hello;

impl Game for Hello {
    fn update(&mut self, _ctx: &mut Context) {}

    fn render(&mut self, _ctx: &Context, frame: &mut Frame<'_>) {
        frame
            .buffer_mut()
            .set_string(1, 1, "Hello from a window!", vnce::vnce_core::Style::new());
    }
}

let mut options = WindowOptions::titled("Hello");
options.size = WindowSize::Cells(100, 34); // or WindowSize::Pixels(1280, 720)
options.font_size = 18.0; // logical pixels; the screen's scale is applied
vnce::vnce_window::run(&mut Hello, RunConfig::default(), &options)?;
# Ok::<(), vnce::vnce_runtime::RunError>(())
```

`vnce_window::run` must be called on the main thread (macOS requires it).

## What changes in a window

- **Pictures** use `GraphicsMode::Native`: `frame.draw_image` shows them in real pixels,
  drawn under the cells, so text and menus stay on top. `frame.image_pixel_size(area)` is
  the area in physical pixels, so render your picture at that size for a sharp result.
  GPU pictures (`RenderTarget::show`, chapter 9) are shown without a readback.
- **Keys** come with presses and releases on every system, so held keys and key
  combinations always work. F11 and Alt+Enter switch fullscreen; the game does not see
  them.
- **Closing** the window sends `Event::Closed` before the loop ends: the moment to save.
- **The mouse** always has pixel positions, the side buttons and smooth scrolling
  (chapter 2), and the pointer can be grabbed for mouse look (chapter 12).
- **Gamepads** work (chapter 12); terminals cannot read them.
- **Text** in any language shows: symbols the bundled font lacks come from the fonts of
  the system (chapter 13).

`ctx.is_windowed()` tells which case a game is in, for example to show window settings
only in a window.

## Window settings

The window does what the game asks from the next frame on. A settings screen reads
`ctx.window_state()` (`None` in a terminal) and changes it:

```rust,no_run
use vnce::vnce_runtime::Context;

fn window_settings(ctx: &Context) {
    let Some(state) = ctx.window_state() else {
        return; // a terminal: no window settings
    };
    ctx.set_fullscreen(!state.fullscreen);
    ctx.set_vsync(true); // no tearing; false shows frames as fast as the frame limit allows
    ctx.set_smooth_scaling(false); // sharp pixels for pixel art, true for smooth pictures
    ctx.set_cursor_visible(false); // hide the cursor over the game
    ctx.set_title("My game: level 2");
}
```

The settings take effect at once; keep the player's choices in the save file (chapter 6).
Isle and Glide show these rows in their settings menus when they run in a window; they
and Relay keep the display method chosen in a terminal apart from the window's.

## An icon

The window shows the VNCE icon until the game gives its own:

```rust,no_run
use vnce::vnce_raster::Canvas;
use vnce::vnce_window::WindowOptions;

let mut options = WindowOptions::titled("My game");
options.icon = Some(Canvas::load_png("icon.png")?); // 32 × 32 or 48 × 48 works best
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Pictures for a store page

`VNCE_WINDOW_SCREENSHOT=shot.png` saves frame 30 of the window as a PNG
(`VNCE_WINDOW_SCREENSHOT_FRAME` picks another frame). The pictures of the showcases on
the [front page](../index.md) were made this way.

## Shipping

What else a release needs (hiding the console on Windows, building for each system, the
icon of the program file, shipping assets, licenses) is in
[Shipping a game](../SHIPPING-GAMES.md).

Next: [Gamepads and mouse look](12-gamepads-and-mouse-look.md).
