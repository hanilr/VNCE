//! Embedding assets in the binary, from a build script.
//!
//! In the game's `Cargo.toml`, add `vnce-assets` as a build dependency:
//!
//! ```toml
//! [build-dependencies]
//! vnce-assets = "0.6"
//! ```
//!
//! In its `build.rs`, pack a folder:
//!
//! ```ignore
//! fn main() {
//!     vnce_assets::build::embed_folder("assets");
//! }
//! ```
//!
//! And in the game, open the embedded pack with [`embed!`](crate::embed):
//!
//! ```ignore
//! let mut assets = vnce_assets::embed!();
//! ```
//!
//! Cargo builds the game again when a file in the folder changes, is added or is removed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::PackWriter;

/// The file name [`embed_folder`] writes and [`embed!`](crate::embed) reads by default.
pub const DEFAULT_PACK: &str = "vnce-assets.pack";

/// Packs every file under `folder` (relative to the package, like every path in a build
/// script) into `vnce-assets.pack` in Cargo's `OUT_DIR`, for [`embed!`](crate::embed).
///
/// # Panics
///
/// Panics (failing the build with the reason) if it does not run in a build script, or
/// the folder or a file cannot be read or packed.
pub fn embed_folder(folder: impl AsRef<Path>) {
    embed_folder_as(folder, DEFAULT_PACK);
}

/// Like [`embed_folder`], but writes the pack as `file_name` in `OUT_DIR`, for games
/// that embed more than one pack (`embed!("menus.pack")`).
///
/// # Panics
///
/// Panics (failing the build with the reason) if it does not run in a build script, or
/// the folder or a file cannot be read or packed.
pub fn embed_folder_as(folder: impl AsRef<Path>, file_name: &str) {
    let folder = folder.as_ref();
    let out = std::env::var_os("OUT_DIR")
        .map(PathBuf::from)
        .expect("`embed_folder` runs in a build script, where Cargo sets OUT_DIR");
    let mut writer = PackWriter::new();
    if let Err(error) = writer.add_folder(folder) {
        panic!("cannot pack the assets in {}: {error}", folder.display());
    }
    rerun_if_changed(folder);
    let path = out.join(file_name);
    if let Err(error) = writer.write(&path) {
        panic!("cannot write {}: {error}", path.display());
    }
}

/// Tells Cargo to run the build script again when anything under `folder` changes: the
/// folders themselves (for files added or removed) and every file.
fn rerun_if_changed(folder: &Path) {
    println!("cargo:rerun-if-changed={}", folder.display());
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            rerun_if_changed(&path);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}
