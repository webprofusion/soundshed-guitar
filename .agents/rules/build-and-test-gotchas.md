---
trigger: model_decision
description: "CMake, MSVC/Ninja/CI build traps, test sandboxing, known ctest load flakes, file-size pins, ARM64EC/Linux arm64 flags, and release-tag bug triage"
---

# Build & Test Gotchas

## CMake, Dependencies & Patching
- **Patched AudioDSPTools overlay:** The core compiles `<build>/guitarfx_audio_dsp_tools/dsp/ResamplingContainer/` generated at configure time by `core/cmake/GuitarfxAudioDSPTools.cmake`, not `<build>/_deps/nam_oversampler_audio_dsp_tools-src`. Editing `_deps` has no effect; update the CMake module instead. When bumping the pin, verify upstream fixes — configure fails if a patched anchor line disappears.
- **Two Elements patch lists:** Both `nanoq/CMakeLists.txt` and `juce/cmake/NanoQUi.cmake` fetch Cycfi Elements with their own `PATCH_COMMAND` list. Add any desktop Elements patch to **both** lists and rebuild the JUCE host after Nano Q UI changes.
- **FetchContent patches & CRLF:** FetchContent does not reapply modified patches to an already-patched `_deps/<dep>-src` tree (`git checkout -- .` in `_deps/<dep>-src` or delete `_deps/<dep>-{src,build,subbuild}`). Keep leading spaces on blank context lines in `nanoq/patches/*.patch` — `git apply` rejects bare empty lines on CRLF Windows checkouts.
- **Reconfigure after CMakeLists edits or `clean`:**
  - After editing `core/CMakeLists.txt` or `core/tests/CMakeLists.txt`, run `cmake -S core -B core/build` serially once before `--parallel` builds to avoid parallel reconfigure collisions on fetched deps.
  - `cmake --build juce/Builds --target clean` deletes configure-time generated `.rc` files (`SoundshedGuitar_resources.rc`); re-run `cmake -S juce -B juce/Builds` before rebuilding.
- **Combined configure:** Configuring `juce/` with `-DGUITARFX_CORE_BUILD_TESTS=ON` builds both core tests and JUCE targets against one core library.
- **Isolated builds:** Pass `-DGUITARFX_CORE_BUILD_TESTS=ON` (defaults OFF) and `-DNPM_EXECUTABLE=OFF` for C++-only test builds; use `-DCMAKE_EXE_LINKER_FLAGS_DEBUG="/DEBUG:NONE /INCREMENTAL:NO"` on scratch test trees to save disk space. Note `juce/CMakeLists.txt` uses `_NPM_EXECUTABLE`, so a standalone JUCE build needs `core/ui/node_modules`.
- **Gradle in PowerShell:** Quote `-P` flags containing dots (e.g. `'-Pssg.abis=arm64-v8a'`) so PowerShell does not split on `.`.

## MSVC & Linker Traps
- **Never pipe builds into `Select-Object -First` / `head`:** Breaking stdout kills or orphans MSBuild, causing `C1041` PDB locks and `LNK1103` corrupt debug info. Redirect build output to a log file and check exit codes before running `ctest` (otherwise `ctest` runs stale executables).
- **LNK1103 / C2859 recovery:** After a core PCH rebuild or interrupted build, delete only the failing test's `.obj` (deleting the whole `<Test>.dir` removes CMake's `copy_idb_pdb_*.cmake` and triggers `MSB3073`). On `C2859` PCH/PDB mismatch, delete `cmake_pch.pch`, `cmake_pch.obj`, and `SoundshedGuitarCore.pdb`, then rebuild. If `LNK1103` or `C1060` (out of heap) spreads, lower parallelism (e.g. `--parallel 3`).
- **`IRConvolutionTests.cpp` Release compile time:** Compiles slowly in Release (`/Ox /fp:fast`); build named targets when full Release test builds aren't needed.
- **MSVC 19.52 lambda structured-binding quirk:** Avoid `for (const auto& [k, v] : {std::pair{...}})` with init-captures inside a lambda (`C2228`/`C3493`); use a `static const` array and a plain loop variable.
- **MSVC Debug `std::vector` move allocations:** Debug iterator debugging allocates 16-byte container proxies on moves; allocation-counting tests (`core/tests/helpers/AudioThreadAllocations.h`) should budget Debug proxy bytes or assert zero in Release.

## Cross-Platform & Architecture Flags
- **Linux / Android ARM64 `-fsigned-char`:** Plain `char` is unsigned on arm64 and WDL's `wdltypes.h` static-asserts signed char. `juce/` and `android/` add `-fsigned-char`, while standalone `core/` builds on arm64 Linux need `-DCMAKE_C_FLAGS=-fsigned-char -DCMAKE_CXX_FLAGS=-fsigned-char`.
- **Windows ARM64EC:** MSVC defines `_M_X64` (and `__ARM_ARCH`, not `_M_ARM64`) under ARM64EC — always test `_M_ARM64EC` before `_M_X64`. WASM effects are disabled on ARM64EC (no arm64ec Wasmtime bundle), WebView2 links the x64 static loader, and `minimp3` requires `__ARM_ARCH_6M__` to avoid GCC inline asm.
- **Linux CI container (Ubuntu 20.04):** Keep glibc <= 2.31 compatibility; container jobs default to `sh -e` unless `shell: bash` is set. When testing with Docker, always pass `--platform` explicitly so an arm64 pull doesn't retag the local amd64 image.

## Tests & Quality Gates
- **Sandbox every engine test:** Any test constructing `PluginController` or touching the resource library must call `test::SetSettingsEnvRoot(<unique per-process temp dir>)` first, or it will mutate the user's real `%APPDATA%\Soundshed Guitar\data\v1` profile. Give temp dirs unique per-run suffixes so parallel runs don't collide.
- **Demo audio is MP3:** `core/ui/demo/DI_Guitar_L.mp3` is MP3 (not WAV). Always load demo clips via `core/tests/helpers/DemoAudio.h` or `guitarfx::util::DecodeAudioBytes`, never WAV-only loaders.
- **Known load-sensitive `ctest -j 8` flakes:** `MixerInstanceLockTests`, `AtomicFileWriteTests`, `PresetRetirementTests`, `HostStateThreadTests`, and fixed-`%TEMP%` IR tests can fail under heavy parallel load and pass alone. Rerun the standalone exe before blaming a change; treat any standalone failure as real.
- **File-size gates & formatting:**
  - `tools/check-cpp-file-sizes.js` pins at `ceil(lines * 1.2)` rounded up to a multiple of `250`. `core/ui` `npm run check:sizes` pins **exactly** to current line count (no headroom).
  - Run `node tools/format-cpp.mjs --changed` before counting lines (uncrustify adds blank lines around control flow).
  - Avoid blanket `--update` / `--repin` when unrelated files are dirty; hand-edit the single changed entry instead.
  - Preserve each file's existing line endings (`git ls-files --eol <paths>`).

## Bug Triage Against Shipped Releases
- Releases publish on `https://guitar.soundshed.com` (not GitHub Releases), so **`git tag --sort=-creatordate`** is the source of truth for what users run.
- When triaging user reports, inspect code at the latest release tag (`git show <tag>:<path>`, `git tag --contains <sha>`) rather than assuming `HEAD` matches the user's build.
