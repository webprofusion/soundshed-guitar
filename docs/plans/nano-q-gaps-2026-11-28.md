# Nano Q: what the web UI has that Nano Q does not

Status: **inventory, 2026-11-28**, taken at `1c8df5a3` plus the uncommitted Tone3000 Discover work.
Built from the "left out" notes in [nano-q-parity.md](nano-q-parity.md),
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
| Layout designer, and Edit / Duplicate in the layout picker | Renders layouts and keeps the picker's rules (Layout and Rules tabs) |
| AI Tone Builder | None |
| Tones publishing, + Create Pack | Browse, preview, install, rate and favourite. My Content can delete a tone. Publish and Create Pack explain where to do it |
| Settings > Library > Advanced tab (composite effects, blends, layouts) | None. Needs commands Nano Q does not have yet |
| Create Blend (on a library tone group and on a Tone 3000 tone) | None |
| Practice Tool tablature view (alphaTab) | Keeps a project's tab data and says it shows in Soundshed Guitar |

## 2. Features missing from Nano Q

| # | Feature | Web reference | Notes |
| --- | --- | --- | --- |
| 1 | **Tone 3000 Discover** | `ts/tone3000Discover.ts`, `tone3000DiscoverModel.ts`, `css/tone3000-discover*.css` | **code.** New and still uncommitted in the web UI. No Nano Q or uiclient code yet |
| 2 | ~~Offer to download a preset's missing Tone3000 models when it loads~~ **Done 2026-11-28 (uncommitted)** | `ts/presets/missingResources.ts` | uiclient `tone3000::MissingPresetRefs` and `ToneService::CheckMissingModels` (the question once per model per session, a toast for one that cannot be fetched, fetch and import under the old id, then `reloadPresetResources`); Nano Q asks with Download / Not now. A lost model's slot is named from its saved source (`NodeResourceName`). `MissingModelsClientTests` covers it end to end; both answers checked live on an IR. Covers the active preset only: the web also checks Multi-Rig slots, whose presets Nano Q's client does not hold |
| 3 | Effects mode of the performance pads (experimental) | `ts/performancePads.ts` (`mode: "effects"`, `toggleEffectPad`) | Nano Q's pads have the setlist mode only |
| 4 | Press and hold on a pad's save button | `ts/setlistPads` | Nano Q uses a tap and asks before it replaces |
| 5 | Pickup Match: the global "My Guitars" tab, the input levelling Pickup Match tab, and the control-bar indicator | `ts/pickupMatchGlobal.ts`, `settings/inputCalibration.ts` | All behind the `pickupMatch` flag. The Pickup Match effect node itself is ported |
| 6 | Find on Tone3000 for a library entry (content-hash lookup) | resource browser Library tab | Folder files do get the lookup |
| 7 | Tag filter chips in Settings > Library | `ui-components/panels/settings-library.html` | The resource browser has them |
| 8 | Tone 3000 tab: models filtered by architecture | `ts/tone3000Browser.ts` | |
| 9 | Setlists ... menu: Export and Exit archive session | `ts/presets/setlists.ts` | uiclient has no archive session state |
| 10 | Floating, draggable Jam player | `jam-floating-player-root.html` | Nano Q docks it |
| 11 | Jam player and Scale explorer web views off Windows | `src/WebView.h` is WebView2 only | On macOS, iOS and Linux both open in the browser |
| 12 | Plugin hosting in Nano Q's own builds | `JuceHostedPluginEffect` | Plugins work only when Nano Q is the native editor inside Soundshed Guitar (JUCE engine). In Nano Q's CLAP, VST3, AU and standalone builds the Plugin Host block does nothing |
| 13 | Standalone device page: MIDI output choice and a dropout count | `settings-audio-midi.html` | clap-wrapper does not expose them. Channels and Control Panel were added later (item 52) |
| 14 | Looper overdub alignment with the device's round-trip latency | `ts/looper` | Nano Q standalone: its host reports no latency |
| 15 | Two Blend extras: per-model value inputs, and mappings guessed from model names | `ts/blendUtils.ts` | |

## 3. Smaller differences inside ported features

- **Custom layouts:**
  - background opacity (Artist has no image alpha);
  - layout fonts (Nano Q has no arbitrary fonts);
  - WebP renditions;
  - the chain-card avatar;
  - `visibleWhen` on a layout's own controls;
  - artwork from an exposed resource;
  - in backdrop layouts, the tabs and slots stay above the layout, and the default controls aren't drawn over the backdrop.
- **Effect panel background:** the effect card's frame does not step aside as it does on the web. The Fade slider stays live when no picture is set.
- **Signal flow:** the wrap route between lines does not light.
- **IR alignment:** no typed offset and no arrow-key nudges.
- **Preset chooser:**
  - no spinner on the card that is loading;
  - it does not scroll the playing preset into view;
  - the short window's tag chips scroll instead of wrapping.
- **Save dialog:** the description box has no placeholder.
- **Input mode:** no dot before the name while hosted plugins are shared.
- **Input levelling:** the description is a single-line field.
- **Tone3000 key field:** not masked (Elements has no password input).
- **Software update:** no version chip in the header.
- **Plugin Host:** no spinner beside "Loading plugin..." (the text says it).
- **Practice Tool:** no drag-over highlight on the waveform.
- **Compact density:** the 16 px row gap is not used.
- **Folder tab:** the list is not virtualised.

## 4. Platform and accessibility gaps

- No NSAccessibility or UIAccessibility bridge (macOS, iOS) and no TalkBack (Android).
- Screen-reader detection and reduced motion on macOS, iOS and Linux have never been compiled.
- Reduced motion is not read on GTK or Android.
- Plots have no keyboard control (EQ handles, multiband crossovers).
- UIA RangeValue is 0-100, not in the parameter's units.

## 5. Where Nano Q is ahead (don't copy the web)

- Knob keyboard control, focus trapping and focus return, screen-reader dialogs and announcements.
- The web UI's knobs can't be moved from the keyboard.
- Most web modals lack `role=dialog`, and preset rows can't be reached by keyboard.

## Already at parity, checked against recent web work

The setlist builder in Tones > Your Presets (`library/TonesSetlist.cpp`), the tuner intonation
check (`performance/IntonationPanel.cpp`), the multiband panels (`effects/MultibandSection.cpp`),
and the metronome's accent strip and subdivisions (`performance/Metronome.cpp`).
