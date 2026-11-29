//! `set_data_root` moves every game's data. One test only: the setting is global.

use vnce_game::{SaveFile, data_dir, set_data_root};

#[test]
fn the_data_root_replaces_the_system_folder() {
    let root = std::env::temp_dir().join(format!("vnce-data-root-{}", std::process::id()));
    set_data_root(&root);
    assert_eq!(data_dir("my/game"), Some(root.join("my_game")));
    let save = SaveFile::open("racer");
    assert_eq!(
        save.path(),
        Some(root.join("racer").join("save.txt").as_path())
    );
}
