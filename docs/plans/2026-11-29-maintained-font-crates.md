# Plan: Maintained font crates (before 0.3.2)

**Date:** 2026-11-29
**Status:** Done on 2026-11-29 (approved the same day)

## Goal

After Phase 22 was pushed, CI's `cargo-deny` failed: RustSec marked `ttf-parser`
(RUSTSEC-2026-0192) and `rustybuzz` (RUSTSEC-2026-0206) as unmaintained, with no fixed
version. `ttf-parser` was already in the project through `fontdue` (the rasterizer of the
native window and of `Font::from_ttf`). The user chose to move to maintained crates before
releasing Phase 22 as 0.3.2, instead of ignoring the advisories.

## The change

| Out | In |
| --- | --- |
| `fontdue` 0.9 (outlines and rasterizing) | `skrifa` 0.50 (Google Fonts "fontations": outlines, metrics, character map; MIT / Apache-2.0) and `ab_glyph_rasterizer` 0.1 (lines and curves into a coverage bitmap, no dependencies; Apache-2.0) |
| `ttf-parser` 0.25 (fallback character maps) | the character map of `skrifa` |
| `rustybuzz` 0.20 (shaping) | `harfrust` 0.16 (the HarfBuzz project's maintained Rust port; MIT) |

`skrifa` and `harfrust` share `read-fonts` 0.47 (checked in a scratch project: no
duplicate versions); all need Rust 1.85, within the MSRV of 1.87. `fontdb` (its own
parser) and `unicode-bidi` stay.

## Steps (one commit each)

1. This plan.
2. `vnce-raster`: a public `TtfFace` behind the `ttf` feature (load from bytes and a face
   index, character to glyph, line and glyph metrics, a glyph's coverage at a pixel size)
   on `skrifa` and `ab_glyph_rasterizer`; `Font::from_ttf` uses it (same signature).
   `fontdue` leaves `vnce-raster`.
3. `vnce-window`: the bundled font, the system fonts and shaping on `TtfFace`, the
   character map of `skrifa` and `harfrust`; `fontdue`, `ttf-parser` and `rustybuzz`
   leave the project. The shaping test prints which font it shaped with (macOS CI showed
   an empty Arabic run with `fontdue`; the cause is looked at here).
4. Checks: tests, clippy, the MSRV, the window's screenshot against the one before
   (anti-aliasing may differ by a little), the window renderer's perf test and the time
   to load a large CJK font; push and a green CI with `cargo-deny`; then 0.3.2.

## API

Nothing is removed; `TtfFace` is added (with `ttf`). A patch release stays possible.

## Risks

- Glyphs may look slightly different from `fontdue`'s (edge pixels).
- `harfrust`'s API differs a little from `rustybuzz`; the shaping is the same algorithm.

## Results

Steps 2 and 3 became one commit: the workspace's dependency list changes for both crates
at once, so neither builds alone.

- `vnce_raster::TtfFace` (feature `ttf`): bytes shared in an `Arc`, a `skrifa::FontRef`
  made on each call (it parses only the table directory), `glyph_index`, `chars`,
  `has_outlines`, `line_metrics` (`LineMetrics` with the gap between lines),
  `advance`, `rasterize` (`GlyphBitmap`: the outline flipped and drawn with
  `ab_glyph_rasterizer`). `Font::from_ttf` uses it.
- `vnce-window`: the bundled font, the system fonts (character maps read with `skrifa`,
  fonts loaded as `TtfFace`) and shaping (`harfrust::Font` from the face's shared bytes,
  `ShaperFont`, `shape`) on the new crates. `fontdue`, `rustybuzz` and the direct
  `ttf-parser` dependency are gone.
- `ttf-parser` is still in the lock file through `winit`'s Wayland window decorations
  (`sctk-adwaita` draws the title with `ab_glyph`). Asked on 2026-11-29: the user chose
  to ignore RUSTSEC-2026-0192 in `deny.toml` with that reason (dropped when `winit`
  moves off it) rather than turning off the title text of Wayland decorations.
- Measured on Windows: loading Microsoft YaHei (20 MB) as a face takes 0.01 ms (207 ms
  with `fontdue`), plus reading and copying the file; 2000 CJK glyphs at 16 px take 4.1
  µs each. The window renderer's perf test, old and new interleaved four times: text on
  all cells 0.481 → 0.507 ms (frames reuse the atlas, so this is within the noise),
  pictures the same. The `scripts` example looks the same by eye.
- The shaping test prints the family it shaped Arabic with (Segoe UI on Windows), to
  see on macOS CI which font gave an empty run with `fontdue`.
