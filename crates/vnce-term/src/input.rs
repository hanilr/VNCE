//! Keyboard, mouse, resize, focus, paste and gamepad events.
//!
//! The event types are defined here so that applications never depend on the underlying
//! terminal library directly.
//!
//! Platform notes:
//!
//! - On Windows, both key presses and key releases are reported
//!   ([`KeyEventKind::Release`]). On other platforms usually only presses are reported.
//!   Check [`KeyEvent::is_press`] when an action should happen once per key press.
//! - In raw mode `Ctrl+C` does not stop the program; it arrives as a key event.

use std::fmt;
use std::io;
use std::ops::{BitOr, BitOrAssign};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crossterm::event as ct;
use vnce_core::Size;

pub use crate::gamepad::{
    GamepadAxis, GamepadButton, GamepadEvent, GamepadEventKind, GamepadId, ParseGamepadError,
};

/// A terminal event.
///
/// New kinds of events may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Event {
    /// A key was pressed, repeated or released.
    Key(KeyEvent),
    /// A mouse event. Requires [`TerminalOptions::mouse_capture`](crate::TerminalOptions).
    Mouse(MouseEvent),
    /// The terminal was resized to the given size.
    Resize(Size),
    /// The terminal window gained focus.
    /// Requires [`TerminalOptions::focus_events`](crate::TerminalOptions).
    FocusGained,
    /// The terminal window lost focus.
    /// Requires [`TerminalOptions::focus_events`](crate::TerminalOptions).
    FocusLost,
    /// Text was pasted.
    /// Requires [`TerminalOptions::bracketed_paste`](crate::TerminalOptions).
    Paste(String),
    /// The window was asked to close (its close button). Only native windows send it.
    Closed,
    /// A gamepad was connected or disconnected, or a button or axis changed. Only native
    /// windows send it (terminals cannot read gamepads).
    Gamepad(GamepadEvent),
    /// A finger touched, moved on or left the screen (phones and tablets, and touch
    /// screens). Only native windows send it; on phones the first finger also acts as the
    /// left mouse button, so click interfaces work unchanged.
    Touch(TouchEvent),
    /// Text from the input method (IME) of languages typed through one, such as Chinese,
    /// Japanese and Korean. Only native windows send it, after the game turned the input
    /// method on with `Context::set_ime`; in a terminal, the terminal's own input method
    /// sends the finished text as keys or a paste.
    Ime(ImeEvent),
}

/// An event of the input method (see [`Event::Ime`]).
///
/// New kinds of events may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImeEvent {
    /// Text being composed, not yet part of the text: show it at the cursor (underlined,
    /// for example). An empty text ends the composition. `cursor` is the byte range of
    /// the input method's cursor in `text`, when it shows one.
    Preedit {
        /// The text being composed.
        text: String,
        /// The input method's cursor in `text`, as a byte range.
        cursor: Option<(usize, usize)>,
    },
    /// Finished text, to insert at the cursor.
    Commit(String),
}

/// A keyboard event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct KeyEvent {
    /// The key.
    pub code: KeyCode,
    /// Modifier keys held down.
    pub modifiers: KeyModifiers,
    /// Press, repeat or release.
    pub kind: KeyEventKind,
}

impl KeyEvent {
    /// A `kind` event of the key `code` with `modifiers` held.
    #[must_use]
    pub fn new(code: KeyCode, modifiers: KeyModifiers, kind: KeyEventKind) -> Self {
        Self {
            code,
            modifiers,
            kind,
        }
    }

    /// Returns `true` for presses and repeats (not releases).
    #[must_use]
    pub fn is_press(&self) -> bool {
        matches!(self.kind, KeyEventKind::Press | KeyEventKind::Repeat)
    }
}

/// A key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyCode {
    /// A character key. Letters are reported in their shifted form when Shift is held.
    Char(char),
    /// A function key (`F(1)` is F1).
    F(u8),
    /// Backspace.
    Backspace,
    /// Enter / Return.
    Enter,
    /// Left arrow.
    Left,
    /// Right arrow.
    Right,
    /// Up arrow.
    Up,
    /// Down arrow.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Tab.
    Tab,
    /// Shift + Tab.
    BackTab,
    /// Delete.
    Delete,
    /// Insert.
    Insert,
    /// Escape.
    Esc,
    /// Caps Lock.
    CapsLock,
    /// Scroll Lock.
    ScrollLock,
    /// Num Lock.
    NumLock,
    /// Print Screen.
    PrintScreen,
    /// Pause.
    Pause,
    /// Menu.
    Menu,
    /// The "begin" key (keypad 5 with Num Lock off).
    KeypadBegin,
    /// The null key (often `Ctrl+Space`).
    Null,
}

/// Names of the keys without a character, as used by [`KeyCode`]'s `Display` and `FromStr`.
const KEY_NAMES: [(KeyCode, &str); 23] = [
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::Enter, "Enter"),
    (KeyCode::Left, "Left"),
    (KeyCode::Right, "Right"),
    (KeyCode::Up, "Up"),
    (KeyCode::Down, "Down"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::PageUp, "PageUp"),
    (KeyCode::PageDown, "PageDown"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::BackTab, "BackTab"),
    (KeyCode::Delete, "Delete"),
    (KeyCode::Insert, "Insert"),
    (KeyCode::Esc, "Esc"),
    (KeyCode::CapsLock, "CapsLock"),
    (KeyCode::ScrollLock, "ScrollLock"),
    (KeyCode::NumLock, "NumLock"),
    (KeyCode::PrintScreen, "PrintScreen"),
    (KeyCode::Pause, "Pause"),
    (KeyCode::Menu, "Menu"),
    (KeyCode::KeypadBegin, "KeypadBegin"),
    (KeyCode::Null, "Null"),
];

impl fmt::Display for KeyCode {
    /// A short name that [`FromStr`](std::str::FromStr) reads back: the character itself
    /// (`w`, `?`), `Space`, `F5`, or the key name (`Up`, `Enter`, `Esc`, ...).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::Char(' ') => f.write_str("Space"),
            Self::Char(c) => write!(f, "{c}"),
            Self::F(n) => write!(f, "F{n}"),
            key => {
                let name = KEY_NAMES
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map_or("?", |(_, name)| name);
                f.write_str(name)
            }
        }
    }
}

/// The error returned when a key name cannot be parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseKeyCodeError(String);

impl fmt::Display for ParseKeyCodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown key name {:?}", self.0)
    }
}

impl std::error::Error for ParseKeyCodeError {}

impl std::str::FromStr for KeyCode {
    type Err = ParseKeyCodeError;

    /// Parses a name written by `Display`. A single character is that character key;
    /// longer names ignore case (`esc`, `F5`, `pageup`, `space`).
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut chars = s.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return Ok(Self::Char(c));
        }
        let name = s.trim();
        if name.eq_ignore_ascii_case("space") {
            return Ok(Self::Char(' '));
        }
        if let Some(&(key, _)) = KEY_NAMES.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)) {
            return Ok(key);
        }
        name.strip_prefix(['F', 'f'])
            .and_then(|number| number.parse().ok())
            .map(Self::F)
            .ok_or_else(|| ParseKeyCodeError(s.to_owned()))
    }
}

/// Whether a key was pressed, repeated (held down) or released.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum KeyEventKind {
    /// The key was pressed.
    Press,
    /// The key is held down and repeats.
    Repeat,
    /// The key was released.
    Release,
}

/// Modifier keys (Shift, Control, ...).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct KeyModifiers(u8);

impl KeyModifiers {
    /// No modifier.
    pub const NONE: Self = Self(0);
    /// Shift.
    pub const SHIFT: Self = Self(1);
    /// Control.
    pub const CONTROL: Self = Self(1 << 1);
    /// Alt (Option on macOS).
    pub const ALT: Self = Self(1 << 2);
    /// Super (Windows key, Command on macOS).
    pub const SUPER: Self = Self(1 << 3);
    /// Hyper.
    pub const HYPER: Self = Self(1 << 4);
    /// Meta.
    pub const META: Self = Self(1 << 5);

    const NAMED: [(Self, &'static str); 6] = [
        (Self::SHIFT, "SHIFT"),
        (Self::CONTROL, "CONTROL"),
        (Self::ALT, "ALT"),
        (Self::SUPER, "SUPER"),
        (Self::HYPER, "HYPER"),
        (Self::META, "META"),
    ];

    /// Returns `true` if no modifier is held.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Returns `true` if all modifiers in `other` are held.
    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Modifiers held in either `self` or `other`.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl fmt::Debug for KeyModifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return f.write_str("KeyModifiers(NONE)");
        }
        f.write_str("KeyModifiers(")?;
        let mut first = true;
        for (modifier, name) in Self::NAMED {
            if self.contains(modifier) {
                if !first {
                    f.write_str(" | ")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        f.write_str(")")
    }
}

impl BitOr for KeyModifiers {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        self.union(rhs)
    }
}

impl BitOrAssign for KeyModifiers {
    fn bitor_assign(&mut self, rhs: Self) {
        *self = self.union(rhs);
    }
}

/// A mouse event.
///
/// New fields may be added in later versions; build events with [`MouseEvent::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct MouseEvent {
    /// What happened.
    pub kind: MouseEventKind,
    /// Column of the mouse pointer (0-based).
    pub column: u16,
    /// Row of the mouse pointer (0-based).
    pub row: u16,
    /// Modifier keys held down.
    pub modifiers: KeyModifiers,
    /// The pointer in pixels of the text area (0-based, from its top left corner), when
    /// known: always in a native window; in terminals that report pixels (SGR-Pixels:
    /// kitty, `WezTerm`, foot, Ghostty, xterm) exactly, and in other terminals that told
    /// their cell size the middle of the cell. `None` when the cell size is unknown.
    pub pixel: Option<(u32, u32)>,
}

impl MouseEvent {
    /// An event at a cell, without a pixel position.
    #[must_use]
    pub const fn new(kind: MouseEventKind, column: u16, row: u16, modifiers: KeyModifiers) -> Self {
        Self {
            kind,
            column,
            row,
            modifiers,
            pixel: None,
        }
    }

    /// The event with the pointer at the pixel `(x, y)` of the text area.
    #[must_use]
    pub const fn with_pixel(mut self, x: u32, y: u32) -> Self {
        self.pixel = Some((x, y));
        self
    }
}

/// A finger on a touch screen (see [`Event::Touch`]).
///
/// New fields may be added in later versions; build events with [`TouchEvent::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct TouchEvent {
    /// Which finger: the same number from its touch until it leaves the screen.
    pub id: u64,
    /// What it did.
    pub phase: TouchPhase,
    /// The cell under the finger.
    pub column: u16,
    /// The row under the finger.
    pub row: u16,
    /// The finger in pixels of the text area.
    pub pixel: (u32, u32),
}

impl TouchEvent {
    /// A touch event.
    #[must_use]
    pub const fn new(id: u64, phase: TouchPhase, column: u16, row: u16, pixel: (u32, u32)) -> Self {
        Self {
            id,
            phase,
            column,
            row,
            pixel,
        }
    }
}

/// What a finger did (see [`TouchEvent`]).
///
/// New phases may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TouchPhase {
    /// It touched the screen.
    Started,
    /// It moved on the screen.
    Moved,
    /// It left the screen.
    Ended,
    /// The system took the touch away (for example for a gesture of its own).
    Cancelled,
}

/// The kind of a mouse event.
///
/// New kinds may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MouseEventKind {
    /// A button was pressed.
    Down(MouseButton),
    /// A button was released.
    Up(MouseButton),
    /// The mouse moved while a button was held.
    Drag(MouseButton),
    /// The mouse moved with no button held.
    Moved,
    /// The wheel scrolled down.
    ScrollDown,
    /// The wheel scrolled up.
    ScrollUp,
    /// The wheel scrolled left.
    ScrollLeft,
    /// The wheel scrolled right.
    ScrollRight,
    /// Smooth scrolling (touchpads, free-spinning wheels) in 1/120 steps: positive `x` is
    /// right, positive `y` is down. 120 is one step of a wheel. Native windows send it.
    ScrollBy {
        /// Horizontal amount, in 1/120 steps.
        x: i32,
        /// Vertical amount, in 1/120 steps.
        y: i32,
    },
    /// Raw motion of the mouse, in the device's units (not pixels), while the pointer is
    /// grabbed (`WindowRequest::CursorGrab`); the pointer itself may not move. For mouse
    /// look. Native windows send it.
    Motion {
        /// Horizontal motion, positive is right.
        x: i32,
        /// Vertical motion, positive is down.
        y: i32,
    },
    /// The pointer entered the window. Native windows send it.
    Entered,
    /// The pointer left the window. Native windows send it.
    Left,
}

/// A mouse button.
///
/// New buttons may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MouseButton {
    /// Left button.
    Left,
    /// Right button.
    Right,
    /// Middle button (wheel click).
    Middle,
    /// The back button on the side of many mice. Native windows report it (terminals do
    /// not).
    Back,
    /// The forward button on the side of many mice. Native windows report it.
    Forward,
}

impl MouseButton {
    /// Every button, in a fixed order (for tables indexed by button).
    pub const ALL: [Self; 5] = [
        Self::Left,
        Self::Right,
        Self::Middle,
        Self::Back,
        Self::Forward,
    ];

    /// The button's place in [`MouseButton::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Middle => 2,
            Self::Back => 3,
            Self::Forward => 4,
        }
    }
}

/// The shape of the mouse cursor (see `WindowRequest::CursorIcon`).
///
/// New shapes may be added in later versions, so a `match` needs a `_` arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CursorIcon {
    /// The system's usual arrow.
    #[default]
    Default,
    /// A hand, over something to click.
    Pointer,
    /// A text cursor (I-beam), over editable text.
    Text,
    /// A crosshair, for aiming or picking a point.
    Crosshair,
    /// An open hand, over something that can be dragged.
    Grab,
    /// A closed hand, while dragging.
    Grabbing,
    /// Arrows in four directions, for moving something.
    Move,
    /// Not allowed here.
    NotAllowed,
    /// Busy.
    Wait,
    /// Resizing left and right.
    ResizeHorizontal,
    /// Resizing up and down.
    ResizeVertical,
}

impl CursorIcon {
    /// The CSS name of the shape, as OSC 22 and many systems name it (`pointer`,
    /// `ew-resize`, ...).
    #[must_use]
    pub const fn css_name(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Pointer => "pointer",
            Self::Text => "text",
            Self::Crosshair => "crosshair",
            Self::Grab => "grab",
            Self::Grabbing => "grabbing",
            Self::Move => "move",
            Self::NotAllowed => "not-allowed",
            Self::Wait => "wait",
            Self::ResizeHorizontal => "ew-resize",
            Self::ResizeVertical => "ns-resize",
        }
    }
}

/// Waits up to `timeout` for an event. Returns `Ok(None)` if no event arrived.
///
/// Use `Duration::ZERO` to check for pending events without waiting.
///
/// On Windows the wait ends within about a millisecond of the timeout, although the system
/// waits for console input in steps of about 15.6 ms.
///
/// # Errors
///
/// Returns an error if reading from the terminal fails.
pub fn poll(timeout: Duration) -> io::Result<Option<Event>> {
    let deadline = Instant::now().checked_add(timeout);
    loop {
        let remaining = deadline.map_or(timeout, |d| d.saturating_duration_since(Instant::now()));
        if !wait_for_event(remaining)? {
            return Ok(None);
        }
        // Events we do not report (media keys, modifier-only keys) are skipped.
        if let Some(event) = convert_event(ct::read()?, mouse_units()) {
            return Ok(Some(event));
        }
        if remaining.is_zero() {
            return Ok(None);
        }
    }
}

/// Waits up to `timeout` until an event can be read.
fn wait_for_event(timeout: Duration) -> io::Result<bool> {
    #[cfg(windows)]
    {
        precise_wait(timeout, ct::poll, std::thread::sleep)
    }
    #[cfg(not(windows))]
    {
        ct::poll(timeout)
    }
}

/// Longest wait that is rounded up to the next step of the Windows system timer (15.6 ms
/// by default): waits for console input with a timeout end on those steps only.
#[cfg(any(windows, test))]
const COARSE_STEP: Duration = Duration::from_millis(16);

/// Length of the short sleeps at the end of a wait.
#[cfg(any(windows, test))]
const FINE_STEP: Duration = Duration::from_millis(1);

/// Waits up to `timeout` for `poll` to report an event, ending close to the timeout even
/// when `poll` only wakes up on coarse timer steps (Windows: a 1 ms wait can take 15 ms,
/// which makes a 60 FPS game alternate between 15.6 ms and 31 ms frames).
///
/// `poll` waits coarsely while more than [`COARSE_STEP`] remains; the rest is spent in short
/// `sleep`s (the standard library sleeps with a high-resolution timer), checking for events
/// in between, so an event waits at most [`FINE_STEP`].
#[cfg(any(windows, test))]
fn precise_wait(
    timeout: Duration,
    mut poll: impl FnMut(Duration) -> io::Result<bool>,
    mut sleep: impl FnMut(Duration),
) -> io::Result<bool> {
    let Some(deadline) = Instant::now().checked_add(timeout) else {
        // No deadline that can be represented: wait as long as `poll` does.
        return poll(timeout);
    };
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining > COARSE_STEP {
            if poll(remaining.saturating_sub(COARSE_STEP))? {
                return Ok(true);
            }
            continue;
        }
        if poll(Duration::ZERO)? {
            return Ok(true);
        }
        if remaining.is_zero() {
            return Ok(false);
        }
        sleep(remaining.min(FINE_STEP));
    }
}

/// Blocks until an event arrives.
///
/// # Errors
///
/// Returns an error if reading from the terminal fails.
pub fn read() -> io::Result<Event> {
    loop {
        if let Some(event) = convert_event(ct::read()?, mouse_units()) {
            return Ok(event);
        }
    }
}

/// How the terminal reports mouse positions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MouseUnits {
    /// Cells, with the cell size in pixels when the terminal told it.
    Cells(Option<(u16, u16)>),
    /// Pixels (SGR-Pixels), with the cell size to find the cell.
    Pixels(u16, u16),
}

/// The cell size in pixels (`width << 16 | height`, 0 when unknown), set by the terminal
/// backend for the conversion of mouse events.
static MOUSE_CELL: AtomicU32 = AtomicU32::new(0);
/// Set while the terminal reports mouse positions in pixels.
static MOUSE_PIXELS: AtomicBool = AtomicBool::new(false);

/// Tells the conversion of mouse events the cell size and whether positions arrive in
/// pixels (the terminal backend calls it after setting the modes).
pub(crate) fn set_mouse_units(cell: Option<(u16, u16)>, pixels: bool) {
    let packed = cell.map_or(0, |(w, h)| u32::from(w) << 16 | u32::from(h));
    MOUSE_CELL.store(packed, Ordering::SeqCst);
    MOUSE_PIXELS.store(pixels && packed != 0, Ordering::SeqCst);
}

fn mouse_units() -> MouseUnits {
    let packed = MOUSE_CELL.load(Ordering::SeqCst);
    #[allow(clippy::cast_possible_truncation, reason = "two 16-bit halves")]
    let cell = (packed != 0).then_some(((packed >> 16) as u16, packed as u16));
    match cell {
        Some((w, h)) if MOUSE_PIXELS.load(Ordering::SeqCst) => MouseUnits::Pixels(w, h),
        _ => MouseUnits::Cells(cell),
    }
}

/// The cell and the pixel of a mouse position reported in `units`.
fn mouse_place(column: u16, row: u16, units: MouseUnits) -> (u16, u16, Option<(u32, u32)>) {
    match units {
        MouseUnits::Pixels(w, h) if w > 0 && h > 0 => (
            column / w,
            row / h,
            Some((u32::from(column), u32::from(row))),
        ),
        MouseUnits::Cells(Some((w, h))) => {
            let center =
                |cell: u16, size: u16| u32::from(cell) * u32::from(size) + u32::from(size / 2);
            (column, row, Some((center(column, w), center(row, h))))
        }
        _ => (column, row, None),
    }
}

/// Converts a `crossterm` event, with mouse positions in `units`. Returns `None` for
/// events that are not reported.
fn convert_event(event: ct::Event, units: MouseUnits) -> Option<Event> {
    Some(match event {
        ct::Event::Key(key) => Event::Key(KeyEvent {
            code: convert_key_code(key.code)?,
            modifiers: convert_modifiers(key.modifiers),
            kind: match key.kind {
                ct::KeyEventKind::Press => KeyEventKind::Press,
                ct::KeyEventKind::Repeat => KeyEventKind::Repeat,
                ct::KeyEventKind::Release => KeyEventKind::Release,
            },
        }),
        ct::Event::Mouse(mouse) => {
            let (column, row, pixel) = mouse_place(mouse.column, mouse.row, units);
            let event = MouseEvent::new(
                match mouse.kind {
                    ct::MouseEventKind::Down(button) => {
                        MouseEventKind::Down(convert_button(button))
                    }
                    ct::MouseEventKind::Up(button) => MouseEventKind::Up(convert_button(button)),
                    ct::MouseEventKind::Drag(button) => {
                        MouseEventKind::Drag(convert_button(button))
                    }
                    ct::MouseEventKind::Moved => MouseEventKind::Moved,
                    ct::MouseEventKind::ScrollDown => MouseEventKind::ScrollDown,
                    ct::MouseEventKind::ScrollUp => MouseEventKind::ScrollUp,
                    ct::MouseEventKind::ScrollLeft => MouseEventKind::ScrollLeft,
                    ct::MouseEventKind::ScrollRight => MouseEventKind::ScrollRight,
                },
                column,
                row,
                convert_modifiers(mouse.modifiers),
            );
            Event::Mouse(match pixel {
                Some((x, y)) => event.with_pixel(x, y),
                None => event,
            })
        }
        ct::Event::Resize(width, height) => Event::Resize(Size::new(width, height)),
        ct::Event::FocusGained => Event::FocusGained,
        ct::Event::FocusLost => Event::FocusLost,
        ct::Event::Paste(text) => Event::Paste(text),
    })
}

fn convert_key_code(code: ct::KeyCode) -> Option<KeyCode> {
    Some(match code {
        ct::KeyCode::Char(c) => KeyCode::Char(c),
        ct::KeyCode::F(n) => KeyCode::F(n),
        ct::KeyCode::Backspace => KeyCode::Backspace,
        ct::KeyCode::Enter => KeyCode::Enter,
        ct::KeyCode::Left => KeyCode::Left,
        ct::KeyCode::Right => KeyCode::Right,
        ct::KeyCode::Up => KeyCode::Up,
        ct::KeyCode::Down => KeyCode::Down,
        ct::KeyCode::Home => KeyCode::Home,
        ct::KeyCode::End => KeyCode::End,
        ct::KeyCode::PageUp => KeyCode::PageUp,
        ct::KeyCode::PageDown => KeyCode::PageDown,
        ct::KeyCode::Tab => KeyCode::Tab,
        ct::KeyCode::BackTab => KeyCode::BackTab,
        ct::KeyCode::Delete => KeyCode::Delete,
        ct::KeyCode::Insert => KeyCode::Insert,
        ct::KeyCode::Esc => KeyCode::Esc,
        ct::KeyCode::CapsLock => KeyCode::CapsLock,
        ct::KeyCode::ScrollLock => KeyCode::ScrollLock,
        ct::KeyCode::NumLock => KeyCode::NumLock,
        ct::KeyCode::PrintScreen => KeyCode::PrintScreen,
        ct::KeyCode::Pause => KeyCode::Pause,
        ct::KeyCode::Menu => KeyCode::Menu,
        ct::KeyCode::KeypadBegin => KeyCode::KeypadBegin,
        ct::KeyCode::Null => KeyCode::Null,
        ct::KeyCode::Media(_) | ct::KeyCode::Modifier(_) => return None,
    })
}

fn convert_modifiers(modifiers: ct::KeyModifiers) -> KeyModifiers {
    let pairs = [
        (ct::KeyModifiers::SHIFT, KeyModifiers::SHIFT),
        (ct::KeyModifiers::CONTROL, KeyModifiers::CONTROL),
        (ct::KeyModifiers::ALT, KeyModifiers::ALT),
        (ct::KeyModifiers::SUPER, KeyModifiers::SUPER),
        (ct::KeyModifiers::HYPER, KeyModifiers::HYPER),
        (ct::KeyModifiers::META, KeyModifiers::META),
    ];
    pairs
        .into_iter()
        .filter(|(from, _)| modifiers.contains(*from))
        .fold(KeyModifiers::NONE, |acc, (_, to)| acc | to)
}

fn convert_button(button: ct::MouseButton) -> MouseButton {
    match button {
        ct::MouseButton::Left => MouseButton::Left,
        ct::MouseButton::Right => MouseButton::Right,
        ct::MouseButton::Middle => MouseButton::Middle,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precise_wait_ends_on_time_with_a_coarse_poll() {
        // A poll that, like Windows, rounds every non-zero wait up to 16 ms steps. The test
        // checks what `precise_wait` asks for, not how long sleeping takes: CI machines
        // (macOS in particular) can oversleep by many milliseconds.
        for millis in [0, 1, 5, 17, 40] {
            let timeout = Duration::from_millis(millis);
            let start = Instant::now();
            let deadline = start + timeout;
            let mut coarse_waits = Vec::new();
            let coarse_poll = |wait: Duration| -> io::Result<bool> {
                if !wait.is_zero() {
                    coarse_waits.push((Instant::now(), wait));
                    let steps = wait.as_micros().div_ceil(16_000);
                    let micros = u64::try_from(steps * 16_000).unwrap_or(u64::MAX);
                    std::thread::sleep(Duration::from_micros(micros));
                }
                Ok(false)
            };
            assert!(!precise_wait(timeout, coarse_poll, std::thread::sleep).unwrap());
            let elapsed = start.elapsed();
            assert!(elapsed >= timeout, "{millis} ms: {elapsed:?}");
            // A coarse wait, even rounded up to the next 16 ms step, never reaches past the
            // deadline: only the short sleeps of the last 16 ms are left. (`at` is taken a
            // moment after `precise_wait` computed the wait, hence the small margin.)
            let margin = Duration::from_millis(5);
            for (at, wait) in coarse_waits {
                assert!(
                    at + wait + COARSE_STEP <= deadline + margin,
                    "{millis} ms: {wait:?}"
                );
            }
            // Generous bound: only catches a wait that does not end.
            assert!(
                elapsed < timeout + Duration::from_secs(1),
                "{millis} ms: {elapsed:?}"
            );
        }
    }

    #[test]
    fn precise_wait_returns_as_soon_as_an_event_is_ready() {
        let mut calls = 0;
        let ready = precise_wait(
            Duration::from_secs(10),
            |_| {
                calls += 1;
                Ok(calls == 3)
            },
            |_| {},
        );
        assert!(ready.unwrap());
        assert_eq!(calls, 3);
        // Errors from the poll are returned.
        let error = precise_wait(
            Duration::from_millis(1),
            |_| Err(io::Error::other("closed")),
            |_| {},
        );
        assert!(error.is_err());
    }

    #[test]
    fn key_names_round_trip() {
        let mut keys: Vec<KeyCode> = KEY_NAMES.iter().map(|&(k, _)| k).collect();
        keys.extend([
            KeyCode::Char('w'),
            KeyCode::Char('W'),
            KeyCode::Char(' '),
            KeyCode::Char('#'),
            KeyCode::Char('='),
            KeyCode::Char('ş'),
            KeyCode::F(1),
            KeyCode::F(12),
        ]);
        for key in keys {
            let name = key.to_string();
            assert_eq!(name.parse::<KeyCode>(), Ok(key), "{name}");
        }
    }

    #[test]
    fn key_names_ignore_case() {
        assert_eq!("esc".parse(), Ok(KeyCode::Esc));
        assert_eq!("PAGEUP".parse(), Ok(KeyCode::PageUp));
        assert_eq!("f5".parse(), Ok(KeyCode::F(5)));
        assert_eq!("space".parse(), Ok(KeyCode::Char(' ')));
        assert_eq!(KeyCode::Char(' ').to_string(), "Space");
        assert!("".parse::<KeyCode>().is_err());
        assert!("Nope".parse::<KeyCode>().is_err());
        assert!("F999".parse::<KeyCode>().is_err());
    }

    #[test]
    fn key_events_are_converted() {
        let key = ct::KeyEvent::new_with_kind(
            ct::KeyCode::Char('a'),
            ct::KeyModifiers::CONTROL | ct::KeyModifiers::SHIFT,
            ct::KeyEventKind::Release,
        );
        let event = convert_event(ct::Event::Key(key), MouseUnits::Cells(None));
        assert_eq!(
            event,
            Some(Event::Key(KeyEvent {
                code: KeyCode::Char('a'),
                modifiers: KeyModifiers::CONTROL | KeyModifiers::SHIFT,
                kind: KeyEventKind::Release,
            }))
        );
    }

    #[test]
    fn unsupported_keys_are_skipped() {
        let key = ct::KeyEvent::new(
            ct::KeyCode::Media(ct::MediaKeyCode::Play),
            ct::KeyModifiers::NONE,
        );
        assert_eq!(
            convert_event(ct::Event::Key(key), MouseUnits::Cells(None)),
            None
        );
    }

    #[test]
    fn mouse_resize_focus_and_paste_are_converted() {
        let mouse = ct::MouseEvent {
            kind: ct::MouseEventKind::Drag(ct::MouseButton::Right),
            column: 3,
            row: 4,
            modifiers: ct::KeyModifiers::ALT,
        };
        assert_eq!(
            convert_event(ct::Event::Mouse(mouse), MouseUnits::Cells(None)),
            Some(Event::Mouse(MouseEvent::new(
                MouseEventKind::Drag(MouseButton::Right),
                3,
                4,
                KeyModifiers::ALT,
            )))
        );
        assert_eq!(
            convert_event(ct::Event::Resize(80, 24), MouseUnits::Cells(None)),
            Some(Event::Resize(Size::new(80, 24)))
        );
        assert_eq!(
            convert_event(ct::Event::FocusLost, MouseUnits::Cells(None)),
            Some(Event::FocusLost)
        );
        assert_eq!(
            convert_event(ct::Event::Paste("hi".into()), MouseUnits::Cells(None)),
            Some(Event::Paste("hi".into()))
        );
    }

    #[test]
    fn mouse_positions_in_pixels_or_cells() {
        let mouse = |column, row| {
            ct::Event::Mouse(ct::MouseEvent {
                kind: ct::MouseEventKind::Down(ct::MouseButton::Left),
                column,
                row,
                modifiers: ct::KeyModifiers::NONE,
            })
        };
        let place = |event: Option<Event>| match event {
            Some(Event::Mouse(m)) => (m.column, m.row, m.pixel),
            other => panic!("{other:?}"),
        };
        // SGR-Pixels: the terminal sends pixels; the cell comes from the cell size.
        assert_eq!(
            place(convert_event(mouse(105, 47), MouseUnits::Pixels(10, 20))),
            (10, 2, Some((105, 47)))
        );
        // Cells with a known cell size: the middle of the cell.
        assert_eq!(
            place(convert_event(
                mouse(3, 4),
                MouseUnits::Cells(Some((10, 20)))
            )),
            (3, 4, Some((35, 90)))
        );
        assert_eq!(
            place(convert_event(mouse(3, 4), MouseUnits::Cells(None))),
            (3, 4, None)
        );
        // The backend's setting reaches the conversion.
        set_mouse_units(Some((8, 16)), true);
        assert_eq!(mouse_units(), MouseUnits::Pixels(8, 16));
        set_mouse_units(Some((8, 16)), false);
        assert_eq!(mouse_units(), MouseUnits::Cells(Some((8, 16))));
        set_mouse_units(None, true);
        assert_eq!(mouse_units(), MouseUnits::Cells(None));
    }

    #[test]
    fn key_event_is_press() {
        let mut key = KeyEvent {
            code: KeyCode::Enter,
            modifiers: KeyModifiers::NONE,
            kind: KeyEventKind::Press,
        };
        assert!(key.is_press());
        key.kind = KeyEventKind::Repeat;
        assert!(key.is_press());
        key.kind = KeyEventKind::Release;
        assert!(!key.is_press());
    }

    #[test]
    fn key_modifiers_debug() {
        assert_eq!(
            format!("{:?}", KeyModifiers::CONTROL | KeyModifiers::ALT),
            "KeyModifiers(CONTROL | ALT)"
        );
        assert_eq!(format!("{:?}", KeyModifiers::NONE), "KeyModifiers(NONE)");
    }
}
