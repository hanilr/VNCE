//! # `vnce_term`
//!
//! Cross-platform terminal layer of the Variation CLI Engine:
//!
//! - Our own escape sequence writer (internal).
//! - [`backend`]: the [`Backend`] trait, the real-terminal [`CrosstermBackend`] and the
//!   in-memory [`TestBackend`].
//! - [`terminal`]: the double-buffered [`Terminal`] that only redraws changed cells.
//! - [`capabilities`]: what the terminal supports ([`Capabilities`]).
//! - [`input`]: keyboard, mouse, resize, focus, paste and gamepad [`Event`]s.
//! - [`gamepad`]: gamepad buttons and axes in a standard layout.
//! - Asking the terminal what it supports ([`TerminalInfo`]).
//! - [`graphics`]: how images are shown ([`GraphicsMode`]): Kitty, Sixel, iTerm2 or cells.
//!
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::term`.
//!
//! This crate is part of the **Variation** ecosystem.

// docs.rs shows which feature each item needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

mod ansi;
pub mod backend;
pub mod capabilities;
pub mod gamepad;
pub mod graphics;
pub mod input;
pub mod native;
mod query;
mod sys;
pub mod terminal;
mod tmux;

pub use backend::{Backend, CrosstermBackend, TestBackend};
pub use capabilities::Capabilities;
pub use gamepad::{GamepadAxis, GamepadButton, GamepadEvent, GamepadEventKind, GamepadId};
pub use graphics::{GraphicsMode, GraphicsProtocol};
pub use input::{
    CursorIcon, Event, ImeEvent, KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton,
    MouseEvent, MouseEventKind, ParseKeyCodeError, TouchEvent, TouchPhase,
};
pub use native::{ExternalImage, FrameView, ImageView, WindowRequest, WindowState};
pub use query::TerminalInfo;
pub use terminal::{Frame, Terminal, TerminalOptions};
