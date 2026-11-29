# Plan: Phase 26 — The VNCE logo as the default icon

**Date:** 2026-11-25
**Status:** Done on 2026-11-29 (the user asked on 2026-11-25 that every build made with
vnce gets the logo as its default icon; the refined plan below was approved on
2026-11-29 and the user chose the icon, candidate C).

## Goal

Every game built with vnce shows the VNCE logo (`assets/logo/`, see
`2026-11-25-logo.md`) as its icon unless the game sets its own.

## What it adds

1. **Window and taskbar icon:** `WindowOptions::icon` (`vnce-window`) falls back to the
   VNCE logo when it is `None`; a game sets its own icon as today. The PNGs are embedded
   in the crate (a copy inside `crates/vnce-window`, because a published crate cannot
   read files outside its own folder; CI checks that the copy matches `assets/logo`,
   like the NOTICE copies).
2. **The file icon on Windows:** a library cannot change the icon of the game's `.exe`;
   that needs a resource compiled by the game's own `build.rs`. vnce offers a small
   helper (for example `vnce::build::windows_icon()`, or a documented `build.rs` snippet)
   that embeds the VNCE logo `.ico`, or the game's own, in one line. The tool from the
   logo plan also writes `vnce-logo.ico`.
3. **macOS and Linux:** the window icon from item 1; app bundles (`.icns`) and desktop
   files (`.desktop` + PNG) are documented in `docs/SHIPPING-GAMES.md`, with the logo
   files ready to use.
4. **Terminal:** a terminal program has no icon of its own; this is noted in the docs.

## Steps (one commit each)

1. Refine this plan (which helper for item 2, and whether it needs a build dependency).
2. The default window icon and the CI copy check.
3. The `.ico` output and the Windows helper.
4. Docs: `docs/SHIPPING-GAMES.md`, the tutorial window chapter, the README.

## Dependencies

Possibly a build-time crate for Windows resources (for example `winresource` or
`embed-resource`), only for games that opt in; to be approved by the user.

## Risks / open questions

- Should games that do not want the VNCE icon opt out with a flag, or only by setting
  their own icon?
- Embedding PNGs adds a few kilobytes to every windowed build.

## Plan details and results (2026-11-29)

Decisions (approved): the logo's thin lines vanish below 64 pixels (checked at 32), so
small sizes get their own icon; no opt-out flag (a game's own icon replaces it, and a new
field in `WindowOptions` would break code that builds it field by field); no new
dependency (the `.exe` icon is the game's `build.rs`, documented with `winresource`).

- **The icon** (4f4f1d1): three candidates were drawn (A: the horse's head as an outline,
  B: as a solid shape, C: a bold V); the user chose C, a white V with a red, a green and
  a blue pixel on the logo's badge. `tools/gen-logo/src/icon.rs` draws it in a 32 x 32
  design space with 8 x 8 samples per pixel at 16, 24, 32 and 48 pixels, and writes
  `vnce-icon.ico` (the icon to 48 pixels, the logo at 64 and 256, PNG pictures inside).
  Regenerating showed that the tool was not deterministic: a block's color came from a
  `HashMap`, so equal counts depended on its random order. Ties now go to the brighter
  ink; the logo changed in 0.40 % of its pixels at 256, the banner in 0.08 %.
- **The window** (26b2e70): `WindowOptions::icon: None` shows the icon (Windows: 16 px
  in the title bar, 48 px in the taskbar via `with_taskbar_icon`; elsewhere 48 px);
  `vnce_window::vnce_icon(size)`; copies in `crates/vnce-window/icons`, checked against
  `assets/logo` by CI.
- **Docs**: an "Icons" section in the shipping guide (the `.exe` with `winresource`,
  macOS `.icns` with `iconutil`, Linux `.desktop` files, no icon in a terminal), the
  README, the changelog.

The banner on GitHub (social preview) was uploaded by hand; the regenerated
`vnce-banner.png` differs from it only in a few pixel blocks.
