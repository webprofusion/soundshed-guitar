---
trigger: model_decision
description: "WebView2/WKWebView UI traps: body popovers, pointer-drag rerenders, iOS touch gestures, telemetry CSS paint performance, CSP/escaping, ESLint backtracking, and IR Cab resource paths"
---

# Web UI Gotchas

## Popovers, Pointer Drag & Touch
- **Body-hung control-bar popovers:** Popovers appended to `<body>` (to escape clipping/stacking contexts) must:
  1. Divide `position: fixed` `left`/`top` coordinates by `getUiZoom()` (`pointerDrag.ts`).
  2. Carry `data-control-bar-popover` so compact Controls sheet outside-click checks (`navigation.ts`) ignore them.
  3. Close the popover *before* mutating/re-rendering its own list — re-rendering inside a click handler detaches `event.target` before bubbling to `document`, breaking `closest()` checks.
- **Pointer-drag drop rerenders:** If a `beginPointerDrag` drop synchronously replaces the drag source element in the DOM, Chromium never synthesises the post-drag click, leaving `pointerDrag.ts`'s click swallower armed to eat the next scripted or keyboard click. Defer drops that rebuild the source list (`setTimeout(..., 0)`), as `presets/drag.ts` does.
- **iOS WKWebView touch support:** WKWebView lacks HTML5 DnD, native `contextmenu`, and `window.prompt`.
  - Never use `draggable="true"` for in-app drags; for rows inside scrolling lists, use `beginPointerDrag` with `touchHoldMs` (`TOUCH_DRAG_HOLD_MS`) and `autoScroll`.
  - Listen for standard `contextmenu` events (`touchLongPress.ts` dispatches synthetic ones on 500 ms hold).
  - Use `showPrompt` (`dialogs.ts`), never `window.prompt` or `window.confirm`.

## Performance & Rendering
- **Telemetry-driven visuals must stay paint-only:** Changing `transform`, `width`, or seeking a Web Animation at telemetry rate triggers a full Blink `PaintArtifactCompositor::Update` re-layerize per update. Drive live meters and signal animations with paint-only properties (`background-size`, `background-position`, colour) or on/off class toggles on state change rather than streaming CSS custom properties per frame.
- **IR Cabinet slot rendering:** `IRCabEffect` declares IR A / IR B as `exposedResources` (`irA`/`irB`), so the params panel renders them via `resourceSelector.ts`'s `exposedResources` branch, not its `kCabIr` branch. jsdom tests for IR Cab must register `exposedResources` to hit the real UI path.
- **Stale `core/ui/dist/components/*.js`:** Orphaned `tsc` output from an older structure may remain in local build dirs; `core/ui/ts/components/` no longer exists and nothing imports it — discount those hits when auditing unused CSS/identifiers.
- **Effect `parameterOrder`:** Graphic EQ is not order-sensitive (`GraphicEQEffect::SetParam` treats keys independently). If another effect truly has cross-parameter order dependencies, set `parameterOrder` and test applying keys in a hostile order.

## Security, CSP & Linting
- **CSP & escaping:** `core/ui/index.template.html` enforces a strict script CSP (no `unsafe-inline` / `unsafe-eval`, inline script hashes injected by `assemble-html.js`; never add attribute-evaluating template libraries).
  - `soundshed/no-unescaped-html-attribute` checks quoted HTML attributes only — it does **not** cover text interpolation (`<span>${x}</span>`). Extend `tests/hostilePresetMarkup.test.ts` whenever rendering new preset data.
  - When probing CSP over CDP, pass `allowUnsafeEvalBlockedByCSP: false` to `Runtime.evaluate` (otherwise CDP bypasses CSP).
  - Keep Tone3000 credentials restricted via `isTone3000RequestUrlAllowed` and Tone Sharing auth via `toneSharingFetch`.
- **ESLint backtracking trap:** `soundshed/no-unescaped-html-attribute` can backtrack exponentially and hang ESLint on a single template literal containing multiple consecutive HTML attributes without `<`/`>`. Build multi-attribute fragments by joining an array of single-attribute literals with spaces.
