//! Packs a folder of assets into one file that `vnce_assets::Assets::open_pack` and
//! `Assets::discover` read: ship it next to the game instead of the folder.
//!
//! Run with:
//!
//! ```sh
//! cargo run --example pack -- <folder> <file.pack> [--store]
//! ```
//!
//! `--store` keeps every file as it is instead of deflating the ones that shrink.

use std::process::ExitCode;

use vnce::vnce_assets::{Assets, PackWriter};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let store = args.iter().any(|arg| arg == "--store");
    let paths: Vec<&String> = args.iter().filter(|arg| *arg != "--store").collect();
    let [folder, out] = paths.as_slice() else {
        eprintln!("usage: pack <folder> <file.pack> [--store]");
        return ExitCode::FAILURE;
    };

    let mut writer = PackWriter::new().store_only(store);
    let count = match writer.add_folder(folder) {
        Ok(count) => count,
        Err(error) => {
            eprintln!("cannot pack {folder}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let bytes = writer.to_bytes();
    if let Err(error) = std::fs::write(out, &bytes) {
        eprintln!("cannot write {out}: {error}");
        return ExitCode::FAILURE;
    }

    // Read the pack back, so a pack that is written is known to load.
    let mut assets = match Assets::from_pack(bytes.clone()) {
        Ok(assets) => assets,
        Err(error) => {
            eprintln!("the pack does not load: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut total = 0;
    for name in assets.names() {
        match assets.bytes(&name) {
            Ok(data) => {
                total += data.len();
                println!("{:>10}  {name}", data.len());
            }
            Err(error) => {
                eprintln!("{error}");
                return ExitCode::FAILURE;
            }
        }
    }
    println!(
        "{count} files, {total} bytes, packed into {out} ({} bytes)",
        bytes.len()
    );
    ExitCode::SUCCESS
}
