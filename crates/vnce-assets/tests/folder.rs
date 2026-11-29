//! The asset store reading a folder.

use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "png")]
use std::sync::Arc;

use vnce_assets::{Assets, Reason};
#[cfg(feature = "png")]
use vnce_raster::{Canvas, Rgba};

/// A new, empty folder for one test, removed when the test ends.
struct TempFolder(PathBuf);

impl TempFolder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("vnce-assets-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temporary folder");
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("folders");
        fs::write(path, bytes).expect("file");
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(feature = "png")]
fn picture() -> Canvas {
    Canvas::filled(3, 2, Rgba::rgb(10, 20, 30))
}

// Encoding the pictures needs PNG.
#[cfg(feature = "png")]
#[test]
fn images_load_by_name_once() {
    let folder = TempFolder::new("images");
    folder.write("hero.png", &picture().to_png().expect("png"));
    folder.write("tiles/grass.png", &picture().to_png().expect("png"));
    let mut assets = Assets::folder(folder.path()).expect("folder");

    let hero = assets.image("hero").expect("hero");
    assert_eq!((hero.width(), hero.height()), (3, 2));
    assert_eq!(hero.get(0, 0), Some(Rgba::rgb(10, 20, 30)));
    assert!(Arc::ptr_eq(&hero, &assets.image("hero").expect("again")));

    // The exact name works too, and nested folders use `/`.
    assert_eq!(assets.image("hero.png").expect("exact").width(), 3);
    assert_eq!(assets.image("tiles/grass").expect("nested").height(), 2);
    assert_eq!(assets.loaded(), 3);

    assets.clear();
    assert_eq!(assets.loaded(), 0);
    assert!(!Arc::ptr_eq(
        &hero,
        &assets.image("hero").expect("reloaded")
    ));
}

#[test]
fn text_and_bytes() {
    let folder = TempFolder::new("text");
    folder.write("levels/1.txt", "\u{feff}####\n#..#\n".as_bytes());
    folder.write("story.md", "Şimdi başla".as_bytes());
    folder.write("data.bin", &[0, 159, 255]);
    let mut assets = Assets::folder(folder.path()).expect("folder");

    assert_eq!(&*assets.text("levels/1").expect("level"), "####\n#..#\n");
    assert_eq!(&*assets.text("story.md").expect("story"), "Şimdi başla");
    assert_eq!(&*assets.bytes("data.bin").expect("data"), &[0, 159, 255]);

    let error = assets.text("data.bin").expect_err("not UTF-8");
    assert!(matches!(error.reason(), Reason::Text(_)));
    assert!(error.origin().expect("origin").ends_with("data.bin"));
    // `bytes` takes exact names only.
    assert!(matches!(
        assets.bytes("data").expect_err("no extension").reason(),
        Reason::NotFound { .. }
    ));
}

#[test]
fn errors_name_the_asset_and_the_file() {
    let folder = TempFolder::new("errors");
    folder.write("broken.png", b"\x89PNG not really");
    folder.write("notes.png", b"hello");
    let mut assets = Assets::folder(folder.path()).expect("folder");

    let missing = assets.image("ghost").expect_err("missing");
    assert_eq!(missing.name(), "ghost");
    assert_eq!(missing.origin(), None);
    assert_eq!(
        missing.to_string(),
        "asset `ghost`: not found (also tried .png, .qoi)"
    );

    for name in ["broken", "notes"] {
        let error = assets.image(name).expect_err("not a picture");
        assert!(matches!(error.reason(), Reason::Image(_)), "{error}");
        let text = error.to_string();
        assert!(text.starts_with(&format!("asset `{name}` (")), "{text}");
        assert!(text.contains(&format!("{name}.png")), "{text}");
    }

    for name in ["", "../escape", "a//b", "a\\b", "/root", "C:/x"] {
        let error = assets.text(name).expect_err("invalid");
        assert!(matches!(error.reason(), Reason::InvalidName), "{name:?}");
    }
}

#[test]
fn names_are_exact_and_hidden_files_are_not_assets() {
    let folder = TempFolder::new("names");
    folder.write("Hero.txt", b"big");
    folder.write("music/theme.txt", b"la");
    folder.write(".hidden/secret.txt", b"no");
    folder.write("music/.DS_Store", b"no");
    let mut assets = Assets::folder(folder.path()).expect("folder");

    assert_eq!(assets.names(), ["Hero.txt", "music/theme.txt"]);
    assert!(assets.contains("Hero.txt"));
    assert!(!assets.contains("hero.txt"));
    assert!(!assets.contains("Hero"));
    // Letter case counts on every system, as it does in a pack.
    assert!(assets.text("hero").is_err());
    assert_eq!(&*assets.text("Hero").expect("exact case"), "big");
    assert!(assets.text(".hidden/secret").is_err());
}

#[test]
fn a_missing_folder_is_an_error() {
    let folder = TempFolder::new("missing");
    assert!(Assets::folder(folder.path().join("nothing here")).is_err());
    let file = folder.path().join("file.txt");
    fs::write(&file, b"x").expect("file");
    assert!(Assets::folder(file).is_err());
}

#[test]
fn qoi_pictures() {
    let folder = TempFolder::new("qoi");
    let picture = vnce_raster::Canvas::filled(4, 3, vnce_raster::Rgba::new(200, 100, 50, 128));
    folder.write("sprites/coin.qoi", &picture.to_qoi().expect("qoi"));
    let mut assets = Assets::folder(folder.path()).expect("folder");
    assert_eq!(*assets.image("sprites/coin").expect("coin"), picture);
}

#[cfg(feature = "audio")]
#[test]
fn sounds_by_name() {
    use vnce_audio::Sound;

    let folder = TempFolder::new("sounds");
    let beep = Sound::mono(
        8000,
        (0..800)
            .map(|i| if i % 20 < 10 { 0.5 } else { -0.5 })
            .collect(),
    );
    folder.write("sfx/jump.wav", &beep.to_wav());
    folder.write("broken.wav", b"RIFF....WAVE");
    let mut assets = Assets::folder(folder.path()).expect("folder");

    let jump = assets.sound("sfx/jump").expect("jump");
    assert_eq!((jump.sample_rate(), jump.frames()), (8000, 800));
    assert_eq!(assets.sound("sfx/jump.wav").expect("exact").frames(), 800);
    let error = assets.sound("broken").expect_err("broken");
    assert!(matches!(error.reason(), Reason::Sound(_)), "{error}");
    let missing = assets.sound("ghost").expect_err("missing");
    assert!(
        missing.to_string().ends_with("(also tried .wav, .ogg)"),
        "{missing}"
    );
}
