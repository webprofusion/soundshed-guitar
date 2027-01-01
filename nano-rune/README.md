# Soundshed Nano — Rust Rune UI Experiment

An experimental native UI for Soundshed Guitar built with [Rust Rune](https://github.com/anomalyco/rune), wired directly to the live C++ `guitarfx::PluginController` engine and sharing the exact same theme tokens, control skins, textures, artwork, icons, and fonts as the WebView UI and Cycfi Elements Nano Q UI.

This is the only Rust UI. A declarative-template variant (`nano-ssui/`: `.ssui.xml` templates compiled to Rune and C++20 Nano Q) forked this crate with the same backend and was removed on 2026-12-14; its last state is commit `22325904`.

## Scope (Full WebView UI Parity)

Implemented across `nano-rune/` and `nano-rune/bridge/` with WebView UI (`core/ui/`) as the primary design reference:
- **Main UI Shell & Navigation**: Responsive Full/Wide layout (`>= 980×620`) with `"Soundshed Guitar"` header wordmark (`PLAY` / `TONES` / `JAM` + Settings gear) and Compact Rail layout (`< 980×620`) with 60 px rail (Play, Setlist, Tones, Jam, Tuner, Looper, Settings), draggable chain/editor split handle, and full-width docked Looper strip.
- **Control Bar & Overlays**: Collapsible wide control bar with Input/Output level meters (LED ladder or Studio 1973 analog VU needle gauges), **Input Levelling** flyout + **Train Input Level** modal, **Input Mode** selector (`Auto`, `Mono L`, `Mono R`, `Stereo`, `Sum`), **Gate Settings + Noise Floor Learn** flyout, full WebView **Preset Toolbar** (`New ▾`, `Edit`, `Save`, `Save As`, `Random`, `Back`, `Fwd`, `Publish`, `⋯`), **Save Preset** & **Preset Details** modals, **Output Quick Mute & DSP Status** flyout, compact top bar, Controls sheet, and Global EQ modal (4, 6 or 8 bands).
- **Footer & Popovers**: Chain Undo/Redo/A-B/Copy, Demo Audio player & loop, Tools (`Setlists`, `Tuner`, `MIDI`, `Rec`, `Loop`), Tempo (`BPM` popover, `TAP`, Metronome modal, quick click toggle), 4×2 Theme Flyout with live thumbnails + UI Zoom + Layout density selector, and full **Preset Library Popover** (`Presets` / `Multi-Rig` tabs, Folder Tree, 5-star ratings, `+Mix`, Details).
- **Global Modals & Docked Looper**: **Chromatic Tuner** modal (+ guided **Intonation Check** mode, A4 calibration, mute, cents/Hz toggle), **Metronome** modal (Volume/Pan knobs, BPM ±1/±5 + Tap Tempo, Time Signatures, Sounds, Subdivisions, clickable **Beat Accent Grid** `H/M/L/S`), **MIDI & Automation** modal (`Mappings`, `Keyboard`, `MIDI Log` + right-click MIDI Learn context menu), and docked **Looper Strip** (+ expandable **Layers** panel with volume, mute, reverse, delete, re-amp).
- **Signal Chain & Multi-Rig Mixer**: Scene bar with double-click inline rename, **Multi-Rig Mixer** tab strip & inline per-rig Mix/Pan/Mute/Solo strips, chain wrapped onto lines that share a left edge and are joined by one return cable each, cables that light up with running pulses while signal passes, `+` insert buttons on them (right-click to split parallel), skinned node cards (plain, equipment artwork overhang, compact 42×42 icon tiles), parallel split/join rails, telemetry LEDs, hover bypass/remove buttons, right-click context menu, and searchable 3-column FX Library picker.
- **Effect Shell & Specialized Effect Panels**: Skinned effect shell (including Studio 1973 walnut side cheeks and Studio 2003 corner screws), inline Rename pencil, center live **Peak Meter Rail** + inline **DSP Status Drawer**, optional **Channels** selector (`Follow` / `Mono` / `Mono L` / `Mono R`), Effect Presets flyout with Save/Delete, plus dedicated WebView-parity custom panels for:
  - **IR Cabinet**: Side-by-side IR A / Center Blend (`L/R`, Gain, Phase) / IR B cards + **Dual-IR Alignment** (Cross-Correlation / Peak modes, Auto-Align, Delay ms)
  - **Graphic EQ**: Interactive vertical fader rack with center 0 dB fill + double-click reset + Reset Flat
  - **Simple Cabinet**: Match IR from Library & Export IR to WAV
  - **Noise Gate / Multiband Gate**: Live Noise Floor Learn control
  - **Multiband Compressor / Distortion**: 4-band interactive draggable crossover frequency plot
  - **Signal Analyzer**: 11 live metric cards (Peak, RMS, LUFS, Crest, Loudness Range, Pitch, Cent, Spectral Centroid, Flatness, Dynamic Range, Zero-Crossings) + live Bark spectrum
  - **3D Spatializer**: Interactive draggable 2D azimuth/distance radar + ITD/ILD readouts
  - **Mixer**: Dynamic per-input channel strips (Level, Pan, Mute, Solo)
- **Full 4-Tab Tones Panel**: **Community Presets** (Featured/Recent/Popular/Packs + search/sort/category/preview/download), **Your Presets** (Folder Tree, 5-star ratings, search/filter/sort + side-by-side **Setlist Builder**), **TONE3000** (Discover, Search, Favourites, Tone Detail Page, direct download), and **Library (Models & IRs)** (Source rail, All/NAM/IR & A1/A2 filters, favourites, quick Load on Node, Import NAM/IR/Folder, delete).
- **Full 5-Section Jam Panel**: **Backing Tracks** (Search & Favourites via bridge HTTP), **Scale Guide** (interactive 6-string 15-fret clickable Fretboard with Scales/Chords/Arpeggios, Notes/Intervals/Degrees dots, root/chord/scale color coding, audition on click, and Live Pitch Listener), **Riff Library** (+ Riff Capture modal & export), and **Practice Tool** (waveform, transport, speed/pitch, Loops, Tablature, 6-stem AI Mixer & Smart Metronome, Links).
- **Performance Pads / Setlist Panel**: Full-stage `Setlist` and `Effects` modes, Bank Strip with inline rename/delete, 4/6/8 stage pads (shared bank component reused by Tones Setlist Builder).
- **Complete 6-Tab Settings Panel**: `General`, `Audio & MIDI` (+ Signal Path Test), `DSP Performance` (`Diagnostics` with live DSP load plot + per-node latency/level table, `Processing`, `Levels & Switching`), `User Interface` (8 theme tiles, density, zoom, feature flags), `Collections`, and `Help`.
- **Native Bridge Upgrades (`soundshed_rune_bridge.dll`)**: Native Win32 `IFileOpenDialog` / `IFileSaveDialog` (all `BrowseFileType` variants including folders), external URL launch via `ShellExecuteW`, and non-blocking WinHTTP worker pool (`guitarfx::net::HttpWorkers`) powering Tone Sharing, TONE3000, and Backing Tracks.
- **Exact Single-Source Theme Parity**: `build.rs` parses `core/src/uiclient/ThemeTokens.generated.h` and `core/src/uiclient/ThemeControls.generated.h` directly at build time — zero hand-copied colour tables — supporting all 8 themes (`Light`, `Dark`, `Classic`, `Stage`, `High Gain`, `Studio`, `Studio 2003`, `Studio 1973`).

## Architecture

```
nano-rune/
├── bridge/                  # Tiny C++20 C-ABI DLL wrapping guitarfx::PluginController
│   ├── CMakeLists.txt       # Links against core/build/Release/SoundshedGuitarCore.lib
│   ├── RuneBridge.h
│   └── RuneBridge.cpp       # Engine thread + audio pump + Win32 file dialogs + HttpWorkers
├── build.rs                 # Parses ThemeTokens.generated.h + ThemeControls.generated.h -> OUT_DIR
├── Cargo.toml               # Pinned anomalyco/rune rev + matching patches
└── src/
    ├── bridge.rs            # Dynamic libloading FFI wrapper + HTTP/URL + Rune Waker integration
    ├── theme.rs             # sRGB<->linear Color, Theme, ControlBox & BackdropLayer painter
    ├── assets.rs            # Embedded Inter/Archivo/Oswald/Fraunces TTFs, PNG/JPG/SVG cache
    ├── model.rs             # ClientState, SignalGraph, EffectCatalog, ParamFormat parity
    ├── model_ext.rs         # Extended models (Tuner, Metronome, Looper, Tones, Jam, Setlist, DSP)
    ├── chain_layout.rs      # Serial + nested parallel split/join DAG layout
    ├── signal_flow.rs       # Which nodes pass signal, lighting the chain's cables
    ├── protocol.rs          # Core JSON engine protocol client
    ├── protocol_ext.rs      # Extended protocol handlers + async bridge HTTP (T3K/Sharing/Jam)
    ├── app_state.rs         # UI state, responsive breakpoints, popovers/modals, undo/redo/A/B
    ├── main.rs              # Rune AppSpec entry point + headless verification scenes
    └── ui/
        ├── widgets.rs       # Icons, dressed backdrops, skinned buttons, toggles, knobs, meters/VU
        ├── fit_row.rs       # A button row that drops labels to icons, then wraps, when short of room
        ├── side_menu.rs     # A page's menu as a strip of tabs over it in the compact layout
        ├── shell.rs         # Full & Compact frames, split handle, docked looper, overlay router
        ├── control_bar.rs   # Wide/Compact control bars, 9 flyouts/modals, Controls sheet, Global EQ
        ├── footer.rs        # Wide/Compact footers, BPM popover, Theme Flyout, Preset Library popover
        ├── chain.rs         # Signal chain, Multi-Rig Mixer, inline scene rename, NodeCards, FX Library
        ├── chain_strip.rs   # The chain's lines, cables, return cables and parallel blocks
        ├── effect_panel.rs  # Effect shell, peak meter rail, DSP drawer, resource slots, pickers
        ├── custom_effects.rs# 8 specialized effect panels (IR Cab A/B, GEQ, MB, Analyzer, 3D, Mixer...)
        ├── plots.rs         # Parametric/Graphic EQ curve + handles, Cab/IR curve, Dynamics plot
        ├── tools_modals.rs  # Tuner (+ Intonation), Metronome (+ Beat Grid), MIDI modal, Looper strip
        ├── tones.rs         # 4-tab Tones Panel (Community, Your Presets + Setlists, TONE3000, Library)
        ├── jam.rs           # 5-section Jam Panel (Backing Tracks, Scale Guide Fretboard, Riffs, Practice)
        ├── setlist.rs       # Performance Pads stage view + shared Setlist Bank widget
        └── settings.rs      # 6-tab Settings Panel (General, Audio/MIDI, DSP Perf, UI, Collections, Help)
```

## Running Inside JUCE (`Soundshed Guitar.exe`)

This is the app's default UI (**App UI: Native (Nano)** in the Theme flyout). The Rust Rune UI is embedded directly inside the JUCE window via `juce/source/RuneUiEditor.{h,cpp}` and the Rune UI library (`rune::embed::LayerHost`). `build_windows.bat`, `build_macos.sh` and `build_linux.sh` build that library and ship it: see [BUILD.md](../BUILD.md#rune-ui).

- **Windows**: draws into a child HWND with Direct3D 12 and takes its own input.
- **macOS and Linux**: draws into a surface over the editor (`juce/source/RuneUiSurface*`: a Metal layer, or an X11 window drawn with Vulkan or OpenGL). The surface lets input through to JUCE, which `RuneUiEditor` passes on. YouTube backing tracks open in the browser: only Windows has a web view for them. The macOS side has not been built or run yet (2026-12-17).

- **100% of audio stays in JUCE**: ASIO/WASAPI audio devices, MIDI I/O, DAW plugin hosting (`processBlock`), demo audio playback, tuner, metronome, looper, and hosted VST3/AU plugins all run through `PluginProcessorAdapter` untouched.
- **Live editor switching**: You can switch between the WebView and Rune at runtime without interrupting audio. The UI comparison (**Settings → User Interface**, with the **Capture Debug State** Power Feature on) has a tab for each, and one for the C++ Nano Q in a development build that has it (`SOUNDSHED_NANOQ_UI=ON`).
- **Finding the library**: `RuneUiEditor` takes the file `SOUNDSHED_RUNE_UI_DLL` names, one beside the app or plugin binary, `nano-rune/target/release` (only for a build run from this repository), or the installed copy, in that order. If there is none, or Rune can't start (no usable GPU, say), the Standard UI opens, on Linux too. On Windows that includes a PC where Rune would draw in software (`drawsInSoftwareOnly`), as it freezes there on a resize or close; without WebView2 Rune opens all the same. It also takes over if the GPU is lost while Rune is open (a plugin window has to be reopened), until the app or DAW starts again.

```powershell
# 1. Build soundshed_nano_rune_ui.dll
$env:CARGO_HOME = 'C:\Users\chris\.cargo'
$env:RUSTUP_HOME = 'D:\Rust\rustup'
$env:PATH = "D:\Rust\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;$env:PATH"
cd c:\Work\GIT\soundshed-guitar\nano-rune
cargo build --release --lib

# 2. Build JUCE Standalone (includes RuneUiEditor + the App UI choice)
cmake --build c:\Work\GIT\soundshed-guitar\juce\Builds --config Release --target SoundshedGuitar_Standalone -- /m
```

## Library Size

`tools/build-rune-ui.mjs` ships the `dist` profile without the `standalone` feature. Windows x64, 2026-12-17, median of 5 rounds on a Ryzen 7 8845HS at 1280x820, UI-thread CPU:

| Library | Size | Compressed (xz) | Resize frame | Knob drag frame |
|---|---|---|---|---|
| Before (`release`, all features) | 72.5 MB | 15.1 MB | 4.50 ms | 3.44 ms |
| `dist` at `opt-level = 3` | 51.1 MB | 13.5 MB | 4.46 ms | 3.25 ms |
| `dist`, size for this crate, speed for the rest | 48.2 MB | 12.8 MB | 4.67 ms | 3.41 ms |
| **`dist` as shipped** (`opt-level = "s"`) | 41.9 MB | 11.0 MB | 4.82 ms | 3.47 ms |

- The "before" library also had a full copy of `skinned_button` (about 14.6 KB, plus its cleanup code) for each of nearly 700 buttons, because it was generic over the click handler. A widget that takes a handler should do its work in a function that is not generic, as `button_face` does.
- Panics must unwind (`embed_ffi.rs` catches them), so `panic = "abort"` is not an option.
- The Linux x64 library is 35.6 MB, built and drawn under Xvfb with Mesa's software Vulkan driver. macOS has only been type-checked (both architectures).
- `media` stays on although nothing here plays media: without it this Rune revision does not compile on Windows.

### Other compiler settings tried

Same PC, 2026-12-23, rustc 1.100.1, median of 5 rounds. The page and list columns are new, and the frame times are not comparable with the table above (different harness and app version). `dist` stayed as it was: nothing here was both smaller and as fast, or 10% faster.

| Library | Size | Compressed (xz) | Resize | Knob drag | Page switch | List scroll |
|---|---|---|---|---|---|---|
| **`dist` as shipped** | 41.0 MB | 11.3 MB | 6.46 ms | 5.71 ms | 13.43 ms | 4.62 ms |
| `opt-level = "z"` | 34.0 MB | 9.4 MB | +16% | +13% | -4% | +13% |
| `"z"`, with the hot crates at 3 | 39.8 MB | 11.3 MB | +3% | 0% | +1% | -1% |
| `opt-level = 3` with profile-guided optimization | 52.2 MB | 14.3 MB | -7% | -7% | -9% | -5% |
| `lto = "thin"` | 42.2 MB | 11.3 MB | +6% | +1% | +4% | +3% |

- Differences under about 5% are within the spread between rounds.
- The hot crates, from the profile: `rune` (52% of block counts), `rune-render`, `rune-image`, `rune-motion`, `rune-taffy`, `taffy` and `rune-paint`. This crate is about 2%. Only a tenth of the functions ran in the training session.
- About a third of a frame's UI-thread CPU is the graphics driver, Windows and the heap, which no Rust setting changes.
- Link-time optimization is most of the build: one thread for 10 minutes or more, and about 4 GB of memory. Do not run two at once on a PC with little memory free.
- Profile-guided optimization needs rustup's `llvm-tools`, an instrumented build and a training run, and the profile goes stale as the code and Rune change.

## Building & Running Standalone (Windows PowerShell)

### 1. Build the C++ Bridge DLL
Requires `core/build/Release/SoundshedGuitarCore.lib` to be built first.

```powershell
cmake -S c:\Work\GIT\soundshed-guitar\nano-rune\bridge -B c:\Work\GIT\soundshed-guitar\nano-rune\bridge\build -G "Visual Studio 18 2026" -A x64
cmake --build c:\Work\GIT\soundshed-guitar\nano-rune\bridge\build --config Release
```

### 2. Build & Run the Rust Rune UI
If your `CARGO_HOME` is on an exFAT drive, point `CARGO_HOME` to an NTFS path to avoid pre-1980 crate archive timestamp errors:

```powershell
$env:CARGO_HOME = 'C:\Users\chris\.cargo'
$env:RUSTUP_HOME = 'D:\Rust\rustup'
$env:PATH = "D:\Rust\rustup\toolchains\stable-x86_64-pc-windows-msvc\bin;$env:PATH"

cd c:\Work\GIT\soundshed-guitar\nano-rune
cargo run --release
```

### 3. Headless Snapshot Verification (Built into Rune)
Pass `--scene <name> --size WxH --snap <path.png>` (set `$env:SOUNDSHED_RUNE_PROFILE` to an isolated temp folder so snapshots never touch your real user profile):

```powershell
$env:SOUNDSHED_RUNE_PROFILE = 'D:\t\rune-prof'
$exe = 'c:\Work\GIT\soundshed-guitar\nano-rune\target\release\soundshed-nano-rune.exe'

& $exe --scene dark-wide      --size 1280x820 --snap D:\t\dark-wide.png
& $exe --scene dark-compact   --size 1100x760 --snap D:\t\dark-compact.png
& $exe --scene studio-1973    --size 1280x820 --snap D:\t\studio-1973.png
& $exe --scene studio-2003    --size 1280x820 --snap D:\t\studio-2003.png
& $exe --scene light          --size 1280x820 --snap D:\t\light.png
& $exe --scene theme-flyout   --size 1280x820 --snap D:\t\theme-flyout.png
& $exe --scene fx-picker      --size 1280x820 --snap D:\t\fx-picker.png
& $exe --scene chain-split    --size 1000x760 --snap D:\t\chain-split.png
& $exe --scene chain-split-playing --size 1280x820 --realtime --at 1 --snap D:\t\chain-playing.png
& $exe --scene eq-view        --size 1280x820 --snap D:\t\eq-view.png
& $exe --scene preset-chooser --size 1280x820 --snap D:\t\preset-chooser.png
& $exe --scene ir-cab         --size 1280x820 --snap D:\t\ir-cab.png
& $exe --scene tuner          --size 1280x820 --snap D:\t\tuner.png
& $exe --scene metronome      --size 1280x820 --snap D:\t\metronome.png
& $exe --scene looper         --size 1280x820 --snap D:\t\looper.png
& $exe --scene tones-presets  --size 1280x820 --snap D:\t\tones-presets.png
& $exe --scene tones-library  --size 1280x820 --snap D:\t\tones-library.png
& $exe --scene jam-scales     --size 1280x820 --snap D:\t\jam-scales.png
& $exe --scene jam-practice   --size 1280x820 --snap D:\t\jam-practice.png
& $exe --scene setlist        --size 1280x820 --snap D:\t\setlist.png
& $exe --scene settings-dsp   --size 1280x820 --snap D:\t\settings-dsp.png
```

`chain-split` is a chain long enough to wrap, with a split in it. `chain-split-playing` plays the demo clip through it, so the cables are lit.

Scenes pick the layout from the window size, as the app does (`dark-wide` is always full). Each dialog that no other scene opens has its own `dialog-*` scene, such as `dialog-save-preset` or `dialog-blend-editor`; `--list-scenes` names them all. Check a dialog at 390x844 and 320x640 as well as at desktop size.

Scenes that wait on the network (Community feed, TONE3000, Backing Tracks) need `--realtime`: without it a headless run advances simulated time, and `--at 8` passes long before the HTTP reply lands. Drive taps with `--script file.json` (a JSON array of `{"t": secs, "type": "tap", "key": "<element key>"}`) and dump element keys with `--tree out.json`:

```powershell
& $exe --scene tones-community --size 1280x820 --realtime --script D:\t\load.json --at 8 --snap D:\t\feed.png
```

## Building & Running on Android

`nano-rune\android\deploy.bat build` builds the app, installs it on the connected phone and starts it. See [docs/plans/rune-android.md](../docs/plans/rune-android.md).

## Building & Running on iOS / iPadOS (macOS host with Xcode)

```bash
nano-rune/ios/build.sh run                 # Simulator, Release: build, install and launch
nano-rune/ios/build.sh sim debug           # Simulator, Debug, build only
SSG_IOS_SIGN_ID="Apple Development: …" SSG_IOS_PROFILE=<profile>.mobileprovision \
    nano-rune/ios/build.sh device          # arm64 device build, signed
```

`nano-rune/ios/build.sh` does three things:

1. `nano-rune/ios/CMakeLists.txt` (Ninja, `CMAKE_SYSTEM_NAME=iOS`) builds the core and
   `libsoundshed_rune_bridge.dylib` in `nano-rune/ios/build-<sim|device>`: WASM effects off, as in
   every iOS build. The first configure fetches the core's dependencies.
2. `cargo` builds `soundshed-nano-rune` for `x86_64-apple-ios` (Intel Simulator),
   `aarch64-apple-ios-sim` (Apple silicon Simulator) or `aarch64-apple-ios` (device). `embed_ffi`
   (the JUCE embedding) is left out on Apple platforms. Rune comes from a patched copy of the pinned
   revision (`ios/build-rune`, fetched and patched by the script, passed to cargo as a command-line
   `[patch]`, with `Cargo.lock` restored afterwards). `ios/patches/rune-embed-host.patch` makes
   its iOS host present nothing when a frame would match what is already on screen, adds `Tx::rehearse`
   (below), and keeps up to 2 MB of text layouts not on screen instead of 384 KB.
3. The script assembles `nano-rune/ios/out/<sim|device>/Soundshed Nano Rune.app` (bundle id
   `com.soundshed.nanorune`): the executable, the bridge in `Frameworks/` (where `find_bridge_dll`
   looks), the UI's runtime files in `ui/` (where `resolve_ui_asset_root` looks), and an
   Info.plist whose scene manifest names Rune's `RuneIosSceneDelegate`. Without that entry the
   app launches to a black screen. The launch screen is Nano Q's
   (`nanoq/ios/app/LaunchScreen.storyboard`).

**iOS 12 (iPad mini 2 and its generation):** `nano-rune/ios/build.sh device legacy` builds with a 12.0
minimum in trees of its own (`build-device-legacy`, `target/ios-legacy`, `out/device-legacy`). The
core gets `std::filesystem` built in (`ios/cmake/IosFilesystemBackDeploy.cmake`). The Info.plist has
no scene manifest, so Rune opens its own `UIWindow` (iOS 12 has no scenes), and `build.rs` weak-links
the Apple frameworks, because Rune imports symbols from iOS 13–15. Rune itself targets iOS 15, so
the legacy build uses a Rune copy of its own (`ios/build-rune-ios12`) with two more patches on top of
the one above. `ios/patches/rune-ios12.patch` looks up the iOS
13+ constants and functions at run time (a weak-linked constant that iOS 12 lacks reads as a null
pointer and crashes), and checks `respondsToSelector:` before the newer selectors it found unguarded
(`UIPress.key`, `setCornerCurve:`, the iOS 14 save picker). Missing features (Button Shapes, Low Data
Mode, F-keys, continuous corners) read as off. The patch also covers Rune's vendored `wgpu-hal`: the
A7 and A8 can't draw from a base vertex or first instance (Metal throws `APINotSupported`), so its
Metal backend moves the vertex buffer offsets for those draws instead. A shader that reads
`instance_index` still counts from zero there. Large buffers and textures are freed on a thread of
their own (`metal/retire.rs`), because freeing one could hold the main thread for 100 ms. Install with
`ios-deploy --id <udid> --bundle "nano-rune/ios/out/device-legacy/Soundshed Nano Rune.app"`.
This is best effort: code that reaches an iOS 13+ API the patch doesn't cover still fails there.

**Old GPUs:** `ios/patches/rune-old-gpu.patch` is what makes the UI usable on an A7. Rune's Metal backend
needs iOS 16, so here it draws through wgpu, where one general shader drew every shape. On an iPad mini 2
that took over 300 ms for a whole window; with the patch it takes 27 to 40 ms. The patch gives each kind of
shape a shader of its own, with small ones for what covers the most pixels
(`crates/rune-render/src/variant/tile_fast.rs`: rects, images, shadows, gradients, dashed borders), and
fills the masks of new glyphs with a shader that has only the glyph code. It also skips the middle of
shadows that an opaque gradient hides, and redraws part of the window wherever it can. Pictures go
straight into shared memory from the upload thread (`crates/rune-gpu/src/shared_image.rs`) instead of
through a staging buffer of up to 8 MB. The shaders compile in the background after launch, largest shapes first, and
frames use each one as soon as it is ready. Measured results are in
`docs/reviews/nano-q-vs-rune-benchmark-2026-12-15.md`.

To check the picture, build the `sim` app and the `sim legacy` one, launch each with
`SIMCTL_CHILD_RUNE_GPU_BACKEND=wgpu` and compare screenshots: the first draws with Rune's own shaders and the
second with the patch's. One app with the variable changed is no check, because without iOS 16's Metal
backend Rune falls back to wgpu and draws both the same way. The Simulator says nothing about speed on an A7.

**First visits to a page:** the first time a page opens, all its text is shaped and every new glyph gets a
mask, which an A7 takes about twice as long over as over the next visit. So once the app has been still for
1.5 s, `src/rehearsal.rs` has Rune lay out the pages not yet opened (`Tx::rehearse`), one at a time, and upload
what they need without showing them. It starts again when the theme, zoom or window size changes, because the
glyphs do too. While a page is being rehearsed `AppState::page` is that page, so `poll_app` does nothing until
it is over: code that reacts to `page` must run from there, not from a view. The larger text budget is part of
this: with 384 KB, the last pages rehearsed pushed out the first.

**Keeping pages light:** on an A7 the time to open a page follows the number of elements in it. Build long
lists with `virtual_rows`, and give a label its own box (`text(..).px(..).fill(..).align(Align::Center)
.align_y(Align::Center)`) instead of putting it in one. "Your Presets" goes further: it opens with only the
rows in view, and `AppState::preset_rows_ahead` has it build the next ones 150 ms later.

**Memory allocation:** the iOS app's global allocator (`src/small_alloc.rs`) is the system's, with a cache of
freed blocks of up to 1 KB for the main thread, 2 MB at most. Other threads and the engine don't use the cache.

**Refreshing the Rune patches:** when the Rune rev in `Cargo.toml` changes they may no longer apply.
Edit the copy (`git add -N` any new file) and save its diff before the next build, which resets a copy
that doesn't match the patches. The iOS 12 copy has all three applied. No file is in more than one, so
save each by its own files:

```bash
git -C nano-rune/ios/build-rune diff > nano-rune/ios/patches/rune-embed-host.patch
C=nano-rune/ios/build-rune-ios12
git -C $C diff -- crates/rune/src/{render,runtime,window} crates/rune-{render,gpu} \
    > nano-rune/ios/patches/rune-old-gpu.patch
git -C $C diff -- vendor crates/rune/src ':!crates/rune/src/'{render,runtime,window,el} \
    ':!crates/rune/src/platform/embed'{,.rs,_frame.rs} > nano-rune/ios/patches/rune-ios12.patch
```

**Meters and other level displays:** the engine reports levels many times a second. Bind a meter to
`AppState::live_levels` (`src/live_levels.rs`), which repaints it without building the view. A view that
reads the numbers itself goes through `AppState::levels()` or `dsp_perf()`, which keeps it rebuilding
while it is on screen.

The profile lives in the app container (`$HOME/Library/Soundshed Guitar`). Audio is the bridge's
silent pump: there is no device I/O on iOS yet, so this build is for UI work. The shell pads its
frame by `Cx::safe_area()` to stay clear of the status bar and home indicator.

## WebView Parity Review (2026-12-14)

A screen-by-screen comparison of Rune against the WebView UI (`core/ui/`), each gap fixed in Rune and checked against the live engine through the bridge. Nano Q already had every behaviour Rune gained here.

| Area | Gap in Rune | Now | Verified by |
| --- | --- | --- | --- |
| Protocol | Rune's sends and handlers were not checked against the engine | `tools/check-protocol.mjs` reads Rune as a third client | `node tools/check-protocol.mjs` |
| Tones · Your Presets | Presets could be put on a setlist pad only as the active preset | Drag any preset card onto a pad (pads highlight while dragging) | Live: assignment persisted across a relaunch |
| Tones · Library | Tag filter not sent on load-more; architecture missing from the query key | Tags and architecture in every page's query | Code + live library scene |
| Tones · TONE3000 | Import request lacked the WebView's name, folder, file name and licence metadata | Same request shape as the WebView | `tone3000_import_tests` |
| Tones · TONE3000 | Preview with no amp or cab in the chain sent an empty target, which the engine then guessed (and a test caught: a preview without a node must change nothing) | Rune names the slot to add; the engine no longer guesses a node | `ResourcePreviewWorkflowTests` |
| Tones · Community | Installed items never showed as installed (record id compared with item id) | Matches install records and preset origins as `presetLinks.ts` does; feed shows a disabled "Installed" | `installed_tone_sharing_tests` + live feed |
| Metronome | Odd meters had no grouping; accents did not follow the engine | 22 meters with groupings, engine-exact default accents, gaps at group heads | `meter_tests` + live 7/8 (2+2+3) |
| Jam · Scale Guide | POS fixed at "All" (engine view never requested from the top tab) | Requested when the page shows; POS steps through engine positions with labels and dims dots outside | Live jam-scales scene |
| Jam · Practice Tool | Loops dropped their gain/balance/speed/pitch; fake bar-sync controls did nothing | Loops save and recall their settings; bar sync left to the web UI (score view) | Code + live |
| Settings · General | Update check ran at every launch, ignoring "Check for updates on startup" | Runs once after settings arrive, only when on | Live: setting persists off across relaunch |
| Session | Page and tabs were not saved with the project | Saved in `uiViewState`, under the WebView's own keys, so either UI opens where the other was left | Rune's view state tests + `core/tests/UiViewStateTests.cpp` (save/restore round trip) |

Engine fix found on the way: a web UI `viewState` replace kept only Nano Q's `native` entry and dropped `rune` (`MessageDispatchSettings.cpp`).

Still different from the WebView:
- Practice Tool score view, cursor and bar sync are rendered via an embedded WebView2 alphaTab host on Windows (`RunePracticeTabHost`); on non-Windows/mobile builds score view remains web-only (as in Nano Q).
- Restoring the saved view was checked in REAPER (VST3, 2026-12-14): the editor was left on Jam → Riff Library, the project saved `"rune":{"page":"jam","jamSection":3,…}`, and on reopening the editor came back on that page. The same run found an unedited preset reopening as "Unsaved": saving a project stamps each model's `source`, which the library copy lacked, and the unsaved-changes comparison counted it. The comparison now ignores `source` (`PresetComparisonForm`; test `TestRestoredProjectOpensClean`).

A second, screen-by-screen pass the same day (every view and modal side by side, button rows turned into dropdowns, open items listed) is in [`docs/reviews/rune-webview-screen-review-2026-12-14.md`](../docs/reviews/rune-webview-screen-review-2026-12-14.md).

Two traps it found, worth knowing before writing Rune UI code:
- `on_layout` reports `[x, y, width, height]`, not `[left, top, right, bottom]`. Width is `r[2]`, the bottom edge is `r[1] + r[3]`.
- Text wraps only with `.wrap()`; without it, a long `text(…)` runs past its box on one line. Inside an `el()` box it still won't narrow to the box: put it in a `col()` and give the text `.w_full()`.

After the merge, a third pass compared every screen again and brought the footer, control bar, toolbar, Tones tabs, Your Presets, Library (pack groups), Settings rail, setlist pads, modal backdrops, preset chooser, Community, Jam rail, Riff Library and Practice Tool (with WebView-compatible projects) into line. The results and the items still open are in the same review document.

## Evaluation Findings: Rust Rune vs Cycfi Elements (Nano Q)

### What Worked Exceptionally Well
- **Declarative ergonomics & visual fidelity**: Full WebView UI parity across all 8 themes (including multi-layer CSS backdrops, Studio 1973 walnut cheeks/VU gauges/pinstripes/stitched leather, Studio 2003 Phillips corner screws/LCD preset display, custom PNG knobs, equipment artwork overhang, interactive EQ/multiband/3D radar/fretboard/IR alignment plots, Tones, Jam, Setlist, Settings, Tuner, Metronome, and Looper) spans ~99,000 lines of Rust across `nano-rune/src/` (including generated string tables) with zero manual invalidation/dirty-rect bugs and 88+ unit tests checked in CI (`.github/workflows/rust-checks.yml`).
- **Single-source theme codegen**: `build.rs` reads `ThemeTokens.generated.h` and `ThemeControls.generated.h` directly, so CSS theme edits propagate automatically to WebView, Nano Q, and Rune with zero drift.
- **GPU-accelerated steady-state performance**: Measured in Release (`1280×820`, live C++ `PluginController` + 60-effect catalog + 21 presets):
  - `dark-wide`: **52.5 ms** cold first frame (GPU init 166 ms), **0.002 ms** p50 at-rest frame CPU, **1.04 ms** p95 across 30 frames (357 layout nodes, 2,458 GPU instances, 431 glyphs).
  - `studio-1973`: **117.2 ms** cold first frame (including JPEG/PNG decoding + font atlas), **0.003 ms** p50 at-rest, **1.64 ms** p95 across 30 frames (407 layout nodes, 862 GPU instances, 432 glyphs).
- **First-class headless verification & accessibility**: Built-in `--scene`, `--snap`, `--frames`, `--script`, and AccessKit debug checks make automated UI regression testing dramatically easier than WebView2 CDP or native window capture.

### Trade-offs & Production Gaps to Weigh Before Replacing Nano Q
1. **Binary size & compile time**: Unstripped Release binary is **56.0 MB** (plus **23.0 MB** `soundshed_rune_bridge.dll`, including embedded TTF fonts + `wgpu`/`naga`/`parley`/`usvg`/`tooling`), and a cold Release build takes ~6 min (incremental Release rebuilds are ~44 s; incremental dev rebuilds are ~18–25 s with `rust-lld`). Stripping symbols, disabling the `tooling` feature in shipping builds, and enabling thin LTO/opt-level `z` would shrink this significantly, though `wgpu`+`naga`+`parley` still carry a larger baseline footprint than Cairo/Elements.
2. **VST3/CLAP/AU plugin hosting**: Rune embeds into JUCE's `RuneUiEditor` via `LayerHost::from_window_handle` / `from_core_animation_layer` (with serialized `rune_ui_prewarm` vs `rune_ui_create` GPU initialization, Windows `WM_GETDLGCODE` keyboard forwarding, and matching `SizeLimits`). Multi-instance DAW hosting and long-running soak tests across Cubase, Ableton Live, Studio One, FL Studio, and Logic Pro still require dedicated host verification beyond REAPER.
3. **Ecosystem maturity**: `anomalyco/rune` is currently git-pinned (not yet published to crates.io) and requires `[patch.crates-io]` forks for `winit`, `parley_engine`, `wgpu-hal`, and `naga`. We also hit two Rune quirks that required workarounds:
   - `row().wrap()` inside a vertical `.scroll(...)` container does not wrap cleanly across lines — grids/wrapped card lists need explicit row chunking or CSS Grid columns.
   - Windows MSVC debug builds need `-C link-arg=/STACK:8388608` (Rune's recursive layout/paint exceeds the 1 MB Windows default thread stack in unoptimized debug builds).
4. **Cross-platform / Mobile / Linux Kiosk**: Nano Q currently also serves Android and headless/kiosk Linux ARM64. `wgpu` supports Vulkan/GLES/Metal/DX12, so Android and Linux are feasible in principle, though Vulkan/driver quirks on low-end ARM/Android GPUs and soft-keyboard/touch-gesture polish would need validation.
