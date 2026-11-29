# vnce on Android

A small vnce game (`game/`) packed as an Android app: a template for games of your own.
The game is a Rust library; Android's `NativeActivity` loads it and calls its
`android_main`, which runs the game with `vnce::android::run`. There is no Java or Kotlin
code.

## What you need

- Rust with an Android target: `rustup target add aarch64-linux-android` (phones) and
  `x86_64-linux-android` (the emulator on a PC).
- The Android SDK and NDK, for example from Android Studio, with `ANDROID_HOME` and
  `ANDROID_NDK_HOME` set.
- `cargo install cargo-ndk`.
- Java 17 or newer and Gradle 8.9 or newer (Android Studio brings both).

## Build and run

From this folder:

```sh
# The game for 64-bit ARM phones, into the folder Gradle packs.
cargo ndk -t arm64-v8a -o app/src/main/jniLibs build --release --manifest-path game/Cargo.toml
# The app (app/build/outputs/apk/debug/app-debug.apk).
gradle assembleDebug
# On a phone with USB debugging on:
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

Add `-t x86_64` to `cargo ndk` for the emulator. `gradle bundleRelease` makes the app
bundle (`.aab`) that Google Play takes; sign it with your own key first (see Android's
documentation on app signing).

On the desktop, `cargo run --manifest-path game/Cargo.toml --example desktop` runs the
same game in a window or the terminal.

## Making it your game

- Rename the crate in `game/Cargo.toml` and the library name in
  `app/src/main/AndroidManifest.xml` (`android.app.lib_name`: the crate's name with `_`).
- Change `namespace` and `applicationId` in `app/build.gradle.kts` (they identify the app
  on the phone and in stores) and the label in the manifest.
- Icons: add `app/src/main/res/mipmap-*/ic_launcher.png` (for example from
  `assets/logo/vnce-icon-48.png` and the larger logo sizes) and
  `android:icon="@mipmap/ic_launcher"` on `<application>`.
