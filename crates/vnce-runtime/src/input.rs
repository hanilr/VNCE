//! Keyboard, mouse and gamepad state for fixed-timestep updates.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::{Duration, Instant};

use vnce_core::Position;
use vnce_term::input::{MouseButton, MouseEvent, MouseEventKind, TouchEvent, TouchPhase};
use vnce_term::{
    Event, GamepadAxis, GamepadButton, GamepadEventKind, GamepadId, KeyCode, KeyEventKind,
    KeyModifiers,
};

/// Stick and trigger values closer to rest than this count as `0.0` in
/// [`InputState::axis`] (worn sticks rarely rest exactly at the center).
pub const DEAD_ZONE: f32 = 0.15;

/// A stick pushed this far (or a trigger pulled this far) counts as held for
/// [`InputState::is_stick_down`] and for stick bindings of actions.
pub const STICK_PRESS: f32 = 0.5;

/// A stick direction: an axis and its sign (`true` for the positive side).
type StickDirection = (GamepadAxis, bool);

/// Presses of the same button at most this far apart, on the same cell, count as a double
/// (or triple, ...) click.
pub const CLICK_INTERVAL: Duration = Duration::from_millis(400);

/// The number of mouse buttons tracked ([`MouseButton::ALL`]).
const BUTTONS: usize = MouseButton::ALL.len();

/// A mouse button held down after the pointer moved away from where it was pressed (see
/// [`InputState::drag`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Drag {
    /// The cell where the button was pressed.
    pub start: Position,
    /// The pixel where the button was pressed, when known.
    pub start_pixel: Option<(u32, u32)>,
    /// How far the pointer is from the start, in cells (positive is right / down).
    pub cells: (i32, i32),
    /// How far the pointer is from the start, in pixels, when both are known.
    pub pixels: Option<(i32, i32)>,
}

/// A finger on the screen (see [`InputState::touches`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Touch {
    /// Which finger (the same while it stays on the screen).
    pub id: u64,
    /// The cell under it now.
    pub cell: Position,
    /// The pixel under it now.
    pub pixel: (u32, u32),
    /// The cell where it touched the screen.
    pub start: Position,
    /// The pixel where it touched the screen.
    pub start_pixel: (u32, u32),
}

/// Where a held button was pressed, and whether the pointer moved off since.
#[derive(Debug, Clone, Copy)]
struct Press {
    cell: Position,
    pixel: Option<(u32, u32)>,
    moved: bool,
}

/// The last press of a button: when, where and how many clicks it made in a row.
#[derive(Debug, Clone, Copy)]
struct Click {
    at: Instant,
    cell: Position,
    count: u8,
}

/// A connected gamepad as seen by [`InputState`].
#[derive(Debug, Clone, PartialEq)]
pub struct Gamepad {
    id: GamepadId,
    name: String,
    buttons: HashSet<GamepadButton>,
    axes: [f32; 6],
}

impl Gamepad {
    /// The pad's id.
    #[must_use]
    pub fn id(&self) -> GamepadId {
        self.id
    }

    /// The pad's name as the system reports it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns `true` while `button` is held down on this pad.
    #[must_use]
    pub fn is_down(&self, button: GamepadButton) -> bool {
        self.buttons.contains(&button)
    }

    /// The value of `axis` on this pad with the [`DEAD_ZONE`] applied.
    #[must_use]
    pub fn axis(&self, axis: GamepadAxis) -> f32 {
        apply_dead_zone(self.axes[axis.index()])
    }

    /// The value of `axis` as the pad reported it.
    #[must_use]
    pub fn axis_raw(&self, axis: GamepadAxis) -> f32 {
        self.axes[axis.index()]
    }
}

/// Which keys and mouse buttons are held down, and what changed since the previous update.
///
/// "Pressed" and "released" are reported in exactly one [`Game::update`](crate::Game)
/// call, even when several frames pass between two updates or several updates run in one
/// frame.
///
/// Character keys are case-insensitive: `Char('A')` and `Char('a')` are the same key, so
/// pressing or releasing Shift while a letter is held never leaves a key stuck.
///
/// On terminals that do not report key releases
/// ([`InputState::key_release_events`] is `false`), a key counts as released when no
/// press or repeat arrived for [`RunConfig::key_hold_timeout`](crate::RunConfig). Because
/// the operating system only repeats the most recently pressed key, holding two keys at
/// once is only reliable on terminals that report releases.
#[derive(Debug, Clone)]
pub struct InputState {
    key_release_events: bool,
    hold_timeout: Duration,
    /// Keys held down, with the time of their last press or repeat.
    down: HashMap<KeyCode, Instant>,
    /// Changes collected since the previous update.
    pending: Changes,
    /// Changes visible during the current update.
    current: Changes,
    modifiers: KeyModifiers,
    mouse_position: Option<Position>,
    mouse_pixel: Option<(u32, u32)>,
    /// Whether the pointer is over the window (until a native window says it left).
    mouse_inside: bool,
    mouse_down: [bool; BUTTONS],
    /// Where each held button was pressed.
    presses: [Option<Press>; BUTTONS],
    /// The last press of each button, for click counts.
    clicks: [Option<Click>; BUTTONS],
    /// Smooth scrolling not yet turned into whole steps, in 1/120 steps.
    scroll_rest: (i32, i32),
    /// The fingers on the screen, in the order they touched it.
    touches: Vec<Touch>,
    /// Connected gamepads by id.
    pads: BTreeMap<GamepadId, Gamepad>,
}

/// Changes between two updates.
#[derive(Debug, Clone, Default)]
struct Changes {
    pressed: HashSet<KeyCode>,
    released: HashSet<KeyCode>,
    mouse_pressed: [bool; BUTTONS],
    mouse_released: [bool; BUTTONS],
    /// The click count of each button's press, 0 when it was not pressed.
    click_counts: [u8; BUTTONS],
    scroll: (i32, i32),
    scroll_exact: (f32, f32),
    motion: (i32, i32),
    pad_pressed: HashSet<(GamepadId, GamepadButton)>,
    pad_released: HashSet<(GamepadId, GamepadButton)>,
    stick_pressed: HashSet<(GamepadId, StickDirection)>,
    stick_released: HashSet<(GamepadId, StickDirection)>,
}

impl Changes {
    fn clear(&mut self) {
        self.pressed.clear();
        self.released.clear();
        self.mouse_pressed = [false; BUTTONS];
        self.mouse_released = [false; BUTTONS];
        self.click_counts = [0; BUTTONS];
        self.scroll = (0, 0);
        self.scroll_exact = (0.0, 0.0);
        self.motion = (0, 0);
        self.pad_pressed.clear();
        self.pad_released.clear();
        self.stick_pressed.clear();
        self.stick_released.clear();
    }
}

/// `value` with the dead zone cut out and the rest stretched back to the full range.
fn apply_dead_zone(value: f32) -> f32 {
    let size = value.abs();
    if size <= DEAD_ZONE || value.is_nan() {
        0.0
    } else {
        value.signum() * ((size - DEAD_ZONE) / (1.0 - DEAD_ZONE)).min(1.0)
    }
}

/// Whether `value` holds the stick direction `positive`.
fn holds(value: f32, positive: bool) -> bool {
    if positive {
        value >= STICK_PRESS
    } else {
        value <= -STICK_PRESS
    }
}

impl InputState {
    /// Creates an empty input state.
    #[must_use]
    pub fn new(key_release_events: bool, hold_timeout: Duration) -> Self {
        Self {
            key_release_events,
            hold_timeout,
            down: HashMap::new(),
            pending: Changes::default(),
            current: Changes::default(),
            modifiers: KeyModifiers::NONE,
            mouse_position: None,
            mouse_pixel: None,
            mouse_inside: false,
            mouse_down: [false; BUTTONS],
            presses: [None; BUTTONS],
            clicks: [None; BUTTONS],
            scroll_rest: (0, 0),
            touches: Vec::new(),
            pads: BTreeMap::new(),
        }
    }

    /// Whether the terminal reports key releases. When `false`, releases are detected with
    /// a timeout.
    #[must_use]
    pub fn key_release_events(&self) -> bool {
        self.key_release_events
    }

    /// Returns `true` while `key` is held down.
    #[must_use]
    pub fn is_down(&self, key: KeyCode) -> bool {
        self.down.contains_key(&normalize(key))
    }

    /// Returns `true` if `key` was pressed since the previous update.
    #[must_use]
    pub fn was_pressed(&self, key: KeyCode) -> bool {
        self.current.pressed.contains(&normalize(key))
    }

    /// Returns `true` if `key` was released since the previous update.
    #[must_use]
    pub fn was_released(&self, key: KeyCode) -> bool {
        self.current.released.contains(&normalize(key))
    }

    /// Returns `true` if any of `keys` is held down.
    #[must_use]
    pub fn any_down(&self, keys: &[KeyCode]) -> bool {
        keys.iter().any(|&key| self.is_down(key))
    }

    /// All keys currently held down (characters in lowercase).
    pub fn keys_down(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.down.keys().copied()
    }

    /// Modifier keys of the most recent key or mouse event.
    #[must_use]
    pub fn modifiers(&self) -> KeyModifiers {
        self.modifiers
    }

    /// Last known mouse position, if the mouse was seen.
    #[must_use]
    pub fn mouse_position(&self) -> Option<Position> {
        self.mouse_position
    }

    /// Last known mouse position in pixels of the text area, when the window or the
    /// terminal reported it (see `MouseEvent::pixel`).
    #[must_use]
    pub fn mouse_pixel(&self) -> Option<(u32, u32)> {
        self.mouse_pixel
    }

    /// Whether the pointer is over the window: `true` once the mouse was seen, `false`
    /// after a native window reported that it left.
    #[must_use]
    pub fn mouse_inside(&self) -> bool {
        self.mouse_inside
    }

    /// Returns `true` while `button` is held down.
    #[must_use]
    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        self.mouse_down[button.index()]
    }

    /// Returns `true` if `button` was pressed since the previous update.
    #[must_use]
    pub fn was_mouse_pressed(&self, button: MouseButton) -> bool {
        self.current.mouse_pressed[button.index()]
    }

    /// Returns `true` if `button` was released since the previous update.
    #[must_use]
    pub fn was_mouse_released(&self, button: MouseButton) -> bool {
        self.current.mouse_released[button.index()]
    }

    /// The click count of `button`'s press in this update: 1 for a single click, 2 for a
    /// double click, 3 for a triple click (presses within [`CLICK_INTERVAL`] on the same
    /// cell), 0 when it was not pressed.
    #[must_use]
    pub fn click_count(&self, button: MouseButton) -> u8 {
        self.current.click_counts[button.index()]
    }

    /// Returns `true` if `button` was pressed for the second time in a row (or more) in
    /// this update.
    #[must_use]
    pub fn was_double_clicked(&self, button: MouseButton) -> bool {
        self.click_count(button) >= 2
    }

    /// The drag of `button`: while it is held after the pointer moved away from the cell
    /// (or 4 pixels) where it was pressed. Ends when the button is released.
    #[must_use]
    pub fn drag(&self, button: MouseButton) -> Option<Drag> {
        let press = self.presses[button.index()].filter(|p| p.moved)?;
        let now = self.mouse_position?;
        let pixels = match (press.pixel, self.mouse_pixel) {
            (Some(from), Some(to)) => Some((pixel_delta(from.0, to.0), pixel_delta(from.1, to.1))),
            _ => None,
        };
        Some(Drag {
            start: press.cell,
            start_pixel: press.pixel,
            cells: (
                i32::from(now.x) - i32::from(press.cell.x),
                i32::from(now.y) - i32::from(press.cell.y),
            ),
            pixels,
        })
    }

    /// Scroll since the previous update in whole steps: `(horizontal, vertical)`, positive
    /// is right / down. Smooth scrolling counts once it adds up to a step.
    #[must_use]
    pub fn scroll(&self) -> (i32, i32) {
        self.current.scroll
    }

    /// Scroll since the previous update in steps with fractions (smooth scrolling of
    /// touchpads in a window): `(horizontal, vertical)`, positive is right / down.
    #[must_use]
    pub fn scroll_exact(&self) -> (f32, f32) {
        self.current.scroll_exact
    }

    /// The fingers on the screen now, in the order they touched it (touch screens in a
    /// native window). For on-screen controls and gestures; the first finger also moves
    /// the mouse on phones.
    pub fn touches(&self) -> impl Iterator<Item = &Touch> + '_ {
        self.touches.iter()
    }

    /// The finger `id`, while it is on the screen.
    #[must_use]
    pub fn touch(&self, id: u64) -> Option<&Touch> {
        self.touches.iter().find(|touch| touch.id == id)
    }

    /// Raw mouse motion since the previous update, in the device's units, while a native
    /// window grabs the pointer (`Context::set_cursor_grab`): for mouse look.
    #[must_use]
    pub fn mouse_motion(&self) -> (i32, i32) {
        self.current.motion
    }

    /// The connected gamepads, by id.
    pub fn gamepads(&self) -> impl Iterator<Item = &Gamepad> + '_ {
        self.pads.values()
    }

    /// The gamepad `id`, if it is connected.
    #[must_use]
    pub fn gamepad(&self, id: GamepadId) -> Option<&Gamepad> {
        self.pads.get(&id)
    }

    /// Returns `true` while `button` is held down on any gamepad.
    #[must_use]
    pub fn is_button_down(&self, button: GamepadButton) -> bool {
        self.pads.values().any(|pad| pad.is_down(button))
    }

    /// Returns `true` if `button` was pressed on any gamepad since the previous update.
    #[must_use]
    pub fn was_button_pressed(&self, button: GamepadButton) -> bool {
        self.current.pad_pressed.iter().any(|&(_, b)| b == button)
    }

    /// Returns `true` if `button` was released on any gamepad since the previous update.
    #[must_use]
    pub fn was_button_released(&self, button: GamepadButton) -> bool {
        self.current.pad_released.iter().any(|&(_, b)| b == button)
    }

    /// Returns `true` if `button` was pressed on pad `id` since the previous update (for
    /// games with a pad per player).
    #[must_use]
    pub fn was_pad_button_pressed(&self, id: GamepadId, button: GamepadButton) -> bool {
        self.current.pad_pressed.contains(&(id, button))
    }

    /// The value of `axis` with the [`DEAD_ZONE`] applied; with several pads, the one
    /// pushed furthest. `0.0` without pads.
    #[must_use]
    pub fn axis(&self, axis: GamepadAxis) -> f32 {
        self.pads
            .values()
            .map(|pad| pad.axis(axis))
            .fold(0.0, |best, v| if v.abs() > best.abs() { v } else { best })
    }

    /// Returns `true` while a stick (or trigger) of any pad is pushed past
    /// [`STICK_PRESS`] in the direction of `axis` (`positive`: right / up / pulled).
    #[must_use]
    pub fn is_stick_down(&self, axis: GamepadAxis, positive: bool) -> bool {
        self.pads
            .values()
            .any(|pad| holds(pad.axes[axis.index()], positive))
    }

    /// Returns `true` if a stick was pushed past [`STICK_PRESS`] in that direction since
    /// the previous update (a menu step per push).
    #[must_use]
    pub fn was_stick_pressed(&self, axis: GamepadAxis, positive: bool) -> bool {
        self.current
            .stick_pressed
            .iter()
            .any(|&(_, direction)| direction == (axis, positive))
    }

    /// Returns `true` if a stick came back from that direction since the previous update.
    #[must_use]
    pub fn was_stick_released(&self, axis: GamepadAxis, positive: bool) -> bool {
        self.current
            .stick_released
            .iter()
            .any(|&(_, direction)| direction == (axis, positive))
    }

    fn handle_gamepad(&mut self, id: GamepadId, kind: &GamepadEventKind) {
        match kind {
            GamepadEventKind::Connected(name) => {
                self.pads.entry(id).or_insert_with(|| Gamepad {
                    id,
                    name: name.clone(),
                    buttons: HashSet::new(),
                    axes: [0.0; 6],
                });
            }
            GamepadEventKind::Disconnected => {
                if let Some(pad) = self.pads.remove(&id) {
                    for button in pad.buttons {
                        self.pending.pad_released.insert((id, button));
                    }
                    for axis in GamepadAxis::ALL {
                        for positive in [false, true] {
                            if holds(pad.axes[axis.index()], positive) {
                                self.pending.stick_released.insert((id, (axis, positive)));
                            }
                        }
                    }
                }
            }
            GamepadEventKind::ButtonPressed(button) => {
                let pad = self.pad_entry(id);
                if pad.buttons.insert(*button) {
                    self.pending.pad_pressed.insert((id, *button));
                }
            }
            GamepadEventKind::ButtonReleased(button) => {
                let pad = self.pad_entry(id);
                if pad.buttons.remove(button) {
                    self.pending.pad_released.insert((id, *button));
                }
            }
            GamepadEventKind::AxisChanged(axis, value) => {
                let value = if value.is_nan() {
                    0.0
                } else {
                    value.clamp(-1.0, 1.0)
                };
                let pad = self.pad_entry(id);
                let old = std::mem::replace(&mut pad.axes[axis.index()], value);
                for positive in [false, true] {
                    match (holds(old, positive), holds(value, positive)) {
                        (false, true) => {
                            self.pending.stick_pressed.insert((id, (*axis, positive)));
                        }
                        (true, false) => {
                            self.pending.stick_released.insert((id, (*axis, positive)));
                        }
                        _ => {}
                    }
                }
            }
            // Later kinds of gamepad events change nothing here.
            _ => {}
        }
    }

    /// The pad `id`, added unnamed if its connection was missed.
    fn pad_entry(&mut self, id: GamepadId) -> &mut Gamepad {
        self.pads.entry(id).or_insert_with(|| Gamepad {
            id,
            name: String::new(),
            buttons: HashSet::new(),
            axes: [0.0; 6],
        })
    }

    /// Updates the state with an input event received at `now`.
    pub fn handle_event(&mut self, event: &Event, now: Instant) {
        match event {
            Event::Key(key) => {
                self.modifiers = key.modifiers;
                let code = normalize(key.code);
                match key.kind {
                    KeyEventKind::Press | KeyEventKind::Repeat => {
                        if self.down.insert(code, now).is_none() {
                            self.pending.pressed.insert(code);
                        }
                    }
                    KeyEventKind::Release if self.down.remove(&code).is_some() => {
                        self.pending.released.insert(code);
                    }
                    // Releases of keys that were not held and later kinds of key events
                    // change no held keys.
                    _ => {}
                }
            }
            Event::Mouse(mouse) => self.handle_mouse(mouse, now),
            Event::Touch(touch) => self.handle_touch(touch),
            Event::FocusLost => self.release_all(),
            Event::Gamepad(pad) => self.handle_gamepad(pad.id, &pad.kind),
            // Resizes, focus gains, pastes, closing and later kinds of events change no
            // held keys or buttons.
            _ => {}
        }
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent, now: Instant) {
        self.modifiers = mouse.modifiers;
        let cell = Position::new(mouse.column, mouse.row);
        self.mouse_position = Some(cell);
        self.mouse_pixel = mouse.pixel;
        self.mouse_inside = true;
        match mouse.kind {
            MouseEventKind::Down(button) => {
                let index = button.index();
                self.mouse_down[index] = true;
                self.pending.mouse_pressed[index] = true;
                let count = match self.clicks[index] {
                    Some(last)
                        if last.cell == cell
                            && now.saturating_duration_since(last.at) <= CLICK_INTERVAL =>
                    {
                        last.count.saturating_add(1)
                    }
                    _ => 1,
                };
                self.clicks[index] = Some(Click {
                    at: now,
                    cell,
                    count,
                });
                self.pending.click_counts[index] = count;
                self.presses[index] = Some(Press {
                    cell,
                    pixel: mouse.pixel,
                    moved: false,
                });
            }
            MouseEventKind::Up(button) => {
                let index = button.index();
                self.mouse_down[index] = false;
                self.pending.mouse_released[index] = true;
                self.presses[index] = None;
            }
            MouseEventKind::ScrollDown => self.scroll_steps(0, 1),
            MouseEventKind::ScrollUp => self.scroll_steps(0, -1),
            MouseEventKind::ScrollRight => self.scroll_steps(1, 0),
            MouseEventKind::ScrollLeft => self.scroll_steps(-1, 0),
            MouseEventKind::ScrollBy { x, y } => {
                #[allow(clippy::cast_precision_loss, reason = "scroll amounts are small")]
                let exact = (x as f32 / 120.0, y as f32 / 120.0);
                self.pending.scroll_exact.0 += exact.0;
                self.pending.scroll_exact.1 += exact.1;
                let rest = (self.scroll_rest.0 + x, self.scroll_rest.1 + y);
                self.pending.scroll.0 += rest.0 / 120;
                self.pending.scroll.1 += rest.1 / 120;
                self.scroll_rest = (rest.0 % 120, rest.1 % 120);
            }
            MouseEventKind::Motion { x, y } => {
                self.pending.motion.0 = self.pending.motion.0.saturating_add(x);
                self.pending.motion.1 = self.pending.motion.1.saturating_add(y);
            }
            MouseEventKind::Left => self.mouse_inside = false,
            // Moves, drags, entering and later kinds: the position is all they change.
            _ => {}
        }
        // A held button whose pointer left its cell (or moved 4 pixels) starts a drag.
        for press in self.presses.iter_mut().flatten() {
            let far = match (press.pixel, mouse.pixel) {
                (Some(from), Some(to)) => {
                    pixel_delta(from.0, to.0).abs() >= 4 || pixel_delta(from.1, to.1).abs() >= 4
                }
                _ => false,
            };
            press.moved |= press.cell != cell || far;
        }
    }

    fn handle_touch(&mut self, event: &TouchEvent) {
        let cell = Position::new(event.column, event.row);
        match event.phase {
            TouchPhase::Started => {
                self.touches.retain(|touch| touch.id != event.id);
                self.touches.push(Touch {
                    id: event.id,
                    cell,
                    pixel: event.pixel,
                    start: cell,
                    start_pixel: event.pixel,
                });
            }
            TouchPhase::Moved => {
                if let Some(touch) = self.touches.iter_mut().find(|t| t.id == event.id) {
                    touch.cell = cell;
                    touch.pixel = event.pixel;
                }
            }
            // Ended, cancelled and later phases: the finger is gone.
            _ => self.touches.retain(|touch| touch.id != event.id),
        }
    }

    /// Adds whole scroll steps.
    fn scroll_steps(&mut self, x: i32, y: i32) {
        self.pending.scroll.0 += x;
        self.pending.scroll.1 += y;
        #[allow(clippy::cast_precision_loss, reason = "one step")]
        let exact = (x as f32, y as f32);
        self.pending.scroll_exact.0 += exact.0;
        self.pending.scroll_exact.1 += exact.1;
    }

    /// Releases every key and mouse button (used when the window loses focus, because
    /// releases that happen in another window are never reported).
    pub fn release_all(&mut self) {
        for (key, _) in self.down.drain() {
            self.pending.released.insert(key);
        }
        for index in 0..self.mouse_down.len() {
            if self.mouse_down[index] {
                self.mouse_down[index] = false;
                self.pending.mouse_released[index] = true;
            }
        }
        self.presses = [None; BUTTONS];
        self.touches.clear();
        self.modifiers = KeyModifiers::NONE;
    }

    /// Starts an update at `now`: applies release timeouts and makes the collected changes
    /// visible.
    pub(crate) fn begin_update(&mut self, now: Instant) {
        if !self.key_release_events {
            let timeout = self.hold_timeout;
            let pending = &mut self.pending;
            self.down.retain(|key, last_seen| {
                let held = now.saturating_duration_since(*last_seen) < timeout;
                if !held {
                    pending.released.insert(*key);
                }
                held
            });
        }
        std::mem::swap(&mut self.current, &mut self.pending);
        self.pending.clear();
    }

    /// Ends an update: the changes have been seen.
    pub(crate) fn end_update(&mut self) {
        self.current.clear();
    }

    pub(crate) fn set_key_release_events(&mut self, enabled: bool) {
        self.key_release_events = enabled;
    }

    pub(crate) fn set_hold_timeout(&mut self, timeout: Duration) {
        self.hold_timeout = timeout;
    }
}

/// Makes keys comparable regardless of Shift: letters become lowercase and `BackTab`
/// (Shift+Tab) becomes `Tab`.
fn normalize(key: KeyCode) -> KeyCode {
    match key {
        KeyCode::Char(c) if c.is_uppercase() => {
            let mut lower = c.to_lowercase();
            match (lower.next(), lower.next()) {
                (Some(single), None) => KeyCode::Char(single),
                _ => key,
            }
        }
        KeyCode::BackTab => KeyCode::Tab,
        other => other,
    }
}

/// `to - from` of two pixel coordinates.
fn pixel_delta(from: u32, to: u32) -> i32 {
    let delta = i64::from(to) - i64::from(from);
    i32::try_from(delta).unwrap_or(if delta < 0 { i32::MIN } else { i32::MAX })
}

#[cfg(test)]
mod tests {
    use vnce_term::KeyEvent;
    use vnce_term::input::MouseEvent;

    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn key(code: KeyCode, kind: KeyEventKind) -> Event {
        Event::Key(KeyEvent {
            code,
            modifiers: KeyModifiers::NONE,
            kind,
        })
    }

    fn mouse(kind: MouseEventKind) -> Event {
        Event::Mouse(MouseEvent::new(kind, 4, 2, KeyModifiers::NONE))
    }

    #[test]
    fn press_and_release_with_release_events() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let a = KeyCode::Char('a');

        input.handle_event(&key(a, KeyEventKind::Press), t);
        input.begin_update(t);
        assert!(input.is_down(a) && input.was_pressed(a) && !input.was_released(a));
        input.end_update();

        // Repeats do not count as new presses, and no timeout applies.
        input.handle_event(&key(a, KeyEventKind::Repeat), t + MS * 10);
        input.begin_update(t + MS * 5000);
        assert!(input.is_down(a) && !input.was_pressed(a));
        input.end_update();

        input.handle_event(&key(a, KeyEventKind::Release), t + MS * 6000);
        input.begin_update(t + MS * 6000);
        assert!(!input.is_down(a) && input.was_released(a));
        input.end_update();
        input.begin_update(t + MS * 6020);
        assert!(!input.was_released(a));
    }

    #[test]
    fn changes_wait_for_the_next_update() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let a = KeyCode::Char('a');
        // A tap shorter than one update is still seen.
        input.handle_event(&key(a, KeyEventKind::Press), t);
        input.handle_event(&key(a, KeyEventKind::Release), t + MS);
        input.begin_update(t + MS * 16);
        assert!(input.was_pressed(a) && input.was_released(a) && !input.is_down(a));
    }

    #[test]
    fn timeout_releases_keys_without_release_events() {
        let t = Instant::now();
        let mut input = InputState::new(false, MS * 500);
        let up = KeyCode::Up;

        input.handle_event(&key(up, KeyEventKind::Press), t);
        input.begin_update(t + MS * 100);
        assert!(input.is_down(up) && input.was_pressed(up));
        input.end_update();

        // Repeats keep the key held.
        input.handle_event(&key(up, KeyEventKind::Press), t + MS * 450);
        input.begin_update(t + MS * 900);
        assert!(input.is_down(up) && !input.was_pressed(up));
        input.end_update();

        input.begin_update(t + MS * 950);
        assert!(!input.is_down(up) && input.was_released(up));
    }

    #[test]
    fn letters_are_case_insensitive() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        input.handle_event(&key(KeyCode::Char('A'), KeyEventKind::Press), t);
        input.handle_event(&key(KeyCode::Char('a'), KeyEventKind::Release), t);
        input.begin_update(t);
        assert!(!input.is_down(KeyCode::Char('A')));
        assert!(input.was_released(KeyCode::Char('A')));

        input.handle_event(&key(KeyCode::BackTab, KeyEventKind::Press), t);
        assert!(input.is_down(KeyCode::Tab));
        assert!(input.any_down(&[KeyCode::Esc, KeyCode::BackTab]));
        assert_eq!(input.keys_down().collect::<Vec<_>>(), vec![KeyCode::Tab]);
    }

    #[test]
    fn focus_loss_releases_everything() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        input.handle_event(&key(KeyCode::Left, KeyEventKind::Press), t);
        input.handle_event(&mouse(MouseEventKind::Down(MouseButton::Left)), t);
        input.handle_event(&Event::FocusLost, t);
        input.begin_update(t);
        assert!(!input.is_down(KeyCode::Left));
        assert!(input.was_released(KeyCode::Left));
        assert!(!input.is_mouse_down(MouseButton::Left));
        assert!(input.was_mouse_released(MouseButton::Left));
    }

    #[test]
    fn mouse_state() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        input.handle_event(&mouse(MouseEventKind::Down(MouseButton::Right)), t);
        input.handle_event(&mouse(MouseEventKind::ScrollDown), t);
        input.handle_event(&mouse(MouseEventKind::ScrollDown), t);
        input.handle_event(&mouse(MouseEventKind::ScrollLeft), t);
        input.begin_update(t);
        assert_eq!(input.mouse_position(), Some(Position::new(4, 2)));
        assert!(input.is_mouse_down(MouseButton::Right));
        assert!(input.was_mouse_pressed(MouseButton::Right));
        assert!(!input.was_mouse_pressed(MouseButton::Left));
        assert_eq!(input.scroll(), (-1, 2));
        input.end_update();
        assert_eq!(input.scroll(), (0, 0));

        input.handle_event(&mouse(MouseEventKind::Up(MouseButton::Right)), t);
        input.begin_update(t);
        assert!(input.was_mouse_released(MouseButton::Right));
        assert!(!input.is_mouse_down(MouseButton::Right));
    }

    fn pad(id: u32, kind: GamepadEventKind) -> Event {
        Event::Gamepad(vnce_term::GamepadEvent::new(GamepadId::new(id), kind))
    }

    #[test]
    fn gamepad_buttons_and_pads() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        input.handle_event(&pad(1, GamepadEventKind::Connected("Pad".into())), t);
        input.handle_event(&pad(2, GamepadEventKind::Connected("Other".into())), t);
        assert_eq!(input.gamepads().count(), 2);
        assert_eq!(
            input.gamepad(GamepadId::new(1)).map(Gamepad::name),
            Some("Pad")
        );
        let south = GamepadButton::South;
        input.handle_event(&pad(2, GamepadEventKind::ButtonPressed(south)), t);
        input.begin_update(t);
        assert!(input.is_button_down(south) && input.was_button_pressed(south));
        assert!(input.was_pad_button_pressed(GamepadId::new(2), south));
        assert!(!input.was_pad_button_pressed(GamepadId::new(1), south));
        input.end_update();
        input.begin_update(t);
        assert!(input.is_button_down(south) && !input.was_button_pressed(south));
        input.end_update();
        // Unplugging releases what it held.
        input.handle_event(&pad(2, GamepadEventKind::Disconnected), t);
        input.begin_update(t);
        assert!(!input.is_button_down(south) && input.was_button_released(south));
        assert_eq!(input.gamepads().count(), 1);
        input.end_update();
        // Focus does not release pads (they keep working in the background).
        input.handle_event(&pad(1, GamepadEventKind::ButtonPressed(south)), t);
        input.handle_event(&Event::FocusLost, t);
        input.begin_update(t);
        assert!(input.is_button_down(south));
    }

    #[test]
    fn sticks_dead_zone_and_directions() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let x = GamepadAxis::LeftX;
        input.handle_event(&pad(0, GamepadEventKind::AxisChanged(x, 0.1)), t);
        input.begin_update(t);
        assert!(input.axis(x).abs() < f32::EPSILON, "inside the dead zone");
        assert!(!input.is_stick_down(x, true));
        input.end_update();
        input.handle_event(&pad(0, GamepadEventKind::AxisChanged(x, -0.8)), t);
        input.begin_update(t);
        assert!(input.axis(x) < -0.7);
        assert!(input.is_stick_down(x, false) && input.was_stick_pressed(x, false));
        assert!(!input.is_stick_down(x, true));
        let pad0 = input.gamepad(GamepadId::new(0)).unwrap();
        assert!((pad0.axis_raw(x) + 0.8).abs() < f32::EPSILON);
        input.end_update();
        input.handle_event(&pad(0, GamepadEventKind::AxisChanged(x, 1.0)), t);
        input.begin_update(t);
        assert!(
            (input.axis(x) - 1.0).abs() < f32::EPSILON,
            "full range after the zone"
        );
        assert!(input.was_stick_released(x, false) && input.was_stick_pressed(x, true));
        input.end_update();
        input.handle_event(&pad(0, GamepadEventKind::AxisChanged(x, f32::NAN)), t);
        input.begin_update(t);
        assert!(input.axis(x).abs() < f32::EPSILON && input.was_stick_released(x, true));
    }

    fn mouse_at(kind: MouseEventKind, column: u16, row: u16, pixel: Option<(u32, u32)>) -> Event {
        let event = MouseEvent::new(kind, column, row, KeyModifiers::NONE);
        Event::Mouse(match pixel {
            Some((x, y)) => event.with_pixel(x, y),
            None => event,
        })
    }

    /// Runs one update with `events` at `t` and returns the state during it.
    fn update(input: &mut InputState, t: Instant, events: &[Event]) {
        input.end_update();
        for event in events {
            input.handle_event(event, t);
        }
        input.begin_update(t);
    }

    #[test]
    fn clicks_count_in_a_row_on_the_same_cell() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let left = MouseButton::Left;
        let down = |c| mouse_at(MouseEventKind::Down(left), c, 1, None);
        let up = |c| mouse_at(MouseEventKind::Up(left), c, 1, None);
        update(&mut input, t, &[down(3), up(3)]);
        assert_eq!(input.click_count(left), 1);
        assert!(!input.was_double_clicked(left));
        update(&mut input, t + MS * 300, &[down(3), up(3)]);
        assert_eq!(input.click_count(left), 2);
        assert!(input.was_double_clicked(left));
        update(&mut input, t + MS * 600, &[down(3)]);
        assert_eq!(input.click_count(left), 3);
        // No press in this update.
        update(&mut input, t + MS * 610, &[up(3)]);
        assert_eq!(input.click_count(left), 0);
        // Too late, or another cell: a single click again.
        update(&mut input, t + MS * 1200, &[down(3), up(3)]);
        assert_eq!(input.click_count(left), 1);
        update(&mut input, t + MS * 1300, &[down(4), up(4)]);
        assert_eq!(input.click_count(left), 1);
        // Back and forward buttons count on their own.
        update(
            &mut input,
            t + MS * 1400,
            &[mouse_at(
                MouseEventKind::Down(MouseButton::Back),
                4,
                1,
                None,
            )],
        );
        assert!(
            input.is_mouse_down(MouseButton::Back) && input.was_mouse_pressed(MouseButton::Back)
        );
        assert_eq!(input.click_count(MouseButton::Back), 1);
        assert!(!input.is_mouse_down(MouseButton::Forward));
    }

    #[test]
    fn drags_start_when_the_pointer_leaves_its_cell() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let right = MouseButton::Right;
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::Down(right), 5, 5, Some((50, 100)))],
        );
        assert_eq!(input.drag(right), None);
        // Inside the cell, under 4 pixels: no drag yet.
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::Drag(right), 5, 5, Some((52, 101)))],
        );
        assert_eq!(input.drag(right), None);
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::Drag(right), 7, 4, Some((70, 80)))],
        );
        let drag = input.drag(right).expect("dragging");
        assert_eq!(
            (drag.start, drag.start_pixel),
            (Position::new(5, 5), Some((50, 100)))
        );
        assert_eq!((drag.cells, drag.pixels), ((2, -1), Some((20, -20))));
        assert_eq!(input.mouse_pixel(), Some((70, 80)));
        // Four pixels within the same cell start a drag too.
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::Up(right), 7, 4, Some((70, 80)))],
        );
        assert_eq!(input.drag(right), None);
        update(
            &mut input,
            t,
            &[
                mouse_at(MouseEventKind::Down(right), 1, 1, Some((10, 10))),
                mouse_at(MouseEventKind::Drag(right), 1, 1, Some((10, 14))),
            ],
        );
        assert_eq!(input.drag(right).map(|d| d.cells), Some((0, 0)));
        // Losing the focus ends it.
        input.release_all();
        assert_eq!(input.drag(right), None);
    }

    #[test]
    fn smooth_scrolling_adds_up_to_steps() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let by = |x, y| mouse_at(MouseEventKind::ScrollBy { x, y }, 0, 0, None);
        update(&mut input, t, &[by(0, 60)]);
        assert_eq!(input.scroll(), (0, 0));
        assert!((input.scroll_exact().1 - 0.5).abs() < 1e-6);
        update(&mut input, t, &[by(0, 90), by(-130, 0)]);
        assert_eq!(input.scroll(), (-1, 1));
        assert!((input.scroll_exact().0 + 130.0 / 120.0).abs() < 1e-6);
        // Whole steps count in both.
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::ScrollUp, 0, 0, None)],
        );
        assert_eq!(input.scroll(), (0, -1));
        assert!((input.scroll_exact().1 + 1.0).abs() < 1e-6);
    }

    #[test]
    fn raw_motion_and_leaving_the_window() {
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        assert!(!input.mouse_inside());
        update(
            &mut input,
            t,
            &[
                mouse_at(MouseEventKind::Entered, 1, 1, Some((5, 5))),
                mouse_at(MouseEventKind::Motion { x: 3, y: -2 }, 1, 1, Some((5, 5))),
                mouse_at(MouseEventKind::Motion { x: 4, y: 1 }, 1, 1, Some((5, 5))),
            ],
        );
        assert_eq!(input.mouse_motion(), (7, -1));
        assert!(input.mouse_inside());
        update(
            &mut input,
            t,
            &[mouse_at(MouseEventKind::Left, 1, 1, Some((5, 5)))],
        );
        assert_eq!(input.mouse_motion(), (0, 0));
        assert!(!input.mouse_inside());
    }

    #[test]
    fn fingers_are_followed_until_they_leave() {
        use vnce_term::{TouchEvent, TouchPhase};
        let t = Instant::now();
        let mut input = InputState::new(true, MS * 500);
        let touch =
            |id, phase, column, x| Event::Touch(TouchEvent::new(id, phase, column, 2, (x, 40)));
        input.handle_event(&touch(7, TouchPhase::Started, 1, 10), t);
        input.handle_event(&touch(9, TouchPhase::Started, 5, 50), t);
        input.handle_event(&touch(7, TouchPhase::Moved, 3, 30), t);
        let ids: Vec<u64> = input.touches().map(|f| f.id).collect();
        assert_eq!(ids, [7, 9]);
        let first = input.touch(7).expect("finger 7");
        assert_eq!(
            (first.start, first.cell),
            (Position::new(1, 2), Position::new(3, 2))
        );
        assert_eq!((first.start_pixel, first.pixel), ((10, 40), (30, 40)));
        input.handle_event(&touch(7, TouchPhase::Ended, 3, 30), t);
        input.handle_event(&touch(9, TouchPhase::Cancelled, 5, 50), t);
        assert_eq!(input.touches().count(), 0);
        // Losing the focus lifts every finger.
        input.handle_event(&touch(1, TouchPhase::Started, 0, 0), t);
        input.release_all();
        assert!(input.touch(1).is_none());
    }
}
