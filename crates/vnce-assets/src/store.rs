//! The asset store: [`Assets`].

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use vnce_raster::{Canvas, ImageError};

use crate::error::{AssetError, Reason};
use crate::name;
use crate::pack::Pack;
use crate::source::{self, Source, Stamp};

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
///
/// # Hot reload
///
/// With assets in a folder, [`reload_changed`](Assets::reload_changed) (called once a frame)
/// loads again the files changed on disk, so pictures, sounds and levels can be tuned
/// while the game runs. It is on by default in debug builds. Handles given out before
/// keep the old asset: ask the store again for the names it reports.
pub struct Assets {
    source: Source,
    images: Cache<Arc<Canvas>>,
    #[cfg(feature = "audio")]
    sounds: Cache<vnce_audio::Sound>,
    texts: Cache<Arc<str>>,
    bytes: Cache<Arc<[u8]>>,
    hot_reload: bool,
    reload_interval: Duration,
    last_check: Option<Instant>,
}

/// How often [`Assets::reload_changed`] looks at the files by default.
const RELOAD_INTERVAL: Duration = Duration::from_millis(250);

/// What [`Assets::reload_changed`] did: the assets loaded again, and the ones whose new
/// files could not be loaded (they keep their old value).
#[derive(Debug, Default)]
pub struct Reloaded {
    changed: Vec<String>,
    errors: Vec<AssetError>,
}

impl Reloaded {
    /// The names of the assets loaded again, as they were asked for.
    #[must_use]
    pub fn changed(&self) -> &[String] {
        &self.changed
    }

    /// Whether the asset asked for as `name` was loaded again.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.changed.iter().any(|changed| changed == name)
    }

    /// The assets whose changed files could not be loaded, for example while they are
    /// still being written; they are tried again when they change again.
    #[must_use]
    pub fn errors(&self) -> &[AssetError] {
        &self.errors
    }

    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.errors.is_empty()
    }
}

/// Loaded assets of one kind by the name they were asked for.
type Cache<T> = HashMap<String, Loaded<T>>;

/// A loaded asset and the file it came from.
// `file` and `stamp` are read by hot reload.
struct Loaded<T> {
    value: T,
    /// The file name in the source.
    file: String,
    /// When the file was last changed and its size, when it was loaded.
    stamp: Option<Stamp>,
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
    if bytes.starts_with(b"qoif") {
        return Canvas::from_qoi(bytes);
    }
    Err(ImageError::Decode("not a PNG or QOI picture".to_owned()))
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
            hot_reload: cfg!(debug_assertions),
            reload_interval: RELOAD_INTERVAL,
            last_check: None,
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

    /// A store that reads a pack file (see [`PackWriter`](crate::PackWriter)). The whole
    /// file is read into memory.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or is not a valid pack.
    pub fn open_pack(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)?;
        let pack = Pack::parse(Cow::Owned(bytes), path.display().to_string())?;
        Ok(Self::with_source(Source::Pack(pack)))
    }

    /// A store that reads a pack in memory: a `Vec<u8>`, or a `&'static [u8]` (which is not
    /// copied).
    ///
    /// # Errors
    ///
    /// Returns an error if the bytes are not a valid pack.
    pub fn from_pack(bytes: impl Into<Cow<'static, [u8]>>) -> io::Result<Self> {
        let pack = Pack::parse(bytes.into(), "pack in memory".to_owned())?;
        Ok(Self::with_source(Source::Pack(pack)))
    }

    /// A store that reads a pack embedded in the binary; [`embed!`](crate::embed) calls
    /// it.
    ///
    /// # Panics
    ///
    /// Panics if the bytes are not a valid pack, which means the build script did not
    /// write them with [`build::embed_folder`](crate::build::embed_folder).
    #[must_use]
    pub fn embedded(bytes: &'static [u8]) -> Self {
        match Pack::parse(Cow::Borrowed(bytes), "embedded pack".to_owned()) {
            Ok(pack) => Self::with_source(Source::Pack(pack)),
            Err(error) => panic!("{error}"),
        }
    }

    /// Finds a game's assets without the game choosing where they are: a folder while it
    /// is developed, a pack file next to the program when it is shipped.
    ///
    /// It takes, in order: the folder or pack file named by the environment variable
    /// `VNCE_ASSETS`, if it is set; the folder `name` or the pack `name.pack` in the
    /// working directory; the same next to the executable.
    ///
    /// ```no_run
    /// use vnce_assets::Assets;
    ///
    /// let assets = Assets::discover("assets")?;
    /// # Ok::<(), std::io::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an error if none of them exists, or the one found cannot be read.
    pub fn discover(name: &str) -> io::Result<Self> {
        let mut tried = Vec::new();
        if let Some(path) = std::env::var_os("VNCE_ASSETS").filter(|path| !path.is_empty()) {
            let path = PathBuf::from(path);
            return if path.is_dir() {
                Self::folder(path)
            } else {
                Self::open_pack(path)
            };
        }
        let mut places = vec![PathBuf::new()];
        if let Some(folder) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        {
            places.push(folder);
        }
        for place in places {
            let folder = place.join(name);
            if folder.is_dir() {
                return Self::folder(folder);
            }
            let pack = place.join(format!("{name}.pack"));
            if pack.is_file() {
                return Self::open_pack(pack);
            }
            tried.push(folder.display().to_string());
            tried.push(pack.display().to_string());
        }
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no assets found (tried {})", tried.join(", ")),
        ))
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

    /// Turns hot reload on or off (on by default in debug builds, off in release builds).
    /// It only works with assets in a folder.
    pub fn set_hot_reload(&mut self, on: bool) {
        self.hot_reload = on;
    }

    /// Whether hot reload is on.
    #[must_use]
    pub fn hot_reload(&self) -> bool {
        self.hot_reload
    }

    /// How often [`reload_changed`](Assets::reload_changed) looks at the files (250 ms by
    /// default); calls in between return at once.
    pub fn set_reload_interval(&mut self, interval: Duration) {
        self.reload_interval = interval;
    }

    /// Loads again the assets whose files changed since they were loaded, when hot reload
    /// is on; call it once a frame. A file that cannot be loaded (half written, or broken)
    /// leaves the old asset in place and is reported in [`Reloaded::errors`].
    ///
    /// ```no_run
    /// # let mut assets = vnce_assets::Assets::folder("assets")?;
    /// # let mut hero = assets.image("hero")?;
    /// let reloaded = assets.reload_changed();
    /// if reloaded.contains("hero") {
    ///     hero = assets.image("hero")?;
    /// }
    /// for error in reloaded.errors() {
    ///     eprintln!("{error}");
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn reload_changed(&mut self) -> Reloaded {
        let mut reloaded = Reloaded::default();
        if !self.hot_reload || !matches!(self.source, Source::Folder(_)) {
            return reloaded;
        }
        let now = Instant::now();
        if self
            .last_check
            .is_some_and(|last| now.duration_since(last) < self.reload_interval)
        {
            return reloaded;
        }
        self.last_check = Some(now);
        reload(&self.source, &mut self.images, &mut reloaded);
        #[cfg(feature = "audio")]
        reload(&self.source, &mut self.sounds, &mut reloaded);
        reload(&self.source, &mut self.texts, &mut reloaded);
        reload(&self.source, &mut self.bytes, &mut reloaded);
        reloaded.changed.sort();
        reloaded.errors.sort_by(|a, b| a.name().cmp(b.name()));
        reloaded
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
    // The time and size are taken before reading, so a change during the read is seen
    // later.
    let stamp = source.stamp(&file);
    let value = read::<T>(source, name, &file)?;
    cache.insert(
        name.to_owned(),
        Loaded {
            value: value.clone(),
            file,
            stamp,
        },
    );
    Ok(value)
}

/// Loads again the assets of `cache` whose files changed.
fn reload<T: Kind>(source: &Source, cache: &mut Cache<T>, reloaded: &mut Reloaded) {
    for (name, loaded) in cache.iter_mut() {
        let stamp = source.stamp(&loaded.file);
        if stamp == loaded.stamp {
            continue;
        }
        // Kept even if loading fails, so a broken file is tried again only once it
        // changes again.
        loaded.stamp = stamp;
        match read::<T>(source, name, &loaded.file) {
            Ok(value) => {
                loaded.value = value;
                reloaded.changed.push(name.clone());
            }
            Err(error) => reloaded.errors.push(error),
        }
    }
}

/// Reads and decodes the file `file` of the asset `name`.
fn read<T: Kind>(source: &Source, name: &str, file: &str) -> Result<T, AssetError> {
    let error = |reason| AssetError::new(name, Some(source.origin(file)), reason);
    let bytes = source.read(file).map_err(error)?;
    T::decode(&bytes).map_err(error)
}
