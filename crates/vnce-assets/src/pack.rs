//! Pack files: many assets in one file, or in the binary.
//!
//! The format (version 1, numbers little-endian):
//!
//! | Bytes         | Contents                                                        |
//! |---------------|-----------------------------------------------------------------|
//! | 8             | the magic `VNCEPAK\0`                                           |
//! | 2             | the version, 1                                                  |
//! | 2             | flags, 0                                                        |
//! | 4             | the number of entries                                           |
//! | for each entry| the name's length (2) and the name (UTF-8), flags (1: bit 0 set when the data is deflated), the data's offset from the start of the file (8), its stored size (8), its size (8) and the CRC-32 of the data (4) |
//! | the rest      | the data of every entry                                         |
//!
//! Entries are sorted by name, so the same files always give the same pack.

use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::Path;

use crate::error::Reason;
use crate::name;

/// The first bytes of every pack.
const MAGIC: &[u8; 8] = b"VNCEPAK\0";
/// The version this crate writes and reads.
const VERSION: u16 = 1;
/// The entry flag of deflated data.
const DEFLATED: u8 = 1;
/// The size of the header before the index.
const HEADER: usize = 16;

/// A pack read into memory (or embedded in the binary).
pub(crate) struct Pack {
    data: Cow<'static, [u8]>,
    /// Sorted by name.
    entries: Vec<Entry>,
    /// Where the pack came from, for error messages.
    label: String,
}

/// One file in a pack.
#[derive(Debug, Clone)]
struct Entry {
    name: String,
    offset: usize,
    stored: usize,
    size: usize,
    crc: u32,
    deflated: bool,
}

impl std::fmt::Debug for Pack {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pack")
            .field("label", &self.label)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Pack {
    /// Reads the index of a pack.
    pub(crate) fn parse(data: Cow<'static, [u8]>, label: String) -> io::Result<Self> {
        let entries = parse_index(&data).map_err(|message| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{label} is not a valid asset pack: {message}"),
            )
        })?;
        Ok(Self {
            data,
            entries,
            label,
        })
    }

    fn entry(&self, file: &str) -> Option<&Entry> {
        self.entries
            .binary_search_by(|entry| entry.name.as_str().cmp(file))
            .ok()
            .map(|index| &self.entries[index])
    }

    pub(crate) fn contains(&self, file: &str) -> bool {
        self.entry(file).is_some()
    }

    /// The contents of an entry, checked against its CRC-32.
    pub(crate) fn read(&self, file: &str) -> Result<Cow<'_, [u8]>, Reason> {
        let entry = self
            .entry(file)
            .ok_or_else(|| Reason::Pack(format!("no entry `{file}`")))?;
        let stored = &self.data[entry.offset..entry.offset + entry.stored];
        let bytes = if entry.deflated {
            let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(stored, entry.size)
                .map_err(|error| Reason::Pack(format!("cannot inflate `{file}`: {error}")))?;
            if bytes.len() != entry.size {
                return Err(Reason::Pack(format!("`{file}` has the wrong size")));
            }
            Cow::Owned(bytes)
        } else {
            Cow::Borrowed(stored)
        };
        if crc32(&bytes) != entry.crc {
            return Err(Reason::Pack(format!(
                "`{file}` does not match its checksum"
            )));
        }
        Ok(bytes)
    }

    pub(crate) fn origin(&self, file: &str) -> String {
        format!("{}: {file}", self.label)
    }

    pub(crate) fn names(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    pub(crate) fn label(&self) -> &str {
        &self.label
    }
}

/// Reads bytes from the start of a slice.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        if self.0.len() < count {
            return Err("the index is cut short".to_owned());
        }
        let (head, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    fn u64_as_usize(&mut self) -> Result<usize, String> {
        usize::try_from(u64::from_le_bytes(self.array()?))
            .map_err(|_| "an entry is too large for this system".to_owned())
    }
}

fn parse_index(data: &[u8]) -> Result<Vec<Entry>, String> {
    if !data.starts_with(MAGIC) {
        return Err("it does not start with `VNCEPAK`".to_owned());
    }
    let mut reader = Reader(&data[MAGIC.len()..]);
    let version = u16::from_le_bytes(reader.array()?);
    if version != VERSION {
        return Err(format!(
            "version {version} (this version of vnce reads version {VERSION})"
        ));
    }
    let flags = u16::from_le_bytes(reader.array()?);
    if flags != 0 {
        return Err(format!("unknown flags {flags:#x}"));
    }
    let count = u32::from_le_bytes(reader.array()?);
    // Each entry needs at least 32 bytes of index: never trust the count further.
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    if count > reader.0.len() / 32 {
        return Err("the index is cut short".to_owned());
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let length = usize::from(u16::from_le_bytes(reader.array()?));
        let name = std::str::from_utf8(reader.take(length)?)
            .map_err(|_| "an entry name is not UTF-8".to_owned())?;
        if !name::is_valid(name) || name.split('/').any(name::is_hidden) {
            return Err(format!("`{name}` is not a valid asset name"));
        }
        let [flags] = reader.array()?;
        if flags & !DEFLATED != 0 {
            return Err(format!("`{name}` has unknown flags {flags:#x}"));
        }
        let entry = Entry {
            name: name.to_owned(),
            offset: reader.u64_as_usize()?,
            stored: reader.u64_as_usize()?,
            size: reader.u64_as_usize()?,
            crc: u32::from_le_bytes(reader.array()?),
            deflated: flags & DEFLATED != 0,
        };
        let in_bounds = entry
            .offset
            .checked_add(entry.stored)
            .is_some_and(|end| end <= data.len());
        if !in_bounds {
            return Err(format!("the data of `{name}` is outside the file"));
        }
        if !entry.deflated && entry.stored != entry.size {
            return Err(format!("`{name}` has the wrong size"));
        }
        entries.push(entry);
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    if let Some(pair) = entries.windows(2).find(|pair| pair[0].name == pair[1].name) {
        return Err(format!("`{}` is in it twice", pair[0].name));
    }
    Ok(entries)
}

/// Writes pack files: add files by name or whole folders, then write.
///
/// Each file is deflated, and the deflated data is kept only when it is smaller (PNG, QOI
/// and OGG files rarely shrink). The same files always give the same pack.
///
/// ```
/// use vnce_assets::{Assets, PackWriter};
///
/// let mut pack = PackWriter::new();
/// pack.add("levels/1.txt", b"####\n#..#\n####".to_vec())?;
/// let bytes = pack.to_bytes();
///
/// let mut assets = Assets::from_pack(bytes)?;
/// assert_eq!(&*assets.text("levels/1")?, "####\n#..#\n####");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Default, Clone)]
pub struct PackWriter {
    /// Sorted by name.
    files: Vec<(String, Vec<u8>)>,
    store_only: bool,
}

impl PackWriter {
    /// An empty pack.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores every file as it is, without trying to deflate it (faster to write).
    #[must_use]
    pub fn store_only(mut self, store_only: bool) -> Self {
        self.store_only = store_only;
        self
    }

    /// Adds a file. `name` is its asset name with its extension (`hero.png`,
    /// `levels/1.txt`).
    ///
    /// # Errors
    ///
    /// Returns an error if the name is not a valid asset name (see [`Assets`](crate::Assets)),
    /// is hidden (a part starts with `.`), is too long or is already in the pack.
    pub fn add(&mut self, name: &str, bytes: Vec<u8>) -> io::Result<()> {
        let invalid = |message: String| io::Error::new(io::ErrorKind::InvalidInput, message);
        if !name::is_valid(name) || name.split('/').any(name::is_hidden) {
            return Err(invalid(format!("`{name}` is not a valid asset name")));
        }
        if u16::try_from(name.len()).is_err() {
            return Err(invalid(format!("the name `{name}` is too long")));
        }
        if u32::try_from(self.files.len() + 1).is_err() {
            return Err(invalid("a pack holds fewer than 2^32 files".to_owned()));
        }
        match self
            .files
            .binary_search_by(|(file, _)| file.as_str().cmp(name))
        {
            Ok(_) => Err(invalid(format!("`{name}` is already in the pack"))),
            Err(index) => {
                self.files.insert(index, (name.to_owned(), bytes));
                Ok(())
            }
        }
    }

    /// Adds every file under `folder`, named by its path under it; hidden files and
    /// folders (starting with `.`) are left out. Returns the number of files added.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder or a file cannot be read, or a file name is not a
    /// valid asset name.
    pub fn add_folder(&mut self, folder: impl AsRef<Path>) -> io::Result<usize> {
        let folder = folder.as_ref();
        crate::source::check_folder(folder)?;
        let mut names = Vec::new();
        list_files(folder, "", &mut names)?;
        for name in &names {
            let bytes = fs::read(crate::source::path_of(folder, name))?;
            self.add(name, bytes)?;
        }
        Ok(names.len())
    }

    /// The names of the files added so far, sorted.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|(name, _)| name.as_str())
    }

    /// The pack file.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let stored: Vec<(Cow<'_, [u8]>, bool)> = self
            .files
            .iter()
            .map(|(_, bytes)| {
                if self.store_only || bytes.is_empty() {
                    return (Cow::Borrowed(bytes.as_slice()), false);
                }
                let deflated = miniz_oxide::deflate::compress_to_vec(bytes, 6);
                if deflated.len() < bytes.len() {
                    (Cow::Owned(deflated), true)
                } else {
                    (Cow::Borrowed(bytes.as_slice()), false)
                }
            })
            .collect();

        let index: usize = self.files.iter().map(|(name, _)| 2 + name.len() + 29).sum();
        let mut offset = HEADER + index;
        let mut out =
            Vec::with_capacity(offset + stored.iter().map(|(d, _)| d.len()).sum::<usize>());
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        // `add` keeps the count and the name lengths in range.
        let count = u32::try_from(self.files.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&count.to_le_bytes());
        for ((name, bytes), (data, deflated)) in self.files.iter().zip(&stored) {
            let length = u16::try_from(name.len()).unwrap_or(u16::MAX);
            out.extend_from_slice(&length.to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.push(if *deflated { DEFLATED } else { 0 });
            out.extend_from_slice(&(offset as u64).to_le_bytes());
            out.extend_from_slice(&(data.len() as u64).to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            out.extend_from_slice(&crc32(bytes).to_le_bytes());
            offset += data.len();
        }
        for (data, _) in &stored {
            out.extend_from_slice(data);
        }
        out
    }

    /// Writes the pack file to `path`.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written.
    pub fn write(&self, path: impl AsRef<Path>) -> io::Result<()> {
        fs::write(path, self.to_bytes())
    }
}

/// Adds the names of the files under `folder` to `names`, failing on names that are not
/// valid asset names (unlike listing a folder source, which skips them).
fn list_files(folder: &Path, prefix: &str, names: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let part = entry.file_name().into_string().map_err(|part| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is not a UTF-8 name", part.to_string_lossy()),
            )
        })?;
        if name::is_hidden(&part) {
            continue;
        }
        let full = if prefix.is_empty() {
            part
        } else {
            format!("{prefix}/{part}")
        };
        if entry.path().is_dir() {
            list_files(&entry.path(), &full, names)?;
        } else if entry.path().is_file() {
            names.push(full);
        }
    }
    Ok(())
}

/// The CRC-32 (IEEE, as in ZIP and PNG) of `bytes`.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    // `i` is below 256, so it fits a `u32`.
    #[allow(clippy::cast_possible_truncation)]
    const TABLE: [u32; 256] = {
        let mut table = [0; 256];
        let mut i = 0;
        while i < 256 {
            let mut crc = i as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 == 1 {
                    0xEDB8_8320 ^ (crc >> 1)
                } else {
                    crc >> 1
                };
                bit += 1;
            }
            table[i] = crc;
            i += 1;
        }
        table
    };
    !bytes.iter().fold(!0u32, |crc, &byte| {
        TABLE[usize::from(crc.to_le_bytes()[0] ^ byte)] ^ (crc >> 8)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc32(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
    }

    #[test]
    fn the_index_size_matches_what_is_written() {
        let mut writer = PackWriter::new();
        writer.add("a.txt", b"aaaa".to_vec()).expect("add");
        writer.add("b/c", vec![]).expect("add");
        let bytes = writer.to_bytes();
        let index = HEADER + (2 + 5 + 29) + (2 + 3 + 29);
        let pack = Pack::parse(Cow::Owned(bytes.clone()), "test".into()).expect("parse");
        assert_eq!(pack.entries[0].offset, index);
        assert_eq!(
            pack.entries[1].offset,
            pack.entries[0].offset + pack.entries[0].stored
        );
        assert_eq!(bytes.len(), pack.entries[1].offset);
    }
}
