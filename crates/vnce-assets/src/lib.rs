//! # `vnce_assets`
//!
//! Assets for games made with vnce: pictures, sounds and text by name, loaded once and
//! shared, the same way in the terminal and in a window.
//!
//! - [`Assets`]: the store. `assets.image("hero")`, `assets.text("levels/1")`,
//!   `assets.bytes("data.bin")`, and `assets.sound("jump")` with the `audio` feature.
//! - [`AssetError`]: which asset failed, the file it came from and why ([`Reason`]).
//!
//! Pictures are PNG (feature `png`, on by default) or QOI; sounds are WAV, or OGG Vorbis
//! with the `ogg` feature; text is UTF-8.
//!
//! This crate is part of the **Variation** ecosystem.

mod error;
mod name;
mod source;
mod store;

pub use error::{AssetError, Reason};
pub use store::Assets;
