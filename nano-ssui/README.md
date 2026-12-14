# Soundshed Guitar — Cross-Target Declarative UI (`nano-ssui`)

A compile-time declarative XML/XAML UI architecture for Soundshed Guitar where **layout, navigation, modals, controls, localized UI text, stylesheet design tokens, and SVG icon resources are authored once** in `.ssui.xml` + `assets/icons/*.svg` and compiled at build time into **both**:

1. **Rust Rune (`--target rune`)** — full GPU-rendered desktop UI (`crates/soundshed-ssui`) with full WebView & Nano Q feature parity
2. **C++20 Nano Q (`--target nanoq`)** — Cycfi Elements-shaped C++20 headers built via CMake (`cpp-proof/CMakeLists.txt`)

Custom GPU/canvas/gesture components (the Signal Chain DAG, Parametric/Global EQ + FFT plots, 24-fret Scale Guide fretboard + chord wheel, Chromatic Tuner dial, Graphic EQ rack, Multiband crossover plot, Signal Analyzer spectrogram/Bark spectrum, 3D Spatializer radar, Practice Tool / Looper waveforms, and custom user Effect Layouts) stay hand-written behind a clean `<Custom island="..." />` boundary while consuming the exact same generated design tokens and `ThemeTokens` / `ThemeControls` skins.

---

## Architecture Overview

```text
nano-ssui/
├── assets/
│   └── icons/                      # 72 standalone monochrome SVG icon resources (compiled into icons.rs & icons.generated.h)
├── templates/                      # Single-source UI definitions (ZERO Rust or C++ syntax)
│   ├── tokens.ssui.xml             # 147 shared stylesheet design tokens ($font.*, $weight.*, $space.*, $btn.*, $icon.*, $modal.*, ...)
│   ├── strings_core.ssui.xml       # Core domain UI strings (intonation advice, metronome kits, scale guide, audio alerts)
│   ├── strings_es.ssui.xml         # Spanish locale overlay (automatic English fallback)
│   ├── shell.ssui.xml              # WebView-aligned header/footer frames, live audition bar, wide docked split stage, overlays
│   ├── control_bar.ssui.xml        # Input/Gate/Transpose/Preset/EQ/Master bar, 900px Global EQ, Gate/Levelling/Output flyouts, Save/Details modals
│   ├── footer.ssui.xml             # Undo/Redo, A/B+Copy, Demo player, centered tools, BPM/TAP/Metro, 4x2 Theme flyout, Preset Chooser
│   ├── chain.ssui.xml              # Scene bar, interactive Multi-Rig mixer, docked + modal 3-col FX Picker (with Composites), context menu
│   ├── effect_panel.ssui.xml       # Inline rename, channel mode, Effect Presets popover, missing-resource warning, enum/knob/switch params
│   ├── custom_effects.ssui.xml     # IR Cab A/B + alignment + mics, Graphic EQ, Simple Cab, Noise Gate, Multiband, Analyzer, 3D Spatial, Mixer
│   ├── tones.ssui.xml              # 4-tab Tones: Community, Your Presets + Setlist Builder, TONE3000, Library + Bulk Bar, Auth & Publish modals
│   ├── jam.ssui.xml                # Grouped sidebar: Backing Tracks, Favorites, Scale Guide (+ Setup modal), Riff Library (+ Edit modal), Practice Tool + 6-Stem AI Mixer
│   ├── setlist.ssui.xml            # Performance Pads (docked below chain on wide), pad count selector, inline bank rename/delete, FX pads mode
│   ├── settings.ssui.xml           # 6-tab Settings: General (+ Data/Storage), Audio & MIDI (+ Alerts/Standalone), DSP Perf (3 sub-tabs), UI, Collections, Help
│   ├── tools_modals.ssui.xml       # Chromatic Tuner (+ Guided Intonation), WebView Metronome (+ accent beat dots), 3-tab MIDI & Automation, Looper Strip
│   └── designers.ssui.xml          # Blend, Composite, Layout (+ Snap Grid), and WASM Designer modals
├── crates/
│   ├── ssui-compiler/              # Zero-dependency XML parser, expression AST, i18n/token/a11y validator, Rune & Nano Q emitters
│   └── soundshed-ssui/             # Full Rust Rune app (modularized by feature category)
│       └── src/ui/
│           ├── viewmodel/          # Feature-split ViewModel builders: mod.rs, chrome.rs, play.rs, tones_setlist.rs, jam_tools.rs, settings.rs
│           └── adapter/            # Feature-split Rune adapter: mod.rs, actions_chrome.rs, actions_play.rs, actions_tones_jam.rs, controls.rs, islands.rs
└── cpp-proof/                      # C++20 Nano Q CMake target + CTest verification harness
    ├── CMakeLists.txt              # `ssui_generate_nanoq`, `ssui_nanoq_ui` (links core/src/uiclient ThemeTokens/ThemeControls), `ssui_nanoq_verify` + CTest
    ├── ssui_nanoq_runtime.h        # Umbrella header for modular C++20 runtime
    ├── runtime/                    # Feature-split C++20 runtime: host.h, vm_chrome.h, vm_play.h, vm_features.h
    ├── verify_nanoq_compile.cpp    # Verifies real kThemes/kControlSkins (8), 84 templates, 644 strings (en+es), 147 tokens, and 72 SVG icons
    └── generated/                  # Generated C++20 headers (tokens.generated.h, icons.generated.h, strings.generated.h, *.generated.h)
```

---

## Key Guarantees Enforced at Compile Time

1. **Zero Host-Language Leaks**: The expression parser (`crates/ssui-compiler/src/expr.rs`) strictly rejects Rust closures (`|s|`), Rust paths (`::`), Rust macros (`format!`), C++ arrows (`->`), and `<Use>` imports. Templates use pure dot paths (`vm.controlBar.presetName`), typed named actions (`onClick="LoadPreset(pr.id)"`), and `<Custom island="..." />` hooks.
2. **Single-Source UI Text Resources (`<Strings lang="...">`)**: Every UI label is declared once with named template placeholders (`<String id="preset.chooser.title">Presets ({count})</String>`), referenced via `{t('preset.chooser.title', count=vm.presetChooser.totalCount)}`, and compiled to both `strings.rs` and `strings.generated.h`. Unknown keys or mismatched placeholder parameters fail the build.
3. **Single-Source Stylesheet Design Tokens (`<Tokens>`)**: Font sizes, font weights, spacing, radii, border widths, standard button dimensions, icon sizes, chrome bar heights, modal/popover widths, knob/slider/meter sizes, and semantic color aliases are declared in `templates/tokens.ssui.xml` and referenced via `$token.name`. Compiled to:
   - Rust: `crate::ui::generated::tokens::MODAL_W_GLOBAL_EQ` (`pub const ...: f32`)
   - C++20: `nanoq::ui::generated::ssui_tokens::modal_w_global_eq` (`inline constexpr float`)
   - Both compiled templates **and** hand-written custom components (`custom/plots.rs`, `custom/widgets.rs`, `ui/adapter/`, C++ Nano Q custom elements) consume the exact same generated constants.
4. **Single-Source SVG Icon Resources (`assets/icons/*.svg`)**: All 72 monochrome UI icons live as standalone `.svg` files (zero inline SVG markup in Rust or C++ source files) and are compiled at build time into both `icons.rs` (`crate::ui::generated::icons::icon_svg`) and `icons.generated.h` (`nanoq::ui::generated::ssui_icons::icon_svg`).
5. **Compile-Time Accessibility & Theme Validation**: Validates theme color tokens, all 20 real `ThemeControls` backdrop skins, canonical WAI-ARIA roles, duplicate static keys, and accessible names on icon-only buttons, toggles, sliders, knobs, inputs, and modals.

---

## Compiler Metrics (Current Build)

| Metric | Count |
| --- | ---: |
| `.ssui.xml` template modules | 15 |
| Compiled templates | 84 |
| Declarative elements | 1,370 |
| Custom GPU/canvas rendering islands | 21 |
| Accessibility-annotated nodes (templates) | 613 |
| Live AccessKit nodes (`dark-wide`, 0 nameless controls) | 186 |
| Shared localized string resources (`en` + `es`) | 644 |
| Shared stylesheet design tokens | 147 |
| Compiled SVG icon resources (`assets/icons/*.svg`) | 72 |

---

## Building & Verifying (Windows PowerShell)

### 1. Run all Rust compiler + app unit tests and build the Rust Rune app

```powershell
cd C:\Work\GIT\soundshed-guitar\nano-ssui
cargo test --workspace
cargo build -p soundshed-ssui
```

### 2. Run headless visual snapshots & AccessKit tree dump (isolated temp profile)

```powershell
$env:SOUNDSHED_RUNE_PROFILE = 'D:\t\ssui-prof'
New-Item -ItemType Directory -Force -Path D:\t\ssui-prof, D:\t\ssui-snap | Out-Null
.\target\debug\soundshed-ssui.exe --scene dark-wide --size 1280x820 --snap D:\t\ssui-snap\dark-wide.png --tree D:\t\ssui-snap\tree-dark-wide.json
.\target\debug\soundshed-ssui.exe --scene studio-1973 --size 1280x820 --snap D:\t\ssui-snap\studio-1973.png
.\target\debug\soundshed-ssui.exe --scene global-eq --size 1280x820 --snap D:\t\ssui-snap\global-eq.png
```

Available `--scene` presets: `dark-wide`, `dark-compact`, `studio-1973`, `studio-2003`, `light`, `spanish-wide`, `theme-flyout`, `fx-picker`, `eq-view`, `global-eq`, `preset-chooser`, `ir-cab`, `tuner`, `metronome`, `looper`, `tones-presets`, `tones-library`, `jam-scales`, `jam-practice`, `setlist`, `settings-audio`, `settings-dsp`, `settings-ui`, `midi-modal`.

### 3. Build & test the C++20 Nano Q CMake target (`ssui_nanoq_ui` + `SsuiNanoQVerify`)

```powershell
cmake -S C:\Work\GIT\soundshed-guitar\nano-ssui\cpp-proof -B D:\t\ssui-cmake -G "Visual Studio 18 2026" -A x64
cmake --build D:\t\ssui-cmake --config Release
ctest --test-dir D:\t\ssui-cmake -C Release --output-on-failure --verbose
```
