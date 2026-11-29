# Plan: Phase 24 — Mobile platforms (Android and iOS)

**Date:** 2026-11-25
**Status:** Done on 2026-11-29 on the branch `phase-24-mobile` (the user asked on
2026-11-25 for mobile as a platform; put on hold on 2026-11-29 and started again the same
day; the plan details below were approved on 2026-11-29). Not yet tried on a phone (see
Results).

## Goal

Games made with vnce should run on phones and tablets. Phones have no terminal, so a
mobile game runs in the native window of Phase 18. The libraries under the window
already support both platforms (`winit` for Android and iOS, `wgpu` with Vulkan / GLES
on Android and Metal on iOS, `cpal` with AAudio / Oboe and Core Audio), but vnce has
never been built for them and has no touch input.

## What it adds

1. **Feasibility first:** build `vnce-window` and an example for Android and iOS,
   measure what works (start-up, drawing, sound, save files) and list what is missing;
   the rest of the plan is adjusted to what this finds.
2. **The app life cycle:** suspend and resume (the GPU surface is lost and made again),
   rotation and size changes, the back button on Android, and `SaveFile` in the app's
   data folder.
3. **Touch input:** touches as engine events (start, move, end, in cells and in
   pixels), simple gestures (tap, drag, swipe), and on-screen controls (a d-pad,
   buttons, a stick) drawn over the game and bound to `ActionMap` actions.
4. **Layout on phones:** safe areas (notches, rounded corners), a font size chosen from
   the screen's density, portrait and landscape.
5. **Packaging:** building an APK / AAB (with `cargo-apk` or `xbuild`) and an iOS app
   (Xcode project); a section in the shipping guide.
6. **One showcase on a phone:** one of the examples playable with touch.

## Steps (one commit each)

1. Plan details and the feasibility build (Android first; iOS needs a Mac).
2. Life cycle and save files.
3. Touch events and gestures.
4. On-screen controls and `ActionMap` bindings.
5. Safe areas, density and orientation.
6. Packaging and the shipping guide.
7. The showcase on a phone, changelog, closing.

## Dependencies (to be approved)

- Possibly `android-activity` (MIT / Apache-2.0, through `winit`) and `ndk` crates for
  Android; nothing extra is expected for iOS.

## Risks / open questions

- Building for Android needs the Android SDK and NDK and the Rust targets
  (`aarch64-linux-android` …); building for iOS needs a Mac with Xcode and an Apple
  developer account to run on a device. Installing them is the user's decision.
- The CI can build for Android on Linux; iOS needs a macOS runner.
- Terminal-only features (graphics protocols, pixel modes in cells) do not apply on
  phones; games must use `vnce::run` with the `window` feature.

## Plan details (step 1, 2026-11-29)

### The situation

- This machine has no Android SDK, NDK or Android Rust targets (Java 21 only), and the
  user chose not to install them for now; there is no Mac for iOS. Android and iOS code
  is therefore checked by CI only: GitHub's Ubuntu runners have the Android SDK and NDK,
  its macOS runners build for iOS. The work happens on the branch `phase-24-mobile`,
  pushed for CI; it joins `main` when the user says so.
- `vnce-window` runs its event loop with `winit`'s `pump_events`, which Android has and
  iOS does not (iOS needs `run_app`, which never returns).
- `SaveFile` finds the data folder from environment variables, which Android apps do not
  have; the app's folder comes from `AndroidApp::internal_data_path`.
- `gilrs` has no Android backend (it builds, with no pads).

### Decisions (approved on 2026-11-29)

1. **Android entry:** `winit`'s `android-native-activity` feature for Android targets
   only (brings `android-activity` and `ndk`, MIT / Apache-2.0); games write
   `android_main(app)` and call `vnce_window::android::run(app, game, config, options)`.
   The GPU surface is dropped when the app is suspended and made again when it resumes.
2. **Save files:** `vnce_game::save::set_data_root(path)` overrides the data folder;
   the Android entry sets it to the app's internal data path.
3. **Touch:** `Event::Touch(TouchEvent)` (finger id, started / moved / ended /
   cancelled, cell and pixel); the first finger also acts as the left mouse button, so
   click interfaces work unchanged.
4. **On-screen controls:** `vnce_ui::TouchControls` (a d-pad and buttons, drawn over the
   game) turn touches into the events of a virtual gamepad, so `ActionMap`'s gamepad
   bindings drive the game.
5. **Layout:** rotation and density already arrive as resizes and the scale factor;
   safe areas (notches) have no API in `winit` 0.30, which the docs say.
6. **Packaging:** `cargo-ndk` and a small Gradle project in `mobile/android`; a CI job
   builds a debug APK; a mobile section in the shipping guide.
7. **iOS:** compiled for `aarch64-apple-ios` by CI; opening a window there returns an
   error saying iOS is not supported yet.
8. **Showcase:** the platformer gets on-screen controls; Isle plays by touch (taps walk).
9. **Tests on a phone** wait for the user's installs; the code paths that do not depend
   on Android are tested on the desktop.

### Steps (one commit each)

1. This plan.
2. Android entry and the life cycle; CI checks Android and iOS builds.
3. Save files in the app's folder.
4. Touch events and the mouse emulation.
5. On-screen controls.
6. Packaging (Gradle, cargo-ndk), the APK job, the shipping guide.
7. The showcases by touch, docs, changelog, closing.

## Results (2026-11-29)

- **Step 2** (ecf010d): `vnce_window::android::{run, open}` with the app's
  `AndroidApp`; `open_with` takes any event loop; the surface is dropped on `suspended`
  and made again on `resumed`; iOS compiles and `open` returns an error there. CI checks
  `aarch64-linux-android` and `aarch64-apple-ios` builds and runs on `phase-*` branches.
  Both mobile builds passed on the first try.
- **Step 3** (3337a8e): `vnce_game::set_data_root`, set by `vnce::android::run` to the
  app's internal data path; tested in a test binary of its own (the setting is global).
- **Step 4** (8084579): `Event::Touch`, `InputState::touches` / `touch` (tested); the
  window turns touches into events and, on Android and iOS only, the first finger into
  the left mouse button (desktop systems already do that, so doing it there too would
  double the clicks).
- **Step 5** (be727c3): `vnce_ui::TouchControls` (a d-pad and buttons, `TOUCH_PAD`) and
  `Context::feed_event`; a test drives an `ActionMap` through the real game loop with
  touch events.
- **Step 6** (29b5ce9): `mobile/android` (the game crate with `android_main` and a
  desktop example, the Gradle project around `NativeActivity`, a README); the CI job
  builds the library with `cargo-ndk` (the runner's newest NDK), packs it with Gradle
  8.14 and AGP 8.7, and keeps `app-debug.apk` (4.5 MB) as an artifact; the shipping
  guide's "Phones and tablets".
- **Step 7** (d86e5db): the platformer's on-screen controls; touch in chapter 12; README,
  ARCHITECTURE and the changelog.

Not verified: nothing has run on a phone or an emulator yet (no installs on this
machine, by the user's choice). The APK from CI can be installed with
`adb install app-debug.apk` once a phone is at hand; things to check then: start-up,
drawing, touch and the on-screen controls, rotating, going to the background and back,
the save file, sound (`audio` is not in the demo yet). Safe areas (notches) are not
handled (`winit` 0.30 has no API for them).
