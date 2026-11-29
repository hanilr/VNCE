//! Asset names: paths under the asset root with `/` between folders.

/// Whether `name` is a valid asset name: not empty, folders separated by `/`, no empty,
/// `.` or `..` parts, no `\` and no `:` (so a name never leaves the asset root, and means
/// the same on every system).
pub(crate) fn is_valid(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['\\', ':', '\0'])
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

/// The file names to try for `name`, in order: the name itself, then the name with each
/// extension.
pub(crate) fn candidates<'a>(
    name: &'a str,
    extensions: &'a [&'a str],
) -> impl Iterator<Item = String> + 'a {
    std::iter::once(name.to_owned())
        .chain(extensions.iter().map(move |ext| format!("{name}.{ext}")))
}

/// Whether a file or folder name is hidden (starts with `.`): hidden files such as
/// `.DS_Store` or `.gitkeep` are not assets.
pub(crate) fn is_hidden(part: &str) -> bool {
    part.starts_with('.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_names() {
        for name in [
            "hero",
            "hero.png",
            "levels/1",
            "a/b/c.txt",
            "ünlü/şarkı",
            ".hidden",
        ] {
            assert!(is_valid(name), "{name}");
        }
    }

    #[test]
    fn invalid_names() {
        for name in [
            "", "/hero", "hero/", "a//b", "../hero", "a/../b", "./a", "a/.", "a\\b", "C:/x",
            "c:hero", "a\0b",
        ] {
            assert!(!is_valid(name), "{name:?}");
        }
    }

    #[test]
    fn candidates_try_the_name_first() {
        let names: Vec<String> = candidates("hero", &["png", "qoi"]).collect();
        assert_eq!(names, ["hero", "hero.png", "hero.qoi"]);
        let exact: Vec<String> = candidates("data.bin", &[]).collect();
        assert_eq!(exact, ["data.bin"]);
    }
}
