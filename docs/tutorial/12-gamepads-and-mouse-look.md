# 12. Gamepads and mouse look

In a native window (chapter 11) a game can be played with a controller, and the mouse can
turn a 3D camera the way first-person games do. Terminals cannot read gamepads, so the
same game keeps working there with the keyboard.

## Gamepads

Pads in the standard layout (Xbox, PlayStation and most others) are read with `gilrs`.
`ctx.input()` knows every connected pad:

| Method | Gives |
| --- | --- |
| `is_button_down(button)`, `was_button_pressed(button)`, `was_button_released(button)` | a button on any pad |
| `axis(axis)` | a stick or trigger on any pad, from −1 to 1 (triggers 0 to 1) |
| `is_stick_down(axis, positive)`, `was_stick_pressed(..)` | a stick pushed past half way, like a button |
| `gamepads()`, `gamepad(id)` | each pad with its name, buttons and axes |
| `was_pad_button_pressed(id, button)` | a button of one pad, for local multiplayer |

Buttons are named by their place: `South` is A on an Xbox pad and × on a PlayStation
pad, `East` is B or ○. Sticks count up as positive (`LeftY` is 1 pushed up), so negate it
for screen coordinates. Worn sticks rarely rest at the exact center: `axis` cuts out a
dead zone (`DEAD_ZONE`, 0.15) and stretches the rest back to the full range;
`Gamepad::axis_raw` gives the value as the pad reported it.

```rust
use std::time::{Duration, Instant};

use vnce::vnce_runtime::InputState;
use vnce::vnce_term::{Event, GamepadAxis, GamepadButton, GamepadEvent, GamepadEventKind, GamepadId};

// The engine feeds every event to the input state; here we do it by hand.
let mut input = InputState::new(true, Duration::from_millis(500));
let pad = GamepadId::new(0);
let now = Instant::now();
for kind in [
    GamepadEventKind::Connected("Pad".into()),
    GamepadEventKind::AxisChanged(GamepadAxis::LeftX, 0.1), // resting, inside the dead zone
    GamepadEventKind::AxisChanged(GamepadAxis::LeftY, 1.0), // pushed all the way up
    GamepadEventKind::ButtonPressed(GamepadButton::South),
] {
    input.handle_event(&Event::Gamepad(GamepadEvent::new(pad, kind)), now);
}
assert_eq!(input.axis(GamepadAxis::LeftX), 0.0);
assert_eq!(input.axis(GamepadAxis::LeftY), 1.0);
assert!(input.is_button_down(GamepadButton::South));
assert!(input.is_stick_down(GamepadAxis::LeftY, true));
assert_eq!(input.gamepads().count(), 1);
```

Pads that are connected or disconnected while the game runs arrive as
`Event::Gamepad` with `GamepadEventKind::Connected(name)` and `Disconnected` (its buttons
then count as released): a good moment to pause the game or to show "Player 2 joined".

## The same actions for every device

Bind pads to the actions of chapter 2 next to the keys, and the game needs no second
code path. Sticks make `axis` smooth; keys give whole steps:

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
    .bind(Action::Left, Binding::stick(GamepadAxis::LeftX, false))
    .bind(Action::Left, GamepadButton::DPadLeft)
    .bind(Action::Right, KeyCode::Right)
    .bind(Action::Right, Binding::stick(GamepadAxis::LeftX, true))
    .bind(Action::Right, GamepadButton::DPadRight)
    .bind(Action::Jump, ' ')
    .bind(Action::Jump, GamepadButton::South);
assert!(controls.bindings(Action::Jump).any(|b| b.is_gamepad()));
// In `update`: let dx = controls.axis(Action::Left, Action::Right, ctx.input());
```

A controls screen rebinds one device at a time with `rebind_device`, keeping the
bindings of the other device, and saves them as text (`pad:South`, `pad:LeftX-`) in the
save file of chapter 6; `replace_bindings` loads them back.

## Rumble

`ctx.rumble(strength, duration)` shakes every connected pad that can, at `strength` from
0 to 1: short and light for a pickup, longer and stronger for a crash. Terminals and
pads without motors ignore it.

```rust,no_run
use std::time::Duration;

use vnce::vnce_runtime::Context;

fn crashed(ctx: &Context) {
    ctx.rumble(0.8, Duration::from_millis(400));
}
```

## Touch screens

On phones and tablets (and touch screens in a window), `ctx.input().touches()` lists the
fingers on the screen with the cell and pixel under each. On phones the first finger also
acts as the left mouse button, so menus and tap-to-move (Isle's walking) work as they
are. For games played with a pad, `TouchControls` draws a d-pad and buttons over the game
and turns the fingers on them into a gamepad's buttons; feed its events to the input
state and the gamepad bindings above work by touch:

```rust
use vnce::vnce_core::{Position, Rect};
use vnce::vnce_term::{Event, GamepadButton, GamepadEventKind};
use vnce::vnce_ui::TouchControls;

let mut touch = TouchControls::new().button(GamepadButton::South, "Jump");
let screen = Rect::new(0, 0, 60, 20);
// In `update`: the fingers' cells (`ctx.input().touches().map(|t| t.cell)`).
let events = touch.update(screen, [Position::new(1, 15)]); // on the d-pad's left key
for event in &events {
    // ctx.feed_event(event);
    let _ = event;
}
assert!(events.iter().any(|e| matches!(e,
    Event::Gamepad(pad) if pad.kind == GamepadEventKind::ButtonPressed(GamepadButton::DPadLeft))));
// In `render`: touch.render(frame.area(), frame.buffer_mut());
```

The platformer example shows them at the first touch. Running on Android itself is in
[Shipping a game](../SHIPPING-GAMES.md) ("Phones and tablets").

## Mouse look

For a 3D camera, the mouse should turn the view without the pointer leaving the window.
`ctx.set_cursor_grab(true)` keeps it in (locked in place where the system allows, else
confined to the window); `input.mouse_motion()` then gives the raw motion of the mouse
since the last update. Hide the pointer while it is grabbed, and let it go when the
player stops looking or opens a menu:

```rust,no_run
use vnce::vnce_runtime::Context;
use vnce::vnce_term::input::MouseButton;

struct Look {
    yaw: f32,
    pitch: f32,
    looking: bool,
}

impl Look {
    /// In `update`: turns while the right button is held.
    fn update(&mut self, ctx: &Context) {
        let input = ctx.input();
        if input.was_mouse_pressed(MouseButton::Right) {
            self.looking = true;
            ctx.set_cursor_grab(true);
            ctx.set_cursor_visible(false);
        }
        if self.looking && !input.is_mouse_down(MouseButton::Right) {
            self.looking = false;
            ctx.set_cursor_grab(false);
            ctx.set_cursor_visible(true);
        }
        if self.looking {
            let (dx, dy) = input.mouse_motion();
            self.yaw += dx as f32 * 0.004;
            self.pitch = (self.pitch - dy as f32 * 0.004).clamp(-1.4, 1.4);
        }
    }
}
```

`vnce::vnce_core::math::direction(yaw, pitch)` turns the angles into the camera's
forward vector for `Camera3d::new` (chapter 10). Terminals ignore the grab and report no raw
motion; fall back to the pointer's own movement there (`input.drag(MouseButton::Right)`,
or the change of `mouse_pixel()`), as Glide's orbit camera does.

Next: [Text in every language](13-every-language.md).
