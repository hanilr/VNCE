# Stability

From **1.0.0** on, vnce follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
A game written for one 1.x version builds and runs with every later 1.x version.

All eleven crates (`vnce` and the `vnce-*` crates it is made of) share one version number
and are released together.

## What each kind of release may change

| Release | Example         | May contain                                                         |
|---------|-----------------|---------------------------------------------------------------------|
| Patch   | 1.0.0 → 1.0.1   | Bug fixes, faster code, better documentation.                       |
| Minor   | 1.0.0 → 1.1.0   | New features: new functions, types, enum variants, struct fields, and features of Cargo; a higher minimum Rust version; new major versions of dependencies that are not part of the API (such as `wgpu` or `winit`). |
| Major   | 1.x → 2.0.0     | Anything else: removed or renamed items, changed signatures, changed behavior that games rely on. |

What makes adding things safe:

- Enums that may get more variants are `#[non_exhaustive]`: a `match` on them has a `_`
  arm.
- Option, configuration and report structs are `#[non_exhaustive]`: they are made with
  `Default` (or a `new` function) and changed with their `with_*` methods or by setting
  fields, so new fields do not break anything.

Items marked deprecated keep working until the next major version.

## What is covered

- Every public item of every crate, as shown in its documentation on docs.rs.
- The environment variables documented by the crates: `VNCE_TERMINAL`, `VNCE_GRAPHICS`,
  `VNCE_PIXEL_MODE`, `VNCE_COLOR_DEPTH`, `VNCE_SIXEL_ASPECT`, `VNCE_SCALE_QUALITY`,
  `VNCE_GPU_BACKEND`, `VNCE_GPU_POWER`, `VNCE_ASSETS`, `VNCE_WINDOW_SCREENSHOT` and
  `VNCE_WINDOW_SCREENSHOT_FRAME`.
- File formats: asset packs (`PackWriter`, format version 1) and save files (`SaveFile`)
  written by one 1.x version are read by every later 1.x version.
- The command-line switch `--terminal` of `vnce::run`.

## What is not covered

- Items hidden from the documentation (`#[doc(hidden)]`). They exist so that the crates
  can work together (for example, the native window uses the GPU crate's `wgpu`
  handles) and may change in any release.
- `AndroidApp` (`vnce::android::AndroidApp`): it is `winit`'s type, which Android's entry
  point `android_main` must take exactly. It follows `winit`'s version, so a new major
  version of `winit` may change it in a minor vnce release.
- The exact pixels of a picture: fonts, GPU drivers, terminals and their settings differ,
  and drawing may get better.
- Speed and memory use, which may only get better, but are not promised.
- Behavior that the documentation calls a bug, or that crashes or gives wrong results.

## Minimum Rust version

The minimum supported Rust version (MSRV) is **1.87**. CI builds and tests with it.
Raising it is a minor release, never a patch release, and is written in the changelog.

## Platforms

| Platform       | State                                                                    |
|----------------|--------------------------------------------------------------------------|
| Windows        | Tested by hand (terminal and window, GPU, gamepads, mouse) and on CI.    |
| Linux          | Tested on CI (with a software GPU); window, sound and gamepads need the system libraries listed in the README. |
| macOS          | Tested on CI.                                                            |
| Android        | Tested on a phone: the window, touch and the on-screen controls; CI builds the demo APK. |
| iOS            | Compiles (checked on CI); opening a window returns an error for now.     |

Also tested by hand: typing with an input method (IME) in the window, and real mice
(buttons, wheel, pixel positions, a grabbed pointer for mouse look).

## Checking it

Every release after 1.0.0 is checked with
[`cargo-semver-checks`](https://github.com/obi1kenobi/cargo-semver-checks) against the
previous release on crates.io, on CI and before publishing:

```sh
cargo semver-checks --workspace
```
