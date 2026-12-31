---
trigger: model_decision
description: "Nano Q (Cycfi QPlug + Elements) native UI traps: build variants, redraw/lifetime pitfalls, theme control skin generation, DragScroller, KeyRouter, on-screen keyboard, native editor switch, Linux kiosk, and Android"
---

# Nano Q Native UI Development

Architecture and commands live in `docs/plans/nano-q.md` and `docs/agent-quickstart.md`. Key non-obvious traps:

## Builds, Patches & Variants
- **Windows build variants:** Build non-default variants (`x64-avx`, `x64-sse2`, `x86-sse3`, `arm64`) through `nanoq/build.cmd <config> [target] --variant <v>` (config goes first; a lone target is interpreted as the config). Under Ninja, `CMAKE_SYSTEM_PROCESSOR` reflects the host (`AMD64`), so use `guitarfx_detect_windows_arch`. On MSVC x86, `__SSE2__` is undefined — check `_M_IX86_FP >= 2`.
- **Dual Elements patch lists:** Add desktop Cycfi Elements patches to **both** `nanoq/CMakeLists.txt` and `juce/cmake/NanoQUi.cmake` (the JUCE-hosted native UI fetches Elements separately). Also register new `nanoq/src` helpers in `juce/cmake/NanoQUi.cmake`.
- **Linux kiosk & Android patches:** Keep `nanoq/patches/*.patch` CRLF-clean with leading spaces on blank context lines (avoid patching EOF lines without trailing newlines; regenerate with `git diff --output=`). Set `ELEMENTS_CAIRO` explicitly in CMake (Elements treats it as local on first configure). Note `build-nanoq.sh --gpu` (`NANOQ_LINUX_SKIA`) is the working GPU build for Raspberry Pi 4; test standalone binaries invoked by full path from another cwd to verify `<name> Resources` font resolution.

## Drawing, Lifetimes & Theme Skins
- **Elements whole-window redraw traps:**
  - `view::refresh(element)` redraws the **entire window** once more than 4 elements are queued in a single poll, and Elements retains raw pointers to queued elements until the next poll (dangling if rebuilt). Use `Drawn` (`nanoq/src/ui/Drawn.h`) + `UiSession::Repaint` for telemetry/live widgets, and `view.layout(element)` instead of `view.layout()` when only a fixed-size region changed.
  - Never capture `FindEffectType` or other `ClientState` pointers inside lambdas that outlive the call (the engine replaces the catalog).
- **Web CSS is the source of truth for control skins:** After changing theme CSS or fonts, run `node tools/capture-native-controls.mjs` (updates `core/src/uiclient/ThemeControls.generated.h`, checked by `npm run verify`) and `node tools/gen-nano-fonts.mjs` for new font faces/weights. Removing a font leaves stale `.ttf` files in the build's `Soundshed Nano Q Resources` folder until deleted manually.
- **Direct2D gradient & text traps:**
  - Artist's Direct2D backend interpolates gradients straight (not premultiplied like Skia/CSS), so CSS `transparent` stops create grey bands unless routed through `AddCssStops` (`ControlSkin.cpp`).
  - `IconButton` resolves ink contrast on skinned keys centrally via `SameSide` (luma 0.5) rather than per caller.
  - Only draw rounded boxes as circles when square (avoid breaking pill switches).
  - `Ellipsize` allows `+0.01 px` to avoid float-rounding truncation on fixed-width labels.
  - Artist Direct2D shadow memory: keep Elements/Artist pinned at Artist >= 1.0.2 (PR #32 bounds offscreen shadow targets; older versions allocate window-sized render targets per shadowed draw).

## Input, Focus, Accessibility & Touch
- **`DragScroller` (`DragScroll.{h,cpp}`):** Lists cancel control presses on drag by releasing at `(-1e6, -1e6)`. Only tap controls opt in to `TapTarget` (knobs, sliders, plots, `NodeCard`, `Segmented`, and `Stepper` stay out); controls firing on any release must check `ReleasedAway`.
- **`KeyRouter` & `el::indirect`:** Nano Q regions use `el::indirect` slots, so any tree walk must descend `el::indirect_base::get()`. Do not rely on Elements' built-in Tab traversal (walks hidden children and escapes dialogs). Inside `view.in_context_do`, capture `shared_from_this()` and invoke `Activate`/`onClick` *after* the walk so rebuilds don't invalidate traversal.
- **On-screen keyboard:** Hosted directly inside `KeyRouter` (not an Elements layer, because clicking another layer commits/blurs the active text box). It arms on user intent (field press / text dialog), not merely on focus (`Choosers` call `OpenQuietly()`).

## Native Editor Switch (`ui.nativeEditor`)
- The WebView <-> Nano UI switch lives in the theme flyout's **App UI** control (`ui.nativeEditor`); Standalone swaps editors in place (`MainWindow::switchEditorIfChosen`), plugins switch on next editor open. With nothing stored, Rune is the default, and the WebView where Rune cannot run (`PluginProcessorAdapter::wantsNativeEditor`), on Linux too.
- Nano Q is not in a release: `SOUNDSHED_NANOQ_UI` is off by default and the three release scripts pass `OFF`. Configure with `-DSOUNDSHED_NANOQ_UI=ON` to work on it inside the JUCE app; running a release script turns it off again in the tree it uses.
- App settings are stored in `data/v1/soundshed.db` (`items` table, type `setting`), **not** `settings/app.json`.
- `onAppInfo` (`stateHandlers.ts`) rebuilds `environment` field-by-field — add any new `environment.*` flag there or it is silently dropped.
- Defer the screen reader offer and other themed dialogs until `mAppliedTheme == mState.theme` so `Paragraph` captures the active theme's text colour.

## Live Verification & Stress Testing
- **ASan UI stress harness:** Run `nanoq/tools/stress-ui.ps1` (`-Build asan` or `RelWithDebInfo`, replay via `-Replay <run>\commands.log`) after UI overlay/timer/lifetime changes. Avoid `windows_hook_rtl_allocators=true` (Windows shell false positives).
- **DevDriver & capture traps:**
  - DevDriver `key` names are **lowercase** (`key escape`, not `key Escape`); unknown names are silently ignored.
  - Both `window-shot.ps1` (`PrintWindow`) and DevDriver `shot` repaint the whole window, hiding partial-repaint bugs. Diagnose partial repaints with `SOUNDSHED_NANOQ_DRAWSTATS=<file>` + `SOUNDSHED_NANOQ_DRAWRECTS=1` and screen capture (`CopyFromScreen`), driving hover with DevDriver `move x y` (`click.ps1 -Hover` triggers immediate `WM_MOUSELEAVE`).
  - `nanoq/tools/run-isolated.ps1` kills all `"Soundshed Nano Q"` processes; for parallel sessions, copy the standalone folder with a renamed `.exe` (keep `Soundshed Nano Q Resources`), pass `-Process <name>`, and stop by PID.
