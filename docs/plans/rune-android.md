# The Rust Rune UI on Android

An Android app of the Rust UI (`nano-rune/`) on the real engine. For development and comparison:
the Android app that ships is Nano Q's ([nano-q-android.md](nano-q-android.md)).

## How it fits together

| Part | Where it comes from |
|---|---|
| Window, drawing, touch, keyboard, clipboard | Rune's own Android host: `dev.rune.RuneActivity` (Kotlin), compiled from cargo's checkout of the Rune revision that `Cargo.lock` pins, so it always matches the Rust half |
| UI | `libsoundshed_nano_rune_ui.so`, the crate's library; `src/android.rs` is its entry point |
| Engine | `libsoundshed_rune_bridge.so`: the core and `nano-rune/bridge`, as on the desktop and iOS. WASM effects are off, as in every Android build |
| Audio | Nano Q's Oboe streams (`nanoq/android/native/AudioIO`), with the engine behind `AudioProcessor`. The core placement and USB rules are the ones all the Android apps share |
| MIDI | Nano Q's too (`nanoq/android/native/MidiDevices`, `MidiDevices.java`); [android-build.md](../android-build.md), "MIDI devices in Nano Q and Rune" |
| Network | `HttpCall.java` (HttpURLConnection) behind the engine's `HttpTransport` (`native/AndroidHttp.cpp`) |
| Activity | `SoundshedRuneActivity`: unpacks `core/ui`'s runtime files to `files/ui` once per install, sets the folders the UI and the engine read, asks for the microphone, and opens the audio device while the app is on screen |

The engine's thread is the bridge's own. The device decides the sample rate and block size, so
opening it prepares the engine again on that thread before the first callback; the timed silent
pump that other platforms fall back to is not used. Settings and presets live in `files/profile`,
and the engine restores the last preset itself.

Sound stops when the app leaves the screen, as in Nano Q's app. While it is in front it holds Samsung's
CPU clock floor (`android/shared/java/com/soundshed/audio/ClockFloor.java`, shared with Soundshed
Guitar's Android app; [android-build.md](../android-build.md) explains it).

The UI keeps clear of the system bars, and 12 dp further from a navigation bar with buttons. When the
on-screen keyboard would cover the field being typed in, the whole app moves up just far enough
(`keyboard_shift` in `src/ui/on_screen_keyboard.rs`). The activity asks for `adjustResize` for this: Android tells a
window set to `adjustNothing` nothing about the keyboard. Menus end short of the bars too
(`AppState::right_edge`).

## Building and running

Needs the Android SDK with NDK 27.3.13750724 and CMake 3.31.6, Rust with the
`aarch64-linux-android` target, and a JDK in `JAVA_HOME` (Android Studio's `jbr` folder will do).
arm64-v8a only.

```powershell
rustup target add aarch64-linux-android
```

With a phone connected and USB debugging allowed:

```powershell
nano-rune\android\deploy.bat build
```

Set `SSG_RUNE_ANDROID_BUILD` to a folder to keep the build trees out of the source tree. On an
exFAT drive, git also needs `safe.directory` set for the fetched sources.

The build uses the working tree as it is, so it includes anything uncommitted.

Follow the log with `adb logcat -s SoundshedRune Rune SoundshedGuitar`.

## Measured on a Galaxy S21

2026-12-29, Android 15, release build, 48 kHz in blocks of 128, input and output exclusive MMAP, "Big
Metal Rhythm" and the preset next to it. Load is the share of the time budget the engine used over
10 seconds, with the worst single block.

| | Without the clock floor | With it |
|---|---|---|
| Scrolling the chain, or idle | 16-33%, worst 77% | 14-17%, worst 41% |
| Changing preset | 32-41%, worst 147% | 20-22%, worst 51% |

## Not there yet

- Importing files: the bridge has no file picker on Android.
- WASM effects and a choice of audio device. Scanning for Bluetooth MIDI devices.
- YouTube backing tracks and links open in the browser.
- The community preset list has little height on a phone held sideways.
- Two things pass in the tests but have not been seen on a phone: the app moving up for the keyboard
  (an earlier version, with `adjustNothing`, did not move), and menus ending short of the system's
  buttons.
