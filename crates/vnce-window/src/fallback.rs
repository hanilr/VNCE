//! Fonts installed on the system, for symbols the bundled font does not have: text in any
//! language shows instead of empty boxes.
//!
//! The system's fonts are listed (with `fontdb`) the first time a symbol is missing. A
//! short list of families per platform is tried first, then every other font. Which
//! characters a font has is read from its character map (with `ttf-parser`, which takes
//! microseconds); only a font that has a wanted character is loaded for drawing (with
//! `fontdue`, which takes up to a few hundred milliseconds for a large CJK font). The
//! answers are kept, so every font is read and loaded at most once.

use std::collections::HashMap;
use std::sync::Arc;

use fontdue::{Font as FontFile, FontSettings};

/// Families tried first, before every other installed font: good coverage of many scripts
/// with outlines `fontdue` can draw (color-only emoji fonts are skipped anyway).
#[cfg(target_os = "windows")]
const PREFERRED: &[&str] = &[
    "Segoe UI",
    "Segoe UI Symbol",
    "Segoe UI Emoji",
    "Segoe UI Historic",
    "Nirmala UI",
    "Leelawadee UI",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "Microsoft JhengHei",
    "Ebrima",
    "Gadugi",
    "Arial",
    "Cambria Math",
];

#[cfg(target_os = "macos")]
const PREFERRED: &[&str] = &[
    "Menlo",
    "Helvetica Neue",
    "PingFang SC",
    "Hiragino Sans",
    "Apple SD Gothic Neo",
    "Kohinoor Devanagari",
    "Thonburi",
    "Geeza Pro",
    "Arial Hebrew",
    "Apple Symbols",
    "Arial Unicode MS",
];

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
const PREFERRED: &[&str] = &[
    "DejaVu Sans Mono",
    "DejaVu Sans",
    "Noto Sans Mono",
    "Noto Sans",
    "Noto Sans Mono CJK SC",
    "Noto Sans CJK SC",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Emoji",
    "Noto Sans Symbols",
    "Noto Sans Symbols2",
    "FreeSans",
    "Unifont",
];

/// One installed face: where it is and, once read, the characters it has.
struct Face {
    id: fontdb::ID,
    /// Ranges of characters (first and last code point), sorted; `None` until read.
    ranges: Option<Vec<(u32, u32)>>,
    /// Its index in `Fallback::loaded` once loaded for drawing.
    loaded: Option<usize>,
}

/// The system's fonts for missing symbols, read and loaded as they are needed.
#[derive(Default)]
pub struct Fallback {
    /// The installed fonts, listed on the first lookup.
    database: Option<fontdb::Database>,
    /// Every usable face, the preferred families first.
    faces: Vec<Face>,
    /// Fonts loaded for drawing.
    loaded: Vec<FontFile>,
    /// For every loaded font: its face, and its file's bytes once a run of text was
    /// shaped with it (copied only then; most fallback fonts never need them).
    data: Vec<(fontdb::ID, Option<Arc<[u8]>>)>,
    /// The answer for every character asked for: an index into `loaded`, or `None` when
    /// no font has it.
    chars: HashMap<char, Option<usize>>,
}

impl std::fmt::Debug for Fallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fallback")
            .field("faces", &self.faces.len())
            .field("loaded", &self.loaded.len())
            .field("chars", &self.chars.len())
            .finish_non_exhaustive()
    }
}

impl Fallback {
    /// A system font that has `c`, or `None` if no installed font has it.
    pub fn font_for(&mut self, c: char) -> Option<&FontFile> {
        self.index_for(c).map(|index| &self.loaded[index])
    }

    /// The index of a loaded system font that has `c` (see [`Fallback::font`]).
    pub fn index_for(&mut self, c: char) -> Option<usize> {
        if let Some(&answer) = self.chars.get(&c) {
            answer
        } else {
            let answer = self.find(c);
            self.chars.insert(c, answer);
            answer
        }
    }

    /// The loaded font `index` (from [`Fallback::index_for`]).
    pub fn font(&self, index: usize) -> &FontFile {
        &self.loaded[index]
    }

    /// The bytes and face index of loaded font `index`, for shaping text with it.
    pub fn data(&mut self, index: usize) -> Option<(Arc<[u8]>, u32)> {
        let database = self.database.as_ref()?;
        let (id, data) = self.data.get_mut(index)?;
        if data.is_none() {
            *data = database.with_face_data(*id, |bytes, _| Arc::from(bytes));
        }
        let face_index = database.face(*id)?.index;
        data.clone().map(|data| (data, face_index))
    }

    /// Looks `c` up in the faces in order, loading the first one that has it.
    fn find(&mut self, c: char) -> Option<usize> {
        if self.database.is_none() {
            self.list_faces();
        }
        let database = self.database.as_ref()?;
        let code = u32::from(c);
        for face in &mut self.faces {
            let ranges = face
                .ranges
                .get_or_insert_with(|| read_ranges(database, face.id).unwrap_or_default());
            if !contains(ranges, code) {
                continue;
            }
            if let Some(index) = face.loaded {
                return Some(index);
            }
            let font = database.with_face_data(face.id, |data, index| {
                FontFile::from_bytes(
                    data,
                    FontSettings {
                        collection_index: index,
                        ..FontSettings::default()
                    },
                )
                .ok()
            })??;
            self.loaded.push(font);
            self.data.push((face.id, None));
            let index = self.loaded.len() - 1;
            face.loaded = Some(index);
            return Some(index);
        }
        None
    }

    /// Lists the installed faces, the preferred families first (regular before other
    /// styles within a family).
    fn list_faces(&mut self) {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        let rank = |info: &fontdb::FaceInfo| {
            let family = info.families.first().map_or("", |(name, _)| name.as_str());
            let preferred = PREFERRED
                .iter()
                .position(|p| p.eq_ignore_ascii_case(family))
                .unwrap_or(PREFERRED.len());
            let regular = info.style == fontdb::Style::Normal
                && info.weight == fontdb::Weight::NORMAL
                && info.stretch == fontdb::Stretch::Normal;
            (preferred, !regular)
        };
        let mut faces: Vec<_> = database.faces().map(|info| (rank(info), info.id)).collect();
        // A stable sort keeps the system's order among equals.
        faces.sort_by_key(|(rank, _)| *rank);
        self.faces = faces
            .into_iter()
            .map(|(_, id)| Face {
                id,
                ranges: None,
                loaded: None,
            })
            .collect();
        self.database = Some(database);
    }
}

/// The characters of face `id` as sorted ranges, or `None` if it cannot be read or has no
/// outlines `fontdue` can draw (color bitmap fonts).
fn read_ranges(database: &fontdb::Database, id: fontdb::ID) -> Option<Vec<(u32, u32)>> {
    database.with_face_data(id, |data, index| {
        let face = ttf_parser::Face::parse(data, index).ok()?;
        let tables = face.tables();
        if tables.glyf.is_none() && tables.cff.is_none() && tables.cff2.is_none() {
            return None;
        }
        let mut codes = Vec::new();
        for subtable in tables.cmap?.subtables {
            if subtable.is_unicode() {
                subtable.codepoints(|code| {
                    if subtable.glyph_index(code).is_some_and(|glyph| glyph.0 != 0) {
                        codes.push(code);
                    }
                });
            }
        }
        Some(ranges(codes))
    })?
}

/// Sorted, merged ranges of the code points in `codes`.
fn ranges(mut codes: Vec<u32>) -> Vec<(u32, u32)> {
    codes.sort_unstable();
    codes.dedup();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for code in codes {
        match out.last_mut() {
            Some((_, last)) if *last + 1 == code => *last = code,
            _ => out.push((code, code)),
        }
    }
    out
}

/// Whether the sorted `ranges` contain `code`.
fn contains(ranges: &[(u32, u32)], code: u32) -> bool {
    let after = ranges.partition_point(|&(first, _)| first <= code);
    after > 0 && ranges[after - 1].1 >= code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_merge_and_find_code_points() {
        let ranges = ranges(vec![5, 3, 4, 10, 4, 12, 11, 20]);
        assert_eq!(ranges, [(3, 5), (10, 12), (20, 20)]);
        for (code, inside) in [(2, false), (3, true), (5, true), (6, false), (11, true)] {
            assert_eq!(contains(&ranges, code), inside, "{code}");
        }
        assert!(!contains(&ranges, 21));
        assert!(!contains(&[], 1));
    }

    /// Finds system fonts for a few scripts (skipped where none is installed, as on a
    /// bare CI machine), and remembers the answers.
    #[test]
    fn system_fonts_are_found_for_other_scripts() {
        let mut fallback = Fallback::default();
        for c in ['日', 'ا', 'क', '한'] {
            match fallback.font_for(c) {
                Some(font) => assert!(font.has_glyph(c), "{c}"),
                None => eprintln!("no installed font has {c:?}"),
            }
        }
        let asked = fallback.chars.len();
        let _ = fallback.font_for('日');
        assert_eq!(fallback.chars.len(), asked, "answers are kept");
        // A private-use code point: answered once, whatever the answer (macOS has a "last
        // resort" font with a picture for every code point).
        let _ = fallback.font_for('\u{10FFFD}');
        assert!(fallback.chars.contains_key(&'\u{10FFFD}'));
    }
}
