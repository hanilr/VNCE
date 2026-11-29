//! The asset store: [`Assets`].

use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use vnce_raster::{Canvas, ImageError};

use crate::error::{AssetError, Reason};
use crate::name;
use crate::source::{self, Source};

/// Pictures, sounds and text by name, loaded once and shared.
///
/// An asset's name is its path under the asset root with `/` between folders, and the
/// extension may be left out: [`image("hero")`](Assets::image) finds `hero.png` or
/// `hero.qoi`. The first call loads and decodes the file; later calls give the same
/// shared value.
///
/// ```no_run
/// use vnce_assets::Assets;
///
/// let mut assets = Assets::folder("assets")?;
/// let hero = assets.image("hero")?; // assets/hero.png
/// let level = assets.text("levels/1")?; // assets/levels/1.txt
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct Assets {
    source: Source,
    images: Cache<Arc<Canvas>>,
    #[cfg(feature = "audio")]
    sounds: Cache<vnce_audio::Sound>,
    texts: Cache<Arc<str>>,
    bytes: Cache<Arc<[u8]>>,
}

/// Loaded assets of one kind by the name they were asked for.
type Cache<T> = HashMap<String, Loaded<T>>;

/// A loaded asset and the file it came from.
#[allow(dead_code)] // `file` and `modified` are read by hot reload.
struct Loaded<T> {
    value: T,
    /// The file name in the source.
    file: String,
    /// When the file was last changed, when it was loaded.
    modified: Option<SystemTime>,
}

/// A kind of asset: how its files are named and decoded.
trait Kind: Clone {
    /// The extensions tried after the exact name, in order.
    const EXTENSIONS: &'static [&'static str];

    /// Decodes the contents of a file.
    fn decode(bytes: &[u8]) -> Result<Self, Reason>;
}

impl Kind for Arc<Canvas> {
    const EXTENSIONS: &'static [&'static str] = &["png", "qoi"];

    fn decode(bytes: &[u8]) -> Result<Self, Reason> {
        decode_image(bytes).map(Arc::new).map_err(Reason::Image)
    }
}

#[cfg(feature = "audio")]
impl Kind for vnce_audio::Sound {
    const EXTENSIONS: &'static [&'static str] = &["wav", "ogg"];

    fn decode(bytes: &[u8]) -> Result<Self, Reason> {
        Self::decode(bytes).map_err(Reason::Sound)
    }
}

impl Kind for Arc<str> {
    const EXTENSIONS: &'static [&'static str] = &["txt"];

    fn decode(bytes: &[u8]) -> Result<Self, Reason> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        std::str::from_utf8(bytes)
            .map(Arc::from)
            .map_err(Reason::Text)
    }
}

impl Kind for Arc<[u8]> {
    const EXTENSIONS: &'static [&'static str] = &[];

    fn decode(bytes: &[u8]) -> Result<Self, Reason> {
        Ok(Arc::from(bytes))
    }
}

/// Decodes a PNG or QOI picture, recognized by its content.
fn decode_image(bytes: &[u8]) -> Result<Canvas, ImageError> {
    if bytes.starts_with(b"\x89PNG") {
        #[cfg(feature = "png")]
        return Canvas::from_png(bytes);
        #[cfg(not(feature = "png"))]
        return Err(ImageError::Decode(
            "PNG pictures need the `png` feature".to_owned(),
        ));
    }
    Err(ImageError::Decode("not a PNG picture".to_owned()))
}

impl Assets {
    fn with_source(source: Source) -> Self {
        Self {
            source,
            images: HashMap::new(),
            #[cfg(feature = "audio")]
            sounds: HashMap::new(),
            texts: HashMap::new(),
            bytes: HashMap::new(),
        }
    }

    /// A store that reads the files in a folder when they are first asked for.
    ///
    /// # Errors
    ///
    /// Returns an error if `root` is not a folder.
    pub fn folder(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        source::check_folder(&root)?;
        Ok(Self::with_source(Source::Folder(root)))
    }

    /// A picture: `name`, `name.png` or `name.qoi`.
    ///
    /// # Errors
    ///
    /// Returns an error if no such file exists, or it cannot be read or decoded.
    pub fn image(&mut self, name: &str) -> Result<Arc<Canvas>, AssetError> {
        load(&self.source, &mut self.images, name)
    }

    /// A sound: `name`, `name.wav` or `name.ogg` (OGG Vorbis needs the `ogg` feature).
    /// Requires the `audio` feature.
    ///
    /// # Errors
    ///
    /// Returns an error if no such file exists, or it cannot be read or decoded.
    #[cfg(feature = "audio")]
    pub fn sound(&mut self, name: &str) -> Result<vnce_audio::Sound, AssetError> {
        load(&self.source, &mut self.sounds, name)
    }

    /// UTF-8 text: `name` or `name.txt`, without a byte order mark if the file has one.
    ///
    /// # Errors
    ///
    /// Returns an error if no such file exists, or it cannot be read or is not UTF-8.
    pub fn text(&mut self, name: &str) -> Result<Arc<str>, AssetError> {
        load(&self.source, &mut self.texts, name)
    }

    /// The contents of the file `name`, as they are (the name must be exact).
    ///
    /// # Errors
    ///
    /// Returns an error if no such file exists or it cannot be read.
    pub fn bytes(&mut self, name: &str) -> Result<Arc<[u8]>, AssetError> {
        load(&self.source, &mut self.bytes, name)
    }

    /// Whether the source has a file with exactly this name (with its extension).
    #[must_use]
    pub fn contains(&self, file: &str) -> bool {
        name::is_valid(file) && self.source.contains(file)
    }

    /// The names of every file in the source (with their extensions), sorted. Hidden files
    /// and folders (starting with `.`) are not assets and are left out.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.source.names()
    }

    /// Forgets every loaded asset, so the next call loads it again. Handles given out
    /// before stay valid.
    pub fn clear(&mut self) {
        self.images.clear();
        #[cfg(feature = "audio")]
        self.sounds.clear();
        self.texts.clear();
        self.bytes.clear();
    }

    /// The number of assets loaded.
    #[must_use]
    pub fn loaded(&self) -> usize {
        #[cfg(feature = "audio")]
        let sounds = self.sounds.len();
        #[cfg(not(feature = "audio"))]
        let sounds = 0;
        self.images.len() + sounds + self.texts.len() + self.bytes.len()
    }
}

impl fmt::Debug for Assets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Assets")
            .field("source", &self.source.describe())
            .field("loaded", &self.loaded())
            .finish_non_exhaustive()
    }
}

/// Gives the asset `name` from the cache, or loads it from the source.
fn load<T: Kind>(source: &Source, cache: &mut Cache<T>, name: &str) -> Result<T, AssetError> {
    if let Some(loaded) = cache.get(name) {
        return Ok(loaded.value.clone());
    }
    if !name::is_valid(name) {
        return Err(AssetError::new(name, None, Reason::InvalidName));
    }
    let Some(file) = name::candidates(name, T::EXTENSIONS).find(|file| source.contains(file))
    else {
        let extensions = T::EXTENSIONS.to_vec();
        return Err(AssetError::new(name, None, Reason::NotFound { extensions }));
    };
    // The time is taken before reading, so a change during the read is seen later.
    let modified = source.modified(&file);
    let value = read::<T>(source, name, &file)?;
    cache.insert(
        name.to_owned(),
        Loaded {
            value: value.clone(),
            file,
            modified,
        },
    );
    Ok(value)
}

/// Reads and decodes the file `file` of the asset `name`.
fn read<T: Kind>(source: &Source, name: &str, file: &str) -> Result<T, AssetError> {
    let error = |reason| AssetError::new(name, Some(source.origin(file)), reason);
    let bytes = source.read(file).map_err(error)?;
    T::decode(&bytes).map_err(error)
}
