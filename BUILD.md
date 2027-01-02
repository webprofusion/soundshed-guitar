# Building Soundshed Guitar

This guide covers building Soundshed Guitar from source on Windows, macOS, Linux, and mobile platforms.

## Common Prerequisites

- **Git** with submodules initialized:
  ```bash
  git clone --recursive <repo-url>
  # or, in an existing clone:
  git submodule update --init --recursive
  ```
- **CMake 3.25+** and a **C++20** compiler
- **Node.js and npm** (for the WebView UI in `core/ui/`)

CMake fetches core C++ dependencies (NeuralAmpModelerCore, nlohmann/json, Signalsmith, etc.) via `FetchContent`.

The app opens in the native UI, [Rune](#rune-ui). The older native UI, Nano Q, is for development only: `-DSOUNDSHED_NANOQ_UI=ON` builds it in, as a tab in the UI comparison. It is off by default, and the three release scripts pass `OFF`, also to a build tree that cached it on.

To build the WebView UI on its own:

```bash
cd core/ui
npm ci
npm run build
```

---

## Windows

### Prerequisites

- **Visual Studio 2022 or 2026** with the *Desktop development with C++* workload (plus ARM64 / ARM64EC build tools if targeting `arm64`)
- **CMake 3.25+**
- **Node.js and npm**
- **Inno Setup** (only required for installer packaging in `build_windows.bat`)
- **Rust** ([rustup.rs](https://rustup.rs)), for the [Rune UI](#rune-ui) in `build_windows.bat` (`--no-rune` builds without it)

### Release Build Script

Run from the repository root:

```powershell
.\build_windows.bat [x86|x64|arm64] [--simd=avx2|avx|sse2] [--refresh-deps] [--reconfigure] [--no-rune]
```

- `--simd=avx2` *(default)*: `/arch:AVX2` (Intel Haswell 2013+, AMD Excavator 2015+)
- `--simd=avx` (alias `--no-avx2`): `/arch:AVX` (Intel Sandy Bridge / AMD Bulldozer 2011+)
- `--simd=sse2` (alias `--no-avx`): no AVX instructions
- `arm64` builds both native ARM64 and ARM64EC plugins so ARM64EC DAWs (such as REAPER on Windows ARM) and native ARM64 hosts are both supported.

### Manual CMake Build

```powershell
# Clean rebuild
Remove-Item -Recurse -Force juce/builds -ErrorAction SilentlyContinue
cmake -G "Visual Studio 18 2026" -A x64 -S juce -B juce/builds
cmake --build juce/builds --config RelWithDebInfo --parallel
```

Built artefacts are placed under `juce/builds/SoundshedGuitar_artefacts/<Config>/`.

### Local Plugin Install Paths

- **VST3**: `C:\Program Files\Common Files\VST3\`
- **CLAP**: `C:\Program Files\Common Files\CLAP\`

---

## macOS

### Prerequisites

- **Xcode** (with Command Line Tools; minimum deployment target is macOS 11.0)
- **CMake 3.25+** and optionally **Ninja** (auto-detected if installed)
- **Node.js and npm**
- **Rust** ([rustup.rs](https://rustup.rs)), for the [Rune UI](#rune-ui) in `build_macos.sh` (`--no-rune` builds without it)

### Release Build Script

Run from the repository root:

```bash
./build_macos.sh [options]
```

Common options:

- `--universal` *(default)*: build universal binary (`arm64` + `x86_64`)
- `--native`: build only for the host architecture
- `--pkg` *(default)* / `--no-pkg`: assemble or skip the `.pkg` installer
- `--skip-ts`: skip the `core/ui` TypeScript build
- `--skip-build`: re-stage existing artefacts without rebuilding
- `--no-rune`: leave out the [Rune UI](#rune-ui)

This builds Standalone, VST3, AU, and CLAP targets and stages them into `macos-dist/`.

The installer carries the UI (`core/ui`'s runtime files, about 40 MB) once, in `/Library/Application Support/Soundshed Guitar/resources/ui`, rather than in every bundle: the staging step moves it there and the bundles in `macos-dist/` go without. The app and plugins look in their own `Contents/Resources` first and then in that folder, so a bundle from the build folder, which keeps its copy, still runs on its own; a bundle from `macos-dist/` needs the shared folder installed (or `SOUNDSHED_RESOURCE_ROOT` pointing at `macos-dist/Library/Application Support/Soundshed Guitar/resources`). Windows does the same with `ProgramData`.

Every install first clears what earlier versions left ([juce/packaging/macos-preinstall.sh](juce/packaging/macos-preinstall.sh)): the previous shared UI, the shared UI 1.1.0 to 1.3.x put in `/Library/Application Support/Soundshed/Guitar`, copies of the app and plugins in the installing user's `~/Applications` and `~/Library/Audio/Plug-Ins` (which hosts would list beside the installed ones), and bundles under the old name `SoundshedGuitar`. It removes a bundle only when its identifier is `com.soundshed.guitar`. A development build copied into `~/Library/Audio/Plug-Ins` is removed too.

A local build can sign and notarize as the **Build macOS** workflow does. `./build_macos_release.sh` does all of it in one go: it checks the signing setup, builds the UI and every format, signs the AAX with `wraptool`, then stages, signs, packages, notarizes and staples the installer in `macos-dist/`. It reads its settings from `./set_aax.sh` (a local file git ignores) or `--settings <file>`. `--clean` removes the built bundles and `macos-dist` first, `--native` builds for the host architecture only, and `--no-notarize` skips notarization. Only one macOS build runs at a time in a checkout: a second `build_macos.sh` or `build_macos_release.sh` stops with an error rather than overwriting the first.

Each step is off unless its setting is in the environment:

- `GUITARFX_CODESIGN_ID`: a Developer ID Application identity (`security find-identity -v -p codesigning`). The staged app, VST3, AU and CLAP bundles are signed with the hardened runtime. The AAX is signed separately with `juce/packaging/sign-aax.sh` (see below).
- `GUITARFX_PKG_SIGN_ID`: a Developer ID Installer identity (`security find-identity -v`). `--pkg` signs the installer with `productsign`.
- `GUITARFX_NOTARY_PROFILE`: a `notarytool` keychain profile, created once with `xcrun notarytool store-credentials <profile> --apple-id <apple id> --team-id <team id>`. `--pkg` notarizes the signed installer and staples the ticket.

### Local Plugin Install Paths

- **VST3**: `~/Library/Audio/Plug-Ins/VST3/`
- **AU**: `~/Library/Audio/Plug-Ins/Components/`
- **CLAP**: `~/Library/Audio/Plug-Ins/CLAP/`

---

## Linux

### Prerequisites (Ubuntu 22.04–26.04)

```bash
sudo apt-get update
sudo apt-get install build-essential pkg-config cmake ninja-build zip nodejs npm \
  libasound2-dev libx11-dev libxext-dev libxinerama-dev libxi-dev \
  libfreetype-dev libcurl4-openssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev \
  libgl1-mesa-dev libegl-dev libglu1-mesa-dev
sudo apt-get install libxrandr-dev libxcursor-dev libfontconfig1-dev
# Only for a development build with Nano Q (SOUNDSHED_NANOQ_UI=ON): Elements' Cairo backend.
sudo apt-get install libcairo2-dev libharfbuzz-dev libwebp-dev
```

`build_linux.sh` also needs **Rust** ([rustup.rs](https://rustup.rs)) for the [Rune UI](#rune-ui); `--no-rune` builds without it.

*(Release CI builds inside an `ubuntu:20.04` container with GCC 13 for a glibc 2.31 baseline; see [.github/workflows/build-linux.yml](.github/workflows/build-linux.yml).)*

### Release Build Script

Run from the repository root:

```bash
./build_linux.sh --arch x64
./build_linux.sh --arch arm64
./build_linux.sh --arch all
```

Common options:

- `--arch <native|x64|arm64|all>`: target architecture (default: `native`)
- `--no-lv2`: skip building the LV2 bundle (LV2 is built by default)
- `--no-rune`: leave out the [Rune UI](#rune-ui)
- `--no-zip`: skip creating the `.zip` archive (zip is created by default)
- `--skip-ts`: skip the `core/ui` TypeScript build
- `--jobs <n>` / `--lv2-jobs <n>`: parallel build jobs

This configures `juce/builds-linux-<arch>`, builds Standalone, VST3, CLAP, and LV2 targets, stages the distribution into `linux-dist-<arch>/` (with the standalone binary at `opt/Soundshed/soundshed-guitar/soundshed-guitar`), and creates `SoundshedGuitar-<version>-Linux-<arch>.zip`.

When cross-compiling, the helper uses the toolchain files under `cmake/toolchains/`. Install the matching cross compiler and target sysroot, and set `GUITARFX_LINUX_SYSROOT`, `GUITARFX_LINUX_PKG_CONFIG_LIBDIR`, and `GUITARFX_LINUX_PKG_CONFIG_SYSROOT_DIR` if your target packages live outside the default search paths.

#### Cross-compiling for arm64

An arm64 build on an x86_64 machine (WSL included) needs the arm64 `-dev` packages as well as the cross compiler: the x86_64 ones do not count. Without a sysroot, the toolchain file points pkg-config at the arm64 multiarch folders (`/usr/lib/aarch64-linux-gnu/pkgconfig`), and `build_linux.sh` stops before configuring if anything is missing. On Ubuntu, arm64 packages come from `ports.ubuntu.com`, not `archive.ubuntu.com`, so first limit the existing sources to amd64 by adding `Architectures: amd64` to each stanza in `/etc/apt/sources.list.d/ubuntu.sources`, then add `/etc/apt/sources.list.d/ubuntu-ports.sources`, with your release's codename in place of `resolute`:

```text
Types: deb
URIs: http://ports.ubuntu.com/ubuntu-ports/
Suites: resolute resolute-updates resolute-security
Components: main universe restricted multiverse
Architectures: arm64
Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg
```

Then:

```bash
sudo dpkg --add-architecture arm64
sudo apt-get update
sudo apt-get install crossbuild-essential-arm64 \
  libasound2-dev:arm64 libx11-dev:arm64 libxext-dev:arm64 libxinerama-dev:arm64 \
  libxrandr-dev:arm64 libxi-dev:arm64 libxcursor-dev:arm64 libfreetype-dev:arm64 \
  libfontconfig1-dev:arm64 libcurl4-openssl-dev:arm64 libgtk-3-dev:arm64 \
  libwebkit2gtk-4.1-dev:arm64 libgl1-mesa-dev:arm64 libegl-dev:arm64 libglu1-mesa-dev:arm64
rm -rf juce/builds-linux-arm64   # drop pkg-config results cached from the x86_64 libraries
./build_linux.sh --arch arm64
```

The Rune UI cross-compiles with no arm64 packages: `tools/build-rune-ui.mjs` adds the `aarch64-unknown-linux-gnu` Rust target and links with `aarch64-linux-gnu-gcc`.

### The UI on Linux

On Linux the app and its plugins draw themselves with the native UI, Rune. There is no switch to the Standard (WebKitGTK) UI: the Theme flyout has no **App UI** choice, and `--native-ui` / `--web-ui` do nothing. WebKitGTK does not need to be installed to run the app. The Standard UI opens only where Rune cannot: its library is missing (a `--no-rune` build), or it cannot start for want of a GPU driver. That does need WebKitGTK, and says so if it is not there. It is always needed to build (`libwebkit2gtk-4.1-dev`), because JUCE's web view module is compiled in.

---

## Rune UI

The app and plugins draw themselves with the Rust UI in [nano-rune](nano-rune/README.md) by default: it is what **App UI** set to **Native (Nano)** opens (Linux is always native). It is a library they load at run time. Without it, or where it cannot start, the Standard UI opens instead, on Linux too. Rune needs macOS 13 or later, and a Vulkan driver on Linux, so macOS 11 and 12 get the Standard UI.

The three build scripts build it with [tools/build-rune-ui.mjs](tools/build-rune-ui.mjs) and put one copy in the installer or archive, which the app and every plugin format share:

| Platform | Library | Installed in |
| --- | --- | --- |
| Windows | `soundshed_nano_rune_ui.dll` | `C:\Program Files\Common Files\Soundshed\Soundshed Guitar` (on ARM64 also an x64 copy in `x64\`, for the ARM64EC plugins) |
| macOS | `libsoundshed_nano_rune_ui.dylib` | `/Library/Application Support/Soundshed Guitar/resources` |
| Linux | `libsoundshed_nano_rune_ui.so` | `/opt/Soundshed/soundshed-guitar`, beside the app |

This is the one part of the build that needs **Rust** ([rustup.rs](https://rustup.rs)). Without Rust the scripts stop with an error; `--no-rune` builds without the Rune UI, as a 32-bit Windows build always is (Rune does not compile for it). It builds the `dist` profile in [nano-rune/Cargo.toml](nano-rune/Cargo.toml), which optimizes the whole library for size (about 42 MB on Windows x64). That takes 10 minutes or more, every time Rune's code has changed.

CMake does not build the library. A development build run from this repository loads the one in `nano-rune/target/release`, so after changing Rune's code run this, which is quicker and makes a larger library with Rune's development tools in it:

```powershell
cargo build --release --lib --manifest-path nano-rune/Cargo.toml
```

`SOUNDSHED_RUNE_UI_DLL` set to a library's full path loads that one instead.

---

## Mobile (iOS & Android)

- **Shipped mobile apps (Soundshed Nano Q, native UI only):**
  - iOS / iPadOS: [docs/plans/nano-q-ios.md](docs/plans/nano-q-ios.md)
  - Android: [docs/plans/nano-q-android.md](docs/plans/nano-q-android.md)
- **JUCE WebView mobile builds** *(kept for development, not shipped)*:
  - iOS: [docs/ios-build.md](docs/ios-build.md)
  - Android: [docs/android-build.md](docs/android-build.md)
- **Rust Rune UI mobile builds** *(for development, not shipped)*:
  - iOS: [nano-rune/README.md](nano-rune/README.md)
  - Android: [docs/plans/rune-android.md](docs/plans/rune-android.md)

---

## Optional Formats & Branding

- **AAX (Pro Tools):** Disabled by default. Enable with `GUITARFX_ENABLE_AAX=1` (build scripts) or `-DGUITARFX_ENABLE_AAX=ON` (CMake). Requires Avid AAX SDK access. On Windows, AAX is built on `x64` only and requires PACE signing for retail Pro Tools. `build_windows.bat` signs it with PACE's `wraptool` after the build, and the installer carries the AAX only when it is signed. Signing needs the PACE AAX code signing tools installed, the iLok holding the signing credentials plugged in, and these set in the environment:
  - a PACE identity: `GUITARFX_AAX_WRAP_GUID`, or `GUITARFX_AAX_CUSTOMER_NUMBER` with `GUITARFX_AAX_CUSTOMER_NAME`
  - an Authenticode identity: `GUITARFX_AAX_SIGN_ID` (certificate thumbprint), `GUITARFX_AAX_KEYFILE` (a `.pfx`), or `GUITARFX_AAX_SIGNTOOL_OPTIONS` (signtool options for a key those cannot name)

  [juce/packaging/sign-aax.ps1](juce/packaging/sign-aax.ps1) does the signing and lists every setting; it also runs on its own against a built bundle (`-Bundle <path to .aaxplugin>`, and `-VerifyOnly` to check a signature). The comments in [build_windows.bat](build_windows.bat) cover the settings that decide what an unsigned AAX does to the build.

  On macOS, `build_macos.sh` builds and packages the AAX but does not sign it. Sign the built bundle with [juce/packaging/sign-aax.sh](juce/packaging/sign-aax.sh) (same PACE identity settings, with `GUITARFX_AAX_SIGN_ID` set to the Developer ID Application identity), then package it with `./build_macos.sh --skip-ts --skip-build --pkg` (with `GUITARFX_ENABLE_AAX=1` still set). The package step asks `wraptool` whether the AAX is signed and leaves it out of the installer when it is not; `GUITARFX_REQUIRE_SIGNED_AAX=1` makes that an error, and `GUITARFX_ALLOW_UNSIGNED_AAX=1` packages it anyway, as on Windows.

  In CI, the **Build Windows**, **Build macOS** and **Build All Platforms** workflows have an `aax` input, off by default. With it off, every job runs on a hosted runner and no installer carries an AAX. With it on, the Windows x64 legs and the macOS job run on self-hosted runners labelled `aax-signing`, because signing needs the iLok, and they fail if the AAX does not end up signed. The comment at the top of each workflow lists what the runner and the repository need (the `PACE_CUSTOMER_NUMBER` secret and the `PACE_CUSTOMER_NAME` variable).
- **Branding:** Edit `core/config/GuitarFXConfig.h` to customize plugin name and manufacturer, then rebuild.

---

## Tests & Debug Tools

See [TESTING.md](TESTING.md) for the full catalogue of test suites, benchmarks, audio A/B comparisons, memory probes, and plugin validators.

### Core C++ Tests

```powershell
cmake -S core -B core/build -DGUITARFX_CORE_BUILD_TESTS=ON
cmake --build core/build --config Debug --parallel
ctest --test-dir core/build -C Debug --output-on-failure
```

### Web UI Checks

```bash
cd core/ui
npm run verify
```

### Debug Tools

- **Offline Processing Test:**
  ```powershell
  cmake --build build --config Debug --target GuitarFX_OfflineProcessingTest
  ./GuitarFX_OfflineProcessingTest.exe input.wav output.wav [model.nam] [cabinet.wav]
  ```
- **VST3 Debug Host:**
  ```powershell
  cmake --build build --config Debug --target VST3DebugHost
  ./VST3DebugHost.exe --windowed
  ```
- Plugin validation can be run with `pluginval` against the built VST3.
