# Plan: Phase 30 — Two arcade showcases, "Cascade" and "Spire"

**Date:** 2026-12-01
**Status:** Approved (the user chose a mixed piece set for the falling-block game and a
wizard escaping a tower for the platformer, and approved the plan on 2026-12-01)

## Goal

Two games were written by other AI agents with nothing but the published `vnce = "1"`
crate, to see whether the engine is easy to pick up: a falling-block puzzle and a
side-scrolling platformer. Both work well, but both copied famous games: their names,
characters, level, look and (in the platformer) a well-known tune. Those are protected
and cannot ship with vnce.

This phase turns both into original games and adds them as showcases next to Glide, Isle
and Relay. The engine itself does not change.

## 1. Cascade (the falling-block puzzle)

- New name everywhere ("Cascade"); the five-row clear is called "CASCADE!".
- A 12 × 22 well instead of 10 × 20.
- Its own mixed piece set: shapes of three, four and five cells (a bar, an elbow, a
  square, a long bar and five pentominoes), each turning inside its own box. Clearing up
  to five rows at once is possible and scores more.
- Its own colors and a gem-like look for the cells; its own turning rules (simple wall
  kicks).
- Sound with the `audio` feature; without it, or without a device, the game is silent.
- Keeps: hold, next queue, landing shadow, lock delay, levels, settings, zoom, save file,
  native window with fullscreen (the `window` feature).

## 2. Spire (the platformer)

A young wizard is locked at the top of a tower and runs down its halls to escape.

- New hero, enemies, items and tiles, drawn in code:
  - slimes that can be stomped, armored imps that cannot (spikes on their helmets);
  - a ward potion gives a shield that takes one hit (shown as a glow around the wizard);
  - mana sparks to collect, rune stones that give sparks or a potion when hit from
    below, cracked stones that break;
  - stone pillars, torches, banners and windows; the goal is the tower gate.
- A new level built for the theme, not based on any existing level.
- An original tune and effects, made with the synth (`audio` feature).
- Keeps the engine parts the original used: tile map, sprites, camera, collision,
  scenes, particles, the save file and every pixel mode.

## 3. In the repository

- `crates/vnce/examples/cascade/` and `crates/vnce/examples/spire/`, registered in
  `crates/vnce/Cargo.toml` with `test = true` so their smoke tests run with
  `cargo test`.
- Both pass the workspace lints (`clippy::pedantic`, `missing_docs`), `cargo fmt` and the
  CI matrix (with and without features).
- `README.md`, `docs/index.md` and `CHANGELOG.md` list them; screenshots go into
  `docs/images/`.
- The original projects (`vnce-tetris`, `vnce-mario`) are not touched.

## Steps and commits

1. This plan.
2. Cascade: port, rename, new pieces, board and look; tests.
3. Spire: port, new art, level, enemies, items and sound; tests.
4. Documentation and screenshots.

## Dependencies

None.

## Risks / open questions

- The CI runs `clippy` with `-D warnings` and `pedantic`: the ported code needs cleanup.
- Screenshots need a terminal or window capture; if one cannot be made here, the user is
  asked to take them.
