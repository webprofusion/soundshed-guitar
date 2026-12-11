---
trigger: model_decision
description: "Live Standalone UI, WebView2 CDP, and in-app DSP/spectrum verification gotchas supplementing tools/agent-ui-debug/README.md"
---

# Live UI & CDP Verification Gotchas

Supplement to `tools/agent-ui-debug/README.md` for driving the running Standalone app over WebView2 Chrome DevTools Protocol (CDP).

## Launching, Attaching & Profile Safety
- **Single-instance Standalone:** `moreThanOneInstanceAllowed()` is `false`; launching a second Standalone exits immediately. Check for an existing `"Soundshed Guitar"` process first — never kill a user's running instance without asking (note `smoke-test.mjs` without `--attach` runs `taskkill`).
- **Wait for `https://juce.backend`:** Never attach to `about:blank` or call `location.reload()` — WebView2 drops to `about:blank` and stops responding. Poll `/json/list` until the `juce.backend` target appears. For longer sessions, launch the exe directly (PowerShell `Start-Process` with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=9333"`) rather than via `smoke-test.mjs`.
- **Avoid minimised-window stalls:** If the window is minimised, `document.visibilityState` becomes `"hidden"`, freezing rAF, throttling timers, and hanging `Page.captureScreenshot`. Launch with `--disable-features=CalculateNativeWinOcclusion --disable-backgrounding-occluded-windows --disable-renderer-backgrounding --disable-background-timer-throttling` and place the window behind active windows without stealing focus (`SW_SHOWNOACTIVATE` + `HWND_BOTTOM`).
- **UI-only live overlay:** The Standalone serves UI files from `<build>/Standalone/resources/ui`, not `core/ui`. Copy built `css/`, `dist/`, and `index.html` into a scratch copy of the Standalone folder to test UI edits without touching shared build outputs. CSS-only tweaks can also be injected live by disabling the `<link>` and inserting a `<style>` right after it.
- **SQLite WAL profile backup & lock check:** The Standalone writes to the real `%APPDATA%\Soundshed Guitar\data\v1\soundshed.db` (WAL mode). Back up `soundshed.db` and `Soundshed Guitar.settings` with all apps closed, and remove `-wal`/`-shm` before restoring. **Check for file locks and running DAW hosts holding the VST3/CLAP plugins first** — overwriting an open WAL database corrupts or discards the plugin's writes.
- **Watch out for side effects:** Toggling favourites on presets with `toneSharingOrigin` hits the remote API when signed in. Play-view pads mode (`uiViewState.playView`) persists across relaunches and covers the params panel until toggled off (`#footer-pads-btn`).
- **Guard scripted engine payloads:** `MessageDispatcher::Dispatch` catches JSON parse errors, not nlohmann `value()` type mismatches; bad types (e.g. `null` where string expected) can crash the Standalone.

## Driving UI & Measuring Layout
- **Direct ES module access:** `await import("./dist/<module>.js")` inside `Runtime.evaluate` returns the live app's module instances (`state.js`, `bridge.js`, `effectGuids.js`, `presets/load.js`).
- **Emulation traps:**
  - `Emulation.setDeviceMetricsOverride` persists after the WebSocket disconnects; set the desired size explicitly and verify `innerWidth` rather than assuming `clearDeviceMetricsOverride` worked.
  - Let layout settle ~1.5 s after resizing before measuring the signal-path bar (`updateSignalPathLayoutAdapt` updates `--signal-path-scroll-height` asynchronously).
  - `Emulation.setTouchEmulationEnabled` rejects `maxTouchPoints: 0` — send `{ enabled: false }` alone. Combine touch emulation with `{ mobile: true }` to trigger `(pointer: coarse)`.
  - Clipping probes must skip descendants inside scrolling containers (below-the-fold items are reachable, not clipped).
- **Real input vs synthetic `.click()`:**
  - Element `.click()` bypasses pointer events and can hide pointer-capture bugs; verify key interactions with `Input.dispatchMouseEvent` (`mouseMoved`, `mousePressed`, `mouseReleased`).
  - `Input.dispatchKeyEvent` `keyDown` for Enter on focused buttons requires `text: "\r"`. Blur `.focus()` calls before screenshots to avoid stray `:focus-visible` rings.
  - Params-panel knobs sweep full range over `200 px` (`--drag` needs >= 150 px to reliably flip a stepped enum).
  - Node drag tests should run at desktop density; vertical drags >= 36 px with no drop target trigger the bypass flick (`isBypassToggleGesture`).
  - `sendSignalPathNodeParamUpdate` does not echo back into `activePresetDraft`; update `node.params[key]` or check backend state via `captureDebugSnapshot`.
  - Wait ~250 ms after class changes before reading `getComputedStyle` on elements with CSS transitions (e.g. `.preset-action-btn`).
  - Settings toggles bind lazily when Settings first opens — click `.nav-settings-btn` before toggling them over CDP.

## Live DSP, Spectrum & Render-Cost Probes
- **Silent live audio:** Mute output via `(await import("./dist/bridge.js")).setOutputMuted(true)` (applied after the post chain, non-persisted), then drive signal via `postMessage({ type: "previewDemoAudio", clipId: "di-riff-01", repeat: true })` and stop with `{ type: "stopDemoAudio" }`.
- **In-app spectrum tap:** Send `setSpectrumWatch { scope: "preset", nodeId, presetId }` naming the node *after* the one under test (taps its input; renew lease every ~2 s; clear with bare `{ type: "setSpectrumWatch" }`). Wrap `window.IPlugReceiveData` to collect `"sldS"` frames (128 log-spaced dB bins).
- **Per-callback DSP timing distribution:** With diagnostics enabled, poll `window.SoundshedDebug.getUiSnapshot().uiState.dspPerformance` (`totalProcessingTimeUs` / `nodeProcessingTimesUs` are instantaneous last-block values, not rolling averages) every ~20 ms, deduplicating consecutive frames, to measure p99/max callback bursts against real-time audio deadlines (e.g. 1,333 µs at 48 kHz / 64 samples).
- **UI render CPU cost:** Sample CDP `Performance.getMetrics` (`TaskDuration`, `RecalcStyleDuration`) and WebView2 process CPU while audio plays, and trace `PaintArtifactCompositor::Update` events to catch unintended re-layerization. Compare against a separate baseline launch rather than toggling CSS in place.
