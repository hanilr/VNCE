//! The window: `winit` for the window and its events, a `wgpu` surface to draw on, and
//! the engine's [`Backend`] and [`Driver`] on top of them.
//!
//! The driver pumps `winit`'s event loop from the engine's own game loop
//! (`pump_app_events`), so the runtime's loop, timing and fixed updates stay as they are.
//! iOS has no `pump_app_events` (its loop never returns), so windows are not opened there
//! yet; Android pumps like the desktop and drops the GPU surface while the app is in the
//! background.

// On iOS the window is not opened yet, so most of this module is unused there.
#![cfg_attr(target_os = "ios", allow(dead_code, unused_imports))]

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use vnce_core::{Position, Size};
use vnce_raster::{Canvas, Rgba};
use vnce_runtime::Driver;
use vnce_term::input::{MouseButton, MouseEvent, MouseEventKind};
use vnce_term::{
    Backend, CursorIcon, Event, FrameView, ImeEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
    TerminalInfo, TerminalOptions, WindowRequest, WindowState,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, Ime, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{ModifiersState, PhysicalKey};
#[cfg(not(target_os = "ios"))]
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::{CursorGrabMode, Fullscreen, Icon, Window, WindowId};

use crate::gamepad::Gamepads;
use crate::keys;
use crate::renderer::{Layout, Renderer};

/// The VNCE icon at 16 and 48 pixels, drawn sharp at each size by `tools/gen-logo` (CI
/// checks that these copies match `assets/logo`).
const ICON_16: &[u8] = include_bytes!("../icons/vnce-icon-16.png");
const ICON_48: &[u8] = include_bytes!("../icons/vnce-icon-48.png");

/// The VNCE icon, the default window icon: a white V with a red, a green and a blue
/// pixel on a dark badge, drawn for small sizes. `size` 24 or less gives the 16-pixel
/// picture, larger the 48-pixel one.
///
/// # Panics
///
/// Never: the pictures are part of the crate and tested.
#[must_use]
pub fn vnce_icon(size: u32) -> Canvas {
    let bytes = if size <= 24 { ICON_16 } else { ICON_48 };
    Canvas::from_png(bytes).expect("the bundled icon is a valid PNG")
}

/// The `winit` cursor for an engine cursor shape.
fn cursor_icon(icon: CursorIcon) -> winit::window::CursorIcon {
    use winit::window::CursorIcon as Winit;
    match icon {
        CursorIcon::Pointer => Winit::Pointer,
        CursorIcon::Text => Winit::Text,
        CursorIcon::Crosshair => Winit::Crosshair,
        CursorIcon::Grab => Winit::Grab,
        CursorIcon::Grabbing => Winit::Grabbing,
        CursorIcon::Move => Winit::Move,
        CursorIcon::NotAllowed => Winit::NotAllowed,
        CursorIcon::Wait => Winit::Wait,
        CursorIcon::ResizeHorizontal => Winit::EwResize,
        CursorIcon::ResizeVertical => Winit::NsResize,
        // The default arrow, and shapes added later.
        _ => Winit::Default,
    }
}

/// A winit icon from a canvas.
fn winit_icon(canvas: &Canvas) -> Option<Icon> {
    let rgba: Vec<u8> = canvas
        .pixels()
        .iter()
        .flat_map(|p| [p.r, p.g, p.b, p.a])
        .collect();
    Icon::from_rgba(rgba, canvas.width(), canvas.height()).ok()
}

/// Sets the window's icons: the game's own, or the VNCE icon (on Windows the small picture
/// for the title bar and the large one for the taskbar).
fn with_icons(
    attributes: winit::window::WindowAttributes,
    icon: Option<&Canvas>,
) -> winit::window::WindowAttributes {
    if let Some(icon) = icon {
        return attributes.with_window_icon(winit_icon(icon));
    }
    #[cfg(windows)]
    {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes
            .with_window_icon(winit_icon(&vnce_icon(16)))
            .with_taskbar_icon(winit_icon(&vnce_icon(48)))
    }
    #[cfg(not(windows))]
    {
        attributes.with_window_icon(winit_icon(&vnce_icon(48)))
    }
}

/// The size a window opens with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WindowSize {
    /// Columns and rows of cells.
    Cells(u16, u16),
    /// Pixels (logical: they are multiplied by the screen's scale factor).
    Pixels(u32, u32),
}

/// How the window looks and opens.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct WindowOptions {
    /// The title bar.
    pub title: String,
    /// The size it opens with.
    pub size: WindowSize,
    /// Font size in logical pixels (multiplied by the screen's scale factor).
    pub font_size: f32,
    /// Start in (borderless) fullscreen. F11 and Alt+Enter switch at any time.
    pub fullscreen: bool,
    /// The window and taskbar icon (RGBA). `None` shows the VNCE icon (a white V with a
    /// red, a green and a blue pixel; see [`vnce_icon`]). Windows and X11 show it; macOS
    /// takes the icon of the app bundle and Wayland that of the `.desktop` file instead.
    pub icon: Option<Canvas>,
    /// Wait for the screen's refresh before showing a frame (no tearing). Without it
    /// frames are shown at once, as fast as the game's frame limit allows.
    pub vsync: bool,
    /// Save a picture of the window's contents (PNG) at this frame (counted from 1).
    /// `VNCE_WINDOW_SCREENSHOT=file.png` sets it from outside (with
    /// `VNCE_WINDOW_SCREENSHOT_FRAME`, default 30).
    pub screenshot: Option<(PathBuf, u64)>,
}

/// Builder methods: `WindowOptions::default().with_...(...)`.
impl WindowOptions {
    /// Sets [`title`](Self::title).
    #[must_use]
    pub fn with_title(mut self, title: String) -> Self {
        self.title = title;
        self
    }

    /// Sets [`size`](Self::size).
    #[must_use]
    pub fn with_size(mut self, size: WindowSize) -> Self {
        self.size = size;
        self
    }

    /// Sets [`font_size`](Self::font_size).
    #[must_use]
    pub fn with_font_size(mut self, font_size: f32) -> Self {
        self.font_size = font_size;
        self
    }

    /// Sets [`fullscreen`](Self::fullscreen).
    #[must_use]
    pub fn with_fullscreen(mut self, fullscreen: bool) -> Self {
        self.fullscreen = fullscreen;
        self
    }

    /// Sets [`icon`](Self::icon).
    #[must_use]
    pub fn with_icon(mut self, icon: Option<Canvas>) -> Self {
        self.icon = icon;
        self
    }

    /// Sets [`vsync`](Self::vsync).
    #[must_use]
    pub fn with_vsync(mut self, vsync: bool) -> Self {
        self.vsync = vsync;
        self
    }

    /// Sets [`screenshot`](Self::screenshot).
    #[must_use]
    pub fn with_screenshot(mut self, screenshot: Option<(PathBuf, u64)>) -> Self {
        self.screenshot = screenshot;
        self
    }
}

impl Default for WindowOptions {
    fn default() -> Self {
        Self {
            title: "vnce".to_owned(),
            size: WindowSize::Cells(120, 40),
            font_size: 16.0,
            fullscreen: false,
            icon: None,
            vsync: true,
            screenshot: std::env::var_os("VNCE_WINDOW_SCREENSHOT").map(|path| {
                let frame = std::env::var("VNCE_WINDOW_SCREENSHOT_FRAME")
                    .ok()
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(30);
                (PathBuf::from(path), frame)
            }),
        }
    }
}

impl WindowOptions {
    /// Options with this title.
    #[must_use]
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }
}

/// What the backend and the driver share: the window, its surface and renderer, and the
/// events waiting for the game.
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent switches of the window and the mouse"
)]
struct State {
    window: Arc<Window>,
    /// The `wgpu` instance, to make the surface again after the app comes back from the
    /// background (Android destroys it there).
    instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    /// Set while the app is in the background: nothing is drawn.
    suspended: bool,
    config: wgpu::SurfaceConfiguration,
    view_format: wgpu::TextureFormat,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    font_size: f32,
    /// The font size in physical pixels now.
    font_px: f32,
    /// The grid of cells and where it lies in the window.
    grid: (u16, u16),
    layout: Layout,
    events: VecDeque<Event>,
    modifiers: ModifiersState,
    /// The keys sent for each physical key held down, so its release releases them (the
    /// characters a press typed can differ from the key, as `é` from a dead key and `e`).
    held: HashMap<PhysicalKey, Vec<KeyCode>>,
    /// The cell of the input method's candidate window while it is on.
    ime: Option<Position>,
    /// The mouse in cells and in pixels of the grid, and the buttons held (in the order of
    /// [`MouseButton::ALL`]).
    mouse: Option<(u16, u16)>,
    pointer: Option<(u32, u32)>,
    buttons: [bool; 5],
    /// Whether the game grabbed the pointer (raw motion is then reported).
    grabbed: bool,
    /// The finger that acts as the left mouse button on phones.
    primary_touch: Option<u64>,
    /// Frames shown so far, and a picture to save of one of them (see
    /// [`WindowOptions::screenshot`]).
    presented: u64,
    screenshot: Option<(PathBuf, u64)>,
    /// The gamepads (none without the `gamepad` feature).
    pads: Gamepads,
    /// What the game asked for (see [`WindowRequest`]).
    cursor_visible: bool,
    vsync: bool,
    smooth_scaling: bool,
    /// The present modes the surface supports, to switch vsync.
    present_modes: Vec<wgpu::PresentMode>,
}

impl State {
    /// Fits the surface and the grid to the window's size and scale; returns whether the
    /// grid changed.
    fn resize(&mut self) -> bool {
        let size = self.window.inner_size();
        let scale = self.window.scale_factor() as f32;
        let px = (self.font_size * scale).round();
        if (px - self.font_px).abs() > 0.5 {
            self.font_px = px;
            self.renderer.set_font_px(px);
        }
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
        let (grid, layout) = self
            .renderer
            .layout((self.config.width, self.config.height));
        self.layout = layout;
        let changed = grid != self.grid;
        self.grid = grid;
        changed
    }

    /// A pixel position of the window in pixels of the grid (from its top left corner).
    fn grid_pixel(&self, x: f64, y: f64) -> (u32, u32) {
        let at = |v: f64, offset: u32| (v - f64::from(offset)).max(0.0) as u32;
        (at(x, self.layout.offset.0), at(y, self.layout.offset.1))
    }

    /// The cell under a pixel position.
    fn cell_at(&self, x: f64, y: f64) -> (u16, u16) {
        let column =
            ((x - f64::from(self.layout.offset.0)) / f64::from(self.layout.cell.0)).floor();
        let row = ((y - f64::from(self.layout.offset.1)) / f64::from(self.layout.cell.1)).floor();
        let clamp = |v: f64, max: u16| v.clamp(0.0, f64::from(max.saturating_sub(1))) as u16;
        (clamp(column, self.grid.0), clamp(row, self.grid.1))
    }

    /// The present mode for `vsync`: wait for the refresh, or show frames at once
    /// (mailbox where available, so a frame never waits for the screen either).
    fn present_mode(vsync: bool, modes: &[wgpu::PresentMode]) -> wgpu::PresentMode {
        if vsync {
            wgpu::PresentMode::AutoVsync
        } else if modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoNoVsync
        }
    }

    /// Turns the input method on at the cell `position` or off. It is switched only when
    /// that changes (switching it on again can drop the text being composed), and the
    /// candidate window is moved only when the cell changes.
    fn set_ime(&mut self, position: Option<Position>) {
        if self.ime.is_some() != position.is_some() {
            self.window.set_ime_allowed(position.is_some());
        }
        if let Some(cell) = position.filter(|&p| self.ime != Some(p)) {
            let (cw, ch) = self.layout.cell;
            let x = self.layout.offset.0 + u32::from(cell.x) * cw;
            let y = self.layout.offset.1 + u32::from(cell.y) * ch;
            self.window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(x, y),
                winit::dpi::PhysicalSize::new(cw, ch),
            );
        }
        self.ime = position;
    }

    /// Carries out a game's request.
    fn request(&mut self, request: &WindowRequest) {
        match request {
            WindowRequest::Fullscreen(on) => self
                .window
                .set_fullscreen(on.then_some(Fullscreen::Borderless(None))),
            WindowRequest::CursorVisible(on) => {
                self.cursor_visible = *on;
                self.window.set_cursor_visible(*on);
            }
            WindowRequest::Title(title) => self.window.set_title(title),
            WindowRequest::Vsync(on) => {
                if self.vsync != *on {
                    self.vsync = *on;
                    self.config.present_mode = Self::present_mode(*on, &self.present_modes);
                    self.surface.configure(&self.device, &self.config);
                }
            }
            WindowRequest::SmoothScaling(on) => {
                self.smooth_scaling = *on;
                self.renderer.set_smooth(*on);
            }
            WindowRequest::Rumble { strength, duration } => {
                self.pads.rumble(*strength, *duration);
            }
            WindowRequest::Ime(position) => self.set_ime(*position),
            WindowRequest::CursorIcon(icon) => self.window.set_cursor(cursor_icon(*icon)),
            WindowRequest::CursorGrab(grab) => {
                let result = if *grab {
                    // Locked where the system allows it (Wayland, macOS, Windows' newer
                    // versions), else kept inside the window.
                    self.window
                        .set_cursor_grab(CursorGrabMode::Locked)
                        .or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined))
                } else {
                    self.window.set_cursor_grab(CursorGrabMode::None)
                };
                self.grabbed = *grab && result.is_ok();
            }
            // Later kinds of requests are not known to this window.
            _ => {}
        }
    }

    fn window_state(&self) -> WindowState {
        WindowState::default()
            .with_fullscreen(self.window.fullscreen().is_some())
            .with_cursor_visible(self.cursor_visible)
            .with_vsync(self.vsync)
            .with_smooth_scaling(self.smooth_scaling)
    }

    fn toggle_fullscreen(&self) {
        let full = self.window.fullscreen().is_some();
        self.window
            .set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
    }

    fn mouse_event(&mut self, kind: MouseEventKind) {
        if let Some((column, row)) = self.mouse {
            let event = MouseEvent::new(kind, column, row, keys::modifiers(self.modifiers));
            self.events.push_back(Event::Mouse(match self.pointer {
                Some((x, y)) => event.with_pixel(x, y),
                None => event,
            }));
        }
    }

    /// Raw motion of the mouse (only while the pointer is grabbed, for mouse look).
    fn device_event(&mut self, event: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = *event {
            if self.grabbed {
                let round =
                    |v: f64| v.round().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
                self.mouse_event(MouseEventKind::Motion {
                    x: round(x),
                    y: round(y),
                });
            }
        }
    }

    /// A finger touched, moved or left the screen. With `emulate_mouse` (phones, which
    /// have no mouse) the first finger also presses, drags and releases the left button.
    fn touch(&mut self, touch: &winit::event::Touch, emulate_mouse: bool) {
        use vnce_term::{TouchEvent, TouchPhase};
        use winit::event::TouchPhase as Phase;

        let (x, y) = (touch.location.x, touch.location.y);
        let pixel = self.grid_pixel(x, y);
        let (column, row) = self.cell_at(x, y);
        let phase = match touch.phase {
            Phase::Started => TouchPhase::Started,
            Phase::Moved => TouchPhase::Moved,
            Phase::Ended => TouchPhase::Ended,
            Phase::Cancelled => TouchPhase::Cancelled,
        };
        self.events.push_back(Event::Touch(TouchEvent::new(
            touch.id, phase, column, row, pixel,
        )));
        if !emulate_mouse {
            return;
        }
        let primary = self.primary_touch == Some(touch.id);
        let kind = match phase {
            TouchPhase::Started if self.primary_touch.is_none() => {
                self.primary_touch = Some(touch.id);
                self.mouse = Some((column, row));
                self.pointer = Some(pixel);
                self.mouse_event(MouseEventKind::Moved);
                self.buttons[MouseButton::Left.index()] = true;
                MouseEventKind::Down(MouseButton::Left)
            }
            TouchPhase::Moved if primary => MouseEventKind::Drag(MouseButton::Left),
            TouchPhase::Ended | TouchPhase::Cancelled if primary => {
                self.primary_touch = None;
                self.buttons[MouseButton::Left.index()] = false;
                MouseEventKind::Up(MouseButton::Left)
            }
            _ => return,
        };
        self.mouse = Some((column, row));
        self.pointer = Some(pixel);
        self.mouse_event(kind);
    }

    /// A mouse button pressed or released.
    fn mouse_button(&mut self, state: ElementState, button: winit::event::MouseButton) {
        let button = match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Right => MouseButton::Right,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            winit::event::MouseButton::Back => MouseButton::Back,
            winit::event::MouseButton::Forward => MouseButton::Forward,
            winit::event::MouseButton::Other(_) => return,
        };
        let pressed = state == ElementState::Pressed;
        self.buttons[button.index()] = pressed;
        self.mouse_event(if pressed {
            MouseEventKind::Down(button)
        } else {
            MouseEventKind::Up(button)
        });
    }

    /// The wheel or a touchpad scrolled.
    fn wheel(&mut self, delta: MouseScrollDelta) {
        // winit: positive moves the content right and down, so the view scrolls
        // left and up; the engine counts right and down as positive.
        let (x, y) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (f64::from(-x), f64::from(-y)),
            MouseScrollDelta::PixelDelta(p) => (
                -p.x / f64::from(self.layout.cell.0.max(1)),
                -p.y / f64::from(self.layout.cell.1.max(1)),
            ),
        };
        let whole = |v: f64| v.fract() == 0.0 && v.abs() <= 10.0;
        if whole(x) && whole(y) {
            // Wheel clicks: whole steps, as terminals send them.
            let steps = [
                (y, MouseEventKind::ScrollDown, MouseEventKind::ScrollUp),
                (x, MouseEventKind::ScrollRight, MouseEventKind::ScrollLeft),
            ];
            for (amount, forward, back) in steps {
                let kind = if amount > 0.0 { forward } else { back };
                for _ in 0..amount.abs() as u32 {
                    self.mouse_event(kind);
                }
            }
        } else {
            let units = |v: f64| (v * 120.0).round().clamp(-1e6, 1e6) as i32;
            self.mouse_event(MouseEventKind::ScrollBy {
                x: units(x),
                y: units(y),
            });
        }
    }

    /// Turns a window event into engine events.
    fn handle(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.events.push_back(Event::Closed),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if self.resize() {
                    self.events
                        .push_back(Event::Resize(Size::new(self.grid.0, self.grid.1)));
                }
            }
            WindowEvent::Ime(ime) => match ime {
                Ime::Preedit(text, cursor) => self
                    .events
                    .push_back(Event::Ime(ImeEvent::Preedit { text, cursor })),
                Ime::Commit(text) => self.events.push_back(Event::Ime(ImeEvent::Commit(text))),
                Ime::Enabled | Ime::Disabled => {}
            },
            WindowEvent::Focused(true) => self.events.push_back(Event::FocusGained),
            WindowEvent::Focused(false) => self.events.push_back(Event::FocusLost),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                let modifiers = keys::modifiers(self.modifiers);
                let pressed = event.state == ElementState::Pressed;
                let codes = if pressed {
                    let codes =
                        keys::typed_codes(&event.logical_key, event.text.as_deref(), modifiers);
                    self.held.insert(event.physical_key, codes.clone());
                    codes
                } else {
                    self.held.remove(&event.physical_key).unwrap_or_else(|| {
                        keys::key_code(&event.logical_key, modifiers)
                            .into_iter()
                            .collect()
                    })
                };
                let Some(&code) = codes.first() else {
                    return;
                };
                // F11 and Alt+Enter switch fullscreen; the game does not see them.
                let fullscreen = code == KeyCode::F(11)
                    || (code == KeyCode::Enter && modifiers.contains(KeyModifiers::ALT));
                if fullscreen {
                    if pressed && !event.repeat {
                        self.toggle_fullscreen();
                    }
                    return;
                }
                let kind = match (pressed, event.repeat) {
                    (false, _) => KeyEventKind::Release,
                    (true, true) => KeyEventKind::Repeat,
                    (true, false) => KeyEventKind::Press,
                };
                for code in codes {
                    self.events
                        .push_back(Event::Key(KeyEvent::new(code, modifiers, kind)));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let pixel = self.grid_pixel(position.x, position.y);
                if self.pointer != Some(pixel) {
                    self.mouse = Some(self.cell_at(position.x, position.y));
                    self.pointer = Some(pixel);
                    let held = MouseButton::ALL
                        .into_iter()
                        .zip(self.buttons)
                        .find(|(_, down)| *down)
                        .map(|(button, _)| button);
                    self.mouse_event(held.map_or(MouseEventKind::Moved, MouseEventKind::Drag));
                }
            }
            WindowEvent::CursorEntered { .. } => self.mouse_event(MouseEventKind::Entered),
            WindowEvent::CursorLeft { .. } => self.mouse_event(MouseEventKind::Left),
            WindowEvent::MouseInput { state, button, .. } => self.mouse_button(state, button),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            // Phones have no mouse: the first finger acts as one. Desktop systems turn
            // touches into mouse events themselves.
            WindowEvent::Touch(touch) => {
                self.touch(&touch, cfg!(any(target_os = "android", target_os = "ios")));
            }
            _ => {}
        }
    }

    /// The app went to the background (Android, iOS): the surface may not be used until
    /// it comes back.
    fn suspend(&mut self) {
        self.suspended = true;
    }

    /// The app came back: the window's surface is made again, as Android destroyed the old
    /// one. Nothing happens on systems that never suspend.
    fn resume(&mut self) {
        if !self.suspended {
            return;
        }
        if let Ok(surface) = self.instance.create_surface(Arc::clone(&self.window)) {
            self.surface = surface;
            self.suspended = false;
            if self.resize() {
                self.events
                    .push_back(Event::Resize(Size::new(self.grid.0, self.grid.1)));
            }
        }
    }

    /// Draws a frame and shows it.
    fn present(&mut self, frame: &FrameView<'_>) -> io::Result<()> {
        if self.suspended {
            // In the background: the frame is skipped.
            return Ok(());
        }
        let texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => texture,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.resize();
                return Ok(());
            }
            // Minimized, hidden or busy: skip this frame.
            _ => return Ok(()),
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.view_format),
            ..wgpu::TextureViewDescriptor::default()
        });
        self.renderer
            .render(&self.device, &self.queue, &view, frame, self.layout);
        self.window.pre_present_notify();
        self.queue.present(texture);
        self.presented += 1;
        if let Some((path, at)) = self.screenshot.clone() {
            if self.presented == at {
                self.screenshot = None;
                self.save_screenshot(frame, &path)?;
            }
        }
        Ok(())
    }

    /// Draws `frame` again into a texture of the window's size and saves it as a PNG.
    fn save_screenshot(&mut self, frame: &FrameView<'_>, path: &Path) -> io::Result<()> {
        let error = |e: &dyn std::fmt::Display| io::Error::other(e.to_string());
        let (width, height) = (self.config.width, self.config.height);
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vnce_window screenshot"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.view_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer
            .render(&self.device, &self.queue, &view, frame, self.layout);
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vnce_window screenshot"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| error(&e))?;
        receiver
            .recv()
            .map_err(|e| error(&e))?
            .map_err(|e| error(&e))?;
        let bgra = matches!(self.view_format, wgpu::TextureFormat::Bgra8Unorm);
        let mut canvas = Canvas::new(width, height);
        {
            let data = buffer.get_mapped_range(..).map_err(|e| error(&e))?;
            for (y, line) in canvas.pixels_mut().chunks_mut(width as usize).enumerate() {
                let start = y * row as usize;
                for (x, pixel) in line.iter_mut().enumerate() {
                    let p = &data[start + x * 4..start + x * 4 + 4];
                    *pixel = if bgra {
                        Rgba::rgb(p[2], p[1], p[0])
                    } else {
                        Rgba::rgb(p[0], p[1], p[2])
                    };
                }
            }
        }
        buffer.unmap();
        let png = canvas.to_png().map_err(|e| error(&e))?;
        std::fs::write(path, png)
    }
}

/// The `winit` side: creates the window when the event loop starts and passes window
/// events to the shared state.
struct App {
    options: WindowOptions,
    window: Option<Arc<Window>>,
    state: Option<Rc<RefCell<State>>>,
    error: Option<String>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            // Back from the background (Android): draw on a new surface.
            if let Some(state) = &self.state {
                state.borrow_mut().resume();
            }
            return;
        }
        let options = &self.options;
        let mut attributes = Window::default_attributes().with_title(options.title.clone());
        // Cells are sized once the font is known; until then, roughly 9 × 20 pixels.
        let size = match options.size {
            WindowSize::Cells(columns, rows) => {
                let font = crate::glyphs::Font::new(options.font_size);
                let (cw, ch) = font.cell_size();
                LogicalSize::new(u32::from(columns) * cw, u32::from(rows) * ch)
            }
            WindowSize::Pixels(width, height) => LogicalSize::new(width, height),
        };
        attributes = attributes.with_inner_size(size);
        if options.fullscreen {
            attributes = attributes.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        attributes = with_icons(attributes, options.icon.as_ref());
        match event_loop.create_window(attributes) {
            Ok(window) => self.window = Some(Arc::new(window)),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let Some(state) = &self.state {
            state.borrow_mut().handle(event);
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(state) = &self.state {
            state.borrow_mut().suspend();
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        if let Some(state) = &self.state {
            state.borrow_mut().device_event(&event);
        }
    }
}

/// The engine's backend for the window: it draws frames itself and never receives
/// escape sequences.
pub struct WindowBackend {
    state: Rc<RefCell<State>>,
}

impl Backend for WindowBackend {
    fn size(&self) -> io::Result<Size> {
        let grid = self.state.borrow().grid;
        Ok(Size::new(grid.0, grid.1))
    }

    fn write_all(&mut self, _bytes: &[u8]) -> io::Result<()> {
        Ok(())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn enter(&mut self, _options: &TerminalOptions) -> io::Result<()> {
        Ok(())
    }

    fn leave(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn key_release_events(&self) -> bool {
        true
    }

    fn terminal_info(&self) -> TerminalInfo {
        let state = self.state.borrow();
        let (width, height) = state.layout.cell;
        TerminalInfo::default()
            .with_responded(true)
            .with_name(Some("vnce-window".to_owned()))
            .with_native_window(true)
            .with_cell_pixels(Some((width as u16, height as u16)))
            .with_window_pixels(Some(state.layout.target))
    }

    fn present(&mut self, frame: &FrameView<'_>) -> Option<io::Result<()>> {
        Some(self.state.borrow_mut().present(frame))
    }

    fn window(&mut self, request: &WindowRequest) {
        self.state.borrow_mut().request(request);
    }

    fn window_state(&self) -> Option<WindowState> {
        Some(self.state.borrow().window_state())
    }
}

/// The engine's driver for the window: the clock and the window's events.
pub struct WindowDriver {
    event_loop: EventLoop<()>,
    app: App,
    state: Rc<RefCell<State>>,
}

impl Driver for WindowDriver {
    fn now(&mut self) -> Instant {
        Instant::now()
    }

    fn poll_event(&mut self, timeout: Duration) -> io::Result<Option<Event>> {
        {
            let mut state = self.state.borrow_mut();
            let state = &mut *state;
            state.pads.poll(&mut state.events);
            if let Some(event) = state.events.pop_front() {
                return Ok(Some(event));
            }
        }
        #[cfg(not(target_os = "ios"))]
        self.event_loop
            .pump_app_events(Some(timeout), &mut self.app);
        #[cfg(target_os = "ios")]
        let _ = timeout;
        let mut state = self.state.borrow_mut();
        let state = &mut *state;
        // Gamepads are read after the wait too, so a button pressed during it arrives at
        // once (a wait is at most one frame).
        state.pads.poll(&mut state.events);
        Ok(state.events.pop_front())
    }
}

/// Why the window could not be opened.
#[derive(Debug)]
pub struct WindowError(pub(crate) String);

impl WindowError {
    /// What went wrong.
    #[must_use]
    pub fn message(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for WindowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cannot open the window: {}", self.0)
    }
}

impl std::error::Error for WindowError {}

impl From<WindowError> for io::Error {
    fn from(error: WindowError) -> Self {
        io::Error::other(error)
    }
}

/// Opens a window and returns the engine's backend and driver for it, ready for
/// [`vnce_runtime::run_with`] (through a [`vnce_term::Terminal`]).
///
/// Must be called on the main thread (required by some platforms).
///
/// # Errors
///
/// Returns an error when there is no display, no GPU that can draw to the window, or the
/// window cannot be created.
pub fn open(options: &WindowOptions) -> Result<(WindowBackend, WindowDriver), WindowError> {
    #[cfg(target_os = "ios")]
    {
        let _ = options;
        Err(WindowError(
            "iOS is not supported yet: its event loop cannot be pumped from the game loop"
                .to_owned(),
        ))
    }
    #[cfg(not(target_os = "ios"))]
    {
        let event_loop = EventLoop::new().map_err(|e| WindowError(e.to_string()))?;
        open_with(event_loop, options)
    }
}

/// Opens a window with an event loop made by the caller (for example Android's, made from
/// the app). See [`open`].
#[cfg(not(target_os = "ios"))]
pub(crate) fn open_with(
    mut event_loop: EventLoop<()>,
    options: &WindowOptions,
) -> Result<(WindowBackend, WindowDriver), WindowError> {
    let mut app = App {
        options: options.clone(),
        window: None,
        state: None,
        error: None,
    };
    // Run the loop until the window exists.
    let started = Instant::now();
    while app.window.is_none() && app.error.is_none() {
        event_loop.pump_app_events(Some(Duration::from_millis(10)), &mut app);
        if started.elapsed() > Duration::from_secs(10) {
            return Err(WindowError("the window did not appear".to_owned()));
        }
    }
    if let Some(message) = app.error.take() {
        return Err(WindowError(message));
    }
    let window = app
        .window
        .clone()
        .ok_or_else(|| WindowError("no window".to_owned()))?;
    let state = gpu_state(&window, options).map_err(WindowError)?;
    let state = Rc::new(RefCell::new(state));
    app.state = Some(Rc::clone(&state));
    window.set_visible(true);
    Ok((
        WindowBackend {
            state: Rc::clone(&state),
        },
        WindowDriver {
            event_loop,
            app,
            state,
        },
    ))
}

/// The GPU device, the surface and the renderer for `window`.
fn gpu_state(window: &Arc<Window>, options: &WindowOptions) -> Result<State, String> {
    let (gpu, surface) = window_gpu(window)?;
    // The game's GPU pictures can now be shown without reading them back.
    gpu.set_presenting();
    let (adapter, device, queue) = (gpu.adapter(), gpu.device().clone(), gpu.queue().clone());
    let capabilities = surface.get_capabilities(adapter);
    let format = capabilities
        .formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .or_else(|| capabilities.formats.first().copied())
        .ok_or("the window has no surface format")?;
    // Colors are written as sRGB values: draw through a view without sRGB conversion.
    let view_format = format.remove_srgb_suffix();
    let present_mode = State::present_mode(options.vsync, &capabilities.present_modes);
    let size = window.inner_size();
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode,
        desired_maximum_frame_latency: 1,
        alpha_mode: capabilities.alpha_modes[0],
        view_formats: if view_format == format {
            Vec::new()
        } else {
            vec![view_format]
        },
    };
    let px = (options.font_size * window.scale_factor() as f32).round();
    let renderer = Renderer::new(&device, view_format, px);
    let instance = gpu.instance().clone();
    let mut state = State {
        window: Arc::clone(window),
        instance,
        surface,
        suspended: false,
        config,
        view_format,
        device,
        queue,
        renderer,
        font_size: options.font_size,
        font_px: px,
        grid: (0, 0),
        layout: Layout {
            cell: (1, 1),
            offset: (0, 0),
            target: (size.width.max(1), size.height.max(1)),
        },
        events: VecDeque::new(),
        modifiers: ModifiersState::empty(),
        held: HashMap::new(),
        ime: None,
        mouse: None,
        pointer: None,
        buttons: [false; 5],
        grabbed: false,
        primary_touch: None,
        presented: 0,
        screenshot: options.screenshot.clone(),
        pads: Gamepads::empty(),
        cursor_visible: true,
        vsync: options.vsync,
        smooth_scaling: true,
        present_modes: capabilities.present_modes.clone(),
    };
    state.pads = Gamepads::new(&mut state.events);
    state.resize();
    Ok(state)
}

/// The GPU to draw the window with, and its surface: the process's GPU when it can draw
/// to the window (so the game's textures can be shown directly), else a new one that
/// becomes the process's GPU.
fn window_gpu(window: &Arc<Window>) -> Result<(vnce_gpu::Gpu, wgpu::Surface<'static>), String> {
    if let Some(gpu) = vnce_gpu::Gpu::shared() {
        if let Ok(surface) = gpu.instance().create_surface(Arc::clone(window)) {
            if gpu.adapter().is_surface_supported(&surface) {
                return Ok((gpu, surface));
            }
        }
    }
    let descriptor =
        wgpu::InstanceDescriptor::new_with_display_handle(Box::new(Arc::clone(window))).with_env();
    let instance = wgpu::Instance::new(descriptor);
    let surface = instance
        .create_surface(Arc::clone(window))
        .map_err(|e| e.to_string())?;
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        ..wgpu::RequestAdapterOptions::default()
    }))
    .map_err(|e| e.to_string())?;
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("vnce_window device"),
        required_limits: adapter.limits(),
        ..wgpu::DeviceDescriptor::default()
    }))
    .map_err(|e| e.to_string())?;
    let gpu = vnce_gpu::Gpu::from_wgpu(instance, adapter, device, queue);
    gpu.share();
    Ok((gpu, surface))
}
