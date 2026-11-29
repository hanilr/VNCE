//! Pack files: writing, reading and refusing broken ones.

use std::fs;
use std::path::PathBuf;

use vnce_assets::{Assets, PackWriter, Reason};

fn temp_path(test: &str) -> PathBuf {
    std::env::temp_dir().join(format!("vnce-assets-pack-{test}-{}", std::process::id()))
}

fn sample() -> PackWriter {
    let mut pack = PackWriter::new();
    pack.add("levels/1.txt", "####\n#..#\n####\n".repeat(50).into_bytes())
        .expect("add");
    pack.add("story.txt", "Bir varmış, bir yokmuş.".as_bytes().to_vec())
        .expect("add");
    pack.add("noise.bin", (0..=255u8).rev().collect())
        .expect("add");
    pack.add("empty", Vec::new()).expect("add");
    pack
}

#[test]
fn a_pack_gives_the_same_assets_as_its_files() {
    let mut assets = Assets::from_pack(sample().to_bytes()).expect("pack");
    assert_eq!(
        assets.names(),
        ["empty", "levels/1.txt", "noise.bin", "story.txt"]
    );
    assert_eq!(
        &*assets.text("levels/1").expect("level"),
        "####\n#..#\n####\n".repeat(50)
    );
    assert_eq!(
        &*assets.text("story").expect("story"),
        "Bir varmış, bir yokmuş."
    );
    let noise: Vec<u8> = (0..=255u8).rev().collect();
    assert_eq!(
        &*assets.bytes("noise.bin").expect("noise"),
        noise.as_slice()
    );
    assert!(assets.bytes("empty").expect("empty").is_empty());
    assert!(assets.contains("story.txt"));
    assert!(!assets.contains("Story.txt"));

    let missing = assets.text("ghost").expect_err("missing");
    assert!(matches!(missing.reason(), Reason::NotFound { .. }));
}

#[test]
fn packs_are_deterministic_and_deflate_what_shrinks() {
    let bytes = sample().to_bytes();
    // Files added in another order give the same pack.
    let mut other = PackWriter::new();
    for name in ["noise.bin", "empty", "story.txt", "levels/1.txt"] {
        let assets = &mut Assets::from_pack(bytes.clone()).expect("pack");
        other
            .add(name, assets.bytes(name).expect("entry").to_vec())
            .expect("add");
    }
    assert_eq!(other.to_bytes(), bytes);

    let stored = sample().store_only(true).to_bytes();
    // The repeated level shrinks a lot when deflated.
    assert!(
        bytes.len() + 400 < stored.len(),
        "{} {}",
        bytes.len(),
        stored.len()
    );
    let mut assets = Assets::from_pack(stored).expect("stored pack");
    assert!(assets.text("levels/1").expect("level").starts_with("####"));
}

#[test]
fn pack_files_and_folders() {
    let folder = temp_path("folder");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("sub/.git")).expect("folders");
    fs::write(folder.join("a.txt"), b"a").expect("file");
    fs::write(folder.join("sub/b.txt"), b"b").expect("file");
    fs::write(folder.join("sub/.git/config"), b"no").expect("file");
    fs::write(folder.join(".gitkeep"), b"").expect("file");

    let mut writer = PackWriter::new();
    assert_eq!(writer.add_folder(&folder).expect("folder"), 2);
    assert_eq!(writer.names().collect::<Vec<_>>(), ["a.txt", "sub/b.txt"]);
    let file = temp_path("file.pack");
    writer.write(&file).expect("write");

    let mut assets = Assets::open_pack(&file).expect("open");
    assert_eq!(&*assets.text("sub/b").expect("b"), "b");
    let error = assets.text("sub/c").expect_err("missing");
    assert_eq!(error.origin(), None);
    assert!(format!("{assets:?}").contains("file.pack"));

    assert!(Assets::open_pack(folder.join("nothing.pack")).is_err());
    let _ = fs::remove_dir_all(&folder);
    let _ = fs::remove_file(&file);
}

#[test]
fn the_writer_refuses_bad_names() {
    let mut pack = PackWriter::new();
    pack.add("a.txt", vec![1]).expect("add");
    for name in ["a.txt", "", "../a", "a\\b", ".hidden", "sub/.git/x", "a//b"] {
        assert!(pack.add(name, vec![]).is_err(), "{name:?}");
    }
    assert!(pack.add(&"x".repeat(70_000), vec![]).is_err());
}

#[test]
fn broken_packs_are_refused() {
    let good = sample().store_only(true).to_bytes();
    assert!(Assets::from_pack(good.clone()).is_ok());

    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("magic", b"NOTAPACK".to_vec()),
        ("header only", good[..12].to_vec()),
        ("cut index", good[..40].to_vec()),
        ("cut data", good[..good.len() - 1].to_vec()),
    ];
    let mut version = good.clone();
    version[8] = 2;
    cases.push(("version", version));
    let mut count = good.clone();
    count[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    cases.push(("count", count));
    let mut flags = good.clone();
    // The first entry's flags follow its name length and name (`empty`).
    flags[16 + 2 + 5] = 0x80;
    cases.push(("entry flags", flags));

    for (case, bytes) in cases {
        let error = Assets::from_pack(bytes).expect_err(case);
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData, "{case}");
        assert!(
            error.to_string().contains("not a valid asset pack"),
            "{case}"
        );
    }
}

#[test]
fn damaged_data_fails_its_checksum() {
    let mut pack = PackWriter::new().store_only(true);
    pack.add("a.txt", b"hello".to_vec()).expect("add");
    let mut bytes = pack.to_bytes();
    *bytes.last_mut().expect("data") = b'O';

    let mut assets = Assets::from_pack(bytes).expect("index is fine");
    let error = assets.text("a").expect_err("damaged");
    assert!(matches!(error.reason(), Reason::Pack(_)), "{error}");
    assert_eq!(error.origin(), Some("pack in memory: a.txt"));
    assert!(error.to_string().contains("checksum"), "{error}");
}

#[test]
fn embedded_packs_are_not_copied() {
    let bytes: &'static [u8] = Box::leak(sample().store_only(true).to_bytes().into_boxed_slice());
    let mut assets = Assets::embedded(bytes);
    let noise = assets.bytes("noise.bin").expect("noise");
    assert_eq!(noise.len(), 256);
    assert!(format!("{assets:?}").contains("embedded pack"));
}

#[test]
#[should_panic(expected = "not a valid asset pack")]
fn a_broken_embedded_pack_panics() {
    let _ = Assets::embedded(b"VNCEPAK\0broken");
}
