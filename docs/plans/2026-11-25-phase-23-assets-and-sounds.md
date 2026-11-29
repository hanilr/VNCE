# Plan: Phase 23 — Assets and sounds

**Date:** 2026-11-25
**Status:** Done on 2026-11-29 (the user asked on 2026-11-25 for support for adding
assets and sounds to the library; the plan details below, step 1, were approved as a
whole on 2026-11-29)

## Goal

Today a game loads every file itself, by path: `Image::load_png`, `Sound::load`,
`TileMap` from text. The examples carry their art in code or next to the binary. A
game should instead name its assets once, load them the same way in the terminal and
in a window, ship them inside the binary or in one pack file, and see changes while
developing without restarting.

## What it adds

1. **An asset store** (`vnce_game::assets` or a small `vnce-assets` crate, decided in
   step 1): assets by name (`assets.image("hero")`, `assets.sound("jump")`,
   `assets.text("level-1")`), loaded once and shared through handles; a typed error
   that says which file failed and why.
2. **Sources:** a folder on disk (development), files embedded in the binary at build
   time (one executable to ship), and a single pack file next to the binary; a game
   switches between them without changing its code.
3. **Hot reload** (debug builds): changed files on disk are reloaded, and the game is
   told which assets changed, so art and sounds can be tuned while the game runs.
4. **Sounds and music by name:** `vnce_audio` plays sounds from the store (WAV, OGG),
   music streams from it, and sound settings (volume groups) stay as they are.
5. **More image formats** where they help games (for example QOI or JPEG for large
   backgrounds), decided in step 1.
6. **The examples** move their files onto the store; one example shows hot reload.

## Steps (one commit each)

1. Plan details: the crate, the names, the pack format, the formats to add.
2. The store with the folder source; images, sounds, text; tests.
3. Embedded and pack sources; a tool (or `build.rs` helper) that writes a pack.
4. Hot reload in debug builds.
5. `vnce_audio` and the store; the examples move onto it.
6. Tutorial chapter or section, shipping guide (assets in a release), changelog,
   closing.

## Dependencies (to be approved)

- Possibly `notify` (CC0 / MIT / Apache-2.0) to watch files for hot reload, only in
  debug or behind a feature.
- Possibly an image decoder for the formats chosen in step 1.

## Risks / open questions

- Embedding large assets makes builds slower; the pack file is the answer for big
  games.
- Hot reload must not break a running game when a file is half written; a reload that
  fails keeps the old asset and reports the error.

## Plan details (step 1, 2026-11-29)

### What the code does today

- `Canvas::from_png` / `Canvas::load_png` (`vnce-raster`, feature `png`) and
  `Sound::decode` / `Sound::load` (`vnce-audio`, WAV, OGG with the `ogg` feature) load
  one file by path or from bytes. `Sound` is already shared (`Arc<[f32]>`).
- No example reads a file: every picture, level and sound is made in code.
- `vnce-audio` decodes a sound fully before it plays; there is no streaming.

### Decisions (approved on 2026-11-29)

1. **A new crate `vnce-assets`** (`vnce_assets`), not a module of `vnce-game`: sounds
   need `vnce-audio`, which `vnce-game` does not depend on. It depends on `vnce-raster`
   and `miniz_oxide`, and on `vnce-audio` behind its feature `audio` (`ogg` forwards to
   `vnce-audio/ogg`, `png` to `vnce-raster/png`, on by default). The facade gets a
   feature `assets` (on by default, it is light); `audio` turns on `vnce-assets/audio`.
2. **Names:** an asset's name is its path under the asset root with `/` between folders
   (`hero`, `levels/1`). The extension may be left out: `image("hero")` finds
   `hero.png` or `hero.qoi`, `sound("jump")` finds `jump.wav` or `jump.ogg`,
   `text("levels/1")` finds `levels/1.txt`; an exact name always wins. Names with `..`,
   a leading `/` or `\` are refused.
3. **The store `Assets`:** `image`, `sound` (feature `audio`), `text` and `bytes` load
   an asset once and give shared handles (`Arc<Canvas>`, `Sound`, `Arc<str>`,
   `Arc<[u8]>`); `names` lists what the source has. `AssetError` names the asset, the
   file it came from and the reason (not found, cannot read, cannot decode, not UTF-8,
   broken pack).
4. **Sources:** a folder (`Assets::folder`), a pack file (`Assets::open_pack`, read into
   memory) and a pack in the binary (`vnce_assets::embed!()`, no copy). A game does not
   change its code between them: `Assets::discover("assets")` takes `VNCE_ASSETS` (a
   folder or a pack) if it is set, then the folder or `assets.pack` in the working
   directory, then next to the executable.
5. **The pack format** (version 1, little-endian): the magic `VNCEPAK\0`, a version, the
   number of entries, an index (name, offset, stored size, size, CRC-32, whether the
   data is deflated) and the data. `PackWriter` deflates each file with `miniz_oxide`
   and keeps the deflated data only when it is smaller (PNG, OGG and QOI rarely shrink);
   reading checks the CRC-32. Writing a pack: `PackWriter`, `vnce_assets::build`
   (`embed_dir` for a `build.rs`, which also tells Cargo to rebuild when a file changes)
   and the example `pack` (`cargo run --example pack -- assets assets.pack`).
6. **Hot reload by polling** (no `notify`): `Assets::reload_changed` compares the
   modification times of the files loaded from a folder (at most every 250 ms, on by
   default in debug builds, `set_hot_reload` to change it) and reloads the changed ones;
   it returns the names reloaded and the errors. A file that fails to load (for example
   one half written) keeps the old asset; it is tried again when it changes again.
7. **QOI images** in `vnce-raster` without a dependency: `Canvas::from_qoi` and
   `Canvas::to_qoi`, always available. JPEG is left out (it needs a decoder crate).
8. **Sound:** WAV and OGG come from the store by name and play with the existing mixer
   and its volume groups. Music is decoded fully, like today; streaming is left for
   later.
9. **Examples:** a new example `assets` with its own `assets/` folder (a picture, a
   sound, a text) shows the store and hot reload; one showcase game moves a level or its
   text onto the store, so the showcases cover the new crate.

### Steps in detail

1. This plan (one commit).
2. `vnce-assets`: names, the folder source, `Assets` with images (PNG), text and bytes,
   `AssetError`; the facade feature; the NOTICE / LICENSE copies; tests.
3. The pack: format, `PackWriter`, `Assets::open_pack` / `from_pack`, `embed!`,
   `build::embed_dir`, `Assets::discover`, the example `pack`; tests (round trip,
   broken packs, CRC errors).
4. Hot reload: `reload_changed`, `set_hot_reload`; tests with a temporary folder.
5. QOI in `vnce-raster`; sounds in the store (feature `audio`); the example `assets`;
   a showcase on the store.
6. Docs: README, ARCHITECTURE, a shipping section (assets in a release), changelog,
   closing this plan.

## Results

- **Step 2** (fbb1a1e): `vnce-assets` with the folder source, `Assets` (`image`, `text`,
  `bytes`, `names`, `contains`, `clear`), `AssetError` / `Reason`. Letter case counts in a
  folder too (each part of a name is matched against the folder's entries), so a game
  that works from its folder on Windows works from a pack. `vnce_raster::ImageError` is
  now available without the `png` feature, so the store builds without PNG.
- **Step 3** (23095a2): the pack format as planned, `PackWriter` (`add`, `add_folder`,
  `store_only`, `to_bytes`, `write`), `Assets::open_pack` / `from_pack` / `embedded`,
  `embed!`, `build::embed_folder` / `embed_folder_as`, `Assets::discover`, the example
  `pack`. Broken packs (magic, version, flags, counts, bounds, duplicate or hidden names)
  are refused when opened; damaged data fails its CRC-32 when read.
- **Step 4** (d546f00): hot reload by polling the time and size of loaded files;
  `Reloaded` lists the names reloaded and the errors. The size is compared too because
  some file systems keep times coarsely.
- **Step 5** (cd977fb, 5d27004): QOI in `vnce-raster` (decoder and encoder; the example
  files were written by an independent Python encoder and the Rust encoder gives the same
  bytes); sounds in the store with the `audio` feature (it does not turn on audio
  output). The example `assets` (QOI hero, PNG tiles, text level and message, WAV step;
  hot reload; `P` switches between the folder and a pack made in memory). Relay's
  archive page "The engine" is `examples/relay/assets/archive/engine.txt` (reloads while
  the game runs) and the Prism Hall's sprite is `sprites/smile.qoi`; without the folder,
  Relay builds a pack in memory from the same files compiled in.
- **Step 6**: README, ARCHITECTURE (crate table, an Assets section, roadmap), the
  shipping guide (a new section 4, Assets), a tutorial section ("Art from files" in
  chapter 4), the changelog.

Not done, as planned: music streaming (sounds are decoded fully, as before) and JPEG.
