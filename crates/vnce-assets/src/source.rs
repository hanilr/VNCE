//! Where assets come from: a folder on disk or a pack.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::error::Reason;
use crate::name;
use crate::pack::Pack;

/// When a file was last changed, and its size.
pub(crate) type Stamp = (SystemTime, u64);

/// The files of an asset store.
#[derive(Debug)]
pub(crate) enum Source {
    /// Files in a folder, read when they are first asked for.
    Folder(PathBuf),
    /// The entries of a pack file, or of a pack embedded in the binary.
    Pack(Pack),
}

impl Source {
    /// Whether the source has a file with exactly this name (also in letter case, so a
    /// game that works from a folder on Windows or macOS works from a pack too).
    pub(crate) fn contains(&self, file: &str) -> bool {
        match self {
            Self::Folder(root) => exact_file(root, file).is_some(),
            Self::Pack(pack) => pack.contains(file),
        }
    }

    /// The contents of a file the source has.
    pub(crate) fn read(&self, file: &str) -> Result<Cow<'_, [u8]>, Reason> {
        match self {
            Self::Folder(root) => fs::read(path_of(root, file))
                .map(Cow::Owned)
                .map_err(Reason::Io),
            Self::Pack(pack) => pack.read(file),
        }
    }

    /// When a file was last changed, for sources that can change while the game runs.
    /// Its size comes with the time, for file systems that keep times coarsely.
    pub(crate) fn stamp(&self, file: &str) -> Option<Stamp> {
        match self {
            Self::Folder(root) => {
                let metadata = fs::metadata(path_of(root, file)).ok()?;
                Some((metadata.modified().ok()?, metadata.len()))
            }
            Self::Pack(_) => None,
        }
    }

    /// Where a file comes from, for error messages.
    pub(crate) fn origin(&self, file: &str) -> String {
        match self {
            Self::Folder(root) => path_of(root, file).display().to_string(),
            Self::Pack(pack) => pack.origin(file),
        }
    }

    /// Every file name, sorted; hidden files and folders are left out.
    pub(crate) fn names(&self) -> Vec<String> {
        match self {
            Self::Folder(root) => {
                let mut names = Vec::new();
                list_folder(root, "", &mut names);
                names.sort();
                names
            }
            Self::Pack(pack) => pack.names(),
        }
    }

    /// What the source is, for `Debug` output.
    pub(crate) fn describe(&self) -> String {
        match self {
            Self::Folder(root) => format!("folder {}", root.display()),
            Self::Pack(pack) => format!("pack {}", pack.label()),
        }
    }
}

/// The path of an asset file under a folder.
pub(crate) fn path_of(root: &Path, file: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(file.split('/'));
    path
}

/// The path of `file` under `root` if every part of it exists with exactly this name and
/// the last part is a file. Systems that ignore letter case would otherwise find `Hero.png`
/// for `hero.png`.
fn exact_file(root: &Path, file: &str) -> Option<PathBuf> {
    let mut path = root.to_path_buf();
    for part in file.split('/') {
        if name::is_hidden(part) {
            return None;
        }
        let found = fs::read_dir(&path)
            .ok()?
            .filter_map(Result::ok)
            .any(|entry| entry.file_name() == part);
        if !found {
            return None;
        }
        path.push(part);
    }
    path.is_file().then_some(path)
}

/// Adds the names of the files under `folder` (whose name is `prefix`) to `names`.
fn list_folder(folder: &Path, prefix: &str, names: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(part) = entry.file_name().into_string() else {
            continue;
        };
        if name::is_hidden(&part) {
            continue;
        }
        let full = if prefix.is_empty() {
            part
        } else {
            format!("{prefix}/{part}")
        };
        if !name::is_valid(&full) {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => list_folder(&entry.path(), &full, names),
            Ok(_) if entry.path().is_file() => names.push(full),
            _ => {}
        }
    }
}

/// Checks that `root` is a folder.
pub(crate) fn check_folder(root: &Path) -> io::Result<()> {
    if root.is_dir() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{} is not a folder", root.display()),
        ))
    }
}
