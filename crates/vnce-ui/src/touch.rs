//! On-screen controls for touch screens: [`TouchControls`].

use std::collections::BTreeSet;

use vnce_core::{Buffer, Color, Position, Rect, Style};
use vnce_term::{Event, GamepadButton, GamepadEvent, GamepadEventKind, GamepadId};

use crate::text::put_str;

/// The gamepad id of the on-screen controls (far from the ids of real pads).
pub const TOUCH_PAD: GamepadId = GamepadId::new(u32::MAX);

/// Cells of one d-pad key: wide enough for a thumb.
const KEY: (u16, u16) = (5, 3);
/// Cells of one button.
const BUTTON: (u16, u16) = (7, 3);

/// A d-pad and buttons drawn over the game for phones and tablets, which turn the fingers
/// on them into the buttons of a gamepad ([`TOUCH_PAD`]), so a game's gamepad bindings
/// (`ActionMap` with `GamepadButton::DPadLeft`, `South`, ...) work by touch.
///
/// Every update, give it the fingers' cells and feed the events it returns to the input
/// state (`Context::feed_event`); draw it over the game in `render`.
///
/// ```
/// use vnce_core::{Buffer, Position, Rect, Size};
/// use vnce_term::{Event, GamepadButton, GamepadEventKind};
/// use vnce_ui::{TouchControls, Widget};
///
/// let mut controls = TouchControls::new().button(GamepadButton::South, "A");
/// let area = Rect::new(0, 0, 60, 20);
/// // A finger on the left key of the d-pad (bottom left).
/// let events = controls.update(area, [Position::new(1, 15)]);
/// assert!(events.iter().any(|e| matches!(e,
///     Event::Gamepad(pad) if pad.kind == GamepadEventKind::ButtonPressed(GamepadButton::DPadLeft))));
/// // The finger lifts: the key is released.
/// let events = controls.update(area, []);
/// assert!(matches!(&events[..], [Event::Gamepad(pad)]
///     if pad.kind == GamepadEventKind::ButtonReleased(GamepadButton::DPadLeft)));
///
/// let mut buffer = Buffer::empty(Size::new(60, 20));
/// controls.render(area, &mut buffer);
/// ```
#[derive(Debug, Clone)]
pub struct TouchControls {
    dpad: bool,
    buttons: Vec<(GamepadButton, String)>,
    held: BTreeSet<GamepadButton>,
    connected: bool,
    style: Style,
    pressed_style: Style,
}

impl Default for TouchControls {
    fn default() -> Self {
        Self::new()
    }
}

impl TouchControls {
    /// A d-pad at the bottom left and no buttons yet.
    #[must_use]
    pub fn new() -> Self {
        Self {
            dpad: true,
            buttons: Vec::new(),
            held: BTreeSet::new(),
            connected: false,
            style: Style::new()
                .fg(Color::rgb(230, 230, 240))
                .bg(Color::rgb(60, 60, 80)),
            pressed_style: Style::new()
                .fg(Color::rgb(20, 20, 30))
                .bg(Color::rgb(240, 200, 90)),
        }
    }

    /// Without the d-pad (for games that only need buttons).
    #[must_use]
    pub fn without_dpad(mut self) -> Self {
        self.dpad = false;
        self
    }

    /// Adds a button at the bottom right, labeled `label` (the first added is the
    /// rightmost).
    #[must_use]
    pub fn button(mut self, button: GamepadButton, label: impl Into<String>) -> Self {
        self.buttons.push((button, label.into()));
        self
    }

    /// The colors of the keys, and of the keys being pressed.
    #[must_use]
    pub fn styles(mut self, style: Style, pressed: Style) -> Self {
        self.style = style;
        self.pressed_style = pressed;
        self
    }

    /// Where every key is in `area`.
    fn keys(&self, area: Rect) -> Vec<(GamepadButton, Rect, &str)> {
        let mut keys = Vec::new();
        let bottom = area.bottom();
        let at = |x: i32, y: i32, size: (u16, u16)| {
            let x = u16::try_from(x).ok()?;
            let y = u16::try_from(y).ok()?;
            let key = Rect::new(x, y, size.0, size.1);
            (key.right() <= area.right() && key.top() >= area.top()).then_some(key)
        };
        if self.dpad {
            let (w, h) = (i32::from(KEY.0), i32::from(KEY.1));
            let left = i32::from(area.left()) + 1;
            let top = i32::from(bottom) - 3 * h - 1;
            for (button, column, row, label) in [
                (GamepadButton::DPadUp, 1, 0, "▲"),
                (GamepadButton::DPadLeft, 0, 1, "◀"),
                (GamepadButton::DPadRight, 2, 1, "▶"),
                (GamepadButton::DPadDown, 1, 2, "▼"),
            ] {
                if let Some(key) = at(left + column * w, top + row * h, KEY) {
                    keys.push((button, key, label));
                }
            }
        }
        let (w, h) = (i32::from(BUTTON.0), i32::from(BUTTON.1));
        for (index, (button, label)) in self.buttons.iter().enumerate() {
            let index = i32::try_from(index).unwrap_or(i32::MAX);
            // Two rows from the right: 0 and 2 low, 1 and 3 higher and further left.
            let x = i32::from(area.right()) - 1 - (index + 1) * (w + 1);
            let y = i32::from(bottom) - h - 1 - (index % 2) * (h + 1);
            if let Some(key) = at(x, y, BUTTON) {
                keys.push((*button, key, label.as_str()));
            }
        }
        keys
    }

    /// Takes the cells under the fingers now (for example `InputState::touches` with each
    /// touch's `cell`) and returns the gamepad events for the keys that went down or up;
    /// feed them to the input state. The first call also connects the pad.
    pub fn update(
        &mut self,
        area: Rect,
        fingers: impl IntoIterator<Item = Position>,
    ) -> Vec<Event> {
        let keys = self.keys(area);
        let fingers: Vec<Position> = fingers.into_iter().collect();
        let held: BTreeSet<GamepadButton> = keys
            .iter()
            .filter(|(_, key, _)| fingers.iter().any(|&finger| key.contains(finger)))
            .map(|&(button, _, _)| button)
            .collect();
        let mut events = Vec::new();
        let event = |kind| Event::Gamepad(GamepadEvent::new(TOUCH_PAD, kind));
        if !self.connected {
            self.connected = true;
            events.push(event(GamepadEventKind::Connected(
                "Touch controls".to_owned(),
            )));
        }
        for &button in self.held.difference(&held) {
            events.push(event(GamepadEventKind::ButtonReleased(button)));
        }
        for &button in held.difference(&self.held) {
            events.push(event(GamepadEventKind::ButtonPressed(button)));
        }
        self.held = held;
        events
    }

    /// Whether `button` is held by a finger now.
    #[must_use]
    pub fn is_held(&self, button: GamepadButton) -> bool {
        self.held.contains(&button)
    }
}

impl crate::Widget for TouchControls {
    fn render(&self, area: Rect, buffer: &mut Buffer) {
        let area = area.intersection(buffer.area());
        for (button, key, label) in self.keys(area) {
            let style = if self.held.contains(&button) {
                self.pressed_style
            } else {
                self.style
            };
            buffer.set_style(key, style);
            for y in key.top()..key.bottom() {
                for x in key.left()..key.right() {
                    if let Some(cell) = buffer.cell_mut(x, y) {
                        cell.set_symbol(" ");
                    }
                }
            }
            let width = u16::try_from(label.chars().count()).unwrap_or(key.width);
            let x = key.left() + key.width.saturating_sub(width) / 2;
            put_str(
                buffer,
                x,
                key.top() + key.height / 2,
                key.right(),
                label,
                Style::new(),
            );
        }
    }
}
