//! # `vnce_assets`
//!
//! Assets for games made with vnce: pictures, sounds and text by name, loaded once and
//! shared, the same way in the terminal and in a window.
//!
//! - [`Assets`]: the store. `assets.image("hero")`, `assets.text("levels/1")`,
//!   `assets.bytes("data.bin")`, and `assets.sound("jump")` with the `audio` feature.
//! - [`AssetError`]: which asset failed, the file it came from and why ([`Reason`]).
//! - Where assets come from: a folder ([`Assets::folder`]), a pack file
//!   ([`Assets::open_pack`], written with [`PackWriter`]) or a pack in the binary
//!   ([`embed!`] with [`build::embed_folder`] in a build script). [`Assets::discover`]
//!   takes a folder while the game is developed and a pack next to it when it is shipped,
//!   without changing the game's code.
//! - Hot reload: [`Assets::reload_changed`] loads again the files changed in the folder
//!   while the game runs (on by default in debug builds), and says which ([`Reloaded`]).
//!
//! Pictures are PNG (feature `png`, on by default) or QOI; sounds are WAV, or OGG Vorbis
//! with the `ogg` feature; text is UTF-8.
//!
//! Games usually use it through the [`vnce`](https://docs.rs/vnce) crate, as `vnce::assets`.
//!
//! This crate is part of the **Variation** ecosystem.

// docs.rs shows which feature each item needs.
#![cfg_attr(docsrs, feature(doc_cfg))]

pub mod build;
mod error;
mod name;
mod pack;
mod source;
mod store;

pub use error::{AssetError, Reason};
pub use pack::PackWriter;
pub use store::{Assets, Reloaded};

/// Opens the pack a build script wrote with [`build::embed_folder`]: the assets are in the
/// binary, so the game ships as one file. `embed!()` reads `vnce-assets.pack`,
/// `embed!("name.pack")` a pack written with [`build::embed_folder_as`].
///
/// ```ignore
/// let mut assets = vnce_assets::embed!();
/// let hero = assets.image("hero")?;
/// ```
#[macro_export]
macro_rules! embed {
    () => {
        $crate::embed!("vnce-assets.pack")
    };
    ($file:literal) => {
        $crate::Assets::embedded(::core::include_bytes!(::core::concat!(
            ::core::env!("OUT_DIR"),
            "/",
            $file
        )))
    };
}
