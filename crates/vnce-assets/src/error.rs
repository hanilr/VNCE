//! Errors: [`AssetError`] names the asset, where it came from and what went wrong.

use std::fmt;
use std::io;

use vnce_raster::ImageError;

/// An asset that could not be loaded.
#[derive(Debug)]
pub struct AssetError {
    name: String,
    origin: Option<String>,
    reason: Reason,
}

/// Why an asset could not be loaded.
#[derive(Debug)]
#[non_exhaustive]
pub enum Reason {
    /// The name is not a valid asset name (empty, with `..`, `\`, `:` or an empty part).
    InvalidName,
    /// No file in the source has this name, with or without one of the extensions tried.
    NotFound {
        /// The extensions that were tried after the name itself.
        extensions: Vec<&'static str>,
    },
    /// The file could not be read.
    Io(io::Error),
    /// The file is not a picture vnce can decode.
    Image(ImageError),
    /// The file is not a sound vnce can decode.
    #[cfg(feature = "audio")]
    Sound(vnce_audio::DecodeError),
    /// The text is not valid UTF-8.
    Text(std::str::Utf8Error),
    /// The pack file is broken, or the entry's data does not match its checksum.
    Pack(String),
}

impl AssetError {
    pub(crate) fn new(name: &str, origin: Option<String>, reason: Reason) -> Self {
        Self {
            name: name.to_owned(),
            origin,
            reason,
        }
    }

    /// The name the asset was asked for by.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the asset was read from: a file path, or a pack and the entry in it; `None`
    /// when no file was found.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    /// What went wrong.
    #[must_use]
    pub fn reason(&self) -> &Reason {
        &self.reason
    }
}

impl fmt::Display for AssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "asset `{}`", self.name)?;
        if let Some(origin) = &self.origin {
            write!(f, " ({origin})")?;
        }
        write!(f, ": {}", self.reason)
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName => f.write_str(
                "not a valid asset name (use `/` between folders, without `..`, `\\` or `:`)",
            ),
            Self::NotFound { extensions } if extensions.is_empty() => f.write_str("not found"),
            Self::NotFound { extensions } => {
                write!(f, "not found (also tried .{})", extensions.join(", ."))
            }
            Self::Io(error) => write!(f, "cannot read: {error}"),
            Self::Image(error) => error.fmt(f),
            #[cfg(feature = "audio")]
            Self::Sound(error) => error.fmt(f),
            Self::Text(error) => write!(f, "not UTF-8 text: {error}"),
            Self::Pack(message) => write!(f, "broken pack: {message}"),
        }
    }
}

impl std::error::Error for AssetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &self.reason {
            Reason::Io(error) => Some(error),
            Reason::Image(error) => Some(error),
            #[cfg(feature = "audio")]
            Reason::Sound(error) => Some(error),
            Reason::Text(error) => Some(error),
            Reason::InvalidName | Reason::NotFound { .. } | Reason::Pack(_) => None,
        }
    }
}
