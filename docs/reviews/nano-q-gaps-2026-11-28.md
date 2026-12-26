# Nano Q: what the web UI has that Nano Q does not

Status: **inventory, 2026-11-28**, taken at `1c8df5a3` plus the uncommitted Tone3000 Discover work; **worked the same day** (sections 2-4 say what was ported and what was ruled out).
Built from the "left out" notes in [nano-q-parity.md](../plans/nano-q-parity.md),
[nano-q-ui-review-2026-10-29.md](nano-q-ui-review-2026-10-29.md) and
[nano-q-ui-review-2026-11-27.md](nano-q-ui-review-2026-11-27.md) (all 94 items worked), then
checked against the web UI's modules (`core/ui/ts`) for anything newer. Rows marked **code** come
from today's grep of `nanoq/src` and `core/src/uiclient` and have not been seen live.

## 1. Kept in Soundshed Guitar on purpose

Nano Q plays the results of these tools but does not offer them. Where the web UI would offer
the tool, Nano Q says it lives in Soundshed Guitar.

| Feature | What Nano Q does instead |
| --- | --- |
| Blend editor and blend manager | Plays blends and shows NAM Blend knobs, Snap and the mix note. It has no editor pencil |
| Composite effect editor | Follows an edit session started from the web UI (a note and Cancel Editing). It cannot start one |
| Custom Effect designer (Design With AI, Save To My Custom Effects, Use This Effect) | Runs saved Custom Effects, lists them in the FX Library and fills their resource slots |
| AI Tone Builder | None |
| Tones publishing, + Create Pack | Browse, preview, install, rate and favourite. My Content can delete a tone. Publish and Create Pack explain where to do it |
| Settings > Library > Advanced tab (composite effects, blends, layouts) | None. Needs commands Nano Q does not have yet |
| Create Blend (on a library tone group and on a Tone 3000 tone) | None |
| Practice Tool tablature view (alphaTab) | Keeps a project's tab data and says it shows in Soundshed Guitar |

**Layout designer: ported 2026-11-29**, so it left this table. Behind the same
flag as the web's (Settings > Effect Layout Editor). The layout picker's footer offers Edit,
Duplicate and New, and the designer opens over the whole window. It has a canvas to pick, drag
(grid and guide snapping, Alt for free placement), 4-corner resize and pan, plus Ctrl+wheel zoom.
Beside it are the layers list and the properties panel, an Add menu with the unused controls,
slots and decoration (including colour, gradient, and library image backgrounds), undo/redo (50
steps), cut/copy/paste/duplicate, a right-click menu, preview (the controls play the effect, and
bypass overlays live-update conditional overlays), Align to Canvas (6 edges), image knobs
(turning face and filmstrip with auto-detected frames/columns, base and glare), layout-wide and
per-control switch and slider images, generated control shadows (`controlShadow` and per-control
`castShadow`), scaling (`mode`/`minScale`/`maxScale`/`align`), control text typography, "Preview
at panel size…" (Narrow/Laptop/Desktop/Large with scale and rendition readouts), "Images in this
layout" (sizes, hi-res warnings, global replace, licence and credit), the library image picker
(category tabs, Your images / Factory sections, inline category refiling, and file browse),
Export and Import of `.sgfxlayout.zip` archives, and Save / Delete / Reset / Duplicate. Saving
also writes a thumbnail for the picker.

The edits on the layout JSON are shared client code (uiclient `LayoutEditing.h` /
`LayoutEditingMedia.cpp`, tests in `core/tests/LayoutEditingClientTests.cpp`), and archive
packaging/unpacking runs in core (`LayoutArchiveSupport.h/.cpp`), so a layout edited or
exported/imported in either app reads the same in both. Nano Q's side is `effects/LayoutEditor*.cpp`.

Where it differs from the web's designer:
- A save keeps the designer open, and the effect then shows the saved layout.
- A new control goes where there is room.
- A cut element pastes back where it was.
- The keys are Ctrl+Z/Y/S/C/X/V/D, Delete, the arrows, G, P, +/-, 0, F, `[` and `]`.
- Image refiling in the library picker uses a category menu button on each user image rather than
  pointer-dragging onto a tab.
- Nano Q does not generate WebP renditions itself (it reads copies already made by the web UI) and
  cannot decode SVG images via Artist's raster loader.

## 2. Features missing from Nano Q

Worked on 2026-11-28 (uncommitted): each row was checked against the code, then ported, or ruled
out with the reason given.

| # | Feature | Outcome |
| --- | --- | --- |
| 1 | Tone 3000 Discover and tone pages (`ts/tone3000Discover.ts`, `tone3000TonePage.ts`) | **Done.** Discover \| Search \| Favourites in Tones > Tone 3000: the hot-list carousel (8 s, held on hover or focus, still under reduced motion), the hot list, "Something different", Creators, and stacked tone pages that replace the Details dialog. uiclient `Tone3000Discover.cpp`, `ToneServiceDiscover.cpp`; Nano Q `library/TonesDiscover.cpp`, `TonesTonePage.cpp`. Kept in memory for an hour, not across a restart. "Import & create blend" stays in Soundshed Guitar |
| 2 | Offer to download a preset's missing Tone3000 models | **Done** (0cedf895). Active preset only: the web also checks Multi-Rig slots, whose presets Nano Q's client does not hold |
| 3 | Effects mode of the performance pads | **Done.** `performance/EffectPadsView.cpp`, uiclient `PerformancePads.cpp`; same settings JSON as the web |
| 4 | Press and hold on a pad's save button | **Done.** 500 ms, mouse and touch; a short press loads the pad and says "Hold to assign". S and the pad menu stay the keyboard paths |
| 5 | Pickup Match: the input flyout's tab, My Guitars, the indicator | **Done.** `settings/PickupMatchTab.cpp`, uiclient `PickupMatch.cpp`; the indicator sits beside the IN label, as on the web |
| 6 | Find on Tone3000 for a library entry | **Done.** The Library details panel's button, uiclient `FolderToneLookup::LookUpEntry` |
| 7 | Tag filter chips in Settings > Library | **Done.** Tags now split on `, ; / \|` everywhere, as the web's |
| 8 | Tone 3000 models filtered by architecture | **Done** (resource browser's Tone 3000 tab). "Any Architecture" still walks the default listing and A2 |
| 9 | Preset menu: Export and Exit archive session | **Done**, and a dropped `.soundshed.presets` offers the temporary session as the web does |
| 10 | Floating, draggable Jam player | **Not done, on purpose.** The video is a native WebView2 window above everything Elements draws: floating over every page it would hide menus, toasts and dialogs, and drag out of step with the frame. Needs composition hosting, which QPlug's window host lacks. The docked player and the Show/Stop bar stay |
| 11 | Jam player and Scale explorer web views off Windows | **Not done: can't be built or tested here.** `src/WebView.h` is the seam (WKWebView on macOS/iOS, WebKitGTK or a separate window on Linux, android.webkit via JNI) |
| 12 | Plugin hosting in Nano Q's own builds | **Not done: a project of its own** (VST3 ~2-3k lines, CLAP ~1.5k, plus a shared base out of `JuceHostedPluginEffect`). The VST3 SDK's hosting code and the CLAP headers are already fetched |
| 13 | Standalone device page: MIDI output and dropouts | **Done.** RtMidiOut opened by name (`soundshedMidiOutput`), fed through `MidiOutQueue.h`; dropouts counted by `patches/clap-wrapper-stream-xruns.patch` |
| 14 | Looper overdub alignment with the round trip | **Done.** `Engine::GetDeviceLatencySamples`, guarded by `DeviceLatency.h`. ASIO reports a real figure; WASAPI reports 0 (RtAudio asks before Initialize) |
| 15 | Blend extras | **Not applicable.** The value inputs are the blend editor's (kept in Soundshed Guitar). Name-guessed mappings appear in a node panel only for legacy blends, where the engine never guesses, so copying them would copy a web bug |

## 3. Smaller differences inside ported features

All worked 2026-11-28 (uncommitted) unless marked.

- **Custom layouts:** background opacity (Artist does have group opacity), layout fonts (shipped
  faces, or a system family DirectWrite finds, else Inter), WebP renditions (Nano Q reads the copies
  the web UI made), the chain-card avatar, effect-page artwork from exposed resources, and backdrop
  layouts (the model slot in the rows, `defaultControlsMainOnly`, `defaultControlsPanels: false`,
  the web's spacing): **done**. `visibleWhen` on a layout's own controls: **not a gap** (the web
  doesn't apply it either).
- **Effect panel background:** the Fade slider is disabled with no picture: **done**. The card's
  frame already steps aside (`EffectBackdrop`); not yet looked at on Eleven and Studio 1973.
- **Signal flow:** the wrap route lights with the signal: **done**.
- **IR alignment:** typed offset and arrow nudges were **already there**.
- **Preset chooser:** spinner on the loading card and the playing preset scrolled into view:
  **done**. Tag chips scroll in a short window on the web too: **not a gap**.
- **Save dialogs:** description placeholders: **done**. **Input levelling:** a three-row
  description, 200 characters: **done**.
- **Input mode:** the dot while hosted plugins are shared: **done**.
- **Tone3000 key field:** masked, by `patches/elements-text-box-mask.patch`: **done**. Text being
  composed by an input method still shows.
- **Software update:** the version chip: **done**.
- **Plugin Host:** the spinner beside "Loading plugin…": **done**, not seen live (no Plugin Host in
  Nano Q's own build).
- **Practice Tool:** drag-over highlight: **done** (no 0.15 s fade).
- **Compact density:** the 16 px row gap was **already there** (1b27001b).
- **Folder tab:** virtualised (`widgets/VirtualList.h`): **done**.

## 4. Platform and accessibility gaps

- Plots have keyboard control (EQ handles, multiband crossovers: `[` `]` between handles, arrows,
  Shift, Page keys, Home/End, Delete): **done**. The web has none, so Nano Q is ahead here.
- UIA RangeValue reports the parameter's units, and SetValue takes them: **done**
  (uiclient `ParamUnits`). Sliders without a parameter (Practice Tool, Looper, Metronome,
  Settings) still report 0-100.
- **Not done: can't be built or tested here.** No NSAccessibility or UIAccessibility bridge
  (macOS, iOS), no TalkBack (Android), and no AT-SPI (Linux) either; screen-reader detection and
  reduced motion on macOS, iOS and Linux have never been compiled; reduced motion is not read on
  Linux or Android. A macOS and an Ubuntu CI job building nanoq would at least compile them.

## 5. Where Nano Q is ahead (don't copy the web)

- Knob keyboard control, focus trapping and focus return, screen-reader dialogs and announcements.
- The web UI's knobs can't be moved from the keyboard.
- Most web modals lack `role=dialog`, and preset rows can't be reached by keyboard.

## Already at parity, checked against recent web work

The setlist builder in Tones > Your Presets (`library/TonesSetlist.cpp`), the tuner intonation
check (`performance/IntonationPanel.cpp`), the multiband panels (`effects/MultibandSection.cpp`),
and the metronome's accent strip and subdivisions (`performance/Metronome.cpp`).
