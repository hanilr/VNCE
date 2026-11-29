//! Hot reload: files changed in the folder are loaded again.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use vnce_assets::{Assets, PackWriter, Reason};

struct TempFolder(PathBuf);

impl TempFolder {
    fn new(test: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("vnce-assets-reload-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("temporary folder");
        Self(path)
    }

    /// Writes a file and dates it `seconds` after a fixed time, so a change is seen even
    /// where file times are coarse.
    fn write(&self, name: &str, bytes: &[u8], seconds: u64) {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("file");
        let time = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds);
        File::options()
            .write(true)
            .open(&path)
            .expect("open")
            .set_modified(time)
            .expect("set time");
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

fn store(folder: &TempFolder) -> Assets {
    let mut assets = Assets::folder(folder.path()).expect("folder");
    assets.set_hot_reload(true);
    assets.set_reload_interval(Duration::ZERO);
    assets
}

#[test]
fn changed_files_are_loaded_again() {
    let folder = TempFolder::new("changed");
    folder.write("level.txt", b"old", 0);
    folder.write("other.txt", b"same", 0);
    let mut assets = store(&folder);
    let old = assets.text("level").expect("level");
    let exact = assets.text("level.txt").expect("level by its file name");
    assets.text("other").expect("other");
    assert!(assets.reload_changed().is_empty());

    folder.write("level.txt", b"new!", 10);
    let reloaded = assets.reload_changed();
    assert_eq!(reloaded.changed(), ["level", "level.txt"]);
    assert!(reloaded.contains("level") && !reloaded.contains("other"));
    assert!(reloaded.errors().is_empty());
    assert_eq!(&*assets.text("level").expect("level"), "new!");
    // Handles given out before keep the old asset.
    assert_eq!((&*old, &*exact), ("old", "old"));

    assert!(assets.reload_changed().is_empty());
}

#[test]
fn a_broken_file_keeps_the_old_asset_until_it_changes_again() {
    let folder = TempFolder::new("broken");
    folder.write("data.txt", b"good", 0);
    let mut assets = store(&folder);
    assets.text("data").expect("data");

    // Half written: not UTF-8 yet.
    folder.write("data.txt", &[b'g', 0xE2, 0x82], 10);
    let reloaded = assets.reload_changed();
    assert_eq!(reloaded.changed(), &[] as &[String]);
    assert_eq!(reloaded.errors().len(), 1);
    assert_eq!(reloaded.errors()[0].name(), "data");
    assert!(matches!(reloaded.errors()[0].reason(), Reason::Text(_)));
    assert_eq!(&*assets.text("data").expect("old"), "good");
    // Not tried again until it changes.
    assert!(assets.reload_changed().is_empty());

    folder.write("data.txt", "gözel".as_bytes(), 20);
    assert!(assets.reload_changed().contains("data"));
    assert_eq!(&*assets.text("data").expect("new"), "gözel");

    // A removed file keeps the old asset too.
    fs::remove_file(folder.path().join("data.txt")).expect("remove");
    let reloaded = assets.reload_changed();
    assert!(matches!(reloaded.errors()[0].reason(), Reason::Io(_)));
    assert_eq!(&*assets.text("data").expect("still there"), "gözel");
    folder.write("data.txt", b"back", 30);
    assert!(assets.reload_changed().contains("data"));
}

#[test]
fn off_or_too_soon_does_nothing() {
    let folder = TempFolder::new("off");
    folder.write("a.txt", b"1", 0);
    let mut assets = store(&folder);
    assets.text("a").expect("a");

    assets.set_hot_reload(false);
    assert!(!assets.hot_reload());
    folder.write("a.txt", b"22", 10);
    assert!(assets.reload_changed().is_empty());
    assert_eq!(&*assets.text("a").expect("a"), "1");

    assets.set_hot_reload(true);
    assets.set_reload_interval(Duration::from_secs(3600));
    assert!(assets.reload_changed().contains("a"));
    folder.write("a.txt", b"333", 20);
    // Within the interval of the last look.
    assert!(assets.reload_changed().is_empty());
    assert_eq!(&*assets.text("a").expect("a"), "22");
}

#[test]
fn packs_never_change() {
    let mut writer = PackWriter::new();
    writer.add("a.txt", b"1".to_vec()).expect("add");
    let mut assets = Assets::from_pack(writer.to_bytes()).expect("pack");
    assets.set_hot_reload(true);
    assets.set_reload_interval(Duration::ZERO);
    assets.text("a").expect("a");
    assert!(assets.reload_changed().is_empty());
}

#[test]
fn hot_reload_is_on_in_debug_builds() {
    let folder = TempFolder::new("default");
    let assets = Assets::folder(folder.path()).expect("folder");
    assert_eq!(assets.hot_reload(), cfg!(debug_assertions));
}
