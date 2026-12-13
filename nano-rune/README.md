# Soundshed Nano — Rust Rune UI Experiment

An experimental native UI for Soundshed Guitar built with [Rust Rune](https://github.com/anomalyco/rune), wired directly to the live C++ `guitarfx::PluginController` engine and sharing the exact same theme tokens, control skins, textures, artwork, icons, and fonts as the WebView UI and Cycfi Elements Nano Q UI.

## Scope (Initial Cut)

Implemented:
- **Main UI Shell**: Responsive Full/Wide layout (`>= 980×620`) and Compact Rail layout (`< 980×620`), top navigation tabs, 60 px compact left rail, draggable chain/editor split handle, Settings page, and placeholder views for Tones, Jam, and Setlist.
- **Control Bar & Footer**: Collapsible wide control bar (Input/Output level meters — LED ladder or Studio 1973 analog VU needle gauges — global IN / GATE / PITCH / EQ / DOUBLER / OUT controls, preset toolbar, skinned preset display pill), compact top bar, Controls sheet, Global 4-Band EQ modal, Undo/Redo/A/B, Demo player & Metronome controls, 4×2 Theme Flyout with live thumbnails + Layout density selector, and searchable Preset Chooser.
- **Signal Chain Visualisation & Editing**: Scene bar (select/add/remove), wrapped multi-row chain with return cables, 36 px cables with arrowheads and `+` insert dots, skinned node cards (plain, equipment artwork overhang, compact 42×42 icon tiles), parallel split/join rails & dashed branch boxes, telemetry LEDs, hover bypass/remove buttons, right-click context menu, and searchable 3-column FX Library picker with category counts.
- **Effect Visualisation & Editing**: Skinned effect shell (including Studio 1973 walnut side cheeks and Studio 2003 corner screws), equipment artwork, NAM/IR resource slots with prev/next/clear and searchable Resource Library picker, `MAIN` / `ADVANCED` tabs, `visibleWhen` conditional parameters, grouped skinned rotary knobs (custom PNG artwork + rotated pointers + gradient rings + drag/wheel/double-click reset), animated toggle switches, enum dropdowns, effect presets modal, and interactive visualisations (Parametric EQ curve with draggable band handles, Graphic EQ curve, Cab/IR frequency response curve, Dynamics transfer curve).
- **Exact Single-Source Theme Parity**: `build.rs` parses `core/src/uiclient/ThemeTokens.generated.h` and `core/src/uiclient/ThemeControls.generated.h` directly at build time — zero hand-copied colour tables — supporting all 8 themes (`Light`, `Dark`, `Classic`, `Stage`, `High Gain`, `Studio`, `Studio 2003`, `Studio 1973`).

Intentionally left as placeholders for this initial cut:
- Tones panel
- Jam panel

## Architecture

```
nano-rune/
├── bridge/                  # Tiny C++20 C-ABI DLL wrapping guitarfx::PluginController
│   ├── CMakeLists.txt       # Links against core/build/Release/SoundshedGuitarCore.lib
│   ├── RuneBridge.h
│   └── RuneBridge.cpp       # Engine thread + 48 kHz/512-sample audio pump + wake callback
├── build.rs                 # Parses ThemeTokens.generated.h + ThemeControls.generated.h -> OUT_DIR
├── Cargo.toml               # Pinned anomalyco/rune rev + matching patches
└── src/
    ├── bridge.rs            # Dynamic libloading FFI wrapper + Rune Waker integration
    ├── theme.rs             # sRGB<->linear Color, Theme, ControlBox & BackdropLayer painter
    ├── assets.rs            # Embedded Inter/Archivo/Oswald/Fraunces TTFs, PNG/JPG/SVG cache
    ├── model.rs             # ClientState, SignalGraph, EffectCatalog, ParamFormat parity
    ├── chain_layout.rs      # Serial + nested parallel split/join DAG layout
    ├── protocol.rs          # Full JSON engine protocol client
    ├── app_state.rs         # UI state, responsive breakpoints, popovers, undo/redo/A/B
    ├── main.rs              # Rune AppSpec entry point + headless verification scenes
    └── ui/
        ├── widgets.rs       # Icons, dressed backdrops, skinned buttons, toggles, knobs, meters/VU
        ├── shell.rs         # Full & Compact frames, split handle, Settings & placeholders
        ├── control_bar.rs   # Wide/Compact control bars, preset pill, Controls sheet, Global EQ
        ├── footer.rs        # Wide/Compact footers, 4x2 Theme Flyout, Options, Preset Chooser
        ├── chain.rs         # Signal chain rows, cables, parallel blocks, NodeCards, FX Library
        ├── effect_panel.rs  # Effect shell, resource slots, grouped controls, pickers/menus
        └── plots.rs         # Parametric/Graphic EQ curve + handles, Cab/IR curve, Dynamics plot
```

## Building & Running (Windows PowerShell)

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
& $exe --scene eq-view        --size 1280x820 --snap D:\t\eq-view.png
& $exe --scene preset-chooser --size 1280x820 --snap D:\t\preset-chooser.png
```

## Evaluation Findings: Rust Rune vs Cycfi Elements (Nano Q)

### What Worked Exceptionally Well
- **Declarative ergonomics & visual fidelity**: Recreating all 8 themes (including multi-layer CSS backdrops, Studio 1973 walnut cheeks/VU gauges/pinstripes/stitched leather, Studio 2003 Phillips corner screws/LCD preset display, custom PNG knobs, equipment artwork overhang, and interactive EQ curves) took ~5,500 lines of clean Rust with zero manual invalidation/dirty-rect bugs.
- **Single-source theme codegen**: `build.rs` reads `ThemeTokens.generated.h` and `ThemeControls.generated.h` directly, so CSS theme edits propagate automatically to WebView, Nano Q, and Rune with zero drift.
- **GPU-accelerated steady-state performance**: Measured in Release (`1280×820`, live C++ `PluginController` + 60-effect catalog + 21 presets):
  - `dark-wide`: **52.5 ms** cold first frame (GPU init 166 ms), **0.002 ms** p50 at-rest frame CPU, **1.04 ms** p95 across 30 frames (357 layout nodes, 2,458 GPU instances, 431 glyphs).
  - `studio-1973`: **117.2 ms** cold first frame (including JPEG/PNG decoding + font atlas), **0.003 ms** p50 at-rest, **1.64 ms** p95 across 30 frames (407 layout nodes, 862 GPU instances, 432 glyphs).
- **First-class headless verification & accessibility**: Built-in `--scene`, `--snap`, `--frames`, `--script`, and AccessKit debug checks make automated UI regression testing dramatically easier than WebView2 CDP or native window capture.

### Trade-offs & Production Gaps to Weigh Before Replacing Nano Q
1. **Binary size & compile time**: Unstripped Release binary is **53.2 MB** (including embedded TTF fonts + `wgpu`/`naga`/`parley`/`usvg`/`tooling`), and a cold Release build takes ~6 min (incremental dev rebuilds are ~18–25 s with `rust-lld`). Stripping symbols, disabling the `tooling` feature in shipping builds, and enabling thin LTO/opt-level `z` would shrink this significantly, though `wgpu`+`naga`+`parley` still carry a larger baseline footprint than Cairo/Elements.
2. **VST3/CLAP/AU plugin hosting**: Rune exposes `LayerHost::from_window_handle` (using `raw-window-handle`) for embedding into a foreign host `HWND` / `NSView` / `X11` window, which is the right primitive for a JUCE/CLAP plugin editor, **but** multi-instance DAW hosting (multiple simultaneous plugin editor windows sharing or isolating `wgpu` devices, modal resize, keyboard focus forwarding, and teardown inside DAWs like Cubase/Reaper/Logic) still needs dedicated stress-testing.
3. **Ecosystem maturity**: `anomalyco/rune` is currently git-pinned (not yet published to crates.io) and requires `[patch.crates-io]` forks for `winit`, `parley_engine`, `wgpu-hal`, and `naga`. We also hit two Rune quirks that required workarounds:
   - `row().wrap()` inside a vertical `.scroll(...)` container does not wrap cleanly across lines — grids/wrapped card lists need explicit row chunking or CSS Grid columns.
   - Windows MSVC debug builds need `-C link-arg=/STACK:8388608` (Rune's recursive layout/paint exceeds the 1 MB Windows default thread stack in unoptimized debug builds).
4. **Cross-platform / Mobile / Linux Kiosk**: Nano Q currently also serves Android and headless/kiosk Linux ARM64. `wgpu` supports Vulkan/GLES/Metal/DX12, so Android and Linux are feasible in principle, though Vulkan/driver quirks on low-end ARM/Android GPUs and soft-keyboard/touch-gesture polish would need validation.
