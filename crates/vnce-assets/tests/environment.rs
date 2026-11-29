//! What depends on environment variables: `Assets::discover` and the build script helper.
//! One test only, so no other test in this binary sees the variables change.

use std::fs;

use vnce_assets::{Assets, PackWriter, build};

#[test]
fn discover_and_embed_folder() {
    let root = std::env::temp_dir().join(format!("vnce-assets-env-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let folder = root.join("assets");
    fs::create_dir_all(folder.join("levels")).expect("folders");
    fs::write(folder.join("levels/1.txt"), b"from the folder").expect("file");

    // `VNCE_ASSETS` names a folder.
    // SAFETY: this binary runs one test, so no other thread reads the environment.
    unsafe { std::env::set_var("VNCE_ASSETS", &folder) };
    let mut assets = Assets::discover("anything").expect("folder");
    assert_eq!(&*assets.text("levels/1").expect("level"), "from the folder");

    // `VNCE_ASSETS` names a pack.
    let mut writer = PackWriter::new();
    writer
        .add("levels/1.txt", b"from the pack".to_vec())
        .expect("add");
    let pack = root.join("game.pack");
    writer.write(&pack).expect("write");
    // SAFETY: as above.
    unsafe { std::env::set_var("VNCE_ASSETS", &pack) };
    let mut assets = Assets::discover("anything").expect("pack");
    assert_eq!(&*assets.text("levels/1").expect("level"), "from the pack");

    // Without it, nothing named so exists here or next to the test binary.
    // SAFETY: as above.
    unsafe { std::env::remove_var("VNCE_ASSETS") };
    let error = Assets::discover("no-such-assets-folder").expect_err("missing");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(
        error.to_string().contains("no-such-assets-folder.pack"),
        "{error}"
    );

    // The build script helper writes the pack into `OUT_DIR`.
    let out = root.join("out");
    fs::create_dir_all(&out).expect("out");
    // SAFETY: as above.
    unsafe { std::env::set_var("OUT_DIR", &out) };
    build::embed_folder(&folder);
    build::embed_folder_as(&folder, "second.pack");
    for file in [build::DEFAULT_PACK, "second.pack"] {
        let mut assets = Assets::open_pack(out.join(file)).expect("embedded pack");
        assert_eq!(&*assets.text("levels/1").expect("level"), "from the folder");
    }

    let _ = fs::remove_dir_all(&root);
}
