# Shipping a game

A vnce game runs in a terminal for development and sharing, and in its own window for a
release: a program that starts with a double click, like any other game (for example on
Steam or itch.io). The game code is the same; only the build differs.

## 1. Run through `vnce::run`

Start the game with `vnce::run(&mut game, config)` instead of `vnce_runtime::run`. Built
without the `window` feature it runs in the terminal; built with it, it opens a window:

```toml
[dependencies]
vnce = { version = "0.5", features = ["window"] }   # add "gpu", "audio" as needed
```

```sh
cargo run --release                 # the window
cargo run --release -- --terminal   # the same build in the terminal (or VNCE_TERMINAL=1)
```

For more control (title, size in cells or pixels, font size, fullscreen at start, icon,
vsync) call `vnce::vnce_window::run(&mut game, config, &options)` with
`vnce_window::WindowOptions`.

In the window, F11 and Alt+Enter switch fullscreen, keys are reported with presses and
releases, and the close button sends `Event::Closed` to the game before the loop ends (a
good moment to save). Images are drawn under the cells, so menus stay visible over the
game's picture. With the `gpu` feature, `RenderTarget::show` hands GPU pictures to the
window without reading them back.

## 2. Hide the console on Windows

A Windows program opens a console window unless it is built for the Windows subsystem.
Add this to the top of the game's `main.rs`, so only window builds lose the console:

```rust,ignore
#![cfg_attr(feature = "window", windows_subsystem = "windows")]
```

(with a `window` feature in the game's own `Cargo.toml` that enables `vnce/window`).
Printed output is then not visible; write logs to a file instead.

## 3. Build for each platform

```sh
cargo build --release --features window
```

- **Windows:** ship the `.exe` (and any assets). An icon for the file itself needs a
  resource compiler step in the game's `build.rs` (see "Icons" below); the window and
  taskbar icon come from `WindowOptions::icon`.
- **macOS:** wrap the binary in an app bundle (`Game.app/Contents/MacOS/game` with an
  `Info.plist`), for example with `cargo bundle`. Build on a Mac (or in CI) for Apple
  silicon and Intel.
- **Linux:** ship the binary in a tarball or an AppImage. The window works on X11 and
  Wayland; the system needs `libxkbcommon` and the usual graphics drivers (Vulkan or
  OpenGL). Building needs the udev development files for the gamepads (`libudev-dev` on
  Debian / Ubuntu, `systemd-devel` on Fedora); a game without gamepads can turn them off
  with `vnce-window`'s `gamepad` feature.

The GPU drivers are found at run time (Vulkan, DX12, Metal or OpenGL); without a GPU,
games with a CPU renderer still run.

### Phones and tablets

- **Android:** the game is a library that Android's `NativeActivity` loads; instead of
  `main`, it has an `android_main` that calls `vnce::android::run`:

  ```rust,ignore
  #[unsafe(no_mangle)]
  fn android_main(app: vnce::android::AndroidApp) {
      let _ = vnce::android::run(app, &mut MyGame::new(), vnce::vnce_runtime::RunConfig::default());
  }
  ```

  The game fills the screen; rotating the phone is a resize; save files go to the app's
  own folder; nothing is drawn while the app is in the background. The first finger acts
  as the left mouse button, so menus and click-to-move work by touch, and
  `vnce_ui::TouchControls` draws a d-pad and buttons that act as a gamepad (chapter 12's
  bindings work unchanged). [`mobile/android`](../mobile/android) is a complete app to
  start from: the game in Rust, a small Gradle project, and how to build the APK with
  `cargo-ndk` (the CI builds it too). Notches and rounded corners are not reported yet
  (`winit` 0.30 has no safe-area API): keep important things away from the edges.
- **iOS:** the engine compiles for iOS, but a window cannot be opened there yet (iOS needs
  an event loop that never returns).

### Icons

A window shows the VNCE icon (a white V with a red, a green and a blue pixel) until the
game sets its own with `WindowOptions::icon`; `vnce_window::vnce_icon` gives the same
picture. Windows and X11 show it in the title bar and the taskbar. The files of the
icon and the logo are in [`assets/logo`](../assets/logo): `vnce-icon-{16,24,32,48}.png`,
`vnce-logo-{64,256,512}.png` and `vnce-icon.ico` (16 to 256 pixels). Use them, or your
own pictures at the same sizes. A game in a terminal has no icon of its own: the
terminal's shows.

- **Windows, the `.exe` file:** a library cannot change it; the game's `build.rs`
  compiles the icon into the program, for example with `winresource` (it needs the
  Windows SDK's resource compiler, installed with the MSVC build tools):

  ```toml
  [build-dependencies]
  winresource = "0.1"
  ```

  ```rust,ignore
  // build.rs
  fn main() {
      if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
          let mut resource = winresource::WindowsResource::new();
          resource.set_icon("vnce-icon.ico"); // or your own .ico
          resource.compile().expect("the icon is compiled into the program");
      }
  }
  ```

- **macOS:** the window takes the app bundle's icon. Put the PNGs in a `Game.iconset`
  folder as `icon_16x16.png`, `icon_32x32.png`, `icon_256x256.png` and
  `icon_512x512.png` (and the `@2x` sizes if you have them), run
  `iconutil -c icns Game.iconset`, copy `Game.icns` into `Game.app/Contents/Resources`
  and name it in the `Info.plist` (`CFBundleIconFile`).
- **Linux:** Wayland takes the icon from the game's `.desktop` file (X11 shows the window
  icon too). Install a PNG as `~/.local/share/icons/hicolor/48x48/apps/game.png` (and
  `256x256`) and point a `game.desktop` file in `~/.local/share/applications` at it with
  `Icon=game`.

## 4. Assets

Load pictures, sounds and levels through `vnce_assets` and choose how they travel with the
game; the game code stays the same:

- **A pack next to the game:** `Assets::discover("assets")` reads the folder `assets`
  while the game is developed and `assets.pack` next to the executable once it is
  shipped. Write the pack with `PackWriter` (or `cargo run --example pack -- assets
  assets.pack` in the vnce repository) and ship it beside the `.exe`, inside the app
  bundle's `MacOS` folder or in the tarball.
- **In the binary:** one file to ship. Add `vnce-assets` to `[build-dependencies]`, call
  `vnce_assets::build::embed_folder("assets")` in `build.rs` and open the assets with
  `vnce_assets::embed!()`. Large assets make every build slower; prefer a pack for big
  games.

`VNCE_ASSETS=<folder or pack>` points a built game at other assets, for example to try a
pack before shipping it. Hot reload is on in debug builds only, so a release never looks
at the disk again after loading an asset.

## 5. Controllers and window settings

In a window, gamepads work out of the box (`gilrs`: XInput and Windows.Gaming.Input on
Windows, evdev on Linux, macOS game controllers). They arrive as `Event::Gamepad`, and
`ActionMap` binds their buttons and stick directions like keys:

```rust
use vnce::vnce_game::{ActionMap, Binding};
use vnce::vnce_term::{GamepadAxis, GamepadButton, KeyCode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Left,
    Right,
    Jump,
}

let controls = ActionMap::new()
    .bind(Action::Left, KeyCode::Left)
    .bind(Action::Left, GamepadButton::DPadLeft)
    .bind(Action::Left, Binding::stick(GamepadAxis::LeftX, false))
    .bind(Action::Right, KeyCode::Right)
    .bind(Action::Right, GamepadButton::DPadRight)
    .bind(Action::Right, Binding::stick(GamepadAxis::LeftX, true))
    .bind(Action::Jump, ' ')
    .bind(Action::Jump, GamepadButton::South);
// `controls.axis(Action::Left, Action::Right, ctx.input())` is smooth with a stick.
assert_eq!(controls.bindings(Action::Jump).count(), 2);
```

- Buttons are named by position (`South` is A on Xbox pads and Cross on Sony pads); show
  the player names that fit, or both.
- A controls screen should rebind with `ActionMap::rebind_device` (keys and pad buttons
  separately) and load saved controls with `replace_bindings`, so an old save file keeps
  the default pad buttons. The examples' controls screens take a key or a pad button.
- `ctx.rumble(strength, duration)` rumbles the pads that can.
- On Windows, the Switch Pro Controller, Joy-Cons and third-party pads in their "Switch"
  mode are ignored: without Nintendo's handshake they send made-up presses. Tell players
  to use such pads in their XInput mode (many have a mode switch or a button
  combination) or through Steam Input.

Settings screens can offer the window's switches: `ctx.set_fullscreen`,
`ctx.set_vsync`, `ctx.set_cursor_visible` (hide it while playing with a pad or the keys),
`ctx.set_smooth_scaling` and `ctx.set_title`; `ctx.window_state()` says what the window
does (`None` in a terminal, where these requests are ignored). Save fullscreen and vsync
and restore them at start, as Isle and Glide do.

## 6. Save files and settings

`SaveFile::open("game")` stores settings and progress in the user's data folder
(`%APPDATA%\game`, `~/Library/Application Support/game`, `~/.local/share/game`). Store
the display method under a key of its own for the window (see the examples'
`display_key`), so a terminal's choice does not carry over to the window.

## 7. Licenses

For the engine itself, a credit that players can see is enough: say that the game was
made with VNCE (for example "Made with VNCE" in the credits, on the title screen, on the
store page or in the documentation). The additional permission in `NOTICE` allows this;
the engine's `LICENSE` and `NOTICE` may still be shipped, but they do not have to be.
This covers only vnce: the libraries it depends on keep their own licenses, and their
notices belong in the game's third-party licenses (for example with `cargo about`).
A game built with the `window` feature also contains the JetBrains Mono font: include
`crates/vnce-window/fonts/OFL.txt` (SIL Open Font License 1.1). The font may be shipped
and sold with the game; it may not be sold on its own.

## 8. Check before releasing

- Run the game in a window at several sizes and in fullscreen, on each platform, with
  the keyboard and with a controller.
- `VNCE_WINDOW_SCREENSHOT=shot.png` saves a frame (frame 30, or
  `VNCE_WINDOW_SCREENSHOT_FRAME`) for store pages.
- The examples show the patterns: `cargo run --release --example glide --features
  gpu,window,audio`.
