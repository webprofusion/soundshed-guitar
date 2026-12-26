# Rune and WebView parity catalog, 2026-12-20

Every difference found between the Rune UI (`nano-rune/`) and the WebView UI (`core/ui/`), screen by screen, with
the WebView as the reference. It describes Rune at commit `8064febb`. `core/ui` is the same at that commit as at
`2cdc533f`, where the review began.

This follows [the audit of 2026-12-19](rune-webview-audit-2026-12-19.md), made at `2cdc533f`, and the six fix
commits that came after it (`5156ab68` to `8064febb`). Each section below says which of that audit's claimed fixes
hold, which hold in part and which do not. Earlier reviews: [screens, 2026-12-14](rune-webview-screen-review-2026-12-14.md)
(its "Different on purpose" list is honoured here) and [consistency, 2026-12-17](ui-consistency-review-2026-12-17.md).

**Nothing was fixed by this review.** It changes no source file.

## How it was done

- **Both UIs were run and driven, not only read.** The WebView ran as the VST3 plugin in REAPER on sandbox
  profiles and was driven over the WebView2 debug port with real mouse events. Rune ran from
  `soundshed-nano-rune.exe` with the real engine on sandbox profiles, driven by scripted taps, keys and wheel
  steps, with element-tree dumps for sizes and positions. Section 8 is Rune as the plugin's own editor in REAPER.
- **Two passes.** The first, at `2cdc533f`, is superseded: the fixes landed while it ran. Every Rune capture and
  every finding below was redone at `8064febb`. The WebView captures of the first pass were kept, since `core/ui`
  did not change.
- **Seven areas were reviewed separately**, each with its own pair of sandboxes, then the worst findings of each
  were checked again from the screenshot pairs. A few rows describe the same difference seen from two areas (the FX
  library being a modal, the default Jam page, the Scale Guide's extra strip).
- **Size.** 1280x820 unless a row says otherwise. Section 7 covers eight themes, eleven window sizes, zoom and
  device scale.
- **Kinds:** Missing, Broken, Behaviour, Layout, Visual, Text, Extra (in Rune only).
  **Severity:** Critical (unusable, or a control out of reach), Major (a wrong or missing part a user notices at
  once), Moderate, Minor.
- **Evidence** names in the tables are screenshot and tree files under the scratch folder `D:\t\rr\<area>\`
  (`wv` WebView, `rn2` Rune at `8064febb`, `rn` Rune at `2cdc533f`). They are not in the repository.

**Host differences, not counted as findings.** The WebView side ran as a plugin and the Rune side mostly as its own
host, so these differ by host and were left out or marked: the looper (stand-alone only in the WebView), the audio
device panel, tempo and metronome control (host-locked in a DAW), the input mode list, and Plugin Host in the FX
library.

## The short version

448 rows: 7 Critical, 50 Major, 135 Moderate, 256 Minor.

| Area | Rows | Critical | Major | Moderate | Minor |
|---|---|---|---|---|---|
| 1. Play page shell | 67 | 0 | 5 | 25 | 37 |
| 2. Effect shell, model and IR effects, pickers, blends, designers | 77 | 2 | 12 | 22 | 41 |
| 3. Other effect panels, FX library | 53 | 2 | 5 | 14 | 32 |
| 4. Tones | 54 | 0 | 6 | 24 | 24 |
| 5. Jam | 67 | 0 | 13 | 23 | 31 |
| 6. Settings, tools, dialogs | 79 | 0 | 3 | 10 | 66 |
| 7. Themes, sizes, zoom | 44 | 3 | 5 | 14 | 22 |
| 8. Inside a DAW | 7 | 0 | 1 | 3 | 3 |

**What the fixes did.** The faults that made whole screens unusable at desktop size are gone: the Tuner, Metronome,
Publish Preset, effect presets list and layout picker all open in full, effects have their own icons and artwork
again (four exceptions, see 5.1 below), the Global EQ's fourth band fits, and the Latest packs strip is back. Nothing was found that the fixes broke
outright. They did introduce a few new differences, listed per section under "New since the fixes".

**The seven Critical rows** (all checked a second time from the captures):

| ID | Where | What |
|---|---|---|
| A2-67 | Composite effects (a Power feature) | **Edit** loads the composite's inner chain as an ordinary preset: no edit banner, no Save / Save As / Cancel, and the preset that was open is replaced. |
| A2-68 | Composite effects | Inside that chain every inner effect is a wrench tile named by its raw id with "No editable parameters". |
| A3-41 | Verbal, custom layout | The HOLD group runs past the right edge of the faceplate; the Hold Mode knob cannot be reached. |
| A3-43 | Auto Arpeggiator, custom layout | Four groups on one row overflow the pedal; Pitch Trigger and Pitch cannot be reached. |
| A7-38 | Tones > Your Presets at 740x360 and 320x640 | Opening the Setlist panel hides the preset list, and the PADS dropdown covers the toggle, so it cannot be closed. The state is saved. |
| A7-41 | Effect page at 390 and 320 wide | The effect shell is a fixed 448 pt: Presets, the ON switch, DSP status and the model clear button are off the right edge. |
| A7-42 | Metronome at 390 and 320 wide | Fixed-height card that does not scroll: beat dots, status, and at 320 wide TAP and Play, are cut off. |

**The Major rows, by theme:**

- **Work lost or a wrong result.** Save As from a factory preset stores the copy at the root, not in the folder
  shown (A1-18). A saved effect preset is gone from the list after a restart (A2-10). Toggling an effect on or off
  in its panel does not mark the preset as changed (A2-04). After saving a custom progression the dropdown still
  names the old one (A5-20). Every community pack says "1 preset" (A4-01). Collections "Check Usage" does nothing
  (A6-51).
- **A control that is there but cannot be used as shown.** Rename opens without keyboard focus, so typing goes
  nowhere and Enter presses another button (A2-01; the folder rename prompt does the same, A1-35). Setlist
  previous / next bank buttons have zero width (A4-24). Library row checkboxes are invisible until ticked (A4-43).
  The preview banner is cut in half under the control bar (A4-12). The MIDI learn bar covers Edit / Save / Save As
  and its text is cut (A6-83). Escape closes the whole plugin window in a DAW (E-01, needs a check by hand).
  Community search only runs on Enter while the header already says "Search results" (A4-02). Practice Tool
  keyboard shortcuts do nothing (A5-77).
- **Raw ids shown to the user.** "COMMON.ALIGNMENT" as the IR alignment heading (A2-37),
  `data.features.pickupMatch.description` in the new Pickup Match tab (A1-04, Moderate), effect GUIDs in
  Collections > Effect Layouts (A6-55).
- **Screens that are a different, smaller design.** FX library as a click-to-add modal instead of the docked panel
  with drag (A1-46). Multi-Rig Mix view and Save Mix (A1-41, A1-42). Gate flyout (A1-08). Layout designer
  (A2-62, A2-63). Composite properties and New Composite (A2-69, A2-70). Blend node panel (A2-53). Pack view modal
  (A4-17). Riff capture, its Advanced controls and Edit Riff (A5-60, A5-61, A5-67). Practice Tool loops (A5-74).
  Riff Library tags and categories (A5-53, A5-54). Custom progression editing (A5-18, A5-19). Minimised backing
  player (A5-40).
- **Missing parts.** The 22 arpeggio entries in the Scale list (A5-13). TONE3000 "By Audio" and "Similar" in the
  resource picker (A2-30).
- **Plots that do not show the same thing.** IR alignment waveform (A2-38), Simple Cabinet response curve (A2-47),
  multi-band compressor and distortion crossover plot (A3-24).
- **Effect panel sizing.** The shell is 940 px wide for every effect, so large panels wrap and four need scrolling
  (A3-10); with a splitter in the chain the panel gets 259 px (A3-53).
- **Themes.** Stage keeps rounded corners (A7-14). Studio has no meter housings or knob value arcs (A7-19, A7-20).
  Studio 1973 has unreadable control-bar labels and no value arcs (A7-26, A7-27).

**Audit claims that do not fully hold at `8064febb`.** Partly fixed: 1.3 input levelling flyout (the new tabs are
the wrong way round), 1.4 gate flyout, 1.5 output status, 2.3 knob value arcs (Studio 2003 only), 5.1 effect icons
(not Auto Arpeggiator, Verbal, blend nodes or composite inner nodes), 6.5 effect shell width, 7.1 Latest packs,
7.4 Load More (pages instead of appending), 8.4 the "Play E" readout, 8.5 Practice Tool transport and Mix, 8.6 backing search, 8.7 Riff Library filter, 10.2 DSP Performance, 10.4 Collections, 11.2
Metronome (still cut at phone widths), 11.14 Save Preset As, effect preset handling (A2-10), Simple Cabinet.
Not fixed: 2.5, 3.3, 3.4, 4.2, 5.3, 8.3 STRINGS highlight, 7.3 pack header menu, 7.5, 7.6, 9.1, 11.13 Blend Editor, 11.16 Add Models
modal, the effect shell's "red glowing LED". Two of the audit's WebView references were wrong: 1.3 (the WebView
hides the Pickup Match tab when the feature is off) and 6.7 (the WebView picker has no "All Folders" tab).

## Not covered

Each section ends with its own "Could not reach or verify" list. The gaps that apply across the review:

- **Anything behind a sign-in** (Tone Sharing publish, packs, profile, consent; TONE3000 favourites and downloads).
  Those modals were compared in their signed-out or static form only.
- **Native file dialogs** (import, export, browse, choose image) were not driven on either side.
- **Live audio.** No instrument or MIDI device was connected: the tuner with a pitch, MIDI learn completing, riff
  recording, level meters with signal and stems splitting were not compared.
- **Backing-track search** was compared from first-pass captures, fixtures and code in the second pass, so that no
  more search requests were sent.
- **The first-frame layout flash** on narrow windows (audit 3.1) was not checked: all captures are settled frames.
- **Themes other than Dark, Studio and Studio 1973** were compared on Play, a knob-heavy panel and Your Presets
  only; their other screens are captured but were not compared.
- **macOS, Linux and other DAW hosts.** Windows and one host only.
- **Nano Q** is not part of this review.

## 1. Play page: header, control bar, preset bar, chain, footer, their flyouts and modals

Status: complete. Second pass, Rune build `8064febb`. All findings below describe `8064febb` only.

- WebView shots: `D:\t\rr\a1\wv\<name>.png` (REAPER host, port 9334; `core/ui` has not changed since they were taken).
- Rune shots at `8064febb`: `D:\t\rr\a1\rn2\<name>.png`; accessibility dumps `D:\t\rr\a1\rune\tree-<name>.json`.
- Rune shots at `2cdc533f` (first pass, kept for before/after): `D:\t\rr\a1\rn\<name>.png`.
- Side-by-side composites (red frame or top = WebView, blue or bottom = Rune): `D:\t\rr\a1\pairs\<name>.png`.
- Window 1280x820 unless a row says otherwise.
- Severity: Critical = unusable or a control out of reach; Major = wrong or missing part noticed at once; Moderate; Minor.
- "On purpose" = listed as different on purpose in `docs/reviews/rune-webview-screen-review-2026-12-14.md`.

Totals: 67 findings. By kind: Text 19, Extra 13, Behaviour 13, Layout 12, Broken 5, Visual 3, Missing 2. By severity: Critical 0, Major 5, Moderate 25, Minor 37.

Worst five: A1-18 (Save As ignores the shown folder), A1-46 (FX Library is a modal, no drag into the chain), A1-41 and A1-42 (Multi-Rig mixer view and Save Mix flow), A1-08 (gate flyout layout). A1-35 (folder rename prompt takes no typing until clicked) and A1-20 (previous / next order) are the worst of the Moderate ones.

### Coverage

| Screen / modal | WebView shot | Rune shot (rn2) | Compared |
|---|---|---|---|
| Play page, default | play-main | play-main | yes |
| Control bar collapsed | cb-collapsed | cb-collapsed | yes |
| Control bar, all switches on + muted | switches-on | switches-on | yes |
| Input levelling flyout | in-level-menu | in-level-menu, il-pm | yes |
| Input Level Training modal | cal-modal | cal-modal | yes (opened only, no training run) |
| Input mode flyout | in-mode | in-mode | partly (WebView list is empty in REAPER) |
| Gate settings flyout, Learn | gate-flyout, gate-learn, gate-learn2 | gate-flyout, gate-learn-mid, gate-learn | yes |
| Output status flyout, add menu, remove tile | out-status, out-status-add, os-remove | out-status, out-status-add, os-remove, os-add | yes |
| Global EQ modal | eq-modal | eq-modal | yes |
| Knob drag / double-click / wheel / value edit | knob-drag, knob-valclick (wheel read as text) | knob-drag, knob-dbl, knob-wheel, knob-valclick | yes |
| Knob right-click menus | knob-rclick, knob-rclick-transpose | knob-rclick, kr-gate, kr-out, knob-rclick2, kr-dbl | yes |
| New menu, ⋯ menu | tb-new, tb-more | tb-new, tb-more | yes |
| Save Preset As (Details, Advanced, folder list, empty name) | saveas, saveas-adv, saveas-empty, saveas-dupname | saveas, saveas-factory, saveas-adv, saveas-folder, saveas-empty1 | yes |
| After Save As | after-saveas | after-saveas, after-saveas2 | yes |
| Edit dialog, Save | edit-modal, tb-save | edit-modal, tb-save | yes |
| Random, Back, Forward, previous, next, favourite | tb-random, fav-on | tb-random, tb-back, tb-fwd, sel-next, sel-prev, fav-on | yes (Random: see "Could not reach or verify") |
| Publish signed out | tb-publish | tb-publish | yes (stopped at the modal) |
| Delete confirmation | del-confirm | del-confirm | yes (cancelled) |
| New empty / basic | new-empty, new-basic | new-empty, new-basic | yes |
| Unsaved badge and dialog | unsaved-badge, unsaved-dialog | unsaved-dialog | yes |
| Chooser, Presets tab | chooser, ch-search, ch-tag, ch-user, ch-pick | chooser, ch-search, ch-tag, ch-tag-rhythm, ch-user, ch-empty, ch-pick | yes |
| Chooser folders: new, rename, delete | ch-folder-new, ch-folder-rename, ch-folder-delete, ch-folder-delete-factory | ch-folder-new, ch-folder-rename, ch-folder-renamed, fren1, fren2, ch-folder-delete, ch-folder-factory-hover | yes |
| Row rating | ch-rated | ch-rated | yes |
| Preset Details | details | details | yes |
| Chooser, Multi-Rig tab | ch-multirig | ch-multirig | yes |
| Mixer: add, Mix view, save, save again | mixer-added, mixer-mix, mixer-save, mixer-saved, mixer-resave | mixer-added, mixer-mix, mixer-save, mr-load, mr-resave | yes |
| Scene bar: select, add, rename, drag, remove, right-click | scene-solo, scene-add, scene-rename, scene-drag, scene-remove | scene-solo, scene-add, scene-rename, scene-drag, scene-remove, scene-rclick | yes |
| Chain: hover, select, bypass, remove, drag reorder | chain-hover, chain-selected, chain-bypassed, chain-removed, chain-drag | chain-hover, chain-selected, chain-bypassed, chain-removed, chain-drag | yes |
| Chain: add menu, "+" click, right-clicks, split, collapse split | chain-addmenu, plus-click, chain-node-rclick, chain-split | chain-addmenu, plus-click, plus-rclick, chain-node-rclick, ctx-split, ctx-replace, ctx-rename, split-collapse | yes |
| Chain: collapse, wrap toggle, split handle | chain-collapse, chain-wrap, split-drag, split-dbl, split-up | chain-collapse, chain-wrap, split-drag, split-restore | yes |
| FX Library: categories, search, empty, favourites, add | fxlib, fxlib2, fxlib-composite, fxlib-search, fxlib-empty, fx-star, fx-added (Equalizers and Utility lists read as text) | fxlib, fxlib-eq, fxlib-ut, fxlib-composite, fxlib-search, fxlib-empty, fx-star, fx-added, plus-added | yes |
| Footer: undo, redo, A/B, copy | ft-ab-b | ft-edit, ft-undo, ft-ab-b | yes |
| Footer: demo clip list, play, repeat, ⋯ menu | ft-demo-more, ft-demo-playing | ft-demo-clip, ft-demo-more, ft-demo-playing | yes (Render WAV not clicked) |
| Footer: BPM popover, TAP, metronome click | (disabled in REAPER) | ft-bpm, ft-tap, ft-metro-click | no: WebView side is host-locked |
| Footer: tool buttons | (opened, read as text) | ft-tuner, ft-midi, ft-rec, ft-setlists | opened only |
| Theme flyout | ft-theme | ft-theme | yes (App UI not switched) |
| Setlists panel: empty, assign, load, banks, pad count | ft-setlists, pads-assigned, pads-empty-click, pads-load, pads-addbank, pads-editbank1, pads-delbank, pads-4 | ft-setlists, pads-assigned, pads-empty-click, pads-load, pads-addbank, pads-editbank1, pads-delbank, pads-dd, pads-mode | yes |
| Play page at 1526x915 | play-main-1526 | play-main-1526 | yes (no extra findings; both show labelled NEW and PUBLISH) |

### Findings

#### 1. Header

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-01 | Extra | Minor | Wordmark "SOUNDSHED GUITAR" in capitals, no dot; only the settings cog at the right. | Green dot + "Soundshed Guitar" in title case; a search icon (Quick Jump, Ctrl K) left of the cog. On purpose per 2026-12-14 review. | pairs/main-top.png |
| A1-02 | Text | Minor | Tooltips: "Collapse controls", "Input levelling options", "Noise gate settings", "Output DSP status", "Choose a new preset configuration", "Save this preset as a new copy", "Load a random preset", "Back to previously loaded preset", "Forward to next loaded preset", "Sign in to Tone Sharing to publish" (signed out), "Extra preset functions", "Previous Preset", "Next Preset", "Toggle Favorite". Save on a factory preset: "Factory presets cannot be overwritten. Use Save As to keep your own copy." | "Hide controls", "Input levelling", "Gate settings", "Output status", "New preset", "Save as a new preset", "Random preset", "Back to previous preset", "Forward to next preset", "Publish Preset", "More preset actions"; the previous, next and favourite buttons have no tooltip and no accessible name; disabled Save on a factory preset only says "Save preset". | WebView titles read from the DOM; rune/tree-play-main.json |

#### 2. Control bar

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-03 | Extra | Moderate | Input levelling flyout with the Pickup Match feature off (the default): no tabs (the tab strip is in the DOM but hidden). | Shows tabs "Levelling" and "Pickup Match". New since the fixes. | pairs/in-level-menu.png, rn2/il-pm.png |
| A1-04 | Broken | Moderate | (no Pickup Match tab with the feature off) | The Pickup Match tab shows "Pickup Match is not available yet." and then the raw text key `data.features.pickupMatch.description` instead of a sentence, above a "Features" button. New since the fixes. | rn2/il-pm.png, rune/tree-il-pm.json |
| A1-05 | Text | Moderate | Title "INPUT LEVELLING", line "No active levelling"; row "No levelling" + "Use raw input without a global trim" with an "ACTIVE" tag at the right; row "Train Input Level" + "Open the training dialog and save a new profile" with a "TRAIN" tag. Opens flush with the left window edge. | Title "Levelling", "Peak -120.0 dBFS" at the right; row "No levelling (0.0 dB)" + the same sub-line, no ACTIVE tag; training is a full-width orange button "Train Input Level…" with no description. Opens under the meter button. | pairs/in-level-menu.png |
| A1-06 | Text | Minor | Input Level Training modal, 680 px wide: tile captions "Raw input before any trim", "Peak hold saved into this profile", "Applied globally before the chain"; status "Play your loudest picking or strumming to capture a training peak."; labels "Profile Name", "Description"; placeholders "Guitar X, Interface Gain at 0", "Single coils, bridge pickup, interface knob at 12 o'clock". | 500 px wide, smaller type: captions "Current raw hardware input", "Highest clean peak held", "Global trim toward target"; status "Waiting for signal — strum loudly to capture your raw peak level."; labels "GUITAR PROFILE NAME", "DESCRIPTION"; placeholders "Profile name (e.g. Strat Neck, Les Paul Bridge)…", "Optional notes (e.g. Interface gain at 10 o'clock)…". Title, intro text, tiles, Reset Peak Hold position and buttons now match. | pairs/cal-modal.png |
| A1-07 | Text | Minor | Input mode flyout title "INPUT MODE". In REAPER the list is empty (the engine supplies the modes; in a DAW only dual mono can be picked). | Title "INPUT ROUTING" with five modes (Mono In 1, Mono In 2, Mono 1+2, Stereo, Dual mono), each with a sub-line. Only the title is a finding; the list could not be compared (see "Could not reach or verify"). | wv/in-mode.png, rn2/in-mode.png |
| A1-08 | Layout | Major | Gate flyout is a vertical list, one row per control with the name left, a small knob, the value right: Threshold, Attack, Hold, Release, Mode (a switch reading "Gate"), Swell, heading ADVANCED, Hysteresis, Range, Stereo Link (switch reading "Linked"). Title "NOISE GATE" in capitals. 272 px wide, opens at the left edge. | Knob grid in a 340 px card: Mode is a "Gate / Swell" segmented control with a Swell knob at the right, then a row of four knobs, then ADVANCED with two knobs and a Stereo Link switch without the "Linked" text. Title "Noise Gate". The ADVANCED heading and the bottom "Reset to defaults" are now there. | pairs/gate-flyout.png |
| A1-09 | Text | Minor | Gate flyout values "1.0 ms", "50 ms", "800 ms", "4.0 dB", "-80 dB"; Learn hint "Mute the strings, then Learn."; while learning "Listening… keep the strings quiet". | "1.0ms", "50ms", "800ms", "4.0dB", "-80dB" (Threshold keeps the space: "-60 dB"); hint "Mute strings and click Learn"; while learning "Listening… 52% (mute strings)"; the on/off switch carries an "OFF"/"ON" caption. | pairs/gate-flyout.png, rune/tree-gate-learn-mid.json |
| A1-10 | Layout | Minor | Output status flyout: five tiles and the "+" tile in a 4-across grid (403 px wide); "+" is a small square tile. | Three tiles per row (356 px wide); the add control is a "+ Add" drop-down the size of a tile. Title "OUTPUT" and "0 smp (0.00 ms)" now match. | wv/out-status.png, rn2/out-status.png |
| A1-11 | Text | Minor | Output status: silent level tiles read "-120.0 dBFS"; add-menu group headings "LEVELS", "LOUDNESS", "DSP". | Silent level tiles read "-∞ dB"; headings "LEVEL", "LOUDNESS", "ENGINE & LATENCY". | wv/out-status-add.png, rn2/out-status-add.png |
| A1-12 | Text | Minor | Global EQ: switch caption "ENABLED"; band names "LOW MID", "HIGH MID"; values "+0.0 dB", "100 Hz", "400 Hz", "2.00k Hz", "8.00k Hz". | Switch caption "OFF"/"ON"; "LOW-MID", "HIGH-MID"; "+0.0dB", "100Hz", "400Hz", "2.0kHz", "8.0kHz". | pairs/eq-modal.png |
| A1-13 | Extra | Minor | Global EQ plot has no axis text and no "Reset Flat". | Frequency labels under the plot (50Hz … 10k), letters in the band handles (L, LM, HM, H), "Reset Flat" button. Reset Flat is on purpose per 2026-12-14 review. | pairs/eq-modal.png |
| A1-14 | Text | Minor | Mute button tooltip turns to "Unmute output" when muted. | Still "Mute output" when muted. | pairs/switches.png |
| A1-15 | Broken | Minor | One wheel notch down from +0.0 dB shows "-0.1 dB". | One wheel notch down shows "-0.0 dB" (a negative zero); a notch up returns to "+0.0 dB". The step is smaller than the display resolution. | rn2/knob-wheel.png, rune/tree-knob-wheel.json |
| A1-16 | Behaviour | Minor | Dragging the IN knob 40 px up gives +4.0 dB. Double-click on the value text opens the inline editor. | 40 px up gives +5.3 dB. A single click on the value opens the editor. | wv/knob-drag.png, rn2/knob-drag.png, rn2/knob-valclick.png |
| A1-17 | Extra | Minor | Right-click on IN: menu "Input Level" with "MIDI Learn…" and "MIDI Learn for this preset…". Same on OUT ("Output Level"). | Menu "Global · Input Trim" / "Global · Output Trim" with "MIDI Learn (Global)…", "MIDI Learn (This Preset)…", and two more items: "MIDI Learn Toggle / Latch…", "Open MIDI Mappings…". | wv/knob-rclick.png, rn2/knob-rclick.png, rn2/kr-out.png |

Checked and the same on both sides: collapsed bar ("CONTROLS" strip), gate / EQ / doubler switches and their lit look, muted icon, double-click reset on knobs, no right-click menu on Transpose, Gate threshold, Doubler, switches and mute, Reset to defaults in the gate flyout, removing and re-adding an output tile, add-menu items (RMS avg, Headroom avg, Momentary, Short-term, Integrated, Processing avg).

#### 3. Preset toolbar

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-18 | Broken | Major | Save As from a factory preset that sits in a factory folder: SAVE FOLDER shows "High Gain Rhythm" and the copy is stored there (folder count goes up, the row shows the folder path). | SAVE FOLDER shows "High Gain Rhythm" but the copy is stored at the root: "High Gain Rhythm" stays at 5, the new row has no folder path, and Edit on it shows "All Presets (Root)". | rn2/saveas-factory.png, rn2/after-saveas.png, rune/tree-after-saveas2.json |
| A1-19 | Broken | Moderate | After Save As the name pill badge reads "User". | The badge still reads "Factory" on the new user copy (the chooser row for the same preset says "User"). | rn2/after-saveas.png (pill "A1 Third Factory") |
| A1-20 | Behaviour | Moderate | Previous / next arrows step through the same alphabetical list the chooser shows (Big Metal Rhythm, then Black Album). | The arrows step through user presets first (A1 Copy, A1 Second, A1 Third, Black Album user copy…), then factory presets in pack order, and wrap: from the factory "Black Album (Full Rig)" next goes to "Space" and previous to "Lead 1"; previous from "A1 Copy" goes to "Convoluted Acoustic Sim". The chooser list is alphabetical, so the arrows do not match what the user sees. | rune/tree-sel-next.json, tree-sel-prev.json, tree-nx1..nx3.json, tree-pv1.json; WebView values read from the page |
| A1-21 | Behaviour | Moderate | Publish while signed out goes to the TONES page and opens "Account" (Signed out, EMAIL, ONE-TIME CODE, Send Code). | Stays on PLAY and opens "Sign In to Tone Sharing" (one sentence, an email field, Cancel, Send Sign-In Code); no one-time-code field at this step. | pairs/dialogs.png (top row) |
| A1-22 | Behaviour | Moderate | New → Empty Preset / Basic Signal Chain shows the toast "Preset created: New Preset" and stores a "New Preset" user preset in the library at once. | No toast, nothing stored until Save. After Basic Signal Chain the selected node is Neural FX (WebView: Neural Amp). | wv/new-empty.png, rn2/new-empty.png, rn2/new-basic.png |
| A1-23 | Behaviour | Moderate | Unsaved-changes prompt: "Discard unsaved changes?" with Cancel and OK. | '"<name>" has unsaved changes. Do you want to save them before switching presets?' with Cancel, Discard and Save (Save As… on a factory preset). An extra way out, different question. | pairs/dialogs.png (bottom row) |
| A1-24 | Extra | Moderate | ⋯ menu: Save As, Export preset, Import preset, Delete preset. Text only. | Save As…, Duplicate Preset, Preset Details…, Add to Multi-Rig Mixer, Export preset..., Import preset..., Delete Preset, each with an icon, two dividers. Three items WebView does not have. | pairs/tb-menus.png |
| A1-25 | Extra | Minor | New menu items are titles only. | Each has a second line ("Clean input → output chain", "Starter amp & cabinet rig"). | pairs/tb-menus.png |
| A1-26 | Layout | Moderate | Save Preset As: card sized to its content; tag chips in one line of eight and one of four; Input Peak Level box has two rows with the values at the right ("-120.0 dBFS", "—") and an enabled "Apply Current"; the name field is focused with its text selected. | Card is a fixed 720 px tall with an empty band above the buttons; tag chips wrap four to a row in the left half; peak box reads "Raw Input Peak (10s): —" / "Designed Input Peak: —" with "Apply Current" disabled; the name field is not focused. Description is now multi-line. | pairs/saveas.png |
| A1-27 | Extra | Minor | Save Preset As has no custom tag field, no tag counter and no folder creation; the folder list is a native select. | "1 selected" counter, "Add custom tag (Enter)…" field with "Add Tag", and the folder drop-down has "All Presets (Root)" plus a "New Folder Name" / "Add" row. Advanced tab has an extra "Measure Level" button. | pairs/saveas.png, rn2/saveas-folder.png, rn2/saveas-adv.png |
| A1-28 | Text | Minor | Description placeholder "Optional description…"; Advanced heading "Preset JSON (read-only)", result "No issues found."; save toast "Preset saved: <name>". | "Optional tone notes…"; "PRESET VALIDATION & JSON", "Preset JSON is valid."; toast "Preset saved" without the name. | wv/saveas-adv.png, rn2/saveas-adv.png, rune/tree-tb-save.json |
| A1-29 | Behaviour | Minor | Empty name: the save button stays enabled; pressing it shows the toast "Error: Preset name is required". | The save button is disabled while the name is empty; no message. | wv/saveas-empty.png, rn2/saveas-empty1.png |
| A1-30 | Text | Minor | Delete confirmation: "Delete preset" / 'Are you sure you want to delete "A1 Copy"?' / Cancel, OK (both buttons orange). | "Delete Preset?" / 'Permanently delete "A1 Copy"? This cannot be undone.' / Cancel (grey), Delete (red outline). | pairs/dialogs.png (middle row) |

Checked and the same on both sides: Edit opens the same dialog titled "Overwrite Preset"; Edit and Save are disabled on a factory preset; Save on a user preset shows a toast; Back / Forward enable and move through the load history; the favourite heart toggles without a toast; the "New" and "• Unsaved" badges; a duplicate name is accepted by Save As. Delete was cancelled on both sides.

#### 4. Preset selector row and chooser

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-31 | Behaviour | Moderate | The chooser stays open after a preset (or a saved Multi-Rig) is clicked, so several can be auditioned; Escape closes it. | The chooser closes on every pick. | wv/ch-pick.png, rune/tree-ch-pick.json, rune/tree-mr-load.json |
| A1-32 | Behaviour | Moderate | Tag chips match saved tags only: "lead" gives 0 rows, "rhythm" 2. | "lead" gives 3 factory presets, "rhythm" 9 rows (factory presets included). A "Clear" chip appears while a tag is active (WebView has none). | wv/ch-tag.png, rn2/ch-tag.png, rn2/ch-tag-rhythm.png |
| A1-33 | Layout | Moderate | Rows are tall cards: name, category badge, folder path, the preset's tag chips, description, then "Not Rated" / "4/5" and stars on a bottom line; the loaded row has an orange outline. No heart in rows. | Compact two-line rows: no tag chips and no description; a heart button in every row (extra); rating label "Your rating" instead of "4/5"; the loaded row is only slightly lighter. | pairs/chooser.png |
| A1-34 | Text | Minor | The row badge shows the preset's category ("Factory" on a user copy of a factory preset). | The row badge shows the source ("User"). | pairs/chooser.png (row "A1 Copy") |
| A1-35 | Broken | Moderate | Folder rename: type the new name in the folder field, press the rename icon, confirm 'Rename folder "A1F" to "A1G"?'. | Pencil on a user folder opens a prompt 'Enter a new name for "A1F":' whose field is drawn focused and pre-filled, but typing and Enter go nowhere until the field is clicked (focus stays on the pencil button; the field is not in the accessibility tree). After a click it works. | pairs/rn-ch-rename.png, rune/tree-fren1.json, rune/tree-fren2.json |
| A1-36 | Layout | Minor | Folder tools are three icons in the toolbar (create, rename, delete) acting on the selected folder; they also act on factory folders (delete asks 'Delete folder "…" and all subfolders?'). Export all is an icon at the top right. | Only "+" in the toolbar; rename and delete are icons on each user folder row; factory folders have neither. "Export All" is a button at the bottom left. | pairs/chooser.png, rn2/ch-folder-idle.png |
| A1-37 | Text | Minor | Toasts "Folder created: A1F", "Folder deleted: A1F"; delete text 'Delete folder "A1F" and all subfolders?' / OK; empty list "No presets match your current search or folder."; the popover shrinks when the list is short. | No toast on create or delete; "Delete Folder?" / 'Delete folder "A1F"? Presets inside will remain in All Presets.' / Delete; "No matching presets"; fixed height. | wv/ch-folder-new.png, wv/ch-folder-delete.png, rn2/ch-folder-delete.png, rn2/ch-empty.png |
| A1-38 | Layout | Moderate | Preset Details: card sized to its content; tiles Folder, Effects, Scenes; dark header with a green top line. | Card is a fixed 740 px tall with a large empty area; a Rating tile ("★★★★☆ (4/5)") that WebView does not have; a scroll bar with arrow buttons under the chain although the chain fits; orange header tint. | pairs/details.png |
| A1-39 | Text | Minor | Preset Details counts 6 effects for Input, Gate, TS9, Amp, Doubler, Output, and lists each model once per scene (two scenes, so every line twice). | Counts 4 effects for the same chain; lists each model once. | pairs/details.png |
| A1-40 | Layout | Moderate | Multi-Rig tab rows: name, "N presets", ×, the preset names, description and tags; clicking the row loads it. | Rows show the name, a "Load" button and a bin only. Empty text (first pass, not re-checked: the sandbox now has a saved mix) said "Click '+ Mix' on any preset" while the button is labelled "+ Mixer". | wv/ch-multirig.png, rn2/ch-multirig.png |

Checked and the same on both sides: search ("metal" gives one row), All / User / Factory source filter, folder create and delete, star rating in a row, Details opens from a row and closes the chooser, "+ Mixer" / "In Mixer", Recents and Favourites entries. Neither side has a sort control. Folder rename and delete icons no longer show on factory folders in Rune.

#### 5. Multi-Rig mixer

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-41 | Layout | Major | Rig tabs are underlined text tabs with "⚖ Mix" at the far right. The Mix view hides the scene bar and the add button, and shows one compact row: per rig MIX, PAN, MUTE and SOLO switches and a labelled INPUT select ("All Inputs"); Master at the far right with save and delete icons. | Tabs are chips with "Mix" straight after the rigs. The Mix view keeps the scene bar and the "+" button, and shows boxed cards: MIX, PAN, "M" / "S" buttons, an unlabelled "All" drop-down; a Master card next to the rigs with an orange "Save Mix" button. About twice as tall. | pairs/mixer.png |
| A1-42 | Behaviour | Major | Save (new mix) opens the modal "Save Multi-Rig Mix": Title (placeholder "My Live Mix"), Description, tag chips, Cancel / Save Mix; toast 'Multi-Rig "A1 Mix" saved.'. | Save Mix opens the preset chooser on its Multi-Rig tab with an inline name field pre-filled "Multi-Rig Mix", "Description (optional)…", "Tags (comma sep)…" as free text and "Save Current Mix". No dedicated modal, no tag chips. | pairs/mixer.png (bottom row) |

Checked and the same on both sides: adding a preset from the chooser makes two tabs plus Mix; removing a rig tab asks nothing; saving a loaded mix again saves in place without a dialog (Rune no longer makes a duplicate).

#### 6. Scene bar

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-43 | Layout | Minor | A preset with one scene shows no scene chip, only a "+ Scene" button. | Shows a "Scene 1" chip and a "+" button. | wv/new-empty.png, rn2/new-empty.png |
| A1-44 | Text | Minor | Remove scene dialog: title "Remove scene", button "Remove". | Title "Delete Scene?", button "Delete scene" (same message text). | wv/scene-remove.png, rn2/scene-remove.png |
| A1-45 | Extra | Minor | Right-click on a scene chip does nothing. | Opens a MIDI learn menu titled "Scene 1 (Rhythm)" with four items. | rn2/scene-rclick.png |

Checked and the same on both sides: select a scene, "+" adds "Scene 3" at once and marks the preset unsaved, double-click renames in place, drag reorders, × asks before removing.

#### 7. Signal chain and FX Library

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-46 | Layout | Major | "Add FX…" opens the FX Library as a panel docked under the chain ("FX LIBRARY", hint "Drag an effect into the signal chain, or drag effects in the chain to move them."); effects are dragged into the chain and the chain stays in view. | Opens a centred modal "FX Library — Add Effect" over the chain; a click adds the effect at the end and closes it. No drag into the chain. (Open item 13 of the 2026-12-14 review, not on purpose.) | wv/fxlib.png, rn2/fxlib.png |
| A1-47 | Behaviour | Moderate | "+" between two nodes opens a small flyout "ADD EFFECT" anchored at the "+"; a click inserts there. | Opens the same centred modal, titled "FX Library — Insert Effect". | wv/plus-click.png, rn2/plus-click.png |
| A1-48 | Extra | Moderate | Equalizers lists 2 effects with the Pickup Match feature off. | Equalizers lists 3: "Pickup Match" is offered although the feature is off. | WebView list read as text (category counts in wv/fxlib.png), rn2/fxlib-eq.png |
| A1-49 | Missing | Moderate | Utility lists 4 effects including "Plugin Host". | Utility lists 3 (Gain, Signal Analyzer, Splitter); no Plugin Host. May depend on the host; see "Could not reach or verify". | WebView list read as text (category counts in wv/fxlib.png), rn2/fxlib-ut.png |
| A1-50 | Behaviour | Minor | Search "rev" also returns the 3 composite effects that contain a reverb. | Search matches effect names only (11 reverbs). | wv/fxlib-search.png, rn2/fxlib-search.png |
| A1-51 | Extra | Minor | Categories start at Favourites, Recent, Amplifiers; favourite stars show on hover; composites carry their sub-type ("Channel Strip") and a box mark. | An extra "All Effects 57" category; stars always shown; category tag in capitals on each card; composites tagged "COMPOSITE". | wv/fxlib.png, rn2/fxlib.png, rn2/fxlib-composite.png |
| A1-52 | Visual | Moderate | Node status dot (bottom right of each card) is green when the effect is on, grey when bypassed. | The dot is grey on every node, on or bypassed. | pairs/main-top.png, pairs/chain-ops.png |
| A1-53 | Layout | Moderate | A parallel split draws two thin lanes inline between Splitter and Mixer; the chain keeps its height and stays on one row at 1280. | Each branch is an 88x80 box stacked above the other, so the strip is about 2.5 times as tall and Output wraps to a second row at 1280. | pairs/chain-ops.png (rows 3 and 4) |
| A1-54 | Extra | Moderate | Right-click on a node or on "+" does nothing. A split is made by adding the Splitter effect. | Right-click on a node opens a menu (Bypass effect, Move earlier, Move later, Split Parallel After, Rename Effect…, Replace Effect…, Remove effect). Right-click on "+" makes a parallel split at once, with no menu and no confirmation. The Mixer node has a "Collapse parallel split" ×. | rn2/chain-node-rclick.png, rn2/plus-rclick.png, rn2/ctx-split.png, rn2/ctx-replace.png |
| A1-55 | Behaviour | Moderate | The handle between chain and panel snaps between two heights: drag up for compact tiles, drag down or double-click for full. | The handle drags freely to any height (120 px down made the strip 238 px tall with empty space); double-click goes to the compact height, not to full. | wv/split-up.png, wv/split-dbl.png, rn2/split-drag.png, rn2/split-restore.png |
| A1-56 | Visual | Minor | Hover controls on a node: × and a speaker icon; a bypassed node shows an "OFF" tag under the speaker (top right). | × and a green power icon; "OFF" tag at the bottom left. The Neural FX card has an orange-brown outline like an amp (WebView: neutral grey). | pairs/chain-ops.png |
| A1-57 | Text | Minor | Add menu: "Add FX…", "Add Scene…"; it opens above the round button. | "Add FX…", "Add scene"; it opens below the button. | wv/chain-addmenu.png, rn2/chain-addmenu.png |

Checked and the same on both sides: select a node, bypass from the hover control, remove without a confirmation, drag a node to reorder, an added effect is selected and marks the preset unsaved, collapse to a "SIGNAL CHAIN" strip and back, wrap toggle, favourites in the FX Library, empty search text "No effects match your search". Per-effect icons and artwork, green A2 tags, hover-only × and bypass, and the plain wrap toggle now match.

#### 8. Footer

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-58 | Layout | Moderate | Theme flyout: theme cards three to a row, tall previews (8 themes in 3 rows), the current theme marked with a tick after its name; then an APP UI row ("Standard", "Native (Nano) BETA") with a paragraph of help. | Theme cards four to a row, short previews (2 rows); a LAYOUT row (Auto, Full, Compact) instead. The LAYOUT row is on purpose per 2026-12-14 review; the APP UI row belongs to the plugin host and is absent in the headless standalone run (host difference, not switched). The grid shape is the finding. | pairs/ft-theme.png |
| A1-59 | Behaviour | Moderate | Record riff opens "New Riff" already armed: "● REC" tag, status "Armed · 120.0 BPM · count-in active · waiting for signal…", Stop and play buttons, Main / Advanced tabs, Cancel / Save Take. | Opens "Record New Riff" idle, with a different control set (−5 / +5 BPM, count-in, Click, Metronome, 4/4, Repeat, Crop Audio, Reset Trim). The modal itself belongs to the riff capture review; noted here because the footer button behaves differently. | wv/ft-rec.png, rn2/ft-rec.png |
| A1-60 | Extra | Minor | BPM panel (from the markup; it cannot be opened in REAPER, see below): a BPM number field and a 30–300 slider. | "TEMPO" heading with the value, slider with 30 / 300 end labels, buttons −10, −1, +1, +10, a field with "Set", and "Metronome Settings…". | core/ui/ui-components/footer-bar.html lines 83-88, rn2/ft-bpm.png |
| A1-61 | Text | Minor | Undo tooltip names the edit: "Undo Remove Noise Gate (Ctrl+Z)"; redo "Redo Chain edit (Ctrl+Shift+Z)" / "Nothing to redo (Ctrl+Shift+Z)"; A and B tooltips "Chain A — 3 edits"; copy toast "Chain A copied to B". | "Undo signal chain change Ctrl Z", "Redo signal chain change Ctrl Y" (a different redo shortcut is shown); one tooltip "Compare A/B chain slots" for both A and B; toast "Copied A → B". | WebView titles read from the DOM, rune/tree-ft-undo.json, rune/tree-ft-ab-b.json |
| A1-62 | Text | Minor | Demo ⋯ menu: heading "RATE", rate list, "Render WAV". | Heading "RENDER SAMPLE RATE", rate drop-down, "Render WAV…". | wv/ft-demo-more.png, rn2/ft-demo-more.png |

Checked and the same on both sides: undo and redo of a chain edit, A / B slots, copy (button flips to "Copy chain B to A" on B), the seven demo clips, play turning into stop, repeat, Setlists / Tuner / MIDI & automation buttons each open their panel or modal, Theme zoom list. Rune also has a Looper button (standalone only, host difference).

#### 9. Performance pads / Setlists

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-63 | Missing | Minor | Saving the current preset to a pad shows the toast "Path saved: Pad 2: <preset>"; clicking an empty pad shows "Empty path: Assign a preset to this setlist slot first." | No toast in either case; an empty pad click does nothing visible. | wv/pads-assigned.png, wv/pads-empty-click.png, rune/tree-pads-assigned.json, rune/tree-pads-empty-click.json |
| A1-64 | Visual | Minor | Pad titles about 19 px, a round amber-tinted save button, pads about 95 px tall. | Pad titles about 15 px, a square dark save button, pads 135 px tall (the panel fills the height). | pairs/ft-setlists.png |
| A1-65 | Text | Minor | Delete bank: "Delete setlist" / 'Delete "Bank 2"?' / Cancel, OK. | "Delete Setlist Bank?" / "Delete bank 'Bank 2' and its pad assignments?" / Cancel, Delete. | wv/pads-delbank.png, rn2/pads-delbank.png |

Checked and the same on both sides: empty panel (Bank 1, "No paths assigned", eight "Empty Path / ASSIGN IN SETLIST" pads), "Setlist" is the only mode button on both, save to a pad ("TAP TO LOAD", "2 of 2 paths visible"), tap to load, Add bank (inline name field with Save / Cancel / Delete), Edit bank, delete bank with confirmation, PADS 4 / 6 / 8, First / Last bank buttons.

#### 10. Toasts, tooltips, empty states

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A1-66 | Extra | Minor | Toasts are a plain pill above the footer. | Toasts carry a "Dismiss notification" × button. | wv/play-main-1526.png (toast "Riff capture cancelled"), rn2/ft-ab-b.png |
| A1-67 | Text | Minor | No drag-hint tooltip was seen on the control bar knobs. | Every control bar knob shows "IN: +0.0 dB (Drag · Shift=fine · Double-click=reset)". | rn2/knob-rclick2.png |

Missing toasts are listed where they occur (A1-22, A1-37, A1-63); tooltip wording is in A1-02 and A1-61; empty-state texts in A1-37 and A1-40.

### Claims in docs/reviews/rune-webview-audit-2026-12-19.md checked for this area

| Audit item | Claimed in its Resolution Summary | Result on `8064febb` | Evidence |
|---|---|---|---|
| 1.1 Idle OUT meter reads -35 dB | not claimed | Not fixed in snapshot runs: the non-realtime capture still reads "-35 dB" with a lit bar; with the engine running it reads "-∞ dB". Looks like a first-frames artefact, not counted as a finding. | rn2/play-main.png, rn2/switches-on.png |
| 1.2 Header wordmark and search icon | not claimed | Unchanged; on purpose (A1-01). | pairs/main-top.png |
| 1.3 Input Levelling flyout | "aligned (Levelling / Pickup Match)" | Partly, and wrong way round: WebView hides the tabs while the feature is off, so the new tabs are an extra (A1-03) and the Pickup Match tab shows a raw text key (A1-04). The sub-line is back; title and train row still differ (A1-05). | pairs/in-level-menu.png, rn2/il-pm.png |
| 1.4 Gate Settings flyout | "ADVANCED + Reset to defaults" | Partly: both were added; the knob-grid layout, segmented mode and value formats remain (A1-08, A1-09). | pairs/gate-flyout.png |
| 1.5 Output Status flyout | "aligned" | Partly: title, sample count and the removed "OK" tag are fixed; three-across grid and "+ Add" drop-down remain (A1-10, A1-11). | rn2/out-status.png |
| 1.6 Preset ⋯ menu | not claimed | Not fixed (A1-24). Note: the audit's WebView list is wrong for the wide layout; Back / Forward are toolbar buttons there. | pairs/tb-menus.png |
| 1.7 MIDI Learn addresses | not claimed | Fixed as far as the UI shows: menus are titled "Global · Input Trim" / "Global · Output Trim"; Gate threshold has no menu any more. | rn2/knob-rclick.png, rn2/kr-out.png, rn2/kr-gate.png |
| 4.2 Theme flyout grid | not claimed | Not fixed (A1-58). | pairs/ft-theme.png |
| 4.3 BPM popover slider | "BPM popover slider" | Fixed: slider present. Step buttons, Set and Metronome Settings remain as extras (A1-60). | rn2/ft-bpm.png |
| 4.4 Preset chooser | "natural sorting & hover-only user folder actions" | Fixed for folder icons (none on factory folders, hover-only on user folders) and list order; Export All is enabled. Not fixed: the chooser still closes on pick (A1-31). | pairs/chooser.png, pairs/rn-ch-rename.png |
| 5.1 Per-effect icons and artwork | "fixed effects_by_guid" | Fixed. | pairs/main-top.png |
| 5.2 × / power always shown on the selected node | "hover-only" | Fixed. | pairs/main-top.png, pairs/chain-ops.png |
| 5.3 FX Library as a centred modal | not claimed | Not fixed (A1-46). | rn2/fxlib.png |
| 5.4 Collapse chevron and orange wrap toggle | "restored" | Wrap toggle fixed. The chevron is not a difference: WebView has the same "Collapse signal chain" chevron. | pairs/main-top.png |
| 5.5 Split chain clipping, Save Mix duplicates | "Save Mix preserving id" | Save Mix fixed (saving a loaded mix keeps one entry). Split layout still much taller than WebView (A1-53); no clipped row seen at 1280x820. | rune/tree-mr-count.json, pairs/chain-ops.png |
| 9.1 Setlist pad styling | not claimed | Not fixed (A1-64). | pairs/ft-setlists.png |
| 11.4 Global EQ HIGH band clipped | "fixed Global EQ 4th band clipping" | Fixed; the "EQ CURVE ±12 dB" and "PARAMETRIC EQ" headings are there too. | pairs/eq-modal.png |
| 11.9 Preset Details duplicates | "deduplicated resources across scenes" | Done in Rune, but WebView itself lists each model once per scene, so the two now differ the other way (A1-39). Icons fixed. | pairs/details.png |
| 11.10 Input Level Training | "aligned" | Mostly fixed: title, intro, captions, status row, labelled fields, multi-line description. Wording of captions, status, labels and placeholders still differs (A1-06). Saving was not tested (no training run). | pairs/cal-modal.png |
| 11.14 Save Preset As | "Save Preset" in the commit title | Partly: multi-line description and two-line peak read-out done; custom tag field, half-width tags and the tall card remain (A1-26, A1-27). | pairs/saveas.png |
| 11.15 Disabled Sign-In button contrast | "disabled button parity" | Looks readable now (grey text on a dim brown fill). | pairs/dialogs.png |

### Fixed since the first pass

Old shot = `D:\t\rr\a1\rn\` (at `2cdc533f`), new shot = `D:\t\rr\a1\rn2\` (at `8064febb`).

- Global EQ: HIGH band no longer cut off; shape drop-down and Q knob in reach; curve and section headings added. rn/eq-modal.png → rn2/eq-modal.png
- Chain nodes show their own icons and artwork (gate icon, TS9 thumbnail). rn/play-main.png → rn2/play-main.png
- A2 tags are green, not orange. rn/play-main.png → rn2/play-main.png
- × and bypass on a node show on hover only. rn/play-main.png → rn2/play-main.png, rn2/chain-hover.png
- Wrap toggle is a plain icon, not an orange box. rn/play-main.png → rn2/play-main.png
- Input Level Training: title "Input Level Training", full intro text, captions under the three tiles, status row with Reset Peak Hold, labelled name and multi-line description. rn/cal-modal.png → rn2/cal-modal.png
- Input levelling flyout: the "Use raw input without a global trim" sub-line is back. rn/in-level-menu.png → rn2/in-level-menu.png
- Gate flyout: ADVANCED heading and bottom "Reset to defaults". rn/gate-flyout.png → rn2/gate-flyout.png
- Output status: title "OUTPUT", no "OK" tag, latency "0 smp (0.00 ms)". rn/out-status.png → rn2/out-status.png
- Gate threshold knob no longer offers a MIDI learn menu (WebView has none with the gate off). rn/kr-gate.png → rn2/kr-gate.png
- Save Preset As: Description is multi-line; peak read-out on two lines. rn/saveas.png → rn2/saveas.png
- Chooser: rename and delete icons no longer sit permanently on every folder. rn/chooser.png → rn2/chooser.png
- Input node panel is titled "Input / UTILITY · INPUT" (was "Input Stage"). rn/new-empty.png → rn2/new-empty.png

### New since the fixes

- A1-03: "Levelling / Pickup Match" tabs now show while the Pickup Match feature is off; WebView hides them. rn2/in-level-menu.png
- A1-04: the new Pickup Match tab shows the raw key `data.features.pickupMatch.description`. rn2/il-pm.png
- A1-36 (part): factory folders can no longer be renamed or deleted from the chooser; WebView still offers both.
- A1-39 (part): Preset Details now lists each model once, WebView lists it once per scene.

Still present from the first pass (not touched by the fixes): A1-18, A1-19, A1-15, A1-21 to A1-24, A1-31 to A1-35, A1-40 to A1-42, A1-46 to A1-51, A1-54.

### Could not reach or verify

- Input mode list: in REAPER the WebView flyout is empty (the engine supplies the modes), so Rune's five modes could not be compared.
- BPM panel, metronome click toggle and TAP: in REAPER the WebView BPM button and the click toggle are disabled and TAP changes nothing (host tempo). Rune was operated (TAP x3 gave 60.1 BPM, click toggle turns to "Stop metronome"); the BPM panel was compared against the WebView markup only.
- Theme flyout APP UI row: left alone as instructed. It shows only in the plugin host; the Rune headless run is standalone.
- Gate Learn result: WebView in REAPER ends with "No audio reached the gate. Is the audio device running?"; Rune with its engine running ends with "Noise floor -140 dB · Threshold -80 dB" and turns the gate on. The hosts differ, so only the listening text was compared (A1-09).
- Random: in scripted Rune runs Random always gave the same chain (A1 Copy → Lead 1 → Black Album → Lead 1) across separate launches. WebView gave different presets each time. The headless runs may use a fixed clock, so this is not reported as a finding; worth one manual check.
- Default wrap state: WebView starts with the chain on one line, Rune starts wrapped. The WebView sandbox profile is not a fresh one, so the default could not be established.
- Plugin Host in the FX Library (A1-49) may depend on the host build.
- Export preset, Import preset, Export All, Render WAV: they open native file dialogs; not clicked on either side.
- Dragging an effect from the WebView docked FX Library into the chain was not driven (pointer drags from the library did not register over the debug port); effects were added through the "+" flyout instead.
- Input training was opened and not run; Publish stopped at the sign-in modal; no sign-in.
- Rune "Rename Effect…" from the node menu: no editor could be identified in the dump (rn2/ctx-rename.png); not compared, WebView has no such menu.
- Active pad label: Rune shows "CURRENT" on the loaded pad; the WebView text of the loaded pad was not read at that moment.
- WebView Multi-Rig tab holds two older entries ("Sasdfsdfsdfg sadfsdfg", "Trouble") from the copied sandbox profile; they show preset ids instead of names. Data, not a UI difference.
- Tooltip texts on the WebView side were read from `title` attributes, not from drawn tooltips.
- First pass (`2cdc533f`): one Rune run ended with exit code 0xC0000409 (bypass under the realtime engine). Not seen in about 190 runs on `8064febb`.
- Compact and phone layouts were not part of this area.

## 2. Effect panel shell, model and IR effects, resource picker, blends and designers

Rune build reviewed: `8064febb`. WebView is the reference (core/ui unchanged since the first pass). Window 1280x820 unless a shot name or note says otherwise.

Shots: WebView `D:\t\rr\a2\wv\<name>.png`; Rune on this build `D:\t\rr\a2\rn2\<name>.png`; Rune first pass (`2cdc533f`) `D:\t\rr\a2\rn\<name>.png`; stacked pairs (WebView on top) `D:\t\rr\a2\cmp2\<name>.png` (first-pass pairs in `cmp\`).

### Coverage

| Screen / modal | WebView shot | Rune shot (rn2) | Compared |
|---|---|---|---|
| Effect shell, NAM amp node (default, 1280 and 1526 wide) | test0, s20-shell-1526 | s01-default, s20-shell-1526 | yes, pair cmp2/s01-default |
| Shell with Effect Layout Editor on (layout buttons) | s30-shell-features-on | s01-default | yes, cmp2/s19-30 |
| Rename (pencil), Enter / Escape / click away | s02-rename | s02-rename, k01-rename-enter, k01e-rename-click-enter, k01f-rename-click-esc, k02-rename-esc | yes, operated |
| DSP status drawer, add menu, remove tile | s03-dsp, s03b-dsp-add | s03-dsp, s03b-dsp-add | yes, operated |
| Presets flyout, effect with no factory presets (NAM) | s04-presets, s16-presets-save-empty | s04-presets | yes |
| Presets flyout, Noise Gate: list, pick, save, reopen, delete confirm, overwrite confirm | s15-presets-gate, s16a/s16b, s17-presets-delete-confirm, s18-presets-overwrite-confirm | s15-presets-gate, s15c-presets-gate-pick, s16-presets-save-empty, s16b-presets-saved, s16c-presets-reopen, s16d-presets-reopen-wait, s17-…, s18-… | yes, operated, cmp2/s16-18 |
| On / bypass toggle and preset dirty state | s09-bypassed | s09-bypassed, s09b-knob-dirty | yes, operated |
| Channel selector (setting on) | s19-channel-mode | s19-channel-mode, s19b-channel-menu | yes, operated |
| Main / Advanced tabs | s06-advanced | s06-advanced | yes |
| Knob: double-click reset, value edit, right-click menu | s07-knob-rclick, s10-knob-valedit | s07-knob-rclick, s10a-knob-dbl, s10c-knob-valclick | yes, operated |
| Input and Output node panels | s11-input-node, s12-output-node | same names | yes |
| Nothing selected | s13-none-selected | (first pass only) | neither UI can deselect a node; no finding |
| Neural FX (NAM) | s14-neural-fx, s14b-neural-fx-adv | s14-neural-fx | yes |
| NAM model slot: next/prev, cleared slot | s21-model-next, s22-model-cleared | same names | yes, operated |
| Resource picker (amp model slot): Library tab, rails, pack, rows | p01-picker-library, p02-picker-pack-open, p10-picker-pack-details | p01-picker-library, p02-picker-pack-open, p16c-picker-library-rail | yes, pair cmp2/p01-picker-library |
| Picker menus: category, tags, sort, filters, tools | p03 … p07 | p03-picker-kind, p04-picker-tags, p05-picker-sort, p06-picker-filters, p07-picker-tools | yes, each opened |
| Picker row: details, row menu, edit | p08-picker-row-info, p09-picker-row-menu, p11-picker-edit | same names | yes, cmp2/p08-09 |
| Picker select, step next, OK, double-click, Cancel, Escape | p12, p13, p25-picker-after-ok | p12-picker-row-selected, p13-picker-step-next, p25-picker-after-ok, p25b-picker-dbl, p25c-picker-cancel | yes, operated (all pass) |
| Picker rails and empty states, search | p14-picker-fav-empty, p15-picker-folders-empty, p16-picker-all, p24-picker-search | same names, p24b-picker-nomatch | yes |
| Picker Tone 3000 tab: Browse, expanded tone, Favourites (signed out) | p20-picker-t3k, p21-picker-t3k-expanded, p22-picker-t3k-audio, p23-picker-t3k-favs, p20r-picker-t3k-recheck | p20-picker-t3k, p21-picker-t3k-expanded, p23-picker-t3k-favs | yes, cmp2/p21-23; nothing downloaded, no sign-in |
| IR Cabinet, empty slots (with the full-rig note) | c01-ircab-added, c02-ircab-tall, c01r-ircab-fullrig-note | c01-ircab-added, c02-ircab-tall | yes, cmp2/c01r |
| IR picker (cab slot) | c04-ir-picker, c05-ir-picker-open | c04-ir-picker | yes, cmp2/c04-11 |
| IR Cabinet, IR A loaded (single-IR response) | c06-ircab-a-loaded | c06-ircab-a-loaded | yes, pair cmp2/c06-ircab-a-loaded |
| IR Cabinet, A and B loaded, alignment section | c07-ircab-ab-loaded | c07-ircab-ab-loaded | yes, pair cmp2/c07-ircab-ab-loaded |
| IR list drawer | c08-ircab-slot-list | c08-ircab-slot-list | yes, opened |
| IR Cabinet Advanced tab | c09-ircab-adv | c09-ircab-adv | yes (same parameters) |
| Auto Align | c10-ircab-autoalign | c10-ircab-autoalign | yes, operated (both land on -0.22 ms, Match +95%) |
| L/R Split, Mics, invert | c11-ircab-mics-lr | c11-ircab-mics-lr | yes, operated (same states and advisory text) |
| Simple Cabinet: Main, Advanced | c12-simplecab, c13-simplecab-adv | same names | yes, pair cmp2/c12-simplecab |
| Simple Cabinet: Match an IR picker, matched result, Export as IR | c14-simplecab-match-picker, c15-simplecab-matched, c16-simplecab-exported | same names | yes, operated |
| Convolution Reverb (IR reverb) and its picker | c20-convrev, c21-convrev-picker | same names | yes, pair cmp2/c20-convrev |
| Blend manager (Settings > Collections > Blends) | b01-collections, b06-blend-saved-list | b01-collections, b01b-collections-blends, b06-blend-saved-list | yes, cmp2/b05-06 |
| Blend editor, new blend (empty) | b02-blend-editor-empty | b02-blend-editor-empty | yes, pair cmp2/b02-blend-editor-empty |
| Add Models modal | b03-blend-add-models | (none: Rune has no such modal; inline list in b02/b03-blend-search) | yes |
| Blend editor with two models: Sweep, Parameters, Try, Save | b04-blend-editor-models, b05-blend-editor-params | b04-blend-editor-models, b05-blend-editor-sweep | yes, operated, pair cmp2/b04-blend-editor-models |
| Blend in the FX library and as a node panel | b07-fx-blends, b08-blend-node | b07b-fx-blends-cat, b08-blend-node | yes, pair cmp2/b08-blend-node |
| Layout picker (Effect Layout Editor on) | d01-layout-picker, d02-layout-picker-rules | d01-layout-picker, d02-layout-picker-scope | yes, cmp2/d01-layout-picker |
| Layout designer: default, control selected, image library, preview | d03-layout-designer | d03-layout-designer, d04-layout-designer-select, d05-layout-designer-images, d06-layout-designer-preview | yes, pair cmp2/d03-layout-designer, cmp2/d04-05 |
| Collections > Composite Effects list | e03-composite-new-after (list behind) | b01-collections | yes (text) |
| Composite effect as a node panel | e01-composite-node | e01-composite-node | yes |
| Composite editor, new composite | e04-composite-edit-mode, e05-composite-properties | e02-composite-editor-new | yes |
| Composite editor, existing composite (Collections Edit and node "Edit Composite") | e06-composite-editor-edit, e07-composite-properties-edit | e06-composite-editor-edit, e09-composite-edit-from-node | yes |
| Composite editor modal (Rune only: "Save Active Chain as Composite…", scene dialog-composite-editor) | (no such modal; Properties tab is the nearest, e07) | e08-composite-dialog, e10-composite-from-active, e11-composite-dialog-exposed | yes |
| Custom Effect node panel | f02-custom-effect-node | f02-custom-effect-node | yes, pair cmp2/f02-custom-effect-node |
| Custom effect designer modal | not reachable (see "Could not reach") | f03-effect-designer-dialog (scene), f04-collections-wasm | Rune only |
| FX library, Utility category | f01-fx-utility | f01-fx-utility | yes |
| Hosted plugin node (Plugin Host) | g01-plugin-host-node | not offered | WebView only |

### Findings

Kinds: Missing, Broken, Behaviour, Layout, Visual, Text, Extra. Severity: Critical, Major, Moderate, Minor. All rows describe `8064febb`.

#### Effect panel shell (NAM amp node selected)

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-01 | Broken | Major | Rename field is focused with the name selected as soon as the pencil is clicked; typing replaces the name, Enter keeps it. | The field opens without keyboard focus: typed text goes nowhere and Enter fires the DSP-status button instead (drawer opens, field stays open). The name can only be edited after clicking into the field. | wv s02-rename; rn2 k01-rename-enter (cmp2/s09-22 row 6) |
| A2-02 | Behaviour | Moderate | Escape abandons the rename. | With the field focused, Escape keeps the typed text ("Metal Guitar (MZZIX READY)…" after type + Escape). Only Escape with the field unfocused abandons. | rn2 k01f-rename-click-esc, k02-rename-esc |
| A2-03 | Layout | Minor | Rename is a bare inline field (click away keeps). | Field plus confirm (tick) and cancel (x) buttons; clicking away does not commit. | wv s02-rename; rn2 s02-rename |
| A2-04 | Behaviour | Major | Toggling On/bypass in the panel marks the preset "Factory • Unsaved" and lights SAVE. | Toggling On in the panel leaves the preset "Factory" with SAVE disabled; the change is not treated as an edit (a knob change does mark "Factory • Unsaved"). | wv s09-bypassed; rn2 s09-bypassed vs s09b-knob-dirty |
| A2-05 | Layout | Moderate | Shell hugs its content: 890 px wide on the amp Main tab, narrower on Advanced; knob groups fill the right-hand card. | Shell is a fixed 940 px at 1280 and at 1526; groups are left-packed with empty space to their right; a divider line sits under the header. | pair cmp2/s01-default; rn2 s20-shell-1526 |
| A2-06 | Visual | Minor | Title 13 px bold; artwork in a framed rounded card; LED bright red with glow. | Title visibly larger; artwork has no frame card; LED is a dull red dot without glow. | pair cmp2/s01-default |
| A2-07 | Layout | Minor | DSP status tiles sit inline in the header rail (between title and Presets). | Tiles are a full-width row under the header that pushes the panel content down. | wv s03-dsp; rn2 s03-dsp |
| A2-08 | Text | Minor | DSP add menu: group "LEVELS", items "Headroom avg", "Momentary", "Short-term", "Integrated". | Group "LEVEL"; items in capitals ("HEADROOM AVG", "MOMENTARY"…). | wv s03b-dsp-add; rn2 s03b-dsp-add |
| A2-09 | Layout | Minor | Presets flyout is a native select ("Select a preset…", groups Factory / My presets), a name field + Save, and "Delete selected". | A click list under an "EFFECT PRESETS" heading with "Factory" / "User" tags and a bin icon per user row; "No presets" row when empty. | wv s15-presets-gate, s16b; rn2 s15-presets-gate, s16b-presets-saved (cmp2/s16-18) |
| A2-10 | Broken | Major | A saved effect preset is listed under "My presets" from then on. | A saved effect preset shows only in the session that saved it. After a restart the Noise Gate list holds the 8 factory presets only, although "A2Gate" is in the profile database (saving the same name again reuses its id). | rn2 s16b-presets-saved vs s16c-presets-reopen, s16d-presets-reopen-wait |
| A2-11 | Missing | Minor | Saving shows the toast "Effect preset saved: A2Gate". | No toast after a save. | wv s16b-presets-saved; rn2 s16b-presets-saved |
| A2-12 | Text | Minor | Confirms: "Delete preset — Delete the saved settings named "A2Gate"?" and "Overwrite preset — Replace the saved settings named "A2Gate"?", buttons Cancel / OK. | "Delete Effect Preset? — Delete "A2Gate"? This cannot be undone." (Cancel / Delete) and "Overwrite Effect Preset? — Replace existing effect preset "A2Gate"?" (Cancel / Overwrite). | wv s17, s18; rn2 s17-presets-delete-confirm, s18-presets-overwrite-confirm |
| A2-13 | Extra | Minor | Knob right-click menu: "MIDI Learn…", "MIDI Learn for this preset…". | Four items: "MIDI Learn (Global)…", "MIDI Learn (This Preset)…", "MIDI Learn Toggle / Latch…", "Open MIDI Mappings…". | wv s07-knob-rclick; rn2 s07-knob-rclick |
| A2-14 | Behaviour | Minor | Knob value: double-click turns it into a number input with spinners (shows -3.5). | A single click turns the value into a text field (shows -3.51). | wv s10-knob-valedit; rn2 s10c-knob-valclick |
| A2-15 | Layout | Minor | With Effect Layout Editor on, two small icon buttons (standard controls, choose layout) sit after the On toggle. | An icon button and a "Layout ▾" text button sit before Presets. | wv s30-shell-features-on; rn2 s01-default (cmp2/s19-30) |

#### Input and Output node panels

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-16 | Missing | Moderate | Input and Output panels carry the full header: DSP status toggle, Presets, On toggle. | Header has title, subtitle and peak rail only: no DSP status button, no Presets, no On toggle. | wv s11-input-node, s12-output-node; rn2 same (cmp2/s09-22 rows 2-3) |

#### Neural FX (NAM)

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-17 | Text | Minor | Subtitle "FX · NEURAL FX (NAM)". | Subtitle "AMP · NEURAL FX (NAM)" (the FX library also files it under Amp). | wv s14-neural-fx; rn2 s14-neural-fx (cmp2/s19-30) |

#### Resource picker (model slot), Library tab

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-18 | Missing | Moderate | An open pack has "Models \| Details" tabs; Details shows gear, "In your library", author, description and tags. | No tabs: an open pack only lists its models. | wv p10-picker-pack-details; rn2 p01-picker-library |
| A2-19 | Missing | Moderate | Tags menu ends with "Manage tags…" (also in the "⋯" tools menu). | Tags menu holds "All tags" only; tools menu has "Rescan library" and "Add folder…"; no way to manage tags from the picker. | wv p04-picker-tags, p07-picker-tools; rn2 same |
| A2-20 | Missing | Moderate | Row details: description line, labelled Path with the full wrapped path and copy / reveal icons, Size "290.3 KB (stored by the app)", "Used by" chips, Creator, and an "All metadata" disclosure. | "290 KB · imported", a path cut off with an ellipsis plus "Copy path" / "Show in folder" text buttons, "Usage: Used by 1: Clean Bass", a creator chip. No description, no "All metadata". | cmp2/p08-09 lower half |
| A2-21 | Layout | Moderate | Edit opens a floating "Edit" popover with labelled Name / Category / Tags (tag pills, "Type or pick tags…") and Cancel / Save. | Edit is three unlabelled text fields inline in the row's details block (name, the raw category id "full-rig", "Comma-separated tags"), Save and an x. | wv p11-picker-edit; rn2 p11-picker-edit |
| A2-22 | Text | Minor | Row sub-line "by factory-archives" (the pack source; clicking filters by creator). | Row sub-line "Full rigs · by tone3000 · A2 · bass": a different creator (the capture's author), plus category, architecture and tag. | pair cmp2/p01-picker-library |
| A2-23 | Layout | Minor | Opens on the "All library" rail; modal hugs its content (about 900x470 here); rows are indented under the pack; pack header reads "by factory-archives · 5 models". | Opens on the "All" rail; modal is a fixed 900x697; rows are flush with the pack header; header reads "5 models". | pair cmp2/p01-picker-library |
| A2-24 | Layout | Minor | Toolbar row 2: prev / next, "File…", "⋯", with the count right-aligned. | Prev / next and "File…" sit at the end of row 1; the "⋯" tools button wraps alone onto row 2 with the count beside it. | pair cmp2/p01-picker-library |
| A2-25 | Text | Minor | Category menu shows counts and the order All Categories (17), Amps (5), Pedals (7), Full rigs (5). | No counts; order All Categories, Amps, Full rigs, Pedals. | wv p03-picker-kind; rn2 p03-picker-kind |
| A2-26 | Text | Minor | Sort: Name (A–Z), Newest first, Largest first, Creator, In use first. | Name (A–Z), Newest, Creator, Largest, In use first. | wv p05-picker-sort; rn2 p05-picker-sort |
| A2-27 | Layout | Minor | Filters is a compact chip panel: Architecture Any / A1 / A2; Source Any / Built-in / Local / Tone3000 / Imported; Status Any / In use / Unused / File not found; "Group packs" checkbox; Reset. | A 380 px tall menu list: "Any architecture / A2 models / A1 models"; Source All / Built-in / Tone 3000 / Local (no Imported); Status All / In use / Unused / Not found; "✓ Group packs"; "Reset All Filters". | wv p06-picker-filters; rn2 p06-picker-filters |
| A2-28 | Text | Minor | Row menu for an item in use: Edit…, Show in folder, Copy path, then a disabled "Delete…" with "In use" beside it. | Edit…, Show in folder, Copy path, then a bare "IN USE" caption; no Delete row. | cmp2/p08-09 upper half |
| A2-29 | Missing | Minor | Empty lists say "Nothing matches. Clear the search or the filters above." and offer a "Clear filters" button; the "All" rail with All Categories is a flat list with a thumbnail per row. | "Nothing matches." only, no button; "All" stays grouped under the pack (17 models). | wv p14, p15, p16; rn2 p14-picker-fav-empty, p24b-picker-nomatch, p16-picker-all |
| A2-36 | Visual | Minor | Footer: Cancel is the filled primary button; OK is disabled until a row is picked. | Cancel is a plain button; OK is the filled primary and is enabled before anything is picked. | cmp2/p-footer rows 1-3 |

#### Resource picker, Tone 3000 tab

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-30 | Missing | Major | Three modes: Browse, By Audio, Favourites. Model rows offer "Similar" on hover. | Browse and Favourites only; no "By Audio" search and no "Similar" action. | wv p22-picker-t3k-audio; cmp2/p21-23 |
| A2-31 | Behaviour | Moderate | First page of results is on screen within 7 s of opening the tab. | The tab sat on "Searching Tone3000…" for 23 s (three runs) and for 40 s (one run); results came after 40 s and 60 s waits. Same machine and network, minutes apart. | wv p20r-picker-t3k-recheck; rn2 p20b-picker-t3k-go, p20d-picker-t3k-refresh, p20-picker-t3k |
| A2-32 | Behaviour | Minor | Gear filter opens on "Full Rigs" for this slot (follows the Library category). | Gear filter opens on "Amps". | cmp2/p21-23 rows 1-2 |
| A2-33 | Text | Minor | Tone rows "by X · 1 model · 295,587 downloads"; footer "Updated just now · Refresh" and "Page 1 of 180". | "by X · Amp · 28 models · 102K downloads" with an architecture badge; footer "Refresh" button and "Page 1 / 147". | cmp2/p21-23 |
| A2-34 | Extra | Minor | Expanded tone: per-model Preview / Select appear on hover. | Preview and Select always shown on every model row, plus an "Import All" button. | cmp2/p21-23 |
| A2-35 | Layout | Minor | Favourites, signed out: mode tabs, the message and the sign-in button only. | Same message and button (with a heart icon), but the search field, filters, Refresh and pagination stay on screen. | cmp2/p21-23 rows 3-4 |

#### IR Cabinet

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-37 | Text | Major | Alignment section is headed "ALIGNMENT". | The heading shows the raw string key "COMMON.ALIGNMENT". | pair cmp2/c07-ircab-ab-loaded; rn2 c10-ircab-autoalign |
| A2-38 | Broken | Major | Alignment waveform is zoomed to the first few ms and draws IR A (blue) and IR B (orange) as two readable traces with an "IR A / IR B" legend; the correlation strip under it has a clear marker. | Waveform draws the whole IR length squeezed into the first few pixels (a spike then a flat line), one colour, no legend, so the two IRs cannot be compared by eye; the correlation strip is a faint hairline. | pair cmp2/c07-ircab-ab-loaded; cmp2/c04-11 row 1 |
| A2-39 | Layout | Minor | Offset is a labelled number input ("Offset [0] ms") followed by the nudge buttons; status line "0.00 ms · B where it was captured" on the left, Match on the right. | Offset is a "+0.00 ms" readout before the nudge buttons with no "Offset" label; status text and Match sit on the same row at the right. | same shots |
| A2-40 | Text | Minor | Response plot caption "A + B RESPONSE … DASHED: WITHOUT INTERFERENCE". | "A + B RESPONSE … Accent = Summed · Grey = Ideal". | same shots |
| A2-41 | Visual | Moderate | A and B cards carry the cabinet artwork (dark grille with glowing speakers), dim when the slot is empty and lit when loaded. | Full-width banner now, but a different picture (a tan amp with a "Soundshed" script logo and a microphone). | pair cmp2/c07-ircab-ab-loaded, cmp2/c01r |
| A2-42 | Layout | Minor | Centre column: IR-list icon button at the top; "L/R SPLIT" and "MICS" captions above their switches with "Off"/"On" under them. | No icon at the top; an "IR List" text button at the bottom; captions beside the switches; no On/Off text. | pair cmp2/c07-ircab-ab-loaded |
| A2-43 | Layout | Minor | IR list drawer: source tabs "IR A · Library" / "IR B · Library", a "Library 6" heading, rows with A / B buttons. | "QUICK IR ASSIGN (7/7)" with a "Filter IRs…" field, rows with A / B buttons; no source tabs. | wv c08-ircab-slot-list; cmp2/c04-11 row 2 |
| A2-44 | Visual | Minor | The full-rig note is an amber notice (cream text, amber border). | Same sentence styled as a red error banner. | cmp2/c01r |
| A2-45 | Layout | Minor | Single-IR "IR RESPONSE" card has an "IR A" legend and a gridded plot about 190 px tall. | Shorter plot without legend or grid, plus an extra caption "Load a second IR for dual phase alignment". | pair cmp2/c06-ircab-a-loaded |
| A2-46 | Text | Minor | Knob caption "SPEAKER DRIVE" in full. | Caption cut to "SPEAKER DR…". | pair cmp2/c07-ircab-ab-loaded |

#### Simple Cabinet

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-47 | Broken | Major | Cabinet Response is a smooth curve: low-end rise to a hump near 150 Hz, a presence lift, then a steep roll-off to the floor. | A straight-line trapezoid (ramp up, flat top, ramp down) for the same default settings; it does not show the same response. | pair cmp2/c12-simplecab |
| A2-48 | Behaviour | Moderate | "Match an IR…" opens a picker with Library and Tone 3000 tabs; a click previews, OK or double-click applies. | Button reads "Match an IR" (no ellipsis); the picker has no tabs and adds "File…"; one click on a row applies the match and closes the picker. | wv c14-simplecab-match-picker; rn2 c14-simplecab-match-picker, c15-simplecab-matched |
| A2-49 | Text | Minor | After a match: toast "Cabinet matched: <IR name>" with the shape error. | Toast "Matched Simple Cab to IR (RMS error 1.3 dB)" (no IR name) and a lasting "Matched · 1.3 dB RMS error" chip beside the buttons. | rn2 c15-simplecab-matched |
| A2-50 | Text | Moderate | Export toast "IR saved to your library: Simple Cab 4x12 Closed Dynamic" (the file is named after the voicing). | Toast "Imported Simple Cabinet (80-7500Hz) IR" (a second export: "… IR 2"); the saved IR is not named after the cabinet and mic. | wv c16-simplecab-exported; rn2 c16-simplecab-exported |
| A2-51 | Text | Minor | Captions "SPEAKER DRIVE"; Advanced "MIC 2 POSITION", "MIC 2 DISTANCE", "MIC 2 INVERT", "STEREO SPREAD". | "DRIVE"; "POSITION", "DISTANCE", "INVERT", "SPREAD". | wv c12-simplecab, c13-simplecab-adv; rn2 same |
| A2-52 | Layout | Minor | Artwork is a tall column the full height of the panel. | Artwork is a 268 px card at the top left. | pair cmp2/c12-simplecab |

#### Convolution Reverb

No difference beyond the shell width (A2-05): slot label, arrows, hint, knobs and picker title ("Select Reverb IR", Reverbs category) now match. Pair cmp2/c20-convrev.

#### Blends

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-53 | Broken | Major | A blend node's panel shows a "BLEND" card only (name, edit pencil, mode, "Playing: …") above the knobs; there is no model slot. | The blend node also shows an empty "MODEL — Choose a model / or drop a .nam file here / Browse" slot with prev / next / clear, as if nothing were loaded, plus the amp-stack artwork. | pair cmp2/b08-blend-node |
| A2-54 | Behaviour | Moderate | A two-model Sweep blend gives the node one "BLEND" knob (0.00) beside Input and Output. | The same kind of blend (two models, Sweep, saved in Rune) gives a "GAIN" knob at 1.2 with a "0.0 · 2.5" range inside the blend card. | wv b08-blend-node; rn2 b08-blend-node |
| A2-55 | Layout | Moderate | Blend editor is titled with the blend name; controls: name, Interpolate / Snap, Parameters / Sweep (opens on Sweep), a model table (Model, Level, up / down / remove), "+ Add Models", "Fill from Names", "Match Levels", a TRY row with knobs and "Playing: …", Cancel / Save. | Titled "NAM Blend Editor"; opens on Parameters; adds "Try Blend", "Export .namz", "Validate", "Auto-Fill" and a row of "COLUMNS" chips; trim is a -/+ stepper; Try is a slider that shows only after pressing "Try Blend"; "Save Blend". No "Fill from Names". | pair cmp2/b02-blend-editor-empty, cmp2/b04-blend-editor-models, cmp2/b05-06 |
| A2-56 | Missing | Moderate | "+ Add Models" opens a separate modal: search, pack filter ("All packs / Not from a pack"), "Tone3000…", "Select all shown", a checkbox list with A1/A2 badges, Cancel / Add. | No modal: models are added from a list inside the editor that shows three rows at a time at 1280x820, with "+ Add" per row, "Select All (17)" and folder chips; no A1/A2 badges, no multi-select before adding. | wv b03-blend-add-models; rn2 b02-blend-editor-empty |
| A2-57 | Text | Minor | Packs are named "Preset Pack Vol. 1". | The folder chip and each row show the raw folder id "Preset-Pack-Vol.-1". | pair cmp2/b04-blend-editor-models |
| A2-58 | Text | Minor | Blend list row "A2Blend — full-rig · 2 models · 0 params · interpolate" with Edit / Export / Delete; node subtitle "FULL RIG · NAM BLEND"; node mode is a dropdown "Default (Interpolate)"; status "Playing: <model>". | Row "2 models · mode: interpolate" with Edit and a delete icon (no Export in the row); subtitle "AMP · NAM BLEND"; mode is three buttons Default / Interpolate / Snap plus "Edit Blend"; status "Mix: <A> 50% / <B> 50%". | cmp2/b05-06, pair cmp2/b08-blend-node |

#### Layout picker

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-59 | Missing | Moderate | Popover under the button with the effect name as subtitle, "LAYOUT \| RULES" tabs, a status note ("No layout preference set — showing standard controls."), a thumbnail per layout, and an "Apply" button: nothing changes until Apply. | A centred 400x440 modal with no subtitle, no tabs, no note, no thumbnails and no Apply: picking a scope or a layout takes effect at once. | cmp2/d01-layout-picker |
| A2-60 | Behaviour | Moderate | "Amps/FX matching a keyword" shows a keyword field (pre-filled "metal") and suggestions; a rule is only saved by Apply and is listed on the Rules tab. | Clicking "Keyword" shows suggestion chips but no text field, and at once lists "ACTIVE RULES (1): Default → __standard__" (a raw id) in the same view. | wv d01-layout-picker, d02-layout-picker-rules; rn2 d02-layout-picker-scope |
| A2-61 | Text | Minor | Scopes "Every use of this effect / Only the preset "Black Album (Full Rig)" / Amps/FX matching a keyword"; footer "New layout…". | "All of this effect / This preset / Keyword" as chips under "APPLY TO"; footer "Open Layout Designer…" and "Import…". | cmp2/d01-layout-picker |

#### Layout designer

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-62 | Missing | Major | Three-pane editor (about 1230x770): left tool rail (text, control, list, image, colour background), canvas, right "Layers" list of every control and a "Properties" inspector (container theme, control text colours and sizes, font, knob image mode, switch images, shadows, fit mode and scale limits, alignment, grid snap, panel-size preview). | One 820x525 pane: no tool rail, no Layers list, no Properties inspector. Selecting a control gives one row (Knob / Slider / Toggle / Dropdown, Z up/down, align L C R T M B, Remove); layout-wide options are a few toolbar chips (background hex, gradient, Images…, Shadow, fit-width, snap). | pair cmp2/d03-layout-designer; cmp2/d04-05 |
| A2-63 | Broken | Major | Canvas draws the real controls (knobs with value arcs, the toggle) with their display names and values, on a visible grid. | Canvas draws each control as a labelled box with the raw parameter id ("inputGain knob", "outputGain knob"); no grid; what is designed does not look like the result until Preview. | pair cmp2/d03-layout-designer |
| A2-64 | Behaviour | Moderate | A new layout starts 400x280 with all eight controls placed (Input, Bass, Mid, Treble, Presence, Output, Mix, Use Calibration), named "Neural Amp (NAM)". | Starts 560x300 with six controls; Mix and Use Calibration must be added with "+ Mix" / "+ Use Calibration"; named "<model name> Custom". | same shots |
| A2-65 | Layout | Moderate | Size is two number inputs (W x H); Undo / Redo are labelled buttons; "Grid" toggle; zoom out / 100% / in / "1:1"; "Default Controls" checkbox. | Size is "560×300" text with W- / W+ / H- / H+ steppers on their own row; undo / redo are small icons; no grid toggle and no 1:1; "Default Ctrls" switch. | same shots |
| A2-66 | Text | Minor | Title "Layout Designer - Neural Amp (NAM)"; footer Export… / Import… / Duplicate, Cancel / Save Layout. | Title "Custom Effect Layout Designer"; Duplicate and Reset in the header; footer "Export Zip" / Import… / Delete, Close / Save Layout; extra add buttons "Bypass Footswitch" and "Resource Picker". | same shots |

#### Composite effects

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-67 | Broken | Critical | "Edit" on a composite (Collections row, or the "Edit Composite" chip on a composite node) enters a composite edit mode: an orange banner "COMPOSITE EFFECT: Clean Jazz Channel" with "Signal Chain \| Properties" tabs and Save / Save As / Cancel. Cancel returns to the preset that was open, with its unsaved chain intact. | The composite's inner graph is loaded as if it were a preset called "Clean Jazz Channel · Factory". No banner, no tabs, no Save / Save As / Cancel, and no way back to the preset that was open (it has been replaced). The edit can be neither saved nor abandoned. (Rune has banner code, `build_composite_edit_banner`, that waits for a composite-edit state message; no banner had appeared 6 s after Edit.) | wv e06-composite-editor-edit; rn2 e06-composite-editor-edit, e06b-composite-edit-wait, e09-composite-edit-from-node |
| A2-68 | Broken | Critical | In edit mode the inner effects are the real ones (Opto Compressor, Parametric EQ, Neural Amp "clean-twin", IR Cabinet "2x12-jazz", Room Reverb), each with its own icon, artwork and full panel (Opto Compressor: Threshold, Ratio, Attack, Release, Makeup, Mix, Main / Advanced). | Inner nodes are five identical wrench tiles named by their raw ids ("COMP", "EQ", "AMP", "CAB", "VERB"). Selecting one shows "comp — UTILITY · COMP — No editable parameters.": none of the inner effects can be edited. | same shots |
| A2-69 | Missing | Major | Properties tab for any composite, new or existing: Name, FX Category, Description, Author, Tags; an "Exposed Parameters" table where each row has id, label, effect, parameter, min, max, default, unit, taper (Linear / Log / Exp), move up / down, remove; "+ Expose Parameter"; "Exposed Resources" with "+ Expose Resource"; and a "Design" button for the composite's layout. | No properties view for an existing composite. The "Composite Effect Editor" modal opens only from "Save Active Chain as Composite…" and always describes the current chain. An exposed row is read-only text ("…: Bass [amp_nam_optimized_…_bass] / Range: -10.00..10.00 (def 0.00 dB)") with a taper chip, up / down and remove: id, label, range, default and unit cannot be edited. No "Design" button. | wv e05-composite-properties, e07-composite-properties-edit; rn2 e08-composite-dialog, e11-composite-dialog-exposed |
| A2-70 | Behaviour | Major | "+ New Composite" asks "Discard unsaved changes?" when the chain is edited, then opens edit mode on an empty Input → Output chain named "New Composite Effect", banner and Properties tab included. | "New Composite" closes Settings and loads an empty preset named "New Composite · Factory" with no banner or properties; nothing says a composite is being made and nothing saves it as one. | wv e02-composite-editor-new, e04-composite-edit-mode; rn2 e02-composite-editor-new |
| A2-71 | Layout | Moderate | (no modal) | Composite Effect Editor modal is 680x410: with two parameters exposed, the list of parameters to pick from is squeezed to under two rows; the 18 candidate rows need scrolling a 75 px window. Long effect names are cut ("…[amp_nam_optimized_1771756898914382…"). | rn2 e11-composite-dialog-exposed |
| A2-72 | Behaviour | Moderate | Missing inner resources show as a red warning badge on the node tiles ("clean-twin", "2x12-jazz"). | A toast "2 models are missing: clean-twin, 2x12-jazz"; the tiles carry no mark (an IR is called a model). | wv e07-composite-properties-edit; rn2 e06-composite-editor-edit |
| A2-73 | Layout | Minor | Composite node panel: an "EDIT COMPOSITE" chip in the header before Presets; the three exposed knobs centred in the card. | A full-width strip in the body, "COMPOSITE EFFECT  Clean Jazz Channel · 3 exposed params  [Edit Composite]"; knobs left-packed under it; header has "Layout ▾". | wv e01-composite-node; rn2 e01-composite-node |
| A2-74 | Text | Minor | Collections > Composite Effects: "Search composites…", "+ New Composite"; rows "In use · channel · 5 effects · 3 params" plus the description line; Edit / Clone / Delete as text buttons. | Tab labels carry counts ("Composite Effects (3)"); shared toolbar "Filter collections", "Check Usage", "Import .namz Blend…"; buttons "New Composite" and "Save Active Chain as Composite…"; rows "channel · 7 nodes · 3 exposed params" (counts Input and Output, no "In use", no description); delete is an icon. | wv e03-composite-new-after; rn2 b01-collections, e10-composite-from-active |

#### Custom Effect and hosted plugins

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A2-75 | Behaviour | Moderate | Custom Effect node has a standard "MODULE" resource slot in its own card above the tabs: a dropdown of saved modules ("No resource selected"), a clear button and a browse-file button. | A "CUSTOM WASM EFFECT — No .wasm module loaded" row inside the Main tab with "Load .wasm…" and a disabled "Save to Library…". No dropdown of saved modules and no clear button. | pair cmp2/f02-custom-effect-node |
| A2-76 | Extra | Minor | Collections has three sub-tabs (Composite Effects, Blends, Effect Layouts); no "save custom effect" form is reachable. | A fourth sub-tab "Custom WASM Effects (0)" ("No custom WASM effects saved yet. Load a .wasm module in a Custom Effect node to save it here.") and a "Save Custom WASM Effect" form (name, category chips, description, tags, Import Bundle…, Export Bundle…, Save to Library). | rn2 f04-collections-wasm, f03-effect-designer-dialog |
| A2-77 | Missing | Moderate | FX library > Utility lists five effects: Custom Effect, Gain, Plugin Host, Signal Analyzer, Splitter. The Plugin Host panel has a "PLUGIN" card ("+" browse, "Open Plugin", "No plugin selected", "All Plugins \| Favourites", "No plugins added yet. Use the folder button to browse for a plugin."), rack artwork and Mix / Input / Output knobs. | Utility lists four: no Plugin Host, so no hosted plugin node can be added. (Rune has panel code for it, `build_hosted_plugin_panel`, but nothing in its FX library reaches it. The WebView runs as a plugin inside REAPER and Rune as its own host, so this may be the host, not the UI.) | wv f01-fx-utility, g01-plugin-host-node; rn2 f01-fx-utility |

### Fixed since the first pass

Old Rune shot is in `rn\`, new one in `rn2\` (same name unless noted).

- Effect presets list was collapsed and unclickable (factory and saved presets out of reach): now a visible list, A–Z, a click applies and closes. rn s15-presets-gate → rn2 s15-presets-gate, s15c-presets-gate-pick.
- Saving an effect preset wiped the factory rows and tagged the new one "Factory" with no delete: now factory rows stay, the saved row is tagged "User" with a delete button. rn s16b-presets-saved → rn2 s16b-presets-saved.
- No overwrite or delete confirmation for effect presets: both confirms now appear. rn s18-presets-overwrite-confirm → rn2 s17-presets-delete-confirm, s18-presets-overwrite-confirm.
- Save with an empty name was a disabled button: now a toast "Enter a name for this effect preset.". rn s04-presets → rn2 s16-presets-save-empty.
- Extra "⋯" replace button in the shell header: removed. rn s05-replace → rn2 s01-default (key `eff/replace` gone).
- Peak rail fixed at 88 px with no tooltip: now flexes (312 px here) and has the "Node peak … · Headroom …" tooltip. rn s01-default → rn2 s01-default.
- DSP status drawer showed 8 tiles, no close, no add: now the 4 default tiles (Peak avg, RMS avg, Processing avg, Latency "—"), a "+" menu and an "x" close; tile id is `processing` like the WebView. rn s03-dsp → rn2 s03-dsp, s03b-dsp-add.
- Knob right-click menu title showed the model name with the parameter cut off: now "Neural Amp (NAM): Bass". rn s07-knob-rclick → rn2 s07-knob-rclick.
- Rename field was 210 px and clipped the name: now sized to the name. rn s02-rename → rn2 s02-rename.
- Channel selector was a cycle button before Presets with short labels: now a dropdown after Presets with Follow / Mono (sum) / Mono (left) / Mono (right). rn s19-channel-mode → rn2 s19-channel-mode, s19b-channel-menu.
- Right-hand column had no card: now in an inset card like the WebView. rn s01-default → rn2 s01-default.
- Input / Output panels were titled "Input Stage" / "Output Stage" with a "LEVEL" group and no subtitle or rail: now "Input" / "Output", "UTILITY · INPUT/OUTPUT", peak rail, 640 px wide (header controls still missing, A2-16). rn s11-input-node → rn2 s11-input-node.
- Neural FX showed the amp-stack artwork: now the pedal artwork (subtitle still says AMP, A2-17). rn s14-neural-fx → rn2 s14-neural-fx.
- Cleared model slot lost its prev/next arrows and had the wrong hint: arrows stay and the hint is "or drop a .nam file here". rn s22-model-cleared → rn2 s22-model-cleared.
- Picker title was "Choose a model" for every slot: now "Select Amp Model" (and slot-specific titles for IR slots). rn p01-picker-library → rn2 p01-picker-library.
- Picker count showed "5": now "5 of 17". Same shots.
- Picker tools and row-menu buttons were blank boxes with a caret: now "⋯" buttons. Same shots.
- "+ + Add folder…" doubled plus in the rail: single plus now. Same shots.
- Pack opened collapsed: opens expanded like the WebView. rn p01-picker-library → rn2 p01-picker-library.
- Sort menu lacked "In use first": present. rn p05-picker-sort → rn2 p05-picker-sort.
- Search placeholder "Search models and IRs": now "Search models…". Same shots.
- Tone 3000 Favourites signed out showed "No Tone3000 tones found…": now the sign-in message and "Sign in with Tone3000" button. rn p23-picker-t3k-favs → rn2 p23-picker-t3k-favs.
- Modal footer (hint, Cancel, OK) stayed on the Tone 3000 tab: hidden there now. rn p20-picker-t3k → rn2 p21-picker-t3k-expanded.
- IR Cabinet: tabs sat above the A/B section: now below it like the WebView. rn c02-ircab-tall → rn2 c02-ircab-tall.
- IR Cabinet artwork was a small thumbnail in a black box: now a full-width banner (still a different picture, A2-41). Same shots.
- IR slots had no prev/next arrows when empty and the hint "Choose a .nam model or a .wav impulse response.": arrows present, hint "or drop a .wav file here". Same shots.
- Slot state was a pill badge and blend read "100/0": now right-aligned "EMPTY / ALONE / 100% / LEFT" text, a boxed invert button, blend "A". rn c07-ircab-ab-loaded → rn2 c07-ircab-ab-loaded.
- Match showed "96%" at zero offset where the WebView says "-2% (cancelling)": now "Match -2% (cancelling)", "Lines up at -0.22 ms", "0.00 ms · B where it was captured" and the advisory sentence. Same shots.
- Alignment section sat between the A/B cards and the knob groups: now below the knob groups. Same shots.
- No response plot with one IR loaded: "IR RESPONSE" plot present. rn c06-ircab-a-loaded → rn2 c06-ircab-a-loaded.
- IR list rows were not in A–Z order: A–Z now. rn c08-ircab-slot-list → rn2 c08-ircab-slot-list.
- IR picker title "Choose an IR": now "Select IR Cabinet" / "Select Reverb IR". rn c04-ir-picker, c21-convrev-picker → rn2 same.
- A node added from the FX library was not selected: it is selected now. rn c12-simplecab (first run) → rn2 c12-simplecab.
- Simple Cabinet tabs sat above the response plot: now below the Match / Export buttons. Same shots.
- Simple Cabinet mic blend read "100% / 0%": now "A". rn c13-simplecab-adv → rn2 c13-simplecab-adv.
- Convolution Reverb slot was labelled "IMPULSE RESPONSE" with no arrows and the .nam hint: now "IR", arrows, "or drop a .wav file here". rn c20-convrev → rn2 c20-convrev.
- Layout picker body was collapsed to nothing (audit 6.2): the list, scopes and footer buttons show. rn2 d01-layout-picker (no first-pass shot; power features were off then).
- Layout designer image library drawer was collapsed (audit 11.6): thumbnails and category chips show. rn2 d05-layout-designer-images.
- "Save Custom WASM Effect" form was too narrow for its buttons (audit Phase 1 "widened WASM Save modal"): the two bundle buttons, Cancel and Save to Library fit on one row now. rn2 f03-effect-designer-dialog (no first-pass shot).

### New since the fixes

- A2-02: Escape in the focused rename field now keeps the typed text (first pass: the field just stayed open). rn k01f-rename-click-esc → rn2 k01f-rename-click-esc.
- A2-37: the alignment heading now shows the raw key "COMMON.ALIGNMENT" (first pass: "DUAL-IR PHASE & DELAY ALIGNMENT"). rn c07-ircab-ab-loaded → rn2 c07-ircab-ab-loaded.
- A2-15: "Layout ▾" text button in the shell header (first pass had power features off, so this is new to the review, not necessarily to the build).
- A2-60: tapping the "Keyword" scope in the layout picker saves a rule "Default → __standard__" at once; it was still there after a restart (rn2 d01c-layout-picker-again).
- Nothing else in this area got worse between `2cdc533f` and `8064febb`; A2-59 … A2-77 cover screens that the first pass did not reach, so they cannot be dated.

### Claims in docs/reviews/rune-webview-audit-2026-12-19.md (area rows)

Each claim was checked by capture on `8064febb`. "Fixed" means the thing the audit row named is gone; remaining differences are listed as findings.

| Audit row / phase claim | Verdict | Evidence and what is left |
|---|---|---|
| 6.1 Effect Presets popover collapsed (Phase 1) | Fixed | rn2 s15-presets-gate, s15c-presets-gate-pick. |
| Phase 1: effect presets wiping, sorting, overwrite, empty-name validation | Partly | Wipe, A–Z order, overwrite / delete confirms and the empty-name toast are fixed (rn2 s16-presets-save-empty, s16b, s17, s18). A saved preset is still gone from the list after a restart (A2-10) and there is no save toast (A2-11). |
| 6.2 Effect Layout Picker collapsed (Phase 1) | Fixed | rn2 d01-layout-picker. It is still a different design (A2-59 … A2-61). |
| 11.6 Layout Designer Images drawer collapsed (Phase 1) | Fixed | rn2 d05-layout-designer-images. The designer itself is still one pane with placeholder boxes (A2-62 … A2-66). |
| Phase 1: every effect shows its own icon and artwork (`effects_by_guid`) | Partly | Neural FX now has the pedal artwork (rn2 s14-neural-fx). A blend node still shows the amp stack (A2-53); inner nodes of a composite are all wrench tiles (A2-68). |
| Phase 1: widened WASM Save modal | Fixed | rn2 f03-effect-designer-dialog. |
| 6.5 / Phase 3: Effect Shell "red glowing LED" | Not fixed | LED is still a dull red dot with no glow (A2-06, cmp2/s01-default). |
| 6.5 / Phase 3: flexing 4 px peak rail, category subtitle, "⋯" removed | Fixed | rn2 s01-default. Shell is still a fixed 940 px (A2-05); Neural FX subtitle says AMP (A2-17). |
| 6.6 / Phase 3: 4-tile DSP status drawer with "+" menu and "×" close | Fixed | rn2 s03-dsp, s03b-dsp-add. Placement and menu text differ (A2-07, A2-08). |
| Phase 3: channel selector | Fixed | rn2 s19-channel-mode, s19b-channel-menu. |
| Phase 3: Input / Output boundary shells | Partly | Titles, subtitle, rail and width fixed (rn2 s11-input-node); DSP status, Presets and On are still missing (A2-16). |
| Phase 3: "SAVE AS dirty highlight" | Partly | A knob change marks the preset unsaved; toggling On in the panel does not (A2-04). |
| 6.7 / Phase 3: Resource Picker tools buttons, double "+", slot titles and drop hints, "In use first", signed-out Tone3000 Favourites | Fixed | rn2 p01-picker-library, p05-picker-sort, p23-picker-t3k-favs. Note: row 6.7 says the WebView has an "All Folders" tab; it does not. Both have "Library \| Tone 3000", with folders in the left rail. |
| Phase 3: "Delete… / In use" row menu | Partly | Rune shows a bare "IN USE" caption and no disabled "Delete…" row (A2-28). |
| 6.3 / Phase 3: IR Cabinet (A/B cards above tabs, full-width artwork, live Match %, single-IR plot, .nam prompt) | Fixed | rn2 c02-ircab-tall, c06-ircab-a-loaded, c07-ircab-ab-loaded. Left: a different picture (A2-41), the raw "COMMON.ALIGNMENT" heading (A2-37, new), the waveform view (A2-38). |
| Phase 3: Simple Cabinet aligned | Partly | Tab order, mic blend "A" and auto-select fixed (rn2 c12-simplecab, c13-simplecab-adv). The response curve is still a trapezoid (A2-47); the Match picker and toasts differ (A2-48 … A2-50). |
| Phase 3: Noise Gate | not checked here | Area a3. |
| 11.13 Blend Editor | Not fixed | Still a different design with a three-row inline model list (A2-55 … A2-58). |
| 11.16 missing modal: Blend "Add Models" | Not fixed | No such modal in Rune (A2-56). |
| 11.5 Custom Effect Designer | Cannot be judged | The WebView designer modal is in the page but no control opens it on `8064febb`, so there is no reachable reference. Rune has the "Save Custom WASM Effect" form only (A2-76). |
| Phase 6: Collections info banner, active sub-tab pill, duplicate Import Archive removed | Fixed | rn2 b01-collections, e10-composite-from-active. |

### Could not reach or verify

- **Nothing-selected state of the effect panel**: neither UI could be put in it (a node is always selected; clicking empty chain space keeps the selection).
- **Missing-model and loading states of a model / IR slot**: not reached on either side. The nearest is the composite's missing "clean-twin" / "2x12-jazz" (A2-72).
- **Calibration chip / "CALIBRATED" badge** on a model slot: not seen live on either side.
- **Custom Effect Designer modal (WebView)**: the modal markup is in the page (`#custom-effect-designer-modal`: prompt thread, "Refine Design", "Generate Module", "Current Design" side panel, download / save / apply), but nothing in the built UI renders the `.custom-effect-design-btn`, `.custom-effect-save-btn` or `.custom-effect-use-btn` buttons that `nodeActions.ts` wires up, so the modal cannot be opened by a user. Not compared. No module was loaded on either side (needs an OS file dialog), so the loaded state of a Custom Effect node and Rune's "Save to Library…" are unchecked.
- **Hosted plugin node in Rune**: Plugin Host is not in Rune's FX library on this host (A2-77), so its panel could not be opened. No plugin was browsed, scanned or loaded on the WebView side.
- **Composite layout "Design" button** (WebView Properties tab) and "+ Expose Parameter / + Expose Resource" rows: captured, not operated. Composite Save / Save As / Clone / Delete were not pressed on either side. Rune's exposed-resource rows ("(NAM)" rows) are below the modal's small list window and were not operated.
- **OS dialogs**: "+ Add folder…", "File…", "Browse", "Load .wasm…", "Import…", "Export…", "Import .namz Blend…" open native dialogs and were not operated.
- **Network on purpose**: no TONE3000 download, favourite or sign-in; no Tone Sharing action. TONE3000 lists were only browsed. Rune's slow first TONE3000 load (A2-31) may depend on the network at the time.
- **Layout designer**: dragging a control, resizing, the colour / gradient pickers, export and import were not operated on either side; Save Layout was not pressed. Rune's Live Preview was captured (rn2 d06-layout-designer-preview: real knobs) but has no WebView counterpart shot.
- **Blend editor**: "Export .namz", "Find on TONE3000" and the Try toggle's sound were not checked; only the two-model Sweep / Parameters paths were operated.
- **Not re-run on `8064febb`**: knob drag, the toggle right-click MIDI items, the Advanced tab of the amp (text-checked only), and the row menu of an item that is not in use (so "Delete…" enabled was not seen on either side).
- **`key:` steps**: the Rune findings that rest on a key press (A2-01, A2-02, picker Escape) were all re-run after the driver fix; none is left unverified.
- **Outside this area, seen in passing**: after adding a node from the FX library the Rune preset header still read "Factory" with SAVE dim (rn2 e01-composite-node), where the WebView reads "Factory • Unsaved". Left for the signal chain reviewer.

#### Sandbox state left behind

- WebView sandbox (port 9335): the four power features are on; effect preset "A2Gate" (Noise Gate); exported IR "Simple Cab 4x12 Closed Dynamic"; blend "A2Blend"; the open preset "Black Album (Full Rig)" is unsaved with five added nodes (IR Cabinet, A2Blend, Clean Jazz Channel, Custom Effect, Plugin Host). No modal is open; the page is on Play.
- Rune sandbox profile (`D:\t\rr\a2\rune\prof`): the four power features are on; effect preset "A2Gate"; exported IRs "Simple Cabinet (80-7500Hz) IR" and "… IR 2"; blend "New NAM Blend"; a layout rule "Default → __standard__" (from A2-60).

## 3. All other effect panels and the FX library

Every finding below describes the Rune build at `8064febb` (re-captured after the six fix commits). The WebView side is unchanged since the first pass.

Shots and dumps:
- WebView: `D:\t\rr\a3\wv\<name>.png` and `.txt` (control list with keys, values, ranges).
- Rune at 8064febb: `D:\t\rr\a3\rn2\<name>.png` and `.txt` (accessibility tree).
- Rune first pass (2cdc533f, stale, kept for before/after): `D:\t\rr\a3\rn\<name>.png`.
- Stacked pairs (WebView above the yellow line, Rune below): `D:\t\rr\a3\pairs2\<name>.png`.
- Parameter-by-parameter comparison of all panel tabs: `D:\t\rr\a3\compare2-all.txt` (first pass: `compare-all.txt`).
- FX library lists: `D:\t\rr\a3\wv-fxlist.txt`, `wv-fxlist-exp.txt` (Experimental Effects on), `rn2-fxlist.txt`.

Method: in both UIs the Doubler node of the factory preset "Black Album (Full Rig)" was replaced with each effect in turn (same node id, engine defaults), then every parameter tab was captured as an image and as a control list. Parameters were matched by key; type, label, value text, order and groups were compared by script. Image pairs were viewed where the lists differed or a custom widget is drawn.

Severity: Critical = unusable or a control out of reach; Major = wrong or missing part noticed at once; Moderate; Minor.

Totals: 53 findings. By kind: Broken 2, Missing 4, Behaviour 2, Layout 11, Visual 14, Text 12, Extra 8. By severity: Critical 2, Major 5, Moderate 14, Minor 32.

### Coverage

"Matches" means: same parameters, same order, same groups, same control types and same value text, apart from the generic findings A3-10 to A3-18 that apply to every panel.

| Screen / modal | WebView shot | Rune shot | Compared |
|---|---|---|---|
| FX library (all categories) | 01-fxlib, split-try, wv-fxlist.txt | fxlib-all, fxlib-(category) x13, rn2-fxlist.txt | yes. A3-01 to A3-08 |
| Heavy American (amp) | heavy-american-main, -advanced | same names | yes. Matches; A3-11, A3-12 |
| Neural Amp (NAM), Neural FX (NAM) | - | - | no (section 2) |
| IR Cabinet, Simple Cabinet | - | - | no (section 2) |
| Clean Jazz Channel (composite) | clean-jazz-channel-main | same name | yes. A3-54 |
| Supercharged Neural Amp (composite) | supercharged-neural-amp-main | same name | yes. A3-54 to A3-56 |
| Vintage Marshall Channel (composite) | vintage-marshall-channel-main | same name | yes. A3-54 |
| Analog Delay | analog-delay-main, -advanced | same names | yes. A3-10, A3-11, A3-12 |
| Digital Delay | digital-delay-main, -advanced | same names | yes. Matches; A3-10 |
| Doubler | doubler-main | doubler-main | yes. Matches |
| Tape Echo | tape-echo-main, -advanced | same names | yes. Matches; A3-12 |
| Distortion | distortion-main | same name | yes. Matches |
| Fuzz | fuzz-main | same name | yes. Matches |
| Multi-band Distortion | multi-band-distortion-main | same name | yes. A3-24, A3-25, A3-11 |
| Overdrive | overdrive-main | same name | yes. Matches |
| Brickwall Limiter | brickwall-limiter-main, -advanced | same names | yes. Matches |
| Multi-band Compressor | multi-band-compressor-main | same name, i-mb-xo | yes. A3-24, A3-11 |
| Multi-band Gate | multi-band-gate-main | same name | yes. A3-20, A3-22, A3-23 |
| Noise Gate | noise-gate-main, -advanced | same names, i-gate-learn | yes. A3-20 to A3-22, A3-13 |
| Noise Reduction | noise-reduction-main, -advanced | same names | yes. Matches |
| Opto Compressor | opto-compressor-main, -advanced | same names | yes. Matches; A3-13 |
| VCA Compressor | vca-compressor-main, -advanced | same names | yes. Matches; A3-13 |
| Graphic Equalizer | graphic-equalizer-main | same name, i-geq-* | yes. A3-29, A3-30 |
| Parametric EQ | parametric-eq-main | same name, i-peq-* | yes. A3-27, A3-28, A3-12 |
| Pickup Match (eq) | - (not in the WebView library) | fxlib-eq | partly (library only: A3-02; the panel belongs to the pickupMatch feature and was not opened) |
| Auto Arpeggiator | auto-arpeggiator-main, -advanced | same names | yes. A3-43, A3-44 |
| Chorus | chorus-main | same name, i-knob-*, i-presets | yes. Matches |
| Dispersal | dispersal-main | same name | yes. Matches |
| Flanger | flanger-main | same name | yes. Matches |
| Phaser | phaser-main | same name | yes. Matches |
| Ring Modulator | ring-modulator-main, -advanced | same names | yes. Matches; A3-11, A3-12 |
| Rotary | rotary-main | same name | yes. Matches |
| Spatial 3D | spatial-3d-main, -advanced | same names, i-sp-radar, i-sp-arc | yes. A3-35 to A3-37, A3-11 |
| Tremolo | tremolo-main, -advanced | same names | yes. Matches |
| Vibe | vibe-main, -advanced | same names | yes. Matches |
| Wah | wah-main, -advanced | same names | yes. Matches; A3-12 |
| Harmonizer | harmonizer-main, -advanced | same names | yes. Matches; A3-10 |
| Octave | octave-main | same name | yes. Matches |
| Pitch Shift | pitch-shift-main | same name, i-ps | yes. A3-38, A3-39 |
| Transpose | transpose-main | same name | yes. Matches |
| Advanced Reverb | advanced-reverb-main, -advanced | same names | yes. Matches |
| Ambient Reverb | ambient-reverb-main, -advanced | same names | yes. Matches; A3-10, A3-12 |
| Chamber Reverb | chamber-reverb-main | same name | yes. Matches |
| Convolution Reverb | convolution-reverb-main | same name | yes. Matches; A3-40 |
| Hall Reverb | hall-reverb-main, -advanced | same names | yes. Matches |
| Plate Reverb | plate-reverb-main, -advanced | same names | yes. Matches |
| Reverse & Gated Reverb | reverse-and-gated-reverb-main, -advanced, rgr-mode-1..3 | same names, rgr-mode-1..2 | yes. Matches, including the Threshold / Release that appear in the Gated modes |
| Room Reverb | room-reverb-main | same name | yes. Matches |
| Spring Reverb | spring-reverb-main | same name | yes. Matches |
| Verbal | verbal-main | verbal-main, i-laystd, i-laypick | yes. A3-41, A3-42, A3-45 |
| Vintage Digital Reverb | vintage-digital-reverb-main, -advanced | same names | yes. Matches |
| Guitar to MIDI | guitar-to-midi-main | same name | partly (default mode only). Matches; A3-11 |
| Synth Voice | synth-voice-main | same name | yes. Matches; A3-11 |
| Gain | gain-main | same name | yes. Matches |
| Plugin Host | plugin-host-main | - | no (not offered by the Rune library: A3-03) |
| Signal Analyzer | signal-analyzer-main | same name | partly (idle state only: the WebView host passes no audio). A3-31 to A3-34 |
| Splitter | splitter-main, -advanced (orphan), split-real-main, split-mode-1..5 | same names | yes, all six routing modes with two branches. A3-46 to A3-49, A3-53 |
| Mixer | mixer-real-main | mixer-real-main | yes (two empty branches). A3-50 to A3-52 |
| Pitch Tracking EQ (experimental) | pitch-tracking-eq-main, -advanced | same names | yes. Matches; A3-18, A3-10 |
| Transpose (Hybrid) (experimental) | transpose-hybrid-main, -advanced | same names | yes. Matches |
| Transpose (STFT) (experimental) | transpose-stft-main | same name | yes. Matches; A3-18 |

### Findings

#### FX library

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-01 | Extra | Minor | Categories: Favourites, Recent, Amplifiers 3, Cabinets 2, Composite Effects 3, Delay 4, Drive 4, Dynamics 7, Equalizers 2, Modulation 11, Pitch 4, Reverb 11, Synth 2, Utility 4. | Same list and order plus an "All Effects 57" row above Amplifiers. | wv-fxlist.txt; rn2/fxlib-all.png |
| A3-02 | Extra | Moderate | Equalizers 2 (Graphic Equalizer, Parametric EQ). Pickup Match is hidden while the Pickup Match feature is off. | Equalizers 3: Pickup Match is listed although the Pickup Match feature switch is OFF in the same sandbox (`collect_fx_picker_entries` in `nano-rune/src/ui/chain.rs` filters only experimental, custom and blend items). | rn2/fxlib-eq.png, rn2/exp-on.png (Pickup Match switch OFF) |
| A3-03 | Missing | Major | Utility 4: Gain, Plugin Host (badge "Requires plugin"), Signal Analyzer, Splitter. | Utility 3: no Plugin Host. Rune has no UI filter for it, so the engine started by the Rune exe does not offer it; this may be an engine capability rather than a UI fault. The panel could not be compared. | wv/plugin-host-main.png; rn2/fxlib-utility.png |
| A3-04 | Text | Minor | Card subtitle is the category name ("Modulation", "Utility"; composites show "Channel Strip" or "Amplifiers"). | Subtitle is a short upper-case id ("MODULATION", "AMP", "CAB", "EQ", "COMPOSITE"). | wv/split-try.png; rn2/fxlib-modulation.png |
| A3-05 | Visual | Minor | Effects that need a file show a folder icon with tooltip "Requires nam / ir / plugin". | Text chips "NAM" / "IR". | wv-fxlist.txt; pairs2/caps.png |
| A3-06 | Visual | Minor | Auto Arpeggiator and Verbal use their own picture as icon; Spatial 3D and Guitar to MIDI use the gear icon. | Per-effect icons now work (Dispersal bolt, Vibe bulb, Wah sliders, Rotary speaker), but Auto Arpeggiator and Verbal show the generic category icon and Spatial 3D the wave icon. | rn2/fxlib-modulation.png, pairs2/caps.png |
| A3-07 | Layout | Moderate | Docked panel under the chain, title "FX LIBRARY", hint "Drag an effect into the signal chain, or drag effects in the chain to move them."; a click on a card adds nothing, effects are dragged in (dragging Splitter onto an edge added Splitter + Mixer). | Centred modal "FX Library — Add Effect", no hint; a click on a card adds the effect. | wv/split-try.png, wv/split-drag.png; rn2/fxlib-modulation.png |
| A3-08 | Visual | Minor | Category rows in upper case with a per-category icon (flame, bolt, sliders, wave, note). In the shot only the hovered card shows a favourite star. | Category rows in title case with a coloured dot. A star is drawn on every card. | wv/split-try.png; rn2/fxlib-modulation.png |

With Experimental Effects switched on in both sandboxes the same three effects appear in both: Pitch Tracking EQ (Equalizers), Transpose (Hybrid) and Transpose (STFT) (Pitch). Evidence: wv-fxlist-exp.txt; rn2/fxlib-exp-eq.png, rn2/fxlib-exp-pitch.png.

#### All effect panels (generic rules)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-10 | Layout | Major | The shell sizes to its content: 640 px wide for small effects (centred), up to the full 1280 px for large ones. Analog Delay, Ambient Reverb and Harmonizer fit in 405 px height, Digital Delay in 267 px. | The shell is always 940 px wide. Small effects leave most of it empty with the controls at the left; large ones wrap their groups onto extra rows. Four effects then exceed the stage (445 px) and must be scrolled where the WebView needs no scrolling: Analog Delay 531 px (OUTPUT group below the fold), Ambient Reverb 536, Harmonizer 522, Digital Delay 460. Extra rows also in Distortion and Rotary (338 vs 219), Hall / Plate / Reverse & Gated / Vintage Digital Reverb (399 vs 267), Ring Modulator (375 vs 267), Heavy American Advanced (399 vs 267), Pitch Tracking EQ (375 vs 267). | pairs2/analog-delay-main.png; shell sizes at the top of each block in compare2-all.txt |
| A3-11 | Text | Moderate | Labels and values are never cut. | Labels and values are capped at 78 px and cut with "…": "4096 (MN30…" (Analog Delay, a value), "PREAMP STA…" (Heavy American), "MIDI CHANN…" (Guitar to MIDI), "VOICE 2 PIT…" (Synth Voice), "STEREO SPR…" (Ring Modulator Advanced), "LOW / LOW…", "LOW MID / H…", "HIGH MID /…" (Multi-band Compressor and Distortion), "HEIGHT SWE…", "DISTANCE S…" (Spatial 3D). At the cap in the tree but not viewed: Pre Emphasis (Heavy American Advanced), V2 Wave Shape, V2 Pulse Width (Synth Voice), Pitch Trigger (Auto Arpeggiator), Transient Assist, Transient Hold (Transpose Hybrid), value "0.50harmonics" (Pitch Tracking EQ). | pairs2/caps.png, pairs2/analog-delay-main.png, pairs2/multi-band-compressor-main.png, pairs2/spatial-3d-main.png |
| A3-12 | Text | Moderate | Full parameter names: "BBD Stages", "Input Trim", "Power Drive", "Tape Age", "Shimmer Pitch", "Pedal Position", "Hold Mode", "LFO Depth / Rate / Shape", "Low Gain / Freq / Q / Shape", "Low-Mid Gain / Freq / Q", "High-Mid Gain / Freq / Q", "High Gain / Freq / Q / Shape". | The group name is stripped from the label (`name_in_group`, `nano-rune/src/model.rs`): "Stages", "Trim", "Drive", "Age", "Pitch", "Position", "Mode", "Depth / Rate / Shape", and four identical "Gain / Freq / Q" sets in the Parametric EQ. 24 parameters in 8 effects. | compare2-all.txt (lines "label wv=... rn=..."); pairs2/parametric-eq-main.png |
| A3-13 | Text | Minor | Stereo Link (Noise Gate, Opto Compressor, VCA Compressor, Advanced tab) shows the raw value "1". | Shows "Linked". (Rune is the clearer one.) | compare2-all.txt |
| A3-14 | Behaviour | Minor | A double-click on a knob's value opens the value editor; a single click does not. The editor of a list parameter shows the index ("0"). | A single click on the value opens the editor. The editor of a list parameter shows "0.00". | wv/splitter-value-click.png, wv/splitter-value-dblclick.png; step list `D:\t\rr\a3\rune2\scripts\split-mode-1.json` and rn2/i-geq-edit.png |
| A3-15 | Extra | Minor | Right-click on a knob: menu "Chorus: Rate" with "MIDI Learn…" and "MIDI Learn for this preset…". | Menu "Chorus: Rate" with four items: "MIDI Learn (Global)…", "MIDI Learn (This Preset)…", "MIDI Learn Toggle / Latch…", "Open MIDI Mappings…". | output of steps/i1.json (wv/splitter-knob-rclick.png shows the same two items on Splitter: Mode); rn2/i-knob-rc.png |
| A3-16 | Visual | Minor | Equipment picture fills a 299 px wide box as tall as the panel (cropped to cover). | Picture box is 268 x 255 and the picture is fitted smaller, so the same rack or amp looks further away. | pairs2/analog-delay-main.png, pairs2/composites.png |
| A3-17 | Layout | Minor | Tabs and parameter groups sit inside a rounded card; a lone group or loose knobs are centred. | No card around tabs and groups; groups and loose knobs are left-aligned. | pairs2/noise-gate-main.png, pairs2/composites.png |
| A3-18 | Visual | Minor | A list parameter with the two values Off / On is a knob: Low-pass (Pitch Tracking EQ), Normalize (Transpose STFT). | Drawn as a switch. All other two-value lists (Sync, Mode, Engine ...) are knobs in both. | compare output for pitch-tracking-eq-main and transpose-stft-main; rn2/pitch-tracking-eq-main.png |

Checked and the same in both: parameter sets, order, groups, tab sets and value text of every tab; knob drag (40 px up on Chorus Rate gives 2.48 Hz in the WebView, 2.70 Hz in Rune); double-click on a knob resets it; the mouse wheel changes the value; parameters that depend on a mode (Splitter, Reverse & Gated Reverb).

#### Noise Gate and Multi-band Gate

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-20 | Text | Minor | Hint beside Learn: "Mute the strings, then Learn." | "Mute strings and click Learn" | pairs2/noise-gate-main.png, pairs2/multi-band-gate-main.png |
| A3-21 | Text | Minor | While learning: button "Cancel", status "Listening… keep the strings quiet". | Button "Cancel", status "Listening… 0% (mute strings)". | output of steps/i2.json; rn2/i-gate-learn.png |
| A3-22 | Visual | Minor | Learn is an orange-outlined pill. | Learn is a grey filled rectangle. | same pairs |
| A3-23 | Visual | Minor | Multi-band Gate band labels ("< 150 Hz" to "> 6 kHz") are right-aligned against the bars. | Left-aligned. | pairs2/multi-band-gate-main.png |

#### Multi-band Compressor and Multi-band Distortion

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-24 | Visual | Major | Plot titled "BANDS" with legend "IN / OUT / REDUCTION" ("DRIVE" for the distortion), band names across the top, three crossover lines with square handles labelled "200", "800", "3.0k", and a per-band in/out strip along the bottom. | Plot titled "4-BAND COMPRESSOR CROSSOVERS" ("4-BAND DISTORTION CROSSOVERS") with "200 Hz · 800 Hz · 3000 Hz" at the right, coloured band header strips and one coloured level line per band, a live spectrum, no legend, no handle labels, no per-band strips. The crossovers sit at other x positions (different frequency scale). Dragging a crossover works in both (40 px: 200 to 253 Hz WebView, 273 Hz Rune). | pairs2/multi-band-compressor-main.png, pairs2/multi-band-distortion-main.png; rn2/i-mb-xo.txt |
| A3-25 | Visual | Moderate | Band names are clear of any line. | In Multi-band Distortion the "High-Mid" band name is struck through by that band's level line. | pairs2/multi-band-distortion-main.png |

#### Parametric EQ

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-27 | Text | Minor | Plot title "EQ CURVE". | "FREQUENCY RESPONSE". | pairs2/parametric-eq-main.png |
| A3-28 | Extra | Minor | No axis labels; plain coloured band handles. | Frequency axis labels (50Hz to 10k) and letters in the handles (L, LM, HM, H). | same pair |

Same in both: four bands with square Q handles each side; dragging a handle sets gain and frequency (WebView 8.90 dB / 505 Hz, Rune 7.90 dB / 551 Hz for the same 40 x 30 px drag); Rune's Q handle drag changes Q (1.00 to 0.70).

#### Graphic Equalizer

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-29 | Visual | Moderate | Per band: an always-visible number box "0.0" with "dB", a fader with a round orange thumb and filled track, a number box with the frequency ("1000", "10000") and "Hz". Panel 640 px wide. | Per band: text "+0.0" without unit (click to edit), a fader with a small rectangular outlined thumb and no fill, the frequency as "1k Hz" / "10k Hz" (click to edit). Two extra grey horizontal lines cross the faders. Panel 940 px wide. A 30 px fader drag gives +8.2 dB (WebView +9.2 dB). | pairs2/graphic-equalizer-main.png; rn2/i-geq-drag.txt, rn2/i-geq-edit.txt, rn2/i-geq-fedit.txt |
| A3-30 | Behaviour | Moderate | A band's frequency is limited to stay between its neighbours (band 2: 61 to 999 Hz; a larger typed number becomes 999). | No such limit: 5000 typed into band 2 is accepted ("5k Hz"), above band 3 at 1 kHz. | output of steps/i3.json and i4.json; rn2/i-geq-f5000.txt |

Same in both: five bands, Reset sets the gains to 0 and keeps the frequencies, double-click on a fader sets 0 dB.

#### Signal Analyzer (idle state only)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-31 | Layout | Moderate | Title "SIGNAL ANALYZER"; 11 tiles in rows of four; panel 633 px wide and 677 px tall with one large display area. | Title "SIGNAL ANALYZER METRICS"; 12 tiles in rows of six (an extra "MODE" tile); 940 px wide, 507 px tall with two shorter display areas. | pairs2/signal-analyzer-main.png |
| A3-32 | Text | Minor | Tile labels carry the unit in brackets: "PEAK (DBFS)", "RMS (DBU)", "MOMENTARY (LUFS)", "SHORT-TERM (LUFS)", "INTEGRATED (LUFS)". | "PEAK dBFS", "RMS dBu", and "MOMENTARY", "SHORT-TERM", "INTEGRATED" without LUFS. | same pair |
| A3-33 | Missing | Minor | Status at the top right: "Waiting for live analyzer data…". | No status text. | same pair |
| A3-34 | Extra | Minor | No sub-headings over the display; nothing below it. | Headings "SPECTROGRAM (TIME → · FREQ ↑)" with "-120..0 dB" and "BARK PERCEPTION SPECTRUM"; a line "No editable parameters." at the bottom. | same pair; rn2/signal-analyzer-main.txt |

#### Spatial 3D

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-35 | Layout | Moderate | The position display is above the Main / Advanced tabs. | It is below the tabs. | pairs2/spatial-3d-main.png |
| A3-36 | Missing | Moderate | Title "SOURCE POSITION", "Best on headphones" at the right, and the help line "Drag the radar to pan and set distance, drag the arc for height. Shift for fine, double-click to reset." | None of the three. A readout block is added instead: "3D SPATIAL RADAR · HEADPHONES", "Azimuth: +0°  Elevation: +0°  Distance: 1.50 m", "ITD: 0 µs  ILD: +0.0 dB". | same pair |
| A3-37 | Visual | Minor | Readout inside the radar's top-left corner; rings labelled 0.5m, 1m, 5m, 10m; blue source dot; height arc at the far right labelled UP / DOWN. | Readout to the right; only "10m" labelled; orange dot with a line from the centre; arc beside the radar labelled +90° / 0° / -90°. | same pair |

Same in both: dragging the radar sets azimuth and distance, dragging the arc sets elevation (WebView 54° / 2.23 m then 43° elevation; Rune 112° / 3.08 m and 57° for like-sized drags on its larger radar).

#### Pitch Shift

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-38 | Layout | Moderate | One row of standard controls: Semitones "0st", Mix, Engine, Snap to Semitone switch ("On"), Range Min "-12st" and Range Max "12st" as knobs. | A custom "RANGE & QUANTISE" block: a large Semitones knob "+0 st", "Min: -12" and "Max: +12" as text with small "-" / "+" buttons instead of knobs, a Snap to Semitone switch without state text; Mix and Engine in a separate group below. | pairs2/pitch-shift-main.png; rn2/i-ps.txt |
| A3-39 | Visual | Minor | - | The four "-" / "+" buttons are 22 px, drawn dim, and their text overflows its box by 3.4 to 5.6 pt (layout warnings in the tree). They do work (Min -12 to -11, Max +12 to +11). | rn2/pitch-shift-main.txt, rn2/i-ps.txt |

#### Convolution Reverb

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-40 | Extra | Minor | Empty IR slot: label "IR", previous / next arrows, "Choose an IR / or drop a .wav file here / Browse". | Same label, text and arrows, plus a clear "x" button on the empty slot. | block convolution-reverb-main in compare2-all.txt; rn2/convolution-reverb-main.png |

#### Verbal (custom layout)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-41 | Broken | Critical | REVERB (Machine, Decay to Output) on one row, HOLD (Hold, Hold Mode) and MACHINE (Size, Mid EQ) below it; everything inside the faceplate. | The HOLD group is placed to the right of REVERB and runs 153 pt past the layout: the Hold switch sits on the stripe at the edge and the Hold Mode knob is at x = 1100, beyond the layout's right edge (1096), so it is cut off and cannot be reached. Only the Standard controls view (the sliders button) brings it back. | pairs2/verbal-main.png; rn2/verbal-main.txt (overflow warning), rn2/i-laystd.txt |
| A3-42 | Visual | Moderate | Faceplate scaled to the full width; controls sit in the inset below the logo; the Machine picker shows the machine's icon. | Faceplate drawn in a 912 px box with the REVERB group overlapping the bottom of the "Verbal" logo; the Machine picker has no icon. | pairs2/verbal-main.png |
| A3-45 | Layout | Minor | Effects with a custom layout have two icon buttons right of the On switch (standard controls, layout menu). | A sliders button and a named chip ("Verbal", "Custom layout") left of Presets. (Shell item, see section 2.) | pairs2/verbal-main.png, pairs2/auto-arpeggiator-main.png |

#### Auto Arpeggiator (custom layout)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-43 | Broken | Critical | All ten controls are on the pedal face: Timing and Pattern on one row, Envelope and Trigger (Pitch Trigger, Pitch) on the next, Mix below. | Timing, Pattern, Envelope and Trigger are put on one row that overflows the pedal by 185 pt: Pitch Trigger (x = 1048) and Pitch (x = 1130) are outside the layout box (right edge 988), cut off and out of reach; Release sits on the edge. | pairs2/auto-arpeggiator-main.png; rn2/auto-arpeggiator-main.txt |
| A3-44 | Visual | Major | The whole pedal picture is scaled to fit; the controls are small translucent knobs (27 px) that suit the artwork. | The picture is drawn larger than its box and cropped (case edges cut at left, right and bottom), with the standard dark 38 px knobs and larger labels. | pairs2/auto-arpeggiator-main.png |

#### Splitter

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-46 | Text | Minor | Section "BRANCHES" with buttons "2", "3", "4". | "PARALLEL BRANCHES" with buttons "2 Branches", "3 Branches", "4 Branches". | pairs2/splitter-main.png |
| A3-47 | Missing | Moderate | Two hint lines: one explains the current routing mode ("Position moves the signal from branch 1 to branch 2", "Only the chosen branch plays; the others ring out", "Soft playing to branch 1, hard to branch 2", "Notes below the split note to branch 1, the rest to branch 2", "Left to branch 1, right to branch 2"), the other says "New branches start empty. Only an empty branch can be removed." | No hint in any mode. | wv/split-mode-1..5.txt; rn2/split-mode-1..5.txt |
| A3-48 | Layout | Minor | Branch section above the tabs, buttons at the left. | Below the tabs, buttons at the right. | pairs2/splitter-main.png |
| A3-49 | Text | Minor | The Advanced tab is empty. | The Advanced tab shows "No advanced parameters for this effect." | wv/splitter-advanced.txt; rn2/splitter-advanced.txt |
| A3-53 | Layout | Major | With a Splitter and Mixer in the chain the chain stays on one row and the whole Splitter panel is visible at 1280 x 820. | The chain wraps (Output on a second row) and the branch lanes are tall, which leaves 259 px for the panel: the Mode knob's value and everything below it are under the fold. (Chain layout belongs to another area; listed because it hides the panel's controls.) | pairs2/mixer-real-main.png; rn2/split-real-main.txt (stage 0,518 1280x259) |

Same in both: Mode values Copy, Blend, Switch, Dynamics, Pitch, Stereo, and the parameters each mode shows (Blend: Position, Curve, Crossfade; Switch: Branch, Crossfade; Dynamics: Detect, Threshold, Width, Release, Crossfade; Pitch: Split Note, Unpitched, Crossfade; Stereo: none), with the same defaults.

#### Mixer

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-50 | Text | Moderate | Each input has a green switch that is on, labelled "Active". | A switch that is off, labelled "Mute". Same state, opposite sense. | pairs2/mixer-real-main.png |
| A3-51 | Text | Minor | Input strip values "0.00dB", "C", "0.00ms". | "0.0dB", "C", "0.0ms" (one decimal); Master stays "0.00dB". | wv/mixer-real-main.txt; rn2/mixer-real-main.txt |
| A3-52 | Layout | Minor | Master knob centred in its own card under the strips; strip knobs 38 px. | Master at the left; strip knobs 32 px. | same dumps |

Same in both: title "INPUT CHANNELS", one strip per branch named after its source ("Splitter"), Level, Pan, Delay, Master.

#### Composite effects

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A3-54 | Extra | Minor | No banner. | A banner above the knobs: "COMPOSITE EFFECT  Clean Jazz Channel · 3 exposed params" (also on the other two composites). | pairs2/composites.png |
| A3-55 | Extra | Minor | Supercharged Neural Amp: the "Amp Model" and "Cab IR" slots have no arrows. | Both slots have previous, next and clear buttons. | pairs2/composites.png |
| A3-56 | Layout | Minor | Supercharged Neural Amp: eight knobs on one row. | Seven on the first row, "Reverb" alone on a second row (follows from A3-10). | pairs2/composites.png |

Same in both: parameters, order, values, slot labels and empty-slot texts of all three composites.

### Claims of docs/reviews/rune-webview-audit-2026-12-19.md checked for this area

| Audit row | Claim | Result at 8064febb |
|---|---|---|
| 5.1 per-effect icons | fixed in 5156ab68 | Partly. Per-effect icons show in the library; the two effects with a picture icon (Auto Arpeggiator, Verbal) still show the category icon (A3-06). |
| 5.3 FX library is a modal | not claimed | Not fixed (A3-07). |
| 6.1 Effect Presets popover collapsed | fixed in 5156ab68 | Fixed. Chorus lists seven factory presets and the Save row (rn2/i-presets.png). |
| 6.2 Effect layout picker collapsed | fixed in 5156ab68 | Fixed. Verbal shows "Standard controls" and "Verbal 1200×576 · Factory" with the Apply-to scopes (rn2/i-laypick.png). |
| 6.4 Noise Gate order and Mode control | fixed in 4a0b8889 | Fixed. "NOISE FLOOR" card above the tabs, upper-case title, Mode is a knob (pairs2/noise-gate-main.png). |
| 6.5 extra header controls, wider card | fixed in 4a0b8889 | Partly. The "⋯" button is gone and the meter is a thin peak rail; the card is still 940 px wide for every effect (A3-10). |
| Resolution: same-type replace is a no-op | fixed in 68e80be7 | Fixed. Doubler replaced by Doubler keeps 33.00 ms / 0.43 (rn2/i-same.txt). |
| Resolution: slot-specific titles and drop hints | fixed in 4a0b8889 | Fixed for Convolution Reverb and the Supercharged Neural Amp slots. |

### Fixed since the first pass

| What | Old shot (2cdc533f) | New shot (8064febb) |
|---|---|---|
| Two-value parameters were drawn as switches (33 parameters: Sync in ten effects, Mode, Engine, Tracking, Shape, Listen, Direction, Stereo, Control, Size); they are knobs again as in the WebView | rn/chorus-main.png, rn/digital-delay-main.png | rn2/chorus-main.png, rn2/digital-delay-main.png |
| Stereo Link (Noise Gate, Opto, VCA) was a switch; now a knob | rn/noise-gate-advanced.png | rn2/noise-gate-advanced.png |
| Noise Gate: the "Noise Floor" card was below the tabs with a title-case title; now above the tabs in upper case | rn/noise-gate-main.png | rn2/noise-gate-main.png |
| Multi-band Gate: title "Noise Floor by Band" is now upper case | rn/multi-band-gate-main.png | rn2/multi-band-gate-main.png |
| Convolution Reverb: the slot label was "IMPULSE RESPONSE", the hint "Choose a .nam model or a .wav impulse response.", no arrows; now "IR", "or drop a .wav file here", previous / next arrows | rn/convolution-reverb-main.png | rn2/convolution-reverb-main.png |
| FX library showed one icon per category; now per-effect icons (except A3-06) | rn/fxlib-all.png | rn2/fxlib-modulation.png |

Every other first-pass finding in this area is still present and is listed above with its current evidence.

### New since the fixes

| ID | Kind | Severity | What | Evidence |
|---|---|---|---|---|
| A3-40 | Extra | Minor | A clear "x" button on the empty Convolution Reverb slot (came with the new arrows). | rn2/convolution-reverb-main.png |

Not a finding, for the record: the effect header no longer has a Replace button or "⋯" menu. Replace is reached by double-clicking the chain node or from its context menu, as in the WebView.

### Could not reach or verify

- Plugin Host: not offered by the Rune library, so its panel has no Rune side (A3-03). WebView side: wv/plugin-host-main.png.
- Live data (Signal Analyzer values and spectrogram, multi-band plots with signal, the result of gate Learn): the WebView host passes no audio to the plugin, so only the idle state was compared. Rune showed live data.
- Mouse-wheel direction on knobs: both change the value, but the sign convention of the Rune script's wheel step is not known, so the direction was not compared.
- Rune value editor focus: in scripted runs a tap on a knob's value opened the editor, but typed text and Enter reached it only after a second tap on the editor itself. Not confirmed with a real mouse and keyboard.
- Guitar to MIDI: default mode only. Splitter and Mixer: two empty branches only (3 and 4 branches, and branches holding effects, not opened).
- Window size: only 1280 x 820 was compared (Rune also at 1280 x 1200 to reach controls under the fold).
- Pickup Match panel: not opened (the feature is off; only its presence in the Rune library was recorded).
- Not compared, other reviewer's area: Neural Amp (NAM), Neural FX (NAM), IR Cabinet, Simple Cabinet, blends, designers, the generic effect shell.

## 4. Tones: Community Presets, Your Presets, TONE3000, Library and their modals

Rune build under review: `8064febb`. WebView reference: `core/ui` (unchanged since the first pass).
WebView shots: `D:\t\rr\a4\wv\`. Rune shots at `8064febb`: `D:\t\rr\a4\rn2\`. Rune shots of the first pass (`2cdc533f`, stale, kept for before/after): `D:\t\rr\a4\rn\`.
Rune accessibility-tree dumps (bounds and text of every element, used for the measurements below): `D:\t\rr\a4\rune\tree-<shot>.json`.
All shots are 1280x820 unless the name ends in `-1526` (1526x915). Both sides signed out; live Tone Sharing and TONE3000 data, so download counts differ between shots taken at different times (not a finding).

Status: complete for `8064febb`. 54 findings (A4-01 to A4-54): 0 Critical, 6 Major, 24 Moderate, 24 Minor. By kind: Layout 17, Text 12, Behaviour 8, Broken 6, Missing 5, Visual 3, Extra 3.
None of the findings is on the "Different on purpose" list of the 2026-12-14 review: that list has no Tones-page entry apart from Preset Details and Delete for factory presets, which behave the same on both sides here.

### Coverage

| Screen / modal | WebView shot | Rune shot | Compared |
|---|---|---|---|
| Tones tab strip | `wv/01-community` | `rn2/01-community` | yes |
| Community > Presets, cards (1280 and 1526) | `wv/01-community`, `wv/01-community-1526` | `rn2/01-community`, `rn2/01-community-1526` | yes |
| Community > card hover / tooltips | `wv/02-card-hover` | `rn2/02-card-hover` | yes |
| Community > Latest packs strip, scrolling | `wv/01-community` | `rn2/01c-strip-wheel`, `rn2/01d-strip-drag`, `rn2/01e-strip-hwheel` | yes |
| Community > Packs | `wv/03-packs` | `rn2/03-packs`, `rn2/03b-packs-bottom` | yes |
| Community > Installed (empty) | `wv/04-installed` | `rn2/04-installed` | partly (nothing installed on either side: no download made) |
| Community > My Content (signed out) | `wv/05-mine` | `rn2/05-mine` | partly (signed out only) |
| Community > List view (presets, packs) | `wv/06-list`, `wv/07-packs-list` | `rn2/06-list`, `rn2/07-packs-list` | yes |
| Community > search (typing, Enter, no match) | `wv/08-search-mesa`, `wv/09-search-empty` | `rn2/08b-search-noenter`, `rn2/08-search-mesa`, `rn2/09-search-empty` | yes |
| Community > tag filter, Clear, tag on a card | `wv/10-tag-filter`, `wv/11-after-clear` | `rn2/01b-tags`, `rn2/10-tag-filter`, `rn2/10b-tag-clear`, `rn2/10c-card-tag-click` | yes |
| Community > pagination / Load More | `wv/01-community` | `rn2/12-bottom`, `rn2/12b-loadmore` | yes |
| + Create Pack (signed out: disabled) | `wv/13-newpack` | `rn2/13-newpack` | yes |
| Sign-in / Account modal | `wv/14-signin` | `rn2/14-signin`, `rn2/25-signin-scene` | yes (capture only, nothing sent) |
| Community preset detail | `wv/15-item`, `wv/15b-item-bottom` | `rn2/15-item`, `rn2/15b-item-bottom`, `rn2/15c-item-cardclick`, `rn2/26-item-scene` | yes |
| Share (copy link) | `wv/16-share` | `rn2/16-share` | yes |
| Preview flow | `wv/17-preview` | `rn2/17-preview`, `rn2/17b-preview-stop` | yes |
| Pack view modal | `wv/18-pack-view` | `rn2/18-pack-view`, `rn2/18b-latest-pack-click` | yes |
| Publish while signed out | `wv/20-publish-signedout` | `rn2/20-publish-signedout` | yes |
| Publish Preset modal | `wv/21-publish-forced`, `wv/21b-publish-forced-bottom` | `rn2/21-publish-scene` | partly (WebView modal shown by forcing `display:flex`, Rune by scene `dialog-sharing-publish`; neither reached through the signed-in flow) |
| Create Pack modal | `wv/22-pack-create-forced` | `rn2/22-pack-create-scene` | partly (same reason) |
| Share terms / consent | `wv/23-consent-forced` | none (inline checkbox, only shown when consent is outstanding) | partly (Rune side read from `nano-rune/src/ui/tones.rs:3866-3943`) |
| Creator profile | none (fields are part of the Account modal when signed in; read from `core/ui/ui-components/modals/tone-sharing-signin-modal.html`) | `rn2/24-profile-scene` | partly (no sign-in allowed) |
| Your Presets main (1280, 1526, without setlist) | `wv/30-local`, `wv/30-local-1526`, `wv/31-local-nosetlist` | `rn2/30-local`, `rn2/30-local-1526`, `rn2/31-local-nosetlist`, `rn2/31-local-nosetlist-1526` | yes |
| Your Presets > source filter, sort, tag filter, search, empty states | `wv/32-local-user-empty`, `wv/33-local-search`, `wv/34-local-search-empty`, `wv/35-local-fav-empty`, `wv/36-local-recents` | `rn2/32-local-user-empty`, `rn2/32a-local-sort`, `rn2/32b-local-tags`, `rn2/33-local-search`, `rn2/34-local-search-empty`, `rn2/44-fav-folder`, `rn2/36-local-recents`, `rn2/45-top-rated` | partly (Favourites empty text not re-shot on Rune: one favourite exists in the sandbox) |
| Your Presets > folder rail, folder hover, right-click | `wv/37-local-folder`, `wv/38-local-folder-rclick` | `rn2/37-local-folder`, `rn2/37b-folder-rename`, `rn2/37c-folder-delete`, `rn2/37d-new-folder`, `rn2/38-local-folder-rclick` | yes (delete not confirmed, folder not created) |
| Your Presets > card: click, right-click, rating, favourite | `wv/39-local-card-rclick`, `wv/40-local-rated-fav` | `rn2/39-local-card-rclick`, `rn2/40-rate3`, `rn2/40b-rate3-again`, `rn2/41b-card-click-long` | yes |
| Preset Details modal | `wv/42-details`, `wv/42b-details-bottom` | `rn2/42-details`, `rn2/42b-details-bottom` | yes |
| Setlist builder (pads, drag, bank edit, add bank, bank select, pads count) | `wv/46-setlist-drag`, `wv/47-setlist-pad-hover`, `wv/48-setlist-bank-edit`, `wv/49-setlist-add-bank` | `rn2/46-setlist-drag`, `rn2/47b-pad-assigned-hover`, `rn2/48-setlist-bank-edit`, `rn2/49a-pads-dd`, `rn2/49b-prev-bank-click`, `rn2/49c-bank-jump` | yes |
| TONE3000 > Discover (1280, 1526, bottom) | `wv/50-t3k-discover`, `wv/50-t3k-discover-1526`, `wv/51-t3k-discover-bottom` | `rn2/50-t3k-discover`, `rn2/50-t3k-discover-1526`, `rn2/51-t3k-discover-bottom` | yes |
| TONE3000 > Search, categories, sort, pager | `wv/52-t3k-categories`, `wv/53-t3k-search`, `wv/54-t3k-search-plexi` | `rn2/52-t3k-categories`, `rn2/53-t3k-search`, `rn2/53a-t3k-sort`, `rn2/53b-t3k-arch`, `rn2/54-t3k-search-plexi`, `rn2/54b-t3k-search-bottom` | yes |
| TONE3000 > By Audio | `wv/55-t3k-audio` | `rn2/55-t3k-audio`, `rn2/55a-t3k-audio-gear` | partly (no audio file chosen, no search run) |
| TONE3000 > Favourites (signed out) | `wv/56-t3k-favs` | `rn2/56-t3k-favs` | partly (signed out only; sign-in button not pressed) |
| TONE3000 > tone detail, creator view | `wv/57-t3k-detail`, `wv/57b-t3k-detail-bottom`, `wv/58-t3k-creator` | `rn2/57-t3k-detail`, `rn2/57b-t3k-detail-bottom`, `rn2/58-t3k-creator` | yes (no import, no preview) |
| TONE3000 "API key required" modal | `wv/59-t3k-required-forced` | none | no (dead markup in the WebView: no script opens it; Rune has only the strings) |
| Library main (1280, 1526) | `wv/60-lib`, `wv/60-lib-1526` | `rn2/60-lib`, `rn2/60-lib-1526` | yes |
| Library > kind, tags, sort, filters, tools menus | `wv/61-lib-kind` to `wv/65-lib-tools` | `rn2/61-lib-kind` to `rn2/65-lib-tools` | yes |
| Library > pack header, pack menu, open pack, pack Details | `wv/66-lib-pack-menu`, `wv/67-lib-pack-open`, `wv/67b-lib-pack-open-meta`, `wv/73-lib-pack-details` | `rn2/66-lib-pack-hover`, `rn2/67-lib-pack-open` | yes |
| Library > row menu, details, used by, edit | `wv/68-lib-row-menu`, `wv/69-lib-row-usedby`, `wv/70-lib-row-details`, `wv/71-lib-row-edit` | `rn2/76-lib-row-menu`, `rn2/77-lib-row-info`, `rn2/78-lib-row-used`, `rn2/79-lib-row-edit` | yes (nothing saved or deleted; listen not pressed) |
| Library > bulk selection | `wv/72-lib-bulk` | `rn2/75-lib-row-check`, `rn2/75b-lib-row-hover`, `rn2/73-lib-bulk-scene` | yes (no bulk action run) |
| Library > favourites filter, search, no match, Favourites and All folders places | `wv/74-lib-fav-filter`, `wv/75-lib-search`, `wv/76-lib-search-empty`, `wv/77-lib-rail-favs`, `wv/78-lib-rail-folders` | `rn2/68-lib-search`, `rn2/69-lib-search-empty`, `rn2/70-lib-favs`, `rn2/71-lib-allfolders`, `rn2/72-lib-all` | yes |
| Library > Add folder…, folder index views, paging | none | none | no (see the last section) |

### Findings

Severity: Critical = unusable or a control out of reach; Major = wrong or missing part a user notices at once; Moderate; Minor.

#### Community Presets

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-01 | Broken | Major | Pack cards show no preset count; the pack view shows the real one ("6 PRESETS" for _MV_GTR_LEAD). | Every pack says "1 preset": in the Latest packs strip, on the Packs cards and in the Packs list. The first pack opens with 6 presets. | `rn2/01-community`, `rn2/03-packs`, `rn2/07-packs-list`, `rn2/18-pack-view` vs `wv/03-packs`, `wv/18-pack-view` |
| A4-02 | Behaviour | Major | Search filters while typing; header becomes "SEARCH RESULTS" with the filtered list. | Typing changes the header to "SEARCH RESULTS" but the list stays unfiltered (first card is still "Synergy Vai Pre" for "mesa"); the search only runs on Enter. | `rn2/08b-search-noenter` vs `rn2/08-search-mesa`, `wv/08-search-mesa` |
| A4-03 | Layout | Moderate | Latest packs strip: tall artwork cards (about 168x210) with title, "pack" pill, full artwork, creator avatar + name and three icon buttons (details, download, share); a horizontal scrollbar under the strip. | Strip is back, but as 240x106 banners: "PACK" badge, the wrong count, "by Bukowski" text without avatar, artwork cropped to a band, no action buttons (a click opens the pack). No scrollbar or arrows: a vertical wheel scrolls the page and a drag does nothing, only a horizontal wheel / trackpad moves the strip, so with a plain mouse packs 5-10 cannot be reached from here. | `rn2/01-community`, `rn2/01c-strip-wheel`, `rn2/01d-strip-drag`, `rn2/01e-strip-hwheel` vs `wv/01-community` |
| A4-04 | Layout | Moderate | Preset cards are small (about 190x150): 5 per row at 1280, 7 per row at 1526; titles wrap to two lines so the whole name reads; one-line description. | Cards are 250x202: 4 per row at 1280, 5 per row at 1526, so about half as many presets per screen; titles are one line with an ellipsis ("Synergy Vai Pre - LoveGod (Slm…"); descriptions run to three lines. | `rn2/01-community`, `rn2/01-community-1526` vs `wv/01-community`, `wv/01-community-1526` |
| A4-05 | Behaviour | Moderate | Footer pinned under the list, always visible: "Load More" + "36 loaded"; Load More appends the next 36. | "Page 1 · 24 presets" + "Load More" sits at the end of the scrolled list (not visible until the bottom). Load More replaces the list with page 2 (a "Prev" button appears, the count stays 24) instead of adding to it; page size is 24, not 36. | `rn2/12-bottom`, `rn2/12b-loadmore` (tree: 24 items, "Page 2 · 24 presets", `com/prev-p`) vs `wv/01-community` |
| A4-06 | Text | Moderate | My Content while signed out: "Sign in to view your content." | "No match was found". | `rn2/05-mine` vs `wv/05-mine` |
| A4-07 | Text | Minor | Search with no result: `No community presets match "zzzqqqxxx".` | "No match was found", centred. | `rn2/09-search-empty` vs `wv/09-search-empty` |
| A4-08 | Layout | Moderate | Packs view: 5 artwork cards per row (190x210), artwork fills the card; footer "Previous / Next / Page 1 · end of results". | 4 cards per row (250x172), artwork used as a darkened background behind the text; one-line titles; no pager at all at the end of the list. | `rn2/03-packs`, `rn2/03b-packs-bottom` vs `wv/03-packs` |
| A4-09 | Layout | Minor | List view: 34 px rows, download badge beside the title; the Latest packs strip also becomes list rows. | 46 px rows, "25 downloads" as plain text at the right; the Latest packs strip stays as cards. | `rn2/06-list` vs `wv/06-list` |
| A4-10 | Extra | Minor | No refresh control; anonymous presets show no creator line; tags on cards are plain labels. | Refresh button right of Clear; anonymous presets show "Community" as creator; clicking a tag on a card sets the tag filter. | `rn2/01-community`, `rn2/12-bottom` ("Pop Punk"), `rn2/10c-card-tag-click` |
| A4-11 | Layout | Minor | Empty-state lines (Installed, My Content, no match) sit top-left of the list area. | Same lines are centred horizontally. | `rn2/04-installed` vs `wv/04-installed` |

#### Community preset detail, preview, share, pack view

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-12 | Broken | Major | While previewing, the preset pill is replaced by an orange banner "Previewing preset: <name>" with a ✕; SAVE is disabled; the card is outlined. | The banner "Previewing Tone Sharing preset: … / Stop preview" is drawn under the pill and cut in half by the bottom edge of the control bar (text and button unreadable). The pill stays and shows the previewed name with "Factory • Unsaved"; SAVE and Edit are enabled. A second "Previewing: …" chip appears in the tab row plus a toast. | `rn2/17-preview` vs `wv/17-preview` |
| A4-13 | Broken | Moderate | Detail tile "EFFECTS 8" for Synergy Vai Pre - LoveGod. | "EFFECTS 6" for the same preset (Input and Output not counted). | `rn2/15-item` vs `wv/15-item` |
| A4-14 | Layout | Moderate | Signal chain fits the modal width up to the mixer; nodes carry status dots and "+" markers between them; the empty dry lane is a thin line. | Chain is drawn larger and does not fit: the mixer and output are off the right edge and need the modal's own arrow buttons / scroll bar under the chain; no status dots or "+" markers; the empty lane is a full-height box. | `rn2/15-item`, `rn2/15b-item-bottom` vs `wv/15-item` |
| A4-15 | Visual | Minor | Purple accent line on top of the modal, purple "COMMUNITY PRESET" badge, plain "Share" button. | Orange gradient header, orange badge, Share button with icon. | `rn2/15-item` vs `wv/15-item` |
| A4-16 | Text | Minor | Share toast: "Share link copied: https://…/share/item/…" (the link is shown). | "Share link copied to clipboard." (no link). | `rn2/16-share` (tree: toast text) vs `wv/16-share` |
| A4-17 | Layout | Major | Pack view: hero with the pack artwork, "PACK" badge, title, "6 PRESETS", share and download icon buttons; each row labelled "PRESET" with three icon buttons; height fits the content. | Plain 540x640 dialog, half of it empty: title, "by Bukowski", a "Tip: Connect Tone3000 in Settings…" line, rows with text buttons Details / Preview / Install, then "Share pack", Close, "Install Full Pack". No artwork, no badge, no preset count. | `rn2/18-pack-view` vs `wv/18-pack-view` |
| A4-18 | Text | Minor | Actions are called "Download" (preset, pack). | Card tooltips say "Download preset/pack" but the pack view says "Install" / "Install Full Pack". | `rn2/18-pack-view` vs `wv/18-pack-view` |

#### Sign-in, publish, pack and profile modals

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-19 | Behaviour | Moderate | "Account" modal: status "Signed out", EMAIL and ONE-TIME CODE fields together, "Send Code". When signed in the same modal holds creator name, bio, avatar image, Sign Out, Save Profile. | "Sign In to Tone Sharing": one sentence, e-mail field only, Cancel + "Send Sign-In Code" (the code field is a later step). Profile is a separate "Creator Profile" modal. | `rn2/14-signin` vs `wv/14-signin` |
| A4-20 | Missing | Moderate | Profile has an avatar image upload and a multi-line bio. | "Creator Profile": Creator Name, single-line Bio, Sign Out, Cancel, Save Profile; no avatar image. | `rn2/24-profile-scene` vs `core/ui/ui-components/modals/tone-sharing-signin-modal.html` |
| A4-21 | Behaviour | Moderate | Publishing asks for the share terms in a separate modal "Share Preset Terms" (CC-0 text, agree checkbox, "Agree and Continue"). | No terms modal: an inline agree checkbox is added to the publish modal while consent is outstanding (`tones.rs:3866`), and "Publish Now" stays disabled until it is ticked. | `wv/23-consent-forced`; Rune from source (not shown in `rn2/21-publish-scene`) |
| A4-22 | Text | Minor | Publish modal: "ADD TO PACK AFTER PUBLISHING (OPTIONAL)", select "Or add to existing draft pack…", button "Upload + Publish"; height fits. | Subtitle with the preset name (extra), "ADD TO PACK (OPTIONAL)", select "(No pack)", button "Publish Now"; fixed 600 px card with a blank band above the buttons. | `rn2/21-publish-scene` vs `wv/21-publish-forced` |
| A4-23 | Text | Minor | Create Pack modal: native file input for the image, "MY PUBLISHED PRESETS". | "Choose Pack Image" button + hint "Pack images take PNG, JPEG, WebP or GIF files.", "MY PRESETS ON TONE SHARING"; fixed 520 px card, lower half blank when there are no presets. | `rn2/22-pack-create-scene` vs `wv/22-pack-create-forced` |

#### Your Presets

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-24 | Broken | Major | Setlist builder: Previous / Next bank are 48x71 buttons either side of the bank card, labelled with the bank they go to ("First", "Last", bank name). | Both buttons have zero width (`sl/prev/true` and `sl/next/true` are 0x64 in the tree); only a small triangle shows at each edge of the bank card and clicking it does nothing (bank stays "BANK 2"). With two or more banks the bank select above still works; it is the only way to change bank. | `rn2/30-local`, `rn2/49b-prev-bank-click`, crop `D:\t\rr\a4\crop\48.png` vs `wv/49-setlist-add-bank` |
| A4-25 | Layout | Moderate | Preset cards are about 105 px tall: title, heart, folder path, stars, Details, Load. Without the setlist 4 columns at 1280; with it 2 columns and 4 rows visible. | Cards are 124-135 px tall because each also shows tag pills and, where present, a description line. Without the setlist 3 columns at 1280 (337 px wide) and still 3 at 1526 (419 px); with it 2 columns and 3.5 rows. | `rn2/30-local`, `rn2/31-local-nosetlist`, `rn2/31-local-nosetlist-1526` vs `wv/30-local`, `wv/31-local-nosetlist` |
| A4-26 | Behaviour | Moderate | Tags and the tag select only appear for presets that have been loaded or opened in Details once (the list summaries carry no tags), so a fresh profile has no tag filter. | "All tags" select is always there with 7 tags (ambient, atmospheric, clean, crunch, high-gain, lead, rhythm) and every card shows its tags from the start. | `rn2/30-local`, `rn2/32b-local-tags` vs `wv/30-local` |
| A4-27 | Extra | Moderate | Folder rail is read-only in this tab: Recents, Favourites, All Presets, folder tree with counts. | Rail adds a "New folder…" field with an add button, and on hover every folder (factory pack folders included) gets Move to root, Rename and Delete buttons; Delete asks "Delete folder 'Cleans'? (Presets inside will remain in All Presets.)". | `rn2/37-local-folder` (crop `D:\t\rr\a4\crop\37.png`), `rn2/37b-folder-rename`, `rn2/37c-folder-delete`, `rn2/37d-new-folder` vs `wv/37-local-folder` |
| A4-28 | Layout | Minor | Toolbar: wide search field (265 px, no icon); the Setlist toggle wraps to a second row at 1280. | Search field is 140 px with a magnifier icon; Setlist toggle stays in the toolbar row, with an icon. | `rn2/30-local` vs `wv/30-local` |
| A4-29 | Visual | Minor | Rated stars are orange. | Rated stars are red. | crop `D:\t\rr\a4\crop\40.png`, `rn2/30-local` vs `wv/40-local-rated-fav` |
| A4-30 | Broken | Moderate | Preset Details tile "EFFECTS 9" for Acoustic Sim. | "EFFECTS 7" for the same preset (same cause as A4-13: Input and Output are left out). | `rn2/42-details` vs `wv/42-details` |
| A4-31 | Layout | Minor | Preset Details: height fits the content (about 470 px); pink accent line on top; folder tile is one line with ellipsis; chain has status dots and "+" markers and a native scrollbar. | Fixed 920x740 card, the lower 40 % empty; orange gradient header; a tag row above the tiles; folder tile wraps to two lines; chain without dots / "+" markers, with arrow buttons and a bar under it. | `rn2/42-details` vs `wv/42-details` |
| A4-32 | Visual | Minor | Setlist builder: an assigned pad is filled green with a round ✕ and is tagged "CURRENT" when it holds the loaded preset; toast "Path saved: Pad 1: Acoustic Sim"; edit mode has a "NAME" label; bank select reads "Bank 2 · Bank 2"; pads 150x84. | Assigned pad looks like an empty one with the name, "DRAG TO MOVE" and a small ×; no mark for the loaded preset; toast "Acoustic Sim on Pad 2"; no "NAME" label; "Bank 2: Bank 2"; pads 138x75 (all 8 fit without scrolling). | `rn2/46-setlist-drag`, `rn2/41-card-click`, `rn2/48-setlist-bank-edit` vs `wv/46-setlist-drag`, `wv/48-setlist-bank-edit` |

Same on both sides (checked at `8064febb`): source filter All / User / Factory; sort options Name A-Z / Top rated; count text ("21 presets", "4 of 21 presets"); empty-state texts (User filter with "Browse Community Presets" button, "No presets match this search."); clicking a card loads it; clicking the current rating clears it; no context menu on cards or folders; drag of a card onto a pad.

#### TONE3000

Nothing in this tab changed between `2cdc533f` and `8064febb`: every first-pass difference is still there.

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-33 | Layout | Moderate | By Audio: a drop zone "Drop a guitar audio file here or Choose Audio File…", formats "WAV, MP3, M4A, FLAC, OGG, or AIFF · Select 2–60 s of isolated guitar…", Gear select, "Verified creators only" checkbox, "Find Matching Tones", hint line under it. | Different design: heading "Tone2Vec Similarity Search (A2 NAM Captures)", a path text field "Path to audio file (.wav / .mp3 / .flac)…" with Browse, "Snippet 0.0s – 10.0s" with Start- / Start+ / End- / End+ buttons, Verified as a toggle button; no drop zone, no M4A / OGG / AIFF, no hint line. | `rn2/55-t3k-audio`, `rn2/55a-t3k-audio-gear` vs `wv/55-t3k-audio` |
| A4-34 | Text | Moderate | Sort options: Most Popular / Most Recent / Trending / Name A-Z. | Most Popular / Trending / Newest / Best Match / Name (A–Z): different order, "Newest" for "Most Recent", extra "Best Match". | `rn2/53a-t3k-sort` vs `wv/53-t3k-search` (options read by eval) |
| A4-35 | Behaviour | Moderate | "Popular in each category →" opens Search on the first category, Pedals (FX), sorted by Trending. The category rail has no heading and no "All" entry: Pedals (FX) / Preamps / Amps / Full Rigs / Cab IRs / Room & Reverb IRs. | Opens Search on "All Gear" + Trending (473 pages instead of 110). Rail has a heading "GEAR CATEGORY", an extra "All Gear" entry (also the default in Search mode) and "Room / Reverb IRs". | `rn2/52-t3k-categories`, `rn2/53-t3k-search` vs `wv/52-t3k-categories` |
| A4-36 | Missing | Minor | Pinned footer in Discover and Search: "Updated just now" + Refresh, and in Search the pager "Previous / Page 1 of 110 / Next" always in view. | No footer and no "updated" time; refresh is an icon in the toolbar; the pager "Prev / Page 1 / 473 / Next" is at the end of the scrolled results. | `rn2/50-t3k-discover`, `rn2/54b-t3k-search-bottom` vs `wv/50-t3k-discover`, `wv/53-t3k-search` |
| A4-37 | Extra | Minor | Toolbar: search, sort, Search button. | Extra "Any Arch" select (Any Arch / A2 (Latest) / A1) and a refresh icon. | `rn2/53b-t3k-arch` vs `wv/50-t3k-discover` |
| A4-38 | Layout | Minor | Discover: chart 400 px wide with full titles; hero title wraps to two lines, outline "Details" + glass "Import", dots only. | Chart 316 px wide (same at 1526), titles cut ("Fender Tweed Bassman 5F6A 1…"); hero has a "#1 Trending" chip, prev / next arrows, one-line title, filled orange "Details". | `rn2/50-t3k-discover`, `rn2/50-t3k-discover-1526` vs `wv/50-t3k-discover`, `wv/50-t3k-discover-1526` |
| A4-39 | Layout | Minor | Result cards: wrapped title, chips (gear, architecture, @creator), "N models", "NK downloads". | One-line title with ellipsis, "A2" badge on the image, "by X · Full rig", downloads and a ♥ count. | `rn2/52-t3k-categories` vs `wv/52-t3k-categories` |
| A4-40 | Behaviour | Minor | Creator view: chip "Tones by AmalgamAudio ×" inside the toolbar; sort switches to Trending. | Chip on its own row under the toolbar; sort stays "Most Popular". | `rn2/58-t3k-creator` vs `wv/58-t3k-creator` |
| A4-41 | Text | Minor | Favourites signed out: "Sign in with your Tone3000 account to view your favourites." + button + footer (Refresh, pager). | "Sign in with Tone3000 to view your favourites" + button, no footer. | `rn2/56-t3k-favs` vs `wv/56-t3k-favs` |
| A4-42 | Layout | Moderate | Tone detail: kicker "FULL RIG · NAM" above the title, chips under the author, date "Published 4 Sept 2026"; "About this tone" is the wide column with clickable links; tags are plain chips; models list has checkbox, name, A2, "Find similar". | Chips above the title, no kicker, date "Published 2026-09-04"; About is a narrow 310 px column and Models the wide one; URLs are plain text; tags written "#tag"; an extra "License: T3K" line; each model row has extra Preview and Import buttons; poster cards have one-line titles. | `rn2/57-t3k-detail`, `rn2/57b-t3k-detail-bottom` vs `wv/57-t3k-detail`, `wv/57b-t3k-detail-bottom` |

#### Library

| ID | Kind | Severity | WebView | Rune (`8064febb`) | Evidence |
|---|---|---|---|---|---|
| A4-43 | Broken | Major | Every row starts with a visible checkbox; ticking one shows the bulk bar. | The checkbox is not drawn until it is ticked: rows show an empty gap where it sits (also on hover), so bulk selection cannot be found. Clicking the invisible 20x18 spot does tick it and shows the bulk bar. | `rn2/67-lib-pack-open`, `rn2/75b-lib-row-hover` (crop `D:\t\rr\a4\crop\r75h.png`), `rn2/75-lib-row-check` (crop `crop\r75.png`) vs `wv/67b-lib-pack-open-meta` |
| A4-44 | Missing | Moderate | Pack header has a ⋯ menu ("Create blend…") and, when open, two sub-tabs: "Models & IRs" and "Details" (Gear, In your library, Author, source, tags). | No pack menu (nothing on hover either) and no sub-tabs: an open pack only lists its rows. | `rn2/66-lib-pack-hover`, `rn2/67-lib-pack-open` vs `wv/66-lib-pack-menu`, `wv/73-lib-pack-details` |
| A4-45 | Text | Moderate | Pack header: "25 items" (17 models + 8 IRs), plus "by factory-archives" once open. | "25 models" for the same pack, which is wrong for a pack that holds 8 IRs; no author. | `rn2/60-lib`, `rn2/67-lib-pack-open` vs `wv/67-lib-pack-open` |
| A4-46 | Missing | Moderate | Row details (ⓘ) open a panel with tabs "Details" / "Used by (1)": a table (Kind, Path with copy and folder icons, Size, Used by, Creator, Gear, Tone type, Architecture, Sample rate, Date, "All metadata") and a list of the presets that use it, each with play and Edit. Clicking the "In use" badge opens the Used by tab. | One flat block: "290 KB · imported", the path with "Copy path" and "Show in folder" buttons, "Usage: Used by 1: Clean Bass", a creator chip. No tabs, no gear / tone type / architecture / sample rate / date, no "All metadata", no per-preset play or Edit; the "In use" badge is not clickable. | `rn2/77-lib-row-info` (crop `crop\r77.png`), `rn2/78-lib-row-used` vs `wv/70-lib-row-details` (crop `crop\wv70.png`), `wv/69-lib-row-usedby` |
| A4-47 | Layout | Moderate | Row menu > Edit… opens a popover card: Name, Category, Tags, "SUGGESTED" tag chips ("+ bass", "+ Ampeg"), Cancel, Save. | Edit turns the row into an inline strip: name field, category field, "Comma-separated tags" field, Save, ×. No suggested tags. | `rn2/79-lib-row-edit` vs `wv/71-lib-row-edit` |
| A4-48 | Missing | Moderate | Tags button opens a popover: "Find a tag…" search, tag list ("No tags yet."), "Manage tags…". Filters popover ends with "Save these filters…" and Reset; Source has "Imported". | Tags is a plain list with only "All tags". Filters is a 380 px scrolling list (Display and Reset are below the fold): no "Save these filters…" (a separate "Save filter…" field appears under the toolbar once a filter is active), no "Imported" source; wording "Any architecture / A2 models / A1 models", "Not found", "Reset All Filters". | `rn2/62-lib-tags`, `rn2/64-lib-filters`, `rn2/69-lib-search-empty` (crop `crop\r69.png`) vs `wv/62-lib-tags`, `wv/64-lib-filters` |
| A4-49 | Text | Minor | Kind menu shows counts and a tick: All kinds 25 / Models 17 / Amps 5 / Pedals 7 / Full rigs 5 / IRs 8 / Cabs 6 / Reverbs 2. | No counts: All kinds / NAM models / Amps / Pedals / Preamps / Full rigs / IRs / Cabs / Reverbs ("NAM models" for "Models", extra empty "Preamps"). | `rn2/61-lib-kind` vs `wv/61-lib-kind` |
| A4-50 | Text | Minor | Sort: Name (A–Z) / Newest first / Largest first / Creator / In use first. Result count "0 of 25" when filtered. Row menu ends with a greyed "Delete…" and "In use" beside it. | "Newest", "Largest"; count shows just "0"; row menu ends with a heading "IN USE" and no Delete entry. | `rn2/63-lib-sort`, `rn2/69-lib-search-empty`, `rn2/76-lib-row-menu` vs `wv/63-lib-sort`, `wv/76-lib-search-empty`, `wv/68-lib-row-menu` |
| A4-51 | Text | Moderate | Empty states: search or Favourites with no result "Nothing matches." + "Clear filters" button; All folders with no folder "No folders yet. Add one to see the models and IRs in it, without copying them." + "Add folder…" button. | Always "No models or IRs match the current filters." (centred), also for All folders, where no button to add a folder is offered; "Clear all" link at the top left. | `rn2/69-lib-search-empty`, `rn2/70-lib-favs`, `rn2/71-lib-allfolders` (crop `crop\r71.png`) vs `wv/76-lib-search-empty`, `wv/77-lib-rail-favs`, `wv/78-lib-rail-folders` |
| A4-52 | Behaviour | Minor | Opens on "All library". | Opens on "All" (same 25 items here; differs once folders are indexed). | `rn2/60-lib` vs `wv/60-lib` |
| A4-53 | Layout | Minor | Bulk bar: "1 selected / Select all 25 / Tags… / Set category… / ★ Favourite / Delete… / Clear". | Same functions, different controls: "1 selected / Select All / ★ Favourite / Set category select / tag field + Tag + Untag / Delete 1 Library Items / Clear Selection", pinned at the bottom of the list. | `rn2/75-lib-row-check` (crop `crop\r75b.png`), `rn2/73-lib-bulk-scene` vs `wv/72-lib-bulk` |
| A4-54 | Layout | Minor | List starts right under the toolbar. | A 40 px empty band between the toolbar and the first pack; the favourites-only star looks switched on (lit background) while it is off. | `rn2/60-lib`, `rn2/67-lib-pack-open` vs `wv/60-lib` |

Tools ⋯ menu: WebView (REAPER plugin) shows "Import files…", a note that folders are scanned by the standalone app, "Manage tags…", "Stored by the app: 6.4 MB"; Rune (standalone) shows "Import NAM model…", "Import IR…", "Rescan library", "Manage tags…", "LIBRARY STORAGE: 6.4 MB". Rescan is a host difference; the split import entries are a wording difference only (`rn2/65-lib-tools` vs `wv/65-lib-tools`).

Same on both sides: rail entries and counts, search placeholder, row title / "In use" badge / meta line ("Model · Full rigs · by tone3000 · A2 · bass"), row actions listen / favourite / details / more, row menu Edit… / Show in folder / Copy path, grouping by pack.

### Fixed since the first pass

Old shot (`rn\`, `2cdc533f`) -> new shot (`rn2\`, `8064febb`).

- Latest packs strip missing from Community > Presets: now present (`rn/01-community` -> `rn2/01-community`); what is left is A4-01 and A4-03.
- Community card description cut mid-line and running past the card: now wraps and ends with an ellipsis, no overflow warnings in the tree (`rn/01-community` -> `rn2/01-community`).
- Publish Preset modal collapsed to header and buttons (body had zero height): body now shows title, description, 12 tags and add-to-pack (`rn/21-publish-scene` -> `rn2/21-publish-scene`).
- Create Pack modal had only title and a single-line description: now multi-line description, pack image, published presets list, Save Draft and Publish Pack (`rn/22-pack-create-scene` -> `rn2/22-pack-create-scene`).
- Community list footer said "Prev / Page 1 / Next": now "Load More" (`rn/12-bottom` -> `rn2/12-bottom`); position and behaviour still differ, see A4-05.
- Splitter node in the community preset detail showed a wrench icon: now the Y-split icon (`rn/15-item` -> `rn2/15-item`).
- Pack view "Open Share Page" (opened the browser): now "Share pack", copies the link (`rn/18-pack-view` -> `rn2/18-pack-view`).
- Preset Details: Noise Gate and Opto Compressor both drew the same bolt icon: each effect now has its own icon (`rn/42-details` -> `rn2/42-details`).
- Library rail "＋ + Add folder…" (double plus): now one plus (`rn/60-lib` -> `rn2/60-lib`).
- Library tools button drawn as a single dot: now "⋯" (`rn/60-lib` -> `rn2/60-lib`).

Everything else seen in the first pass is unchanged at `8064febb` and is listed above as a finding. The Library rows, row actions, bulk selection and empty states (A4-43, A4-46, A4-47, A4-51, A4-53) were first reached in this pass.

### New since the fixes

- A4-03: the restored Latest packs strip cannot be scrolled with a plain mouse (no scrollbar, no drag, vertical wheel scrolls the page), and its cards carry the wrong "1 preset" count (A4-01).
- A4-05: the new "Load More" button pages (replaces the list, shows "Prev") instead of appending.
- A4-43 (invisible row checkboxes) was not seen in the first pass because the Library rows were not reached then, so it may be older than the fixes.

### Claims in docs/reviews/rune-webview-audit-2026-12-19.md (section 7 and Resolution Summary)

| Claim | Result | Note |
|---|---|---|
| 7.1 Latest packs carousel restored | Partly | Present; different card form, wrong count, no scrollbar (A4-01, A4-03). |
| 7.2 Community card clipping eliminated | Fixed | `rn2/01-community`, `rn2/12-bottom`. |
| 7.3 Library double "+" removed, crushed ". ▾" replaced | Fixed | `rn2/60-lib`. |
| 7.3 Pack headers lack the ⋯ pack menu | Not fixed | Not claimed in the summary; still missing (A4-44). |
| 7.4 "Load More" pagination added | Partly | Button exists at the end of the scroll; pages instead of appending, not pinned (A4-05). |
| 7.4 Pack Share copies to clipboard | Fixed | `rn2/18-pack-view` ("Share pack"), `rn2/16-share`. |
| 7.4 Republishing installed community presets blocked; Uninstall Pack confirmation | Not checked | Needs a download or a sign-in. |
| 7.5 Your Presets card clutter and toolbar divergence | Not fixed | Only "card clipping" is claimed; tags and description on cards, the tag select and the New folder box are all still there (A4-25 to A4-27). |
| 7.6 TONE3000 hero chrome, "Any Arch", missing updated / refresh footer | Not fixed | Not claimed; unchanged (A4-36 to A4-38). |
| Phase 1: Publish Preset modal no longer collapsed | Fixed | `rn2/21-publish-scene`. |
| Phase 1: every effect shows its own icon | Fixed | Seen in Preset Details (`rn2/42-details`). |
| Phase 3: "In use first" sort, signed-out Tone3000 Favourites prompt | Fixed | `rn2/63-lib-sort`, `rn2/56-t3k-favs` (prompt wording differs, A4-41). |
| Phase 3: "Delete… / In use" row menu | Partly | Menu ends with a heading "IN USE"; no greyed "Delete…" entry (A4-50). |
| Phase 4: Create Pack modal upgraded | Fixed | `rn2/22-pack-create-scene` (wording differences A4-23). |
| Phase 4: Preset Details resources deduplicated across scenes | Not checked | The preset opened has one scene and one resource. |

### Could not reach or verify

- Loading and error states of Community, TONE3000 and Library: Rune shots are taken after the UI settles, so the loading state never shows; no error could be provoked without cutting the network.
- Everything behind a sign-in (by rule, capture only): My Content with data, the signed-in Account / profile with real values, the publish flow from the PUBLISH button, pack creation with published presets, the code-entry step of the Rune sign-in, TONE3000 favourites and the hero favourite, the TONE3000 sign-in itself (external page, not followed).
- WebView Publish, Create Pack and share-terms modals were shown by forcing `display:flex` on the markup while signed out; the Rune ones by scenes `dialog-sharing-publish`, `dialog-sharing-pack`, `dialog-sharing-profile`. Their behaviour (validation, upload, consent step order) was not exercised. A4-21 rests on reading `nano-rune/src/ui/tones.rs:3866-3943`; A4-20 on the WebView markup.
- Installed packs with content, downloading a preset or pack, uninstalling, importing a TONE3000 tone: nothing was downloaded or installed on either side, so only the empty Installed state was compared.
- Community preview: stopping a preview and getting the earlier preset back was checked in the WebView in the first pass. On Rune a second click on the card preview button does not stop it (`rn2/17b-preview-stop`); the clipped "Stop preview" button and the tab-row chip were not pressed.
- By Audio with a real audio file (file dialog, snippet selection, results), and "Find similar" on a model.
- TONE3000 "API key required" modal: dead markup in the WebView (no script shows it), no counterpart in Rune; not a finding.
- Library: "Add folder…" (opens a native folder dialog; in the WebView plugin host folders are scanned by the standalone app only), folder index views with content, "Manage tags…", "Import…", "Rescan library", "Create blend…", the listen (audition) button with its keep / revert bar, saving a filter, deleting, paging (only 25 items exist). Row edits were opened but not saved.
- Your Presets: Favourites empty-state text on Rune at `8064febb` (one favourite exists in the sandbox; the text matched in the first pass); the Recents count is not comparable between the two sandboxes.
- Power feature "AI Tone Builder" (adds entries to the Community side list): not switched on in the WebView, and commit `8064febb` hides the toggle in Rune as unsupported, so the feature is absent in Rune but its screens were not compared.
- The first-pass finding that rested on a `key:` step (search needs Enter, A4-02) was re-run at `8064febb` with the fixed driver and stands.
- Rune tree bounds in two scrolled TONE3000 dumps (`52-t3k-categories`, `58-t3k-creator`) did not match the picture (tree taken before the scroll reset); those findings rest on the pictures.

## 5. Jam: backing tracks, Scale Guide, Riff Library, Practice Tool

Status: complete. Second pass on Rune build `8064febb`; WebView captures are from the first pass (`core/ui` unchanged since).

Shots: WebView `D:\t\rr\a5\wv\`, Rune second pass `D:\t\rr\a5\rn2\`, Rune first pass (2cdc533f, stale) `D:\t\rr\a5\rn\`.
Rune accessibility trees for every second-pass shot: `D:\t\rr\a5\rune\tree-<name>.json`.
All findings describe Rune at `8064febb`, at 1280x820 unless a size is given.

### Coverage

W = `D:\t\rr\a5\wv\`, R = `D:\t\rr\a5\rn2\` (all .png). "Code" = compared from source because the state could not be opened without a backing-track search.

| Screen / modal | WebView shot | Rune shot | Compared |
|---|---|---|---|
| Jam rail, hint card, page under control bar | sg-scales | sg-scales | Yes |
| Backing: Search, results grid | jam-search, bt-search-faved, bt-hover-card | bt-search (loading), bt-player-open, bt-search-faved | Yes (Rune results from the `jam-backing-player` scene fixture) |
| Backing: Search at 1526x915 | bt-search-1526 | bt-search-1526 | Yes |
| Backing: loading | bt-loading | bt-search | Yes |
| Backing: no results, empty query | bt-noresult, bt-emptyquery | (first pass rn/bt-noresult, rn/bt-emptyquery) | Code only on 8064febb |
| Backing: error / quota-exceeded state | - | - | No (not captured on either side) |
| Backing: Favourites empty / one | bt-fav-empty, bt-fav-one | bt-fav-empty, bt-fav-one | Yes |
| Backing: floating player, minimised, on PLAY page | bt-player-open, bt-player-min, bt-player-on-play, bt-player-min-on-play | bt-player-open, bt-player-min, bt-player-on-play | Yes (video area is a placeholder in headless Rune) |
| Scale Guide: Scales (All, position 1, play) | sg-scales, sg-scales-pos1, sg-scales-intervals, sg-scales-degrees | sg-scales, sg-scales-pos1, sg-scales-all-play, sg-listen-off | Yes |
| Scale Guide: Scales at 1526x915 | sg-scales-1526 | sg-scales-1526 | Yes |
| Scale Guide: dropdowns Key, Scale, Progression, Chord, Tuning, Capo | select dumps (first pass) | sg-dd-scale, sg-dd-prog, sg-dd-tuning (+ trees) | Yes (Key, Chord, Capo from the first pass: same lists) |
| Scale Guide: setup popover, left-handed, 7-string + capo | sg-setup, sg-lefty, sg-7string-capo | sg-setup, sg-7string-capo | Yes |
| Scale Guide: Chords (one chord, shapes, progression) | sg-chords, sg-chords-shape1, sg-chords-prog, sg-chords-1526 | sg-chords, sg-chords-all, sg-chords-prog | Yes |
| Scale Guide: custom progression editor, save, delete | sg-prog-editor, sg-prog-editor-filled, sg-prog-custom-saved | sg-prog-editor, sg-cp-deg, sg-cp-qual, sg-prog-editor-saved, sg-prog-custom-saved, sg-prog-custom-saved2, sg-prog-del, sg-prog-del-done | Yes |
| Scale Guide: Arpeggios (sweep, box, order, fingers, playing) | sg-arp, sg-arp-one, sg-arp-two, sg-arp-box, sg-arp-order, sg-arp-fingers, sg-arp-playing | sg-arp, sg-arp-box, sg-arp-playing | Yes (Order / Fingers / 2 per string by tree only) |
| Riff Library: empty, populated, 1526x915 | rl-empty, rl-two, rl-one, rl-1526 | rl-empty, rl-two, rl-1526 | Yes |
| Riff Library: search no match, tag filter, tags popover, previewing | rl-search-none, rl-tag-filter, rl-tags-popover, rl-previewing | rl-search-none, rl-tag-filter, rl-tags-popover, rl-previewing, rl-more | Yes |
| Riff Library: delete confirmation | rl-delete-confirm | rl-delete-confirm | Yes |
| Riff Capture (New Riff) from list and footer | rcap-idle, rcap-advanced, rcap-footer, rcap-recording, rcap-recording2 | rcap-idle, rcap-footer, rcap-recording, k-rcap-esc | Yes (no audio input on either side: armed state only) |
| Riff Save (Save Take) modal | rsave-import, rsave-tag, rsave-filled, rl-after-import | (Rune has no separate modal: rcap-idle) | Yes |
| Edit Riff | redit | redit, redit2 | Yes |
| Practice Tool: empty | pt-empty | pt-empty | Yes |
| Practice Tool: track loaded, playing, 1526x915 | pt-loaded, pt-newloop, pt-playing, pt-1526 | pt-loaded, pt-playing, pt-1526, pt-loop-rename | Yes |
| Practice Tool: Mix | pt-mix | pt-mix | Yes |
| Practice EQ modal | pt-eq | pt-eq, k-eq-esc | Yes |
| Practice Tool: Tablature tab | pt-tab, pt-tab-youtube | pt-tab | Yes (no tab file loaded on either side) |
| Practice Tool: Stems & Beat tab | pt-stems | pt-stems | Yes, before a split only |
| Practice Tool: Links tab | pt-links-noproj, pt-links-one | pt-links-one, pt-link-del | Yes (Rune no-project state by code) |
| Practice Tool: project save / recall / delete, overwrite, load-new-file confirm | pt-project-saved, pt-project-delete-confirm | pt-project-delete-confirm, pt-save-overwrite, pt-browse-confirm, pt-loop-del | Yes |
| Practice Tool keyboard shortcuts | (step log k1.json) | k-pt-space, k-pt-br, k-pt-esc, k-pt-r | Yes |

### Findings

#### Jam shell (side rail, hint card)

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-01 | Behaviour | Moderate | Opening JAM lands on Search (backing tracks) and runs the default search. | Opening JAM lands on Scales (`jam_section: 2`). | wv/jam-search.png, rn2/sg-scales.png; `nano-rune/src/app_state.rs:1034` |
| A5-02 | Layout | Minor | Hint card under the rail wraps to 3 lines. | Same text wraps to 4 lines (narrower text box). | wv/sg-scales.png, rn2/sg-scales.png |

Rail items (Search, Favourites, Scales, Riff Library, Practice Tool), their order, the selected-item style and how the page sits under the control bar match.

#### Scale Guide

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-10 | Extra | Minor | No Listen switch: the guide listens whenever it is visible. Summary card has Scale, Steps, Quick reference. | "Listen" toggle button in the header and a LISTENING block with a chord wheel in the summary card. On purpose per 2026-12-14 review. | wv/sg-scales.png, rn2/sg-scales.png, rn2/sg-listen-off.png |
| A5-11 | Extra | Moderate | Nothing between the neck and the summary card. | A card "Pick a position to see one run, with its fingers and pick strokes." with five chips ("Position 1, frets 0-3" ...) sits between the neck and the summary. | wv/sg-scales.png, rn2/sg-scales.png |
| A5-12 | Behaviour | Moderate | PLAY is disabled while Position / Shape is "All" (tooltip "Pick a position to hear it"). | PLAY is enabled with "All" and starts playback (button turns to STOP). | wv/sg-scales.png, rn2/sg-scales-all-play.png (tree: `sg/play` = STOP) |
| A5-13 | Missing | Major | Scale dropdown has 63 entries in 7 groups (Essentials, Modes, Melodic minor modes, Harmonic minor modes, Exotic, Symmetric and bebop, Arpeggios). | 41 entries in 4 groups (Pentatonic & Blues, Modes, Harmonic & Melodic, Other scales). All 22 "... arpeggio" entries are missing. | first-pass WebView select dump; rn2/sg-dd-scale.png, tree-sg-dd-scale.json |
| A5-14 | Text | Minor | Tuning groups: Guitar, Bass, Ukulele. | Groups: "STANDARD & HALF-STEP" (holds the two ukuleles), "DROP & ALTERNATE", "EXTENDED & BASS" (holds Baritone ukulele). Same 23 tunings. | wv/sg-setup.png, rn2/sg-dd-tuning.png |
| A5-15 | Behaviour | Major | Chords: a live readout "Play **E**" (the chord to play next) sits left of a separate PLAY button, in One chord and in progression mode. | One chord: the PLAY button itself is relabelled "Play E" and there is no readout. Progression: button reads PLAY and there is no "Play X" readout at all. | wv/sg-chords.png, wv/sg-chords-prog.png, rn2/sg-chords.png, rn2/sg-chords-prog.png |
| A5-16 | Missing | Moderate | Progression dropdown: "One chord", group "Progressions" with the numerals in each name ("Axis · I V vi IV"), group "Saved progressions", and "+ Write a progression...". | "One chord" then 19 bare names (no numerals, no groups), saved ones as "★ name"; writing one is a separate "+ Custom" button beside the dropdown. | wv/sg-chords-prog.png, rn2/sg-dd-prog.png |
| A5-17 | Missing | Moderate | Progression step chips show chord and numeral ("E I", "B V", "C♯m vi", "A IV") and a "ROUND 1" counter after the step buttons. | Chips show the chord only; no round counter. | wv/sg-chords-prog.png, rn2/sg-chords-prog.png |
| A5-18 | Missing | Major | "Edit" button beside a selected progression opens it in the editor (rename, add or remove chords, Save, Cancel, Delete). | No Edit. A saved progression can only be deleted ("Delete Current") and written again. | wv/sg-chords-prog.png, wv/sg-prog-editor-filled.png, rn2/sg-prog-editor-saved.png |
| A5-19 | Behaviour | Major | Progression editor card: Name, removable chord pills, "Add a chord" with 12 degrees (incl. ♭II ... ♭VII) x 22 chord types, live step preview, Save / Cancel / Delete. | "CHORD BUILDER": 7 degrees (I-VII) x 8 types (maj, m, 7, maj7, m7, dim, sus4, 5), "Append" writes into a free-text "Roman numeral chords" field, name field, Save. No pills, no Cancel, no flat degrees. (Open item 17 of the 2026-12-14 review.) | wv/sg-prog-editor.png, wv/sg-prog-editor-filled.png, rn2/sg-prog-editor.png, rn2/sg-cp-deg.png, rn2/sg-cp-qual.png |
| A5-20 | Broken | Major | After Save the dropdown shows the new progression. | After Save the steps switch to the new progression but the Play dropdown still shows the previous name (saved "Third" = I, I while "Axis" was selected: chips read E, E, dropdown reads "Axis"). | wv/sg-prog-custom-saved.png, rn2/sg-prog-custom-saved2.png |
| A5-21 | Text | Minor | Delete confirmation: title "Delete", text `Delete "Parity test"?`. | Title "Delete Current", body "Delete Current" (no name, no question). | `core/ui/ts/scaleGuide/panel.ts:449`; rn2/sg-prog-del.png; `nano-rune/src/ui/jam.rs:2415` |
| A5-22 | Visual | Minor | Chord boxes: root finger orange, other fingers white, red x for unplayed strings, fret number "7" at the left, name under the box. | All finger dots orange, grey x, "7fr", name above the box. | wv/sg-chords.png, rn2/sg-chords.png |
| A5-23 | Behaviour | Minor | Chord tab card with Shape "All": "Pick a shape to see it as tab." | Shows the tab of the first shape ("TAB E shape" + Play) while "All" is selected. | wv/sg-chords.png, rn2/sg-chords-all.png |
| A5-24 | Visual | Moderate | Arpeggios: STRINGS segmented control highlights the current value (5). | No segment is highlighted, though the run uses 5 strings. | wv/sg-arp-one.png, rn2/sg-arp.png |
| A5-25 | Visual | Minor | Dots outside the chosen position are dimmed but keep their colour (roots stay dim orange). | Outside dots are all the same grey. | wv/sg-arp-one.png, rn2/sg-arp.png |
| A5-26 | Layout | Minor | 7-string tuning: the neck grows taller (278 px). Capo drawn as a grey bar. | Neck keeps 224 px, strings are squeezed. Capo is an orange bar. | wv/sg-7string-capo.png, rn2/sg-7string-capo.png |
| A5-27 | Visual | Minor | Large string letters left of the nut, no "0" fret label, neck drawn straight on the page. | Small string letters, a "0" label under the nut, neck inside a bordered card. (Fretboard colours follow the theme: on purpose per 2026-12-14 review.) | wv/sg-scales.png, rn2/sg-scales.png |
| A5-28 | Layout | Minor | Arpeggio summary: formula pills in one row. | Pills wrap to two rows inside a 104 px column (R, 3 / 5). | wv/sg-arp.png, tree-sg-arp.json |
| A5-29 | Extra | Minor | No readout in the header while PLAY runs. | "Hearing G#/Ab3" text appears left of the STOP button while playing. | rn2/sg-arp-playing.png |

Matching on both sides: the three mode tabs, Key (12), Chord (22), Capo (None, 1-12), Dots Notes / Intervals / Degrees (+ Order / Fingers in Arpeggios), Style Sweep / 2 per string / Box, setup popover (Tuning, Capo, Left-handed, Listen marks the whole neck), left-handed neck, setup title "7-string B · Capo 3", tab card under a chosen position, 1526x915 scaling. WebView has no neck-size or zoom control, and Rune has none either.

#### Backing tracks (Search, Favourites, floating player)

Results in Rune come from the `jam-backing-player` scene fixture (no search was run on the second pass). Rows marked "code" rest on source that did not change in the Jam fix commit plus the first-pass captures.

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-30 | Visual | Minor | Blue uppercase "SEARCH" button; plain field. | Small orange "Search" button with a magnifier icon; magnifier icon inside the field. | wv/jam-search.png, rn2/bt-search.png |
| A5-31 | Behaviour | Moderate | Default query "backing track", 12 results. An empty query shows the error card "Enter a search term to find backing tracks." | 16 results (`maxResults=16`). An empty query silently searches "guitar backing track". | wv/bt-emptyquery.png, rn/bt-emptyquery.png; code `nano-rune/src/protocol_ext.rs:8505-8514` |
| A5-32 | Missing | Moderate | No results: card "No matching backing tracks found." | No message; only the "Quick Jam Searches" cards appear. | wv/bt-noresult.png, rn/bt-noresult.png; code `nano-rune/src/ui/jam.rs:407` |
| A5-33 | Extra | Minor | Nothing when the list is empty apart from the state card. | "Quick Jam Searches" card with four preset searches whenever the list is empty. | code `nano-rune/src/ui/jam.rs:407-460`; rn/bt-noresult.png |
| A5-34 | Extra | Minor | No result count; the playing card is not marked. | "16 results" beside the Search button; "PLAYING" badge and accent border on the playing card. | wv/jam-search.png, rn2/bt-player-open.png |
| A5-35 | Visual | Moderate | Card: 16:9 thumbnail, title, channel chip, star button (☆/★, yellow) in its own footer row; play overlay only on hover. | Card: thumbnail area 114 px high (about 2.1:1, cropped), heart button (orange) on the thumbnail, play badge always shown; no footer row. Empty-state text still says "Star a track". | wv/bt-search-faved.png, wv/bt-hover-card.png, rn2/bt-player-open.png, rn2/bt-fav-one.png |
| A5-36 | Layout | Moderate | 1526x915: 6 columns (auto-fill, 190 px minimum). | 1526x915: 4 fixed columns of 305 px. | wv/bt-search-1526.png, rn2/bt-search-1526.png |
| A5-37 | Visual | Minor | Loading: message card "Searching YouTube for backing tracks..." | Loading: plain centred text, no card; Search button disabled. | wv/bt-loading.png, rn2/bt-search.png |
| A5-38 | Text | Minor | Favourites: no heading. Empty: card "No favourites yet. Star a backing track to pin it here." | Heading "Favourite Backing Tracks" with "N saved"; empty: "No favourite backing tracks pinned yet. Star a track in Search to keep it here." | wv/bt-fav-empty.png, rn2/bt-fav-empty.png |
| A5-39 | Layout | Moderate | Floating player 420 px wide; header has title and channel on two lines, then star, minimise (-), close at 30 px. | 380 px wide; one-line title with a play glyph, no channel; heart, open-in-browser, minimise, close at 24 px. | wv/bt-player-open.png, rn2/bt-player-open.png |
| A5-40 | Behaviour | Major | Minimise docks the player into the app header at the top right (280 px: title, channel, star, restore, close). | Minimise gives a 300x46 pill at the bottom right ("YouTube · Playing in background", expand, close, no favourite) and adds a chip with the track title under the side rail. | wv/bt-player-min.png, wv/bt-player-min-on-play.png, rn2/bt-player-min.png |

Matching: search field full width and pre-filled "backing track", player opens at the top right and stays open on the PLAY page, no paging on either side, drag exists in both code paths, neither resizes.

#### Riff Library

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-50 | Layout | Moderate | Panel is capped at about 816 px wide, also at 1526x915. | Rows and toolbar span the full page width (1003 px; 1249 px at 1526). | wv/rl-two.png, wv/rl-1526.png, rn2/rl-two.png, rn2/rl-1526.png |
| A5-51 | Missing | Moderate | Count beside the title: "2 riffs", "1 of 2" when filtered. | No count. | wv/rl-two.png, wv/rl-tag-filter.png, rn2/rl-two.png, rn2/rl-tag-filter.png |
| A5-52 | Missing | Moderate | Row metrics "4 bars · 120 BPM · 4/4 · 8.0s". | "120 BPM · 4/4 · 8.0s" (no bars). | wv/rl-two.png, rn2/rl-two.png |
| A5-53 | Missing | Major | Rows show category and tag chips (Chorus, Rock, blues). | Rows show tags only, as "#blues"; the riff's categories (Chorus, Rock) are not shown anywhere in the list. | wv/rl-two.png, rn2/rl-two.png |
| A5-54 | Behaviour | Major | Tags button opens a popover: "Find a tag..." search, every tag and category with its count, multi-select, active chips row with "Clear all", badge on the button. | Tags is a single-select dropdown: "All tags", "#blues". No search, counts, categories or multi-select. | wv/rl-tags-popover.png, wv/rl-tag-filter.png, rn2/rl-tags-popover.png, rn2/rl-tag-filter.png |
| A5-55 | Layout | Moderate | Row actions: favourite, used, edit, delete icons. Exports live in Edit Riff > Advanced. | Row actions: favourite, used, edit, then "More" menu (Add to Looper, Export Rendered WAV, Export DI WAV, Delete riff). No delete icon. | wv/rl-two.png, rn2/rl-more.png |
| A5-56 | Text | Minor | No match: "No matching riffs" / "Try clearing your search, tags, or switching the filter." | "No matching riffs" / "Click New Riff to record, or import / drop a WAV, AIFF, or MP3 file." (the empty-library hint). | wv/rl-search-none.png, rn2/rl-search-none.png |
| A5-57 | Text | Minor | Delete: "Delete riff" / `Delete "guitar-riff-01"? This cannot be undone.` / Cancel, OK. | "Delete Riff?" / "Permanently delete riff 'guitar-riff-01' and all its takes?" / Cancel, Delete. | wv/rl-delete-confirm.png, rn2/rl-delete-confirm.png |
| A5-58 | Visual | Minor | Rounded filter pills; dark play button. | Rectangular filter chips; orange square play button; red dot on "New Riff". | wv/rl-two.png, rn2/rl-two.png |

#### Riff Capture, Save Take and Edit Riff

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-60 | Layout | Major | "New Riff": 760 px modal with Main / Advanced tabs. Saving opens a second modal "Save Take" (Title, Favorite, Categories, Tags, Notes, Preset + Use Active, Timing). | "Record New Riff": one 520 px modal, no tabs; the save fields sit under the recorder and "Save Riff" is in the same modal. | wv/rcap-idle.png, wv/rcap-advanced.png, wv/rsave-import.png, rn2/rcap-idle.png |
| A5-61 | Missing | Major | Advanced tab: time signature numerator and denominator fields with a bars readout, Pattern (Click / Drum (MIDI)) with pattern id, Count-in bars, Click Volume slider (dB), Metronome Click checkbox, Beat Pattern editor. | Chips only: BPM -5 / 120 / +5, COUNT-IN 1, Click, Metronome, 4/4, Repeat. No Click Volume, Beat Pattern, pattern id, typed time signature or bars readout. | wv/rcap-advanced.png, rn2/rcap-idle.png |
| A5-62 | Missing | Moderate | Status line ("Idle", "Armed · 120.0 BPM · count-in active · waiting for signal...") and a "REC" badge in the header while recording. | No status line or badge; the Record button label changes to "Armed...". | wv/rcap-recording.png, rn2/rcap-recording.png |
| A5-63 | Missing | Moderate | Trim + Loop block: Start and End values, Repeat switch, "Crop to Markers", 718x120 waveform with "No capture yet" and a hint line. | 68 px waveform with two handles, "Trim: 0.00s - 0.00s (0%-100%)", "Crop Audio", "Reset Trim"; no "No capture yet", no hint. | wv/rcap-idle.png, rn2/rcap-idle.png |
| A5-64 | Extra | Minor | Save Take has no tag suggestions, no Load button, no Used / song fields (those are in Edit Riff). | Capture modal has eight tag suggestion chips (+ riff, + solo ...), a "Load" preset button, "Used in song" and an Unused toggle. The Save Take "Timing" block (tempo, time signature, Click, "Metronome...") is absent. | wv/rsave-filled.png, rn2/rcap-idle.png |
| A5-65 | Behaviour | Minor | Escape does not close the New Riff modal. | Escape closes it. | wv/k-rcap-esc.png, rn2/k-rcap-esc.png (tree: no `rcap/` keys left) |
| A5-66 | Visual | Minor | Favourite is a labelled "Favorite" switch in the modal, a star in rows. | Favourite is a heart icon in the modal, a star in rows. | wv/rsave-filled.png, rn2/redit2.png |
| A5-67 | Missing | Major | Edit Riff: save fields plus Used switch and song, a collapsible Advanced section with Start / End Bounds values and "3.13s · 2 bars", Repeat, Reset Bounds, "Non-destructive - full recording stays on disk.", Export WAV (16-bit) with Export DI / Export Rendered and Render Rate, "Metronome..." button; Cancel / Save Changes. | Edit Riff reuses the capture layout: Metro, BPM -5 / +5, 4/4, Repeat chips, waveform, "Trim: 0.00s - 8.00s (0%-100%)", Reset Trim, an "Export: Device rate" selector with no export button in the modal (the two exports are in the row's More menu), then the save fields; Cancel / Update Riff. No bounds values, bars, non-destructive note or Metronome button. | wv/redit.png, rn2/redit2.png, rn2/rl-more.png |

Matching: footer record button opens the same modal as New Riff on both sides; filters All / Favourites / Unused; Use Riff Preset; clicking a row tag filters; tip line; empty-library text; previewing turns the row button into stop and a favourited riff appears in the footer demo list as "★ rock-01".

#### Practice Tool

| ID | Kind | Sev | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A5-70 | Layout | Moderate | One transport row: round play, stop, jump-back icons, clock, Speed slider + value + chips, Pitch slider + value, Mix. | Two rows: "Play" text button, stop, "Loop Start" (or "-5s") text button, "Loop" toggle, clock, Mix, EQ; then a SPEED / PITCH row. | wv/pt-loaded.png, rn2/pt-loaded.png |
| A5-71 | Missing | Moderate | Speed and Pitch values are text fields that can be typed ("100%", "0.0 st"). | Read-only labels "SPEED 100%", "PITCH +0.0st"; pitch has four step buttons (-1, -.1, +.1, +1) instead. | wv/pt-loaded.png, rn2/pt-loaded.png |
| A5-72 | Behaviour | Moderate | Mix opens a floating popover "Track Mix": "EQ..." button, Volume and Balance sliders with typed values ("100%", "C"), hint "Double-click any slider to reset." | Mix toggles an inline VOL / BAL row that pushes the rest of the page down; EQ is a second button beside Mix; balance reads "+0%"; no hint. | wv/pt-mix.png, rn2/pt-mix.png |
| A5-73 | Layout | Minor | Waveform 168 px tall, two lanes, blue; file name and "Browse File..." sit on the waveform. | Waveform 92 px, one lane, accent orange; file name and Browse in a row above it. | wv/pt-loaded.png, rn2/pt-loaded.png |
| A5-74 | Missing | Major | Loops: "+ New Loop" adds a row at once and opens it for editing (name with template list, start and end seconds as number fields). Rows have an active dot, a play-this-loop button, a progress bar, a settings badge ("75%"), edit and delete. A `Looping "New Loop 1" x` pill sits beside the clock. | Loops: "Set A", "Set B", "Clear A/B", a name field, "Save loop", TEMPLATES chips. Rows have name, "0.0s - 4.0s", rename, an "Active" toggle and delete. No per-loop play, no editing of start / end, no progress bar, no settings badge, no pill. | wv/pt-newloop.png, wv/pt-loaded.png, wv/pt-1526.png, rn2/pt-loaded.png, rn2/pt-loop-rename.png |
| A5-75 | Behaviour | Moderate | Deleting a loop happens at once and shows an Undo banner (no dialog). | Deleting a loop asks `Delete loop "New Loop 1"?`; there is no undo. | `core/ui/ts/practiceTool.ts:618-625`; rn2/pt-loop-del.png |
| A5-76 | Missing | Minor | Sub-tabs show count badges (Loops 1, Links 1). | No badges; tab icons differ. | wv/pt-loaded.png, rn2/pt-loaded.png |
| A5-77 | Missing | Major | Keyboard: Space plays / pauses, R jumps back, [ and ] step the speed by 5%, Escape clears the active loop. Checked: [ gave 95%, ] gave 100%, Escape hid the loop pill. | None of these do anything: speed stays 100%, the loop stays active, Play stays Play. No handler in `nano-rune/src/lib.rs`. (The Space step ran as `key: `; the tool has no "Space" name.) | `core/ui/ts/practiceTool/workspace.ts:273-304`; tree-k-pt-br.json, tree-k-pt-esc.json, tree-k-pt-r.json, tree-k-pt-space.json |
| A5-78 | Text | Minor | Project bar hint with a project selected: "DI_Guitar_L.mp3 · 1 loop". | "Recalls this track, its loops and its Volume/Balance/Speed/Pitch settings." | wv/pt-project-saved.png, rn2/pt-loaded.png |
| A5-79 | Text | Minor | Delete project: "Delete project" / `Delete the saved project "DI_Guitar_L"? The track file and its loops are not affected. Its 1 saved link goes with it.` / Cancel, OK. | "Delete Project?" / "Delete the practice project 'DI_Guitar_L'? The track file is not touched." / Cancel, Delete. No word about the saved link. | wv/pt-project-delete-confirm.png, rn2/pt-project-delete-confirm.png |
| A5-80 | Text | Minor | Loading a file over a loaded one: "Load New File" / "Loading a new file will reset the current session - Volume, Balance, Speed, and Pitch will return to their defaults. Save it as a project first if you want it back. Continue?" | Title "Browse File...", text "Discard unsaved changes?", button "Browse File...". | `core/ui/ts/practiceTool/trackImport.ts:49`; rn2/pt-browse-confirm.png |
| A5-81 | Missing | Minor | Tablature: "Open Tab...", "Sync to" (Backing track / YouTube video), link field + "Load Video", "Edit Sync", hint; track and staves pickers after a file loads. | "No tablature loaded (...)", "Open Tab...", VIEW Tab / Score + Tab / Score, and a note that the score, cursor and bar sync show in the web UI. Web-only by decision (nano-rune/README.md). | wv/pt-tab.png, wv/pt-tab-youtube.png, rn2/pt-tab.png |
| A5-82 | Behaviour | Moderate | Stems before a split: only the "Download Model & Split (55 MB)" button and the hint "Splits the loaded backing track locally into Guitar, Drums, Bass, Vocals, Piano, and Other (~55 MB one-time model download)." Quick Mix and the mixer stay hidden. | Quick Mix buttons and six disabled stem rows ("Split into 6 Stems to isolate & view waveform") are shown before any split; no hint text. | wv/pt-stems.png, rn2/pt-stems.png |
| A5-83 | Behaviour | Moderate | Smart Metronome for DI_Guitar_L.mp3: "Could not detect a steady beat grid", Sync disabled, action buttons hidden (also after recalling the project). | Same file: "113.4 BPM · 4/4" with Sync, 1/2x, 2x, -1 Beat, +1 Beat, 4/4, Re-detect all live. Hosts differ (plugin in REAPER vs Rune's own engine); cause not established. | wv/pt-stems.png, rn2/pt-stems.png |
| A5-84 | Layout | Minor | Smart Metronome: heading, Sync button at the right, readout on its own line; time signature is a select (4/4, 3/4, 6/8, 5/4, 7/8). Quick Mix label "Drums & Bass". | One bar: label, Sync button, readout, buttons, a "4/4" button that cycles, Split at the right. Quick Mix label "Drums + Bass". | wv/pt-stems.png (+ DOM dump), rn2/pt-stems.png |
| A5-85 | Missing | Minor | Links: hint lines ("Save the track as a project, or pick a saved one, to keep links with it...", `Links are kept with "DI_Guitar_L" as soon as they're added, and open in your web browser.`), empty card "No links for this project yet."; row is a hyperlink, URL and x. Remove: "Remove link" / `Remove the link "Tab site" from this project?` | No hint lines; row is title, URL, "Open" button and delete. Remove: title "Delete" / `Remove link "Tab site"?` | wv/pt-links-noproj.png, wv/pt-links-one.png, rn2/pt-links-one.png, rn2/pt-link-del.png |
| A5-86 | Text | Minor | Practice EQ: "Reset", switch then "ENABLED" label, no frequency labels under the curve, plain band handles, "LOW MID" / "HIGH MID", footer hint "Drag a band handle on the curve or turn a knob; ... Applies to the backing track only - your guitar signal is untouched." | "Reset Flat", ON/OFF switch after it, frequency labels (50Hz ... 10k) under the curve, letters in the handles (L, LM, HM, H), "LOW-MID" / "HIGH-MID", no footer hint. | wv/pt-eq.png, rn2/pt-eq.png |

Matching: projects bar (select, Delete, name, Preset checkbox, Save), overwrite confirmation text, empty-state texts, speed chips 50 / 75 / 85 / 100%, the four sub-tabs, Smart Metronome button labels, Quick Mix order, Practice EQ layout (curve with Q handles, four bands of three knobs, Shelf dropdown), Escape closes Practice EQ, project saved on one side recalls on the other (same data files).

### Fixed since the first pass

Old shots are in `D:\t\rr\a5\rn\`, new ones in `D:\t\rr\a5\rn2\`. Audit row numbers refer to `docs/reviews/rune-webview-audit-2026-12-19.md`.

- Scale Guide fits 1280x820 again; the "Play guitar to detect [All]" bar is gone (audit 8.2: Fixed; the "Pick a position" strip remains, A5-11). rn/sg-scales -> rn2/sg-scales.
- Scale dots are hollow dark with a white ring and orange roots (8.4: Fixed). rn/sg-scales -> rn2/sg-scales.
- Arpeggio sweep-path lines are drawn (8.3: Fixed). rn/sg-arp-one -> rn2/sg-arp.
- Position and Shape segments carry their sub-labels ("1 5", "2 R"; "1 E", "2 A") (8.3 / 8.4: Fixed). rn/sg-arp, rn/sg-chords -> rn2/sg-arp, rn2/sg-chords.
- Chord tab card sits beside the chord boxes; Play reads "One chord" instead of "None" (8.4: Fixed). rn/sg-chords -> rn2/sg-chords.
- Box style hides STRINGS; the Slides toggle left the style row. rn/sg-arp-box -> rn2/sg-arp-box.
- STRINGS active highlight (8.3): Not fixed, see A5-24.
- "Play E" badge (8.4): Partly, see A5-15.
- Backing search field is full width and pre-filled "backing track" (8.6: Partly; button style and status card unchanged, A5-30, A5-37). rn/bt-search -> rn2/bt-search.
- Floating player opens at the top right like the WebView. rn/bt-player-open -> rn2/bt-player-open.
- Riff Library: refresh icon, visible "Use Riff Preset" checkbox, Export selector off the toolbar (8.7: Fixed for those three; filter still has no categories, A5-54). rn/rl-two -> rn2/rl-two.
- Riff Capture: BARS chip and "Arm (Wait Note)" removed, Cancel added (11.11: Fixed). rn/rcap-idle -> rn2/rcap-idle.
- Edit Riff no longer shows Record / Arm / Count-in / Crop Audio, has Cancel, and draws the edited riff's waveform (8.7: Fixed as far as seen; preview audio not checked). rn/redit2 -> rn2/redit2.
- Practice Tool Stems: "Download Model & Split (55 MB)" stays readable; Sync Metronome & FX, 1/2x, 2x, -1 Beat, +1 Beat, Re-detect and the WebView Quick Mix labels are there (8.1: Fixed). rn/pt-stems -> rn2/pt-stems.
- Practice Tool: Mix button, sub-tab icons, visible Preset checkbox, confirmations for overwrite / delete link / delete loop (8.5: Partly; transport is still two rows and Mix is not a popover, A5-70, A5-72). rn/pt-loaded -> rn2/pt-loaded, rn2/pt-mix.
- Practice EQ is the 920 px shared layout with grid, Q handles, knob rows and Shelf dropdown (11.8: Fixed). rn/pt-eq -> rn2/pt-eq.

### New since the fixes

- A5-15: the "Play E" readout was added as the label of the PLAY button in One chord mode, and is absent in progression mode. rn2/sg-chords.png, rn2/sg-chords-prog.png.
- A5-75: loop delete now asks for confirmation, where the WebView deletes at once and offers Undo. rn2/pt-loop-del.png.
- A5-72: the new Mix button opens an inline row, not a popover, and EQ stays a separate button. rn2/pt-mix.png.
- A5-67: Edit Riff gained an "Export: Device rate" selector, but the export actions are not in the modal. rn2/redit2.png.
- A5-86: the new Practice EQ adds frequency labels and lettered handles the WebView modal does not have (small).

Nothing in the Jam area was seen to break outright after the fixes: no panic, no clipped or unreachable control at 1280x820 or 1526x915. The Rune trees still report small overflows on the pitch step buttons (`pt/p-`, `pt/pf-`) and the progression "first" button (`sg/pr-first`), not visible in the shots.

### Could not reach or verify

- Backing-track search on the second pass: no search was run on either side (quota spent). The Rune Search view was compared from the `jam-backing` / `jam-backing-player` scenes (not realtime, so no engine was attached and no request should have left the process), the first-pass shots and the code. The no-results and empty-query rows (A5-31, A5-32, A5-33) are code plus first-pass shots.
- Searches this area's runs sent: first pass about 11-12 (WebView about 2, Rune realtime runs about 9-10); second pass 0.
- Quota-exceeded / error state: not captured on either side. The Rune "YouTube API key" row and the warning-bordered error card were not opened on the new build.
- Embedded YouTube playback in Rune (headless shows a placeholder with "Open on YouTube"), dragging the player, and the minimised player's audio.
- Live riff recording: no audio reached the WebView host (meters at -inf, modal stayed "Armed ... waiting for signal") and Rune had no input, so the recording, recorded and crop states were not compared. WebView's recorded / Save Take states came from importing a file through the file input.
- Rune riff Import and Practice Tool Browse / Open Tab open native file dialogs: not driven. The Rune Practice Tool track was loaded by recalling the project saved in the WebView (profile data copied across).
- Stems split, the stem mixer after a split and "Synced to track": not run (the 55 MB model download was off limits).
- Tablature with a file loaded, Edit Sync, YouTube sync.
- Audio output of Play / audition / preview on either side (buttons and state changes only).
- Whether the Smart Metronome difference (A5-83) is a host difference or a UI one.
- Rune Links tab with no project selected, and the unsaved-changes prompt when closing Riff Capture (one try with a tag chip gave no prompt).
- `key:` steps: nothing in this report rests on the old failing `key:` step. Escape was re-run on the fixed tool (closes Practice EQ, Riff Capture and dropdowns in Rune). Space could only be sent as `key: `.
- Tooltips were sampled only (Riff row buttons, Mix, Rename loop); not compared one by one.

## 6. Settings, Tuner, Metronome, MIDI & Automation and app-wide dialogs

**Re-check at `8064febb`, 2026-12-19, 1280x820 unless a size is given.** WebView = plugin in REAPER (CDP port 9339, sandbox `D:\t\rr\a6\appdata`); `core/ui` did not
change, so the WebView shots in `D:\t\rr\a6\wv\` and the dumps `wv\dump-settings-all.txt`, `wv\dump-subtabs.txt` are the
first-pass ones. Rune = headless runs on the sandbox profile `D:\t\rr\a6\rune\prof`; new shots are in `D:\t\rr\a6\rn2\`
(`rn2/<name>`), first-pass shots (at `2cdc533f`) stay in `D:\t\rr\a6\rn\` (`rn/<name>`). The first-pass report is kept at
`D:\t\rr\a6\a6-first-pass.md`. Finding IDs are the first-pass ones; findings that are new at this commit start at A6-91.

Severity: **Critical** = unusable or a control out of reach; **Major** = a wrong or missing part a user notices at once;
**Moderate**; **Minor**.

### Summary

- Nothing in this area is unusable any more. The three worst faults of the first pass (Tuner display, Metronome body,
  MIDI "Add Mapping" off the card) are fixed. No Critical finding remains.
- 14 first-pass findings are fixed or withdrawn; about 20 more are partly fixed and stay with what is left of them.
- Nothing was found that the fixes broke. Three new items, all Minor: two drawing or layout points in the now-visible Tuner and
  Metronome (A6-91, A6-92) and the AI Tone Builder switch removed on purpose (A6-93).
- 79 findings remain: 3 Major, 10 Moderate, 66 Minor. By kind: Text 24, Extra 14, Behaviour 12, Missing 11, Layout 9,
  Visual 6, Broken 3. The Major ones: A6-55 (Effect Layouts rows show a GUID, no thumbnail, no Default marker), A6-51
  ("Check Usage" does nothing), A6-83 (MIDI learn bar covers the Edit / Save buttons and its text is cut off).
- Old A6-86 (no unsaved-changes question on bypass then Next) was a test artefact: in real time Rune asks at every gap
  tried, short or long. Details under App-wide dialogs.

### Coverage

| Screen | WebView | Rune at `8064febb` | Result |
| --- | --- | --- | --- |
| Settings frame, Esc, 1526x915 | first pass | re-captured (01, 01f, 01g, 03d, 04g) | differs, minor |
| General | first pass | re-captured (01, 01b health, 20c update check) | differs |
| Audio & MIDI | first pass | re-captured (02, 02b signal test) | differs, minor |
| DSP Performance: Diagnostics, Processing, Levels & Switching | first pass | re-captured (03, 03b, 03c) | differs |
| User Interface: Interface, Features (Power on) | first pass | re-captured (04, 04b, 04f density list) | differs, minor |
| Collections, Power features off and on, all sub-tabs | first pass | re-captured (05, 05b, 05c, 05d, 05e, 05g, 05h) | differs |
| Help | first pass | re-captured (06) | differs, minor |
| Tuner, Hz, mute, reference, Intonation, Esc, 1526x915 | first pass | re-captured (10, 10c, 10d, 10h, 10i, 10j, 10k, 10l) | works; minor differences |
| Metronome, dropdowns, play, BPM entry, 7/8 scene, 1526x915 | first pass (host-locked) | re-captured (11, 11b, 11d to 11m) | works; minor differences |
| MIDI & Automation: Mappings, Keyboard, MIDI Log, learn, add, pick, edit, remove, channel, bank | first pass + checkbox states re-read | re-captured (12, 12b to 12l) | differs |
| Knob right-click learn menu, listening state, armed menu | first pass | re-captured (13, 13b, 13c) | differs |
| Confirm, unsaved changes (scene and live, Cancel and Discard), update modal, toast | first pass | re-captured (20, 20b, 20c, 21 to 21j, 22) | differs, minor |
| Command palette | none (Rune only) | re-captured (23b) | Extra |
| Looper strip and panels | standalone only | re-captured (30, 30b to 30e) | listed only |

### Claims in `docs/reviews/rune-webview-audit-2026-12-19.md` for this area, checked by capture

| Row | Claim in its Resolution Summary | Verdict | What the capture shows |
| --- | --- | --- | --- |
| 10.1 User Interface | Theme grid and Zoom removed, Effect Panel Background above the fold, dropdown Layout Density | Fixed | rn2/04-settings-ui: no grid, no zoom, background rows at y 494–530, density is a dropdown. Option order still differs (A6-39). |
| 10.2 DSP Performance | Heading, readable node names, DAW crackle and mono new-instance warnings, "Fast NAM Engine" / "NAM Processing Quality" / "Output Limiter" labels, Carry Tails dropdown | Partly | All of those are there (rn2/03, 03b, 03c). Not done: Ceiling and Calibration are still step buttons, not number fields (A6-35); node rows are still ungrouped and out of signal order (A6-25); several hints are still short or missing (A6-29, A6-30, A6-33). |
| 10.3 General | Pre-filled Riff path, "Set Path", "Sign in with Tone3000" | Fixed as claimed | rn2/01-settings-general. The duplicates are gone too: Open Data Folder, Check for Updates and Import Archive… now appear once, in General. A "Current: <path>" line still repeats the field (A6-12). |
| 10.4 Collections | Info banner, active sub-tab pill, duplicate Import Archive removed | Partly | Banner, highlighted pill and one import button: yes (rn2/05b-coll-power). Still different: "NAM Blends (0)", one short "Filter collections…" field, the toolbar, "New NAM Blend" inside the card (A6-47, A6-49, A6-50, A6-52). |
| 10.5 Help | Single-column topic cards, duplicate actions and repo link removed | Fixed | rn2/06-settings-help. About, Help & Resources and Keyboard Shortcuts cards remain as Rune extras (A6-58, A6-59, A6-61). |
| 10.6 Features | AI Tone Builder hidden | Fixed | tree 04b-ui-features: 9 Power switches, no AI Tone Builder (recorded as A6-93). |
| 11.1 Tuner | Collapsed body unblocked | Fixed | rn2/10-tuner (560x396), rn2/10d-tuner-intonation (560x530), rn2/10k-tuner-1526. |
| 11.2 Metronome | Collapsed body unblocked | Fixed | rn2/11-metronome (760x440), rn2/11b-metronome-scene (7/8), rn2/11d-metronome-1526. |
| 11.12 MIDI & Automation | Chevrons on disabled dropdowns, visible checkboxes, Learn then Test, "Learn" on Keyboard tab, 16-slot counter and limit | Fixed | rn2/12-midi, rn2/12b-midi-keyboard. Counter "0 of 16" / "1 of 16" seen. The block at 16 was read in code only (`nano-rune/src/ui/tools_modals.rs:1572-1574`, `:2288-2294`), not exercised. |
| 11.17 Update badge | Header shows "Update <ver>" | Fixed | rn2/22-dialog-update-scene: download icon + "Update 9.9.9". The modal's own wording still differs (A6-88). |

Rows 11.10 (Input Level Training), 11.14 (Save Preset As) and 11.15 (disabled button contrast) are outside this area and
were not checked here.

### Fixed since the first pass

| Old ID | Was | Now | Old shot | New shot |
| --- | --- | --- | --- | --- |
| A6-17 | DSP Performance had no load explanation | Heading and "DSP Load is the share of the audio thread's time per block…" shown | rn/03-settings-dsp | rn2/03-settings-dsp |
| A6-24 | Global nodes showed internal ids ("Global Pre · __input__", "global_gate") | "Global Pre · Input", "Global Pre · Noise Gate", "Global Post · Global EQ" and so on | rn/03-settings-dsp | rn2/03-settings-dsp |
| A6-28 | "Fast NAM Engine (Fused SIMD)" | "Fast NAM Engine" | rn/03b-dsp-processing | rn2/03b-dsp-processing |
| A6-37 | Theme grid of eight tiles in Settings | Removed | rn/04-settings-ui | rn2/04-settings-ui |
| A6-38 | UI Zoom dropdown in Settings | Removed | rn/04d-ui-zoom | rn2/04-settings-ui |
| A6-46 | Collections had no "Tones → Library" banner | Banner with "Open Library →" | rn/05-settings-coll | rn2/05b-coll-power |
| A6-57 | Help topics in a two-column grid | Full-width cards, one under another | rn/06-settings-help | rn2/06-settings-help |
| A6-60 | "User Guide & Documentation" opened the source repository | Link removed | rn/06-settings-help | rn2/06-settings-help |
| A6-63 | Tuner display had zero height (card 560x122) | Display drawn, card 560x396 | rn/10-tuner | rn2/10-tuner |
| A6-64 | Intonation panel not visible | Hint and "Set open string" shown | rn/10d-tuner-intonation | rn2/10d-tuner-intonation |
| A6-67 | Metronome body cut to a 35 px strip | All controls drawn, card 760x440 | rn/11-metronome | rn2/11-metronome |
| A6-70 | "Add Mapping" hung off the right edge of the card | Inside the card, with a slot counter | rn/12-midi | rn2/12-midi |
| A6-86 | Bypass then Next switched preset without asking | Withdrawn: a test artefact. In real time Rune asks at gaps of 0.15, 0.6, 1.2 and 2.5 s (see App-wide dialogs) | rn/21d-next-dirty | rn2/21g-next-dirty-rt-0.15 … -2.5 |
| A6-87 | Looper out-of-memory toast after a preset change | Not seen again in five real-time preset changes | rn/21d-next-dirty | rn2/21c-next-clean, rn2/21i-unsaved-discard |

Partly fixed, kept in the findings with what is left: A6-01 (page headings added), A6-04, A6-09, A6-10 and A6-58 (the
duplicate buttons are gone), A6-06 (button text), A6-12 (path filled in, "Set Path"), A6-14 (toast added), A6-29 (multi-core
hint), A6-31 and A6-34 (names), A6-33 and A6-39 (dropdowns), A6-36 (mono hint), A6-59 (repo link gone), A6-73 (slot counter),
A6-74 (Learn before Test), A6-78 ("Learn"), A6-80 (menu title), A6-88 (header badge).

### New since the fixes

Nothing was found that the fixes broke. These three are new at `8064febb`; they also sit in the screen tables below.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-91 | Visual | Minor | Intonation panel has no extra lines. | Lighter lines down both card edges and across the bottom of the Intonation panel; about 100 px of empty space. (Could not be seen before: the panel was collapsed.) | rn2/10d-tuner-intonation |
| A6-92 | Layout | Minor | Metronome card 760x397; accented beat dot larger. | Card 760x440 with about 95 px of empty space at the bottom; beat dots all one size. (Could not be seen before.) | wv/11-metronome vs rn2/11-metronome |
| A6-93 | Missing | Minor | "AI Tone Builder" is the first Power feature. | Switch removed, on purpose. | tree 04b-ui-features |

### Settings table (state at `8064febb`)

Control types: S = switch, Sel = dropdown, Seg = row of chips, Num = typed number field, Step = +/- buttons with a
read-only value, Btn = button, Txt = text field, Sld = slider.

#### General

| Setting | WebView | Rune | Difference |
| --- | --- | --- | --- |
| Version | card "Current Version": label "Soundshed Guitar", value "2.0.0" | line "Soundshed Guitar 2.0.0 (Windows · x64)" | text; one card instead of two |
| Check for updates on startup | S, on. Hint "Automatically checks if a new version of Soundshed Guitar is available." | S, on. Hint "Automatically check for new Soundshed Guitar releases when launching." | hint wording |
| Check for Updates | none | Btn | Rune only |
| Tone3000 account | heading "Tone3000 Account", label "Account", Btn "Sign in with Tone3000", status "Not signed in. Sign in with Tone3000 to view your Favourites." | title "Not connected to Tone3000", "Sign in to sync your Tone3000 favourites and download directly into your library.", Btn "Sign in with Tone3000" | button same; status reworded |
| API health | label "Soundshed API Health", Btn "Check API Health", status "API health: not checked." then "API health: OK" | Btn "Check API Health", no label, no status until pressed, then "Proxy healthy (HTTP 200)" inline and as a toast | label and idle status missing; result wording |
| Library export | Sel "Resources": Only resources used by presets / All resources in library; Btn "Export Library"; ".soundshed-library.zip"; hint | two Btn "Export Used Library…", "Export Full Library…"; no hint | different control; hint missing |
| Open Data Folder | none | Btn | Rune only |
| Import Archive… | none | Btn | Rune only |
| Active indexing | card "Library Indexing", S "Active indexing", off; long hint (standalone only; what off does) | S "Active Local Folder Indexing", off; "Continuously monitor added watch folders for new NAM models and IR WAV files." | renamed; hint loses both facts |
| Riff library path | Txt "Library Path" filled with the current path; Btn "Set Path", "Refresh"; hint "Sets where riff takes and riff metadata are stored on disk." | line "Current: <path>", Txt filled with the path, Btn "Set Path", "Refresh"; no hint | extra "Current:" line; hint missing |

#### Audio & MIDI

| Setting | WebView | Rune | Difference |
| --- | --- | --- | --- |
| Engine summary | none (in a DAW the card "Audio Device" holds only the test button) | card "AUDIO ENGINE": "Sample Rate: 48000 Hz · Block Size: 512 samples · Mode: mono" + "The host chooses the audio device. The standalone app has its own device settings here." | Rune only |
| Signal Path Test | label + Btn "Run Signal Path Test"; result as a toast | Btn; result as a line beside the button and a toast | result wording |
| Show Effect Channels Choice | S, off; hint about Follow / Mono and half the CPU | S, off; "Display Follow / Mono / Mono L / Mono R channel selector in effect editor headers." | hint differs |
| Automation shortcut | none | "21 automation slots configured" + Btn "Open MIDI & Automation…" | Rune only |
| Audio device panel, MIDI inputs/output | standalone only (hidden) | standalone only (hidden) | not compared |

#### DSP Performance

| Setting | WebView | Rune | Difference |
| --- | --- | --- | --- |
| Header | "DSP Load: / Peak Load: / I/O Latency: 0 samples (0.00 ms)" + hint | heading, the same hint, three cards "DSP LOAD / PEAK LOAD / I/O LATENCY 0.00 ms (0 smp)" | cards and colours; latency format reversed |
| Sub-tabs | Diagnostics, Processing, Levels & Switching | same | same |
| Use Multiple CPU Cores | S (off in a DAW); 5-sentence hint with the DAW crackle warning | S (on: the headless run counts as standalone); same hint | same |
| Fast NAM Engine | S, on; hint (half to a fifth of the CPU; rebuilds presets; every instance) | S "Fast NAM Engine", on; "Use optimized fused WaveNet/LSTM SIMD kernels for lower CPU usage." | hint cut |
| NAM quality | card "NAM Processing Quality", Sld "Adjust Quality" Min…Max (0–1, step 0.01), hint | Sld "NAM Processing Quality" with "100%" + chips 25% 50% 75% 100%, listed after oversampling and AA | chips Rune only; order; hint missing |
| Oversampling | Sel: Off, 2x, 4x, 8x, 16x, 32x; hint | Seg "NAM Oversampling": same six | renamed; control type; hint missing |
| AA Filter | Sel: Minimum Phase, Linear Short, Linear Long; hint | Seg "Anti-Aliasing Filter": same three | renamed; control type; hint missing |
| Carry Delay & Reverb Tails | Sel: Off, 1 bar, 2 bars (default), 3 bars, 4 bars; hint | Sel, "2 bars" | hint missing |
| Output Protection Ceiling | Num -6…0 step 0.1, "-1.0" dBFS; hint | Step -0.5 -0.1 +0.1 +0.5, "-1.0 dBFS"; same hint | cannot type; listed after the limiter |
| Output Limiter | S, off; "Catches peaks at the very end of the chain, at the ceiling above. …" | S "Output Limiter", off; "Prevent harsh digital clipping at the master output stage." | hint differs |
| Full Level on Mono Outputs | S, off; long hint + "This instance: off." | S, off; same hint | instance status missing |
| NAM Auto Input Calibration | S, on; "Automatically correct NAM input level using model metadata and the interface calibration level below." | S, on; "Automatically align calibrated NAM captures to your audio interface input level." | hint wording |
| Interface Calibration Level | Num 0…24 step 0.5, "12.0" dBu; hint (12 dBu prosumer, 18 dBu professional) | Step -0.5 +0.5, "12.0 dBu" | cannot type; hint missing |

#### User Interface

| Setting | WebView | Rune | Difference |
| --- | --- | --- | --- |
| Theme | none in Settings (Theme flyout) | none in Settings | same |
| Layout Density | Sel: Auto layout, Compact, Full | Sel: Auto layout, Full, Compact (the test scene forces Full, so the value shown was "Full") | option order |
| UI Zoom | none in Settings | none in Settings | same |
| Transition animations | S, off; same hint | S, off; same hint | same |
| Mouse wheel adjusts controls | S, on; "Turn off to stop the scroll wheel changing knobs and sliders as the pointer passes over them, so it only scrolls the page." | S, on; "Allow scrolling over knobs and sliders to adjust parameter values." | hint differs |
| Effect Panel Background | rows "Image" [Choose Image…] [Remove], "Fade" Sld 0–90 step 5 (30%), hint; Remove and Fade disabled with no image | [Choose Image…] [Remove], "Background Fade" Sld (30%); Remove and Fade dimmed with no image | hint missing; labels |
| Use Rust Rune for Nano UI | S, off, under "Native UI (Experimental)" | hidden in this run | not compared |
| Use Native (Nano) Editor | not in Settings (Theme flyout) | hidden in this run | not compared |
| Features: Core | 11 switches | same 11, same order, same defaults | Core intro hint missing; Resource Library hint has an extra sentence |
| Features: Power | 10 switches, first is AI Tone Builder | 9: no AI Tone Builder; the rest same order and labels | one switch removed on purpose; intro hint missing |
| Factory Preset Archives (flag on) | 2 S with long hints | 2 S, same labels, short hints | hints differ |

### Findings that still differ at `8064febb`

Columns: ID, kind, severity, WebView, Rune, evidence. Shots are `wv/<name>` in `D:\t\rr\a6\wv\` and `rn2/<name>` in
`D:\t\rr\a6\rn2\`; "tree" means the Rune accessibility dump `D:\t\rr\a6\rune\tree-<name>.json`; "dump" means the WebView
text dumps `wv\dump-settings-all.txt` and `wv\dump-subtabs.txt`.

#### Settings frame

Both: title "Settings", Close, six tabs in the same order (General, Audio & MIDI, DSP Performance, User Interface,
Collections, Help), Esc closes. Rune now has a page heading on five of the six tabs.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-01 | Layout | Minor | Rows are a label column (120 px) with the control beside it and the hint below. General is six cards. General's heading is "Software Updates"; Collections has no heading. | Rows are label + hint on the left and the control pushed to the far right. General is three cards. Headings "General" and "Collections". Audio & MIDI has no heading on either side. | wv/01-settings-general vs rn2/01-settings-general, rn2/05b-coll-power |
| A6-02 | Layout | Minor | The whole Settings page scrolls: the "Settings" title and Close scroll away, the tab list stays (sticky). | Title, Close and tab list never move; only the right-hand pane scrolls (519 px high at 1280x820, 614 px at 1526x915). A 40 px empty band sits between the title and the tabs. | wv/01-settings-general-s1 vs rn2/01-settings-general; trees `set/scroll/N` |

#### Settings: General

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-03 | Text | Minor | Version is a labelled value: "Soundshed Guitar" / "2.0.0", in its own "Current Version" card. | "Soundshed Guitar 2.0.0 (Windows · x64)" as a title line in the "SOFTWARE UPDATES" card. | rn2/01-settings-general |
| A6-04 | Extra | Minor | No manual update check anywhere in Settings. | "Check for Updates" button; pressing it shows the toast "You are running the latest version." Now only here (the second one in Help is gone). | rn2/20c-toast |
| A6-05 | Text | Minor | "Automatically checks if a new version of Soundshed Guitar is available." | "Automatically check for new Soundshed Guitar releases when launching." | dump; tree 01-settings-general |
| A6-06 | Text | Minor | Card "Tone3000 Account": label "Account", button "Sign in with Tone3000", status "Not signed in. Sign in with Tone3000 to view your Favourites." | Card "TONE3000": "Not connected to Tone3000" / "Sign in to sync your Tone3000 favourites and download directly into your library." The button now reads "Sign in with Tone3000". | rn2/01-settings-general |
| A6-07 | Text | Minor | Row label "Soundshed API Health"; status line always shown: "API health: not checked." and after the check "API health: OK". | Button with no row label and no status line until pressed; result "Proxy healthy (HTTP 200)" beside the button and again as a toast. | rn2/01b-general-health |
| A6-08 | Behaviour | Moderate | Export is one dropdown "Resources" (Only resources used by presets / All resources in library) + "Export Library" + the file type ".soundshed-library.zip" + hint "Exports your presets and every blend, plus IR/NAM files from the library based on the selected scope." | Two buttons, "Export Used Library…" and "Export Full Library…". No hint, no file type. | wv/01-settings-general-s1 vs rn2/01-settings-general |
| A6-09 | Extra | Minor | No "Open Data Folder". | "Open Data Folder" button. Now only here (the second one in Help is gone). | rn2/01-settings-general |
| A6-10 | Extra | Minor | No import in General. | "Import Archive…" button. Now the only one (Collections no longer has "Import Preset Archive…"). | rn2/01-settings-general, rn2/05b-coll-power |
| A6-11 | Text | Minor | "Library Indexing" / "Active indexing"; hint: "Checks your model and IR folders for added, changed and removed files every few seconds while the standalone app is open. When off, folders are scanned at startup and when you choose Rescan." | "Active Local Folder Indexing" / "Continuously monitor added watch folders for new NAM models and IR WAV files." The hint does not say it only works in the standalone app or what happens when off. | dump; tree 01-settings-general |
| A6-12 | Text | Minor | Riff "Library Path" field with the current path; "Set Path", "Refresh"; hint "Sets where riff takes and riff metadata are stored on disk." | The field is now filled with the path and the button is "Set Path". Left over: a "Current: <path>" line above the field repeats the same path, and there is no hint. | wv/01-settings-general-s1 vs rn2/01-settings-general |

#### Settings: Audio & MIDI

Unchanged since the first pass except the test result (A6-14).

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-13 | Extra | Minor | In a DAW the "Audio Device" card holds only the Signal Path Test row. | "AUDIO ENGINE" card: "Sample Rate: 48000 Hz · Block Size: 512 samples · Mode: mono" and "The host chooses the audio device. The standalone app has its own device settings here." | rn2/02-settings-audio |
| A6-14 | Text | Minor | The test result is a toast: "Signal path test passed: Audio …s, elapsed …s (…x)" (`core/ui/ts/messages/signalPathHandlers.ts:78`). (In REAPER nothing appeared within 15 s; see Could not verify.) | Now a toast as well as a line beside the button, both "Signal path test passed: output -22.9 dBFS RMS (1.4 s)": different figures from the WebView text. | rn2/02b-audio-sigtest |
| A6-15 | Text | Minor | Section "Signal Path". Hint: "Adds a Channels choice to each effect's header: Follow takes the stereo or mono signal it is given, Mono folds a stereo input to one channel and runs the effect mono, at half the CPU." | Section "SIGNAL PATH & AUTOMATION". Hint: "Display Follow / Mono / Mono L / Mono R channel selector in effect editor headers." | rn2/02-settings-audio |
| A6-16 | Extra | Minor | No link to MIDI from Settings. | "21 automation slots configured" and "Open MIDI & Automation…". | rn2/02-settings-audio |

#### Settings: DSP Performance

Now has the "DSP Performance" heading and the load explanation. Global rows have readable names.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-18 | Visual | Moderate | Three plain readouts in a row; latency reads "0 samples (0.00 ms)". | Three boxed cards; DSP Load is drawn orange and Peak Load red even at 5–7 %, which reads as a warning; latency reads "0.00 ms (0 smp)". | rn2/03-settings-dsp |
| A6-19 | Missing | Minor | Diagnostics opens with "Signal levels, headroom and clipping, reported continuously for the chain's input and output and for each node." | No intro line. | rn2/03-settings-dsp |
| A6-20 | Missing | Moderate | "Signal Diagnostics Enabled" card with eight labelled figures: Input Peak, Input RMS, Input Headroom, Input Clipping (green dot + OK), Output Peak, Output RMS, Output Headroom, Output Clipping (OK). | One line: "In: -120.0 dBFS (HR 120.0 dB · RMS -120.0)", "Out: -120.0 dBFS (HR 120.0 dB)", "10s Raw In Peak: -120.0 dBFS", "Total Clips: 0". No Output RMS, no separate input and output clipping state, no Enabled/Disabled status. | rn2/03-settings-dsp |
| A6-21 | Extra | Minor | None. | "REAL-TIME BUDGET" bar with "528 µs / 10667 µs real-time budget (4.9%)". | rn2/03-settings-dsp |
| A6-22 | Visual | Minor | Load history plot about 960x200, black, dashed grid lines, green line and fill. | Plot about 970x90, panel-coloured, labelled "0 – 100%", orange line and fill. | wv/03-settings-dsp-s1 vs rn2/03-settings-dsp |
| A6-23 | Missing | Moderate | "Per-Node Diagnostics" shows "Preset Designed Peak Input:" and "Current Raw Input Peak (10s hold):" above the table. | No designed-peak figure at all; the raw peak is only the "10s Raw In Peak" item in the summary line. | wv/03-settings-dsp-s1 vs tree 03-settings-dsp |
| A6-25 | Layout | Moderate | Rows are grouped under headers "Global pre chain", the preset name, "Global post chain", each in signal order (Input, Pickup Match, Noise Gate, Transpose, Output), with a "Chain input" row first. | No group headers and no "Chain input" row; the group is a prefix on each global row. Order is not signal order: Global Pre is Input, Output, Noise Gate, Pickup Match, TRANSPOSE; the preset's nodes are Doubler, Input, Output, amp, Noise Gate, drive and sit unlabelled between the Global Pre and Global Post rows. | dump vs tree 03-settings-dsp |
| A6-26 | Text | Minor | Preset nodes are named by effect: "Neural FX (NAM)", "Neural Amp (NAM)". Global EQ row is "Parametric EQ". | Named by loaded model: "Ibanez TS9 Tube Screamer - Ibanez TS9 Tube Screamer Drive 2 Tone 7 Level 10", "Metal Guitar (MIX READY) - Black Album". Global rows mix cases: "Global Pre · TRANSPOSE", "Global Post · DOUBLER" beside "Global Pre · Noise Gate"; the EQ row is "Global Post · Global EQ". | same |
| A6-27 | Text | Minor | Columns: Node, Ch, µs, %, Latency, Peak, Clip. Ch is a number ("2"). A node with nothing to report shows "—" (the Help page explains a blank means the node did not run). Peak shows "-120.0" on every row; Clip is a green dot. | Columns: NODE, CH, PEAK / 10S, TIME, %, LATENCY, CLIPS. Ch is "ST" or "M". Idle nodes show "0 µs", "0.0%", "0 smp" instead of a blank; Peak and Clips show "—" on every row. | same |
| A6-29 | Missing | Minor | Fast NAM hint: "Runs NAM amp and effect models on Soundshed's optimised engine, which typically uses a half to a fifth of the CPU of the standard NAM engine for the same sound. Turn it off to compare the two, or if a model behaves differently. Changing it rebuilds the running presets, and in a DAW it applies to every instance." | "Use optimized fused WaveNet/LSTM SIMD kernels for lower CPU usage." (The multi-core hint is now the full WebView text, crackle warning included.) | dump vs tree 03b-dsp-processing |
| A6-30 | Missing | Minor | Hints for Adjust Quality, Oversampling ("…Each step roughly multiplies NAM CPU cost, and applies to every NAM node in every preset.") and AA Filter ("…the linear options are phase-linear but add latency…"). | None of the three has a hint. | dump vs tree 03b-dsp-processing |
| A6-31 | Layout | Minor | Card "NAM Processing Quality": "Adjust Quality" slider between "Min" and "Max" (no number), then "Oversampling" and "AA Filter" dropdowns. | "NAM Oversampling" and "Anti-Aliasing Filter" as chip rows first, then a slider now labelled "NAM Processing Quality" with a "100%" readout and four chips (25% 50% 75% 100%). All in the one "DSP PROCESSING" card. | rn2/03b-dsp-processing |
| A6-32 | Missing | Minor | Levels tab has two titled sections, "Preset Switching" and "Advanced DSP Level Targets" (with "Target level when auto levelling signal chain elements."). | One card "LEVELS & SWITCHING", no sub-headings. | rn2/03c-dsp-levels |
| A6-33 | Missing | Minor | Carry Delay & Reverb Tails has a four-sentence hint (what is kept, bars at the current tempo, CPU cost, switching again may end a tail sooner). | No hint. (The control is now a dropdown, as in the WebView.) | rn2/03c-dsp-levels |
| A6-34 | Text | Minor | "Output Protection Ceiling" first, then "Output Limiter": "Catches peaks at the very end of the chain, at the ceiling above. Applies to the whole output, not to any one preset." | "Output Limiter" first, with "Prevent harsh digital clipping at the master output stage.", then the ceiling (its hint is now the WebView's). | rn2/03c-dsp-levels |
| A6-35 | Behaviour | Moderate | Ceiling and Interface Calibration Level are number fields you can type into (-6…0 step 0.1; 0…24 step 0.5). Calibration hint "Reference level of your audio interface (12 dBu = typical prosumer, 18 dBu = professional)." | Both are read-only values with step buttons (-0.5 -0.1 +0.1 +0.5; -0.5 +0.5). No typing. No calibration hint. NAM Auto Input Calibration hint is worded differently ("Automatically align calibrated NAM captures to your audio interface input level."). | rn2/03c-dsp-levels |
| A6-36 | Missing | Minor | Under Full Level on Mono Outputs: "This instance: off." | No per-instance status. (The hint is now the full WebView text, DAW note included.) | dump vs tree 03c-dsp-levels |

#### Settings: User Interface

The theme grid and UI Zoom are gone from Interface, so the whole tab fits without scrolling. Density is a dropdown.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-39 | Text | Minor | Layout Density options in the order Auto layout, Compact, Full. | Auto layout, Full, Compact. | dump vs tree 04f-ui-density |
| A6-40 | Layout | Minor | Sections: Layout (density, transition animations), Controls (mouse wheel), Effect Panel Background, Native UI (Experimental). | One "LAYOUT & CONTROLS" card holding density, transition animations, mouse wheel and the background rows. | rn2/04-settings-ui |
| A6-41 | Text | Minor | Wheel hint: "Turn off to stop the scroll wheel changing knobs and sliders as the pointer passes over them, so it only scrolls the page." | "Allow scrolling over knobs and sliders to adjust parameter values." | rn2/04-settings-ui |
| A6-42 | Missing | Minor | Effect Panel Background has rows "Image" and "Fade" and the hint "Your own picture behind the effect panel, in place of the theme's backdrop, whichever theme is on. Fade veils it toward the theme's background so the text over it stays readable." | Row "Effect Panel Background" + "Background Fade"; no hint. | rn2/04-settings-ui |
| A6-43 | Missing | Minor | Features opens with "Simplify the options available in the app depending on your preferences for trying online or advanced features."; Core Features has "These are the default features enabled in the app which you can optionally switch off."; Power Features has "These features are optional and may be under development or designed for advanced users." | None of the three lines. | tree 04b-ui-features |
| A6-44 | Text | Minor | Resource Library: "Shows the local model and IR library management tools." | "…management tools. Blend Tools needs it." | tree 04b-ui-features |
| A6-45 | Text | Minor | Factory Preset Archives hints: "Disable this while authoring factory preset archives in development so bundled preset packs stay on disk without being imported at startup." and "Folder and all-preset exports then carry your saved effect presets, with the models, IRs and blends they choose. Bundled as a factory archive, they become factory presets for those effects." | "Automatically load bundled factory preset archives." and "Bundle user effect presets when exporting preset archives." | tree 04b-ui-features |
| A6-93 | Missing | Minor | Power Features starts with "AI Tone Builder" (10 switches). | No "AI Tone Builder" switch (9 switches). Removed on purpose in `8064febb` because Rune has no Tone Builder; listed so the difference is on record. | dump vs tree 04b-ui-features |

#### Settings: Collections

The banner ("Models, IRs, their tags and what the app stores are under Tones → Library." + "Open Library →") is now there
and the selected sub-tab is highlighted. With the Power features off both show only Blends; with them on, the sub-tabs below.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-47 | Text | Minor | Sub-tabs "Composite Effects", "Blends", "Effect Layouts". | "Composite Effects (3)", "NAM Blends (0)", "Effect Layouts (2)": counts added and Blends renamed. | rn2/05b-coll-power |
| A6-48 | Extra | Minor | No custom-effect list in Collections. | Fourth sub-tab "Custom WASM Effects (0)": "No custom WASM effects saved yet. Load a .wasm module in a Custom Effect node to save it here." | rn2/05e-coll-wasm |
| A6-49 | Behaviour | Minor | Each sub-tab has its own full-width search ("Search composites…", "Search blends…", "Search layouts…"). | One short "Filter collections…" field shared by all sub-tabs. | wv/05c-coll-composites vs rn2/05b-coll-power |
| A6-50 | Extra | Minor | No toolbar. ".namz" import is a button inside the Blends tab; unused-resource cleanup lives in Tones → Library. | A toolbar on every sub-tab: "Check Usage", "Import .namz Blend…" and, with Resource Cleanup Tools on, "Remove Unused Resources…" (confirm: "Remove unused models and IRs?" … "(up to 6.4 MB)", Cancel / Remove). "Import Preset Archive…" is gone. | rn2/05b-coll-power, rn2/05g-coll-cleanup |
| A6-51 | Broken | Major | n/a | "Check Usage" shows nothing: no toast, no usage figures on any row, after 3 s in real time. | rn2/05h-coll-usage-rt |
| A6-52 | Text | Minor | Blends: "+ New Blend", "Import .namz"; empty state "No blends defined yet." | "New NAM Blend"; empty state "No NAM blends created yet. Blend multiple NAM captures across gain or tone settings." | rn2/05c-coll-blends, rn2/05-settings-coll |
| A6-53 | Broken | Moderate | Composite rows: "channel · 5 effects · 3 params", "amp · 6 effects · 8 params · 2 resources", and a description line under each. | "channel · 7 nodes · 3 exposed params", "amp · 8 nodes · 8 exposed params": the count includes the Input and Output nodes, "· 2 resources" is dropped, and there is no description line. | wv/05c-coll-composites vs rn2/05b-coll-power |
| A6-54 | Behaviour | Minor | Composite row buttons Edit / Clone / Delete (text). Delete asks "Delete Composite" / "Delete composite "Clean Jazz Channel"? This cannot be undone." with Cancel / OK. | Edit / Clone / bin icon; title "Delete Composite Effect?", same message, Cancel / Delete. Extra button "Save Active Chain as Composite…" beside "New Composite". | rn2/05b-coll-power, rn2/20-dialog-confirm |
| A6-55 | Broken | Major | Layout rows show a thumbnail, the layout name, then "Verbal · 0 controls · 1200×576 · **Default** · FACTORY" (effect name, control count, size, default marker). | No thumbnail. The second line starts with the effect's GUID: "db5be015-42c7-4bc2-a890-cad6478a6c93 · 1200×576 · Factory". No control count, no Default marker. The unnamed layout is "(Unnamed)" in the WebView and "Custom layout" here. | wv/05d-coll-layouts vs rn2/05d-coll-layouts |
| A6-56 | Behaviour | Minor | Factory layout rows offer "Edit" and "Duplicate". No create or import button on the tab. | One button "Clone & Edit". Extra "Design New Layout…" and "Import Layout…" buttons. | rn2/05d-coll-layouts |

#### Settings: Help

Topics are now full-width cards one under another, the About card no longer repeats Open Data Folder and Check for
Updates, and the link that pointed at the source repository is gone.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-58 | Extra | Minor | No About block. | "ABOUT" card: "Soundshed Guitar 2.0.0 (Windows · x64)" and "Interface: Native GPU editor (Rust + Rune)". | rn2/06-settings-help |
| A6-59 | Extra | Minor | One link only, "guitar.soundshed.com", under More Guides. | "HELP & RESOURCES" card with three link rows: Soundshed Guitar Website, Tone3000 Neural Capture Community, Report an Issue on GitHub. | tree 06-settings-help |
| A6-61 | Extra | Minor | No shortcut list. | "KEYBOARD SHORTCUTS" card, seven lines (Ctrl+K palette, Ctrl+S/O/, , undo/redo, Space/Delete/F2, zoom keys, knob gestures, right-click actions). | tree 06-settings-help |
| A6-62 | Text | Minor | More Guides link is plain text "guitar.soundshed.com". Topics are separate cards with upper-case titles. | A button "Open guitar.soundshed.com". Topics sit inside one "HELP TOPICS" card, titles in title case. | wv/06-settings-help-s1 vs rn2/06-settings-help |

#### Tuner modal

Now usable. Rune 560x396 (WebView 560x434), same parts in the same order: -50 … +50 scale with the readout, track and
ball, note row, then Cents / Hz, Live Tuner, reference pitch. Esc closes it. Hz mode, mute, reference ▲ ▼ (440.0 → 440.1)
and Intonation all respond. Same at 1526x915 (560x396, centred).

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-65 | Behaviour | Minor | Reference pitch is a number field (400–480, step 0.1) you can type in at any time. | A button showing "440.0" that turns into an edit field when clicked (tooltip "Click to type custom A4 reference (e.g. 432)"). Arrow steps match (0.1). Typing into it could not be driven by the script (see Could not reach or verify). | rn2/10c-tuner-hz, rn2/10i-tuner-ref-edit |
| A6-66 | Text | Minor | Mute tooltip "Mute output while tuning", then "Unmute output" once muted. | Name "Mute" / "Muted"; the tooltip stays "Mute output while tuning" when muted. | tree 10c-tuner-hz |
| A6-91 | Visual | Minor | Intonation panel sits inside the card with no extra lines. | In Intonation mode the lower part of the card shows a lighter line down both card edges and across the bottom of the panel (a box drawn round the empty scroll area under "Set open string"). The card grows to 560x530 with about 100 px of empty space. | rn2/10d-tuner-intonation |

#### Metronome modal

Now usable: every control is drawn and reachable (card 760x440). Play starts it ("Running", button "Stop"), the three
dropdowns open, beat dots cycle. The WebView one is locked to the host tempo in REAPER (badge "HOST TEMPO"), Rune's
headless run counts as standalone (badge "STANDALONE"), so behaviour could only be compared by code.

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-68 | Extra | Minor | 21 time signatures: 2/4 to 13/4, 3/8, 6/8, 9/8, 12/8, 5/8 (3+2), 5/8 (2+3), 7/8 (3+2+2), 7/8 (2+3+2), 7/8 (2+2+3). | 25: the same plus 2/2, 3/2, 11/8 (3+3+3+2) and 7/16 (2+2+3). | `core/ui/ts/metronomeMeters.ts:64`; tree 11e-metro-ts |
| A6-69 | Text | Minor | Tap tooltip "Tap tempo (or press Space)"; BPM is a number field (30–300, step 0.1) with ▲ ▼ (filled triangles). | Tap tooltip "Tap the tempo"; BPM is a button "Click to type exact BPM" with chevron steppers. | tree 11-metronome |
| A6-92 | Layout | Minor | Card 760x397; the status line and the beat hint are the last row. The accented beat dot is drawn larger than the others. | Card 760x440 with about 95 px of empty space under the status line. All beat dots are the same size (28 px); the accent is shown by colour only. | wv/11-metronome vs rn2/11-metronome |

#### MIDI & Automation modal

"Add Mapping" is now fully inside the card (x 931–1040, card ends 1070) with a "0 of 16" counter beside it. Button order is
Learn, Test. Keyboard tab buttons say "Learn". Channel (1–16) and Bank select (CC0 + CC32, CC0 only, CC32 only, Don't send)
match and are greyed with a chevron while the program-change box is off. Both checkboxes have the same default state as the
WebView (first on, second off).

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-71 | Behaviour | Moderate | "+ Add Custom Slot" (at the end of the list) creates a row "New Slot" at once; "Target" opens an inline editor with a Label field and a "Target parameter" dropdown grouped Global / Other / Presets / Setlist / each effect's parameters, then Apply / Cancel. | "Add Mapping" (top right; turns into "Close Picker") opens a picker: search field "Search global, looper, setlist, or chain params…", scope buttons Global / Per-Preset, a list of targets. Picking one creates the slot and arms MIDI learn straight away. | wv/12e-midi-add, wv/12f-midi-target vs rn2/12e-midi-add |
| A6-72 | Text | Minor | n/a | Picking a target that already has a default slot (Tuner) adds nothing (counter stays "1 of 16"), arms learn on the default slot, and the toast still says "Added 'Tuner' — move a MIDI controller to learn". | rn2/12f-midi-add-pick |
| A6-73 | Layout | Minor | Headings "DEFAULT SLOTS" and "CUSTOM SLOTS (0/16)"; the custom heading is always there. | "DEFAULT SLOTS (21)"; no custom heading until a slot exists, then "CUSTOM GLOBAL SLOTS (1)". The limit is now shown as "0 of 16" beside Add Mapping. | rn2/12-midi, rn2/12l-midi-rm-ok |
| A6-74 | Layout | Moderate | A slot row is five columns: name, address with its range ("setlist.preset1 (0..1)", "global.inputTrim (-40..20 dB)"), MIDI binding, keyboard binding, then Learn and Test. | Name with a "Default" badge and the address under it (no range), one "Unmapped" status (no separate keyboard-binding column), then Learn and Test. | wv/12-midi vs rn2/12-midi |
| A6-75 | Behaviour | Minor | "Test" appears only on trigger slots; Select Bank, Input Level, Output Level and Scene have none. | "Test" is on all 21 default rows. | tree 12-midi |
| A6-76 | Behaviour | Moderate | Editing a custom slot's target is a dropdown of valid targets. | A free-text "Target address" field (placeholder "e.g. global.inputTrim or node.<type>.<param>"); no list to choose from. | wv/12f-midi-target vs rn2/12h-midi-edit |
| A6-77 | Behaviour | Minor | Removing a custom slot is immediate. | Asks first; the dialog's title and body are both "Delete automation slot". | wv/12g-midi-remove vs rn2/12k-midi-rm |
| A6-78 | Text | Minor | Keyboard tab: an unassigned row shows "—". | Shows "No key". (The button is now "Learn", as in the WebView.) | rn2/12b-midi-keyboard |
| A6-79 | Visual | Minor | MIDI Log: checkbox "Enable MIDI logging" with "Clear" next to it. Mappings options are bare rows. | A switch on the left and "Clear" at the far right. Mappings options sit in a bordered box. | rn2/12c-midi-log, rn2/12-midi |
| A6-80 | Text | Minor | Knob right-click menu: title "Neural Amp (NAM): Bass"; items "MIDI Learn…", "MIDI Learn for this preset…". | Title "Neural Amp (NAM): Bass" (now the same); items "MIDI Learn (Global)…", "MIDI Learn (This Preset)…". The listening bar and a new slot are still named after the model: "Metal Guitar (MIX READY) - Black Album · Bass". | rn2/13-knob-rclick, rn2/13b-knob-learn-listening |
| A6-81 | Extra | Minor | Toggle and latch variants are offered only on on/off targets (`core/ui/ts/midiMapping.ts:401-447`). | "MIDI Learn Toggle / Latch…" is offered on a continuous knob, plus "Open MIDI Mappings…". | rn2/13-knob-rclick |
| A6-82 | Behaviour | Minor | While learn is armed the menu holds one item: "Cancel MIDI Learn" with "Listening…". | Keeps all four items and adds "Cancel MIDI Learn". | rn2/13c-knob-rclick-armed |
| A6-83 | Layout | Major | While listening, one pill at the bottom centre: "Move a MIDI control to map **Neural Amp (NAM): Bass**" + Cancel, full text. | A bar at the top that covers the Edit / Save / Save As buttons, with the text cut off ("Move a MIDI control to map Metal Guit…") + Cancel, and a second message at the bottom: "MIDI Learn armed (Global) — move a MIDI controller". With a short name the text fits ("…map Setlist Preset 1…"). | wv/13b-knob-learn-listening vs rn2/13b-knob-learn-listening, rn2/12d-midi-learn |
#### App-wide dialogs

| ID | Kind | Severity | WebView | Rune at `8064febb` | Evidence |
| --- | --- | --- | --- | --- | --- |
| A6-84 | Visual | Minor | Confirm dialog 520x195 with a header row; buttons "Cancel" and "OK" whatever the action. | 420x137, no header row; the confirm button is named for the action ("Delete", "Remove", "Clear") and drawn as a danger button. | wv/20-dialog-confirm vs rn2/20b-dialog-confirm-scene, rn2/12k-midi-rm |
| A6-85 | Behaviour | Minor | Unsaved changes is a two-button confirm: "Unsaved changes" / "Discard unsaved changes?" / Cancel, OK (`core/ui/ts/presets/load.ts:183`). | Three buttons: ""Black Album (Full Rig)" has unsaved changes. Do you want to save them before switching presets?" / Cancel, Discard, Save As…. Cancel keeps the preset and its change; Discard switches. | wv/21-dialog-unsaved vs rn2/21-dialog-unsaved-scene, rn2/21h-unsaved-cancel, rn2/21i-unsaved-discard |
| A6-88 | Text | Minor | Update modal: title "Update available"; "Soundshed Guitar **9.9.9** is available. You are running 2.0.0."; release notes; "Later" and "Download". | Title "Soundshed Guitar v9.9.9 Available"; "Installed version: v2.0.0 (Windows x64)"; notes in a box; "Later", and "Download" only when the update carries a link (the scene shows "Later" alone). | wv/22-dialog-update-static vs rn2/22-dialog-update-scene |
| A6-89 | Visual | Minor | Toast: plain text, bottom centre, leaves after 4 s, no close button (`core/ui/ts/notifications.ts:48`). | Toast with an accent border and a close button. | rn2/13b-knob-learn-listening, rn2/20c-toast |
| A6-90 | Extra | Minor | No command palette. | Search icon or Ctrl+K: "Jump to preset, add effect, open tool, or switch theme…". Offers Open Chromatic Tuner, Open Metronome, Open MIDI & Automation, Open Global 4-Band EQ, Toggle Multi-Rig Mixer, Go to Play / Tones / Setlist / Settings / Jam, Toggle Looper Strip, then every preset. On purpose per the 2026-12-14 review. | rn2/23b-cmd-palette |

**Unsaved changes on bypass then Next (old A6-86), re-tested.** In real time (`rt`) Rune asks every time: gaps of 0.15 s,
0.6 s, 1.2 s and 2.5 s between the bypass and Next all showed the dialog, and the preset pill showed "Factory • Unsaved"
(rn2/21g-next-dirty-rt-0.15, -0.6, -1.2, -2.5). So the gap length is not what decides it. What decides it is the clock:
with the script's stepped clock (no `rt`, 0.6 s gap) the pill never gets the "Unsaved" mark, no dialog appears, and the
switch goes through (rn2/21b-dialog-unsaved-live still shows "Black Album (Full Rig)", but the next launch started on
"Space"). The engine's reply that marks the
preset as changed is not processed between scripted steps unless the run is in real time. The first-pass result came from
runs without `rt`, so it was an artefact of the test, not a fault a user would meet. Withdrawn.

**Looper out-of-memory toast (old A6-87).** Not seen again in five real-time preset changes (21c, 21e, 21e2, 21i, 21j).
The first-pass sighting was in the same stepped-clock run as above. One thing to note: Looper Options shows
"88 / 512 MB in use" with no layers recorded (rn2/30c-looper-opts).
#### Looper (Rune only here; not compared)

The WebView looper is standalone-only, so nothing here could be compared. What Rune has at `8064febb`: a strip above the
footer with REC (rec/play/dub), Stop, Undo, Redo, Clear, loop name, Save, Loops, Press / Armed, Free / Bars, Click, Options,
Layers, close. Layers panel: "LAYERS", "Re-amp all with the current rig", "No layers yet. Press Rec and play." Options
panel: Loop level, Count-in None / 1 bar / 2 bars, Click while recording, After a Bars take Play / Overdub, Arm threshold,
Longest loop 30s / 60s / 120s / 300s, Timing offset − / +, Memory limit 128 MB to 2 GB with "88 / 512 MB in use". Loops
panel: EXPORT THIS LOOP Mix, Mix × 4, Each layer; SAVED LOOPS "No saved loops yet." Shots rn2/30-looper-scene, 30b to 30e.
### Earlier review items re-checked (`docs/reviews/ui-consistency-review-2026-12-17.md`)

| Item | At `8064febb` |
| --- | --- |
| C13 names "Fast NAM Engine (Fused SIMD)", "Output Protection Limiter", "NAM Slimmable Quality", "Save Path" | Fixed: "Fast NAM Engine", "Output Limiter", "NAM Processing Quality", "Set Path" |
| C13 "Test Tone", "AUDIO DEVICE (JUCE STANDALONE)" | Not visible in either UI in this host; not checked |
| C13 dropped warnings (multi-core crackles, mono output new instances) | Fixed: both hints are now the WebView text. "This instance: off." is still missing (A6-36) |
| C14 Check for updates and Open data folder only in Rune | Still true (A6-04, A6-09) |
| D4 second Open Data Folder, second Check for Updates, "Import Archive…" vs "Import Preset Archive…" | Fixed: each appears once, in General |
| D5 theme grid and zoom in Rune Settings | Fixed: both removed |
| D6 "User Guide & Documentation" opens the source repository | Fixed: link removed |

### Could not reach or verify

- Anything that opens a native file dialog or Explorer was not pressed on either side: Export Library, Import Archive,
  Open Data Folder, Set Path, Choose Image (so the background preview and an enabled Fade slider were not seen),
  Import .namz, Import Layout.
- Tone3000 sign-in, by the rules. The signed-in states of the Tone3000 card were not seen.
- WebView "Run Signal Path Test" produced no toast or other result within 15 s in REAPER (first pass). I could not tell
  whether that is the host or a fault, so A6-14 compares the code path with what Rune showed.
- Tuner with a real pitch (note, cents, Hz readout, in-tune colour) and the Intonation steps past "Set open string":
  no instrument.
- Typed entry into Rune fields that open on a click or shortcut: metronome BPM, tuner reference pitch, the MIDI target
  search and the command palette search. The script driver's typed text does not arrive in any of them (it does arrive
  in a field that is clicked directly, such as the Collections filter), so this is a limit of the driver, not evidence
  of a fault. One side effect was seen and is worth a look by hand: with the BPM or reference field open, Enter acted on
  the stepper beside it (BPM 120 → 119 → 118; reference 440.0 → 440.1) and the field stayed open; Esc closed it
  (rn2/11i-metro-bpm-edit, rn2/11j-metro-bpm-restore, rn2/11l-metro-esc-edit, rn2/10l-tuner-ref-enter-esc).
- WebView metronome controls (host-locked) and its Sound list.
- Audio device panel and MIDI Devices (standalone only on both sides); C13's "Test Tone" and "AUDIO DEVICE (JUCE
  STANDALONE)" labels.
- Native-editor switches: not touched. Rune hides both in the headless run.
- Prompt and alert dialogs: nothing in this area raises one.
- The update modal with real release notes and a download link, and the Settings update banner, on either side.
- MIDI learn completing, key learn completing, MIDI Log with events: no MIDI device. The block at 16 custom slots was
  read in code, not exercised.
- Settings at 1526x915: Rune only (General, DSP Processing, User Interface); nothing clipped, the pane grows to
  1244x614. No WebView shot at that size.
- Unsaved changes "Save As…" was not pressed (it leads to the Save Preset As modal, outside this area).

## 7. Themes, window sizes and zoom

Status: complete. Rune build under review: `8064febb` (second pass). WebView reference: `core/ui`, unchanged since the first pass, so the first-pass WebView captures are reused. Every finding below describes `8064febb` only.

Evidence folders:

- WebView: `D:\t\rr\a7\wv`
- Rune, second pass (`8064febb`): `D:\t\rr\a7\rn2`
- Rune, first pass (`2cdc533f`), kept for before/after: `D:\t\rr\a7\rn`
- Side-by-side pairs, WebView left and Rune right: `D:\t\rr\a7\pairs2` (second pass), `D:\t\rr\a7\pairs` (first pass)
- Contact sheets used for the review: `D:\t\rr\a7\sheets2`
- Rune element trees (rects, overflow warnings): `D:\t\rr\a7\rune\tree-<shot>.json` (second pass), `D:\t\rr\a7\rune1` (first pass)

Shot names: `<theme>-<screen>` for themes at 1280x820 (themes `dark light classic stage high-gain studio studio-2003 studio-1973`; screens `flyout play delay chooser fxlib presets library scales settings metro`), `z<W>x<H>-<screen>` for sizes in Dark, `zoom<NN>-play|flyout` for zoom, `s175-*` for device scale 1.75.

Severity: Critical (unusable, or a control out of reach), Major (wrong or missing part a user sees at once), Moderate, Minor.

### Coverage

| Screen / modal | WebView shot | Rune shot | Compared |
|---|---|---|---|
| Play: control bar, chain, amp panel, 8 themes | `wv\<theme>-play.png` | `rn2\<theme>-play.png` | yes |
| Play: knob-heavy panel (Digital Delay), 8 themes | `wv\<theme>-delay.png` | `rn2\<theme>-delay.png` | partly (viewed in Dark, Light, Stage, Eleven, Studio 2003, Studio 1973; Classic and Studio captured, not viewed) |
| Tones > Your Presets, 8 themes | `wv\<theme>-presets.png` | `rn2\<theme>-presets.png` | partly (Eleven captured, not viewed) |
| Theme flyout, 8 themes | `wv\<theme>-flyout.png` | `rn2\<theme>-flyout.png` | partly (viewed at half size in Dark, Studio, Studio 1973; the other five captured, not viewed) |
| Preset chooser popover, 8 themes | `wv\<theme>-chooser.png` | `rn2\<theme>-chooser.png` | partly (same three themes) |
| FX library, 8 themes | `wv\<theme>-fxlib.png` | `rn2\<theme>-fxlib.png` | partly (same three themes) |
| Tones > Library, 8 themes | `wv\<theme>-library.png` | `rn2\<theme>-library.png` | partly (same three themes) |
| Jam > Scale Guide, 8 themes | `wv\<theme>-scales.png` | `rn2\<theme>-scales.png` | partly (same three themes) |
| Settings > General, 8 themes | `wv\<theme>-settings.png` | `rn2\<theme>-settings.png` | partly (same three themes) |
| Metronome modal, 8 themes | `wv\<theme>-metro.png` | `rn2\<theme>-metro.png` | partly (same three themes) |
| 1920x1080: Play, Your Presets, Scale Guide, Settings, Metronome | `wv\z1920x1080-*.png` | `rn2\z1920x1080-*.png` | partly (second-pass Rune checked by tree geometry; images compared in the first pass) |
| 1526x915 (the user's window): same five | `wv\z1526x915-*.png` | `rn2\z1526x915-*.png` | yes |
| 1280x820: same five | `wv\z1280x820-*.png` | `rn2\z1280x820-*.png` | yes |
| 1100x700, 1000x640: same five | `wv\z1100x700-*.png`, `wv\z1000x640-*.png` | `rn2\` same names | partly (1000x640 Play viewed; the rest by tree geometry) |
| 981x621, 980x620, 979x619 (density boundary) | `wv\z981x621-play.png`, `wv\z980x620-*.png`, `wv\z979x619-*.png` | `rn2\` same names | yes for 980x620; the other two by tree and density only |
| 900x600, 800x600: five screens, Controls sheet, Options sheet | `wv\z900x600-*.png`, `wv\z800x600-*.png` | `rn2\` same names | partly (by tree; same layout as 980x620, images compared in the first pass) |
| 740x360: Chain, Effect, Controls, Options, Your Presets, Scale Guide, Settings, Metronome | `wv\z740x360-*.png` | `rn2\z740x360-*.png`, `rn2\z740x360-presets-toggle.png`, `-toggle2.png` | yes |
| 600x800: five screens, Controls, Options | `wv\z600x800-*.png` | `rn2\z600x800-*.png` | partly (by tree; images compared in the first pass) |
| 390x844: Chain, Effect, Controls, Options, Your Presets, Scale Guide, Settings, Metronome | `wv\z390x844-*.png` | `rn2\z390x844-*.png` | yes (the WebView itself misbehaves at this width, see the last section) |
| 320x640: same eight | `wv\z320x640-*.png` | `rn2\z320x640-*.png`, `rn2\z320x640-presets-toggle.png`, `-toggle2.png` | yes (same caveat) |
| Zoom 75%, 90%, 100%, 125%, 150% on Play, plus the flyout | `wv\zoom<NN>-play.png`, `wv\zoom<NN>-flyout.png` | `rn2\zoom<NN>-*.png` | yes (no Rune fault found) |
| Rune at device scale 1.75: Play, Preset chooser, Metronome, Theme flyout | none (not applicable) | `rn2\s175-*.png`, `rn2\s100-chooser.png` | yes (no fault: 2240x1435 output, same logical rects as scale 1, text and artwork sharp) |
| Rune forced layouts: Compact at 390x844, Full at 800x600 | none | `rn2\forced-compact-390.png`, `rn2\forced-full-800.png` | Rune only |

Density rule, checked on both sides: compact when width <= 980 or height <= 620 (full at 981x621 and 1000x640, compact rail at 980x620 and 979x619). Both count zoom: 150% at 1280x820 gives an 853x547 viewport and the compact rail on both sides.

### Findings

#### All themes at 1280x820

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-01 | Layout | Moderate | A knob-heavy panel (Digital Delay) grows to about 1210 px, with all the knobs and the TIMING group in one row. | The effect shell is fixed at 940 px at every wide size. The knob block wraps: DIRECTION drops to a second line and TIMING becomes a third block, so the panel fills the stage down to the footer. | `pairs2\dark-delay.png` (same in the other themes); `rune\tree-z1920x1080-play.json` shell 940 wide |
| A7-02 | Layout | Minor | Theme flyout: three columns of tall tiles that show the whole thumbnail. | 540x290 card with a 4x2 grid of short tiles; thumbnails are cropped to their top strip. The LAYOUT row (Auto / Full / Compact) is on purpose per 2026-12-14 review. The APP UI row is absent in the standalone harness; audit row 4.2 says it shows when embedded. | `pairs2\dark-flyout.png`, `pairs2\studio-1973-flyout.png` |
| A7-03 | Layout | Minor | FX library is a panel docked in the stage, with no backdrop and a "Drag an effect..." hint. | Centred modal over a dark scrim. | `pairs2\dark-fxlib.png` |
| A7-04 | Visual | Minor | Preset chooser: tag chips are outlined pills; the selected "All" segment is a solid accent fill. | Tag chips are plain text; "All" is only outlined. | `pairs2\studio-chooser.png`, `pairs2\dark-chooser.png` |
| A7-05 | Behaviour | Minor | With unsaved changes on a factory preset, SAVE takes the unsaved highlight. | SAVE stays dim and SAVE AS takes the highlight. | `pairs2\dark-play.png`, `pairs2\light-play.png` |
| A7-06 | Visual | Minor | Chain cables are thin grey lines throughout. | Cables after the amp are drawn as thick bright segments with green tips (may follow the live signal, see the last section). | `pairs2\dark-play.png`, `pairs2\studio-2003-play.png` |
| A7-07 | Layout | Minor | Scale Guide: fretboard, then the summary card. | An extra row of position-hint chips and an extra LISTENING tile in the summary card. Fretboard colours that follow the theme, and the Listen button, are on purpose per 2026-12-14 review. | `pairs2\dark-scales.png` |
| A7-08 | Layout | Minor | Your Presets shows two card columns with the Setlist panel open beside them. | Setlist panel starts closed; three columns of taller cards that also show tag chips. | `pairs2\dark-presets.png` |
| A7-09 | Visual | Minor | Metronome card hugs its content (about 395 px). Sound reads "kit1". | Card is a fixed 440 px with an empty band of about 60 px under the status line. Sound reads "Drum Kit". | `pairs2\dark-metro.png`, `rn2\s175-metro.png` |

#### Light

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-10 | Visual | Moderate | Primary buttons (Load, selected All) are bright orange. | Primary buttons are a dark burnt orange. | `pairs2\light-presets.png` |
| A7-11 | Visual | Minor | Preset cards are slate grey with a darker header; setlist pads are solid white; control-bar meters are pale. | Cards are near white; meter segments are a darker grey. | `pairs2\light-presets.png`, `pairs2\light-play.png` |

#### Classic (Vintage)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-12 | Visual | Moderate | Load buttons and the selected All segment are orange; amber is kept for the nav underline, toggles and the scene chip. | Load buttons are amber/gold and All is an amber outline, so the theme's primary colour differs. | `pairs2\classic-presets.png` |
| A7-13 | Visual | Minor | Preset display is brown with a gold border. | Preset display is near black with no gold border. | `pairs2\classic-play.png` |

#### Stage

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-14 | Visual | Major | The theme's square-cornered look: chain nodes, effect panel, knob groups, tabs, buttons and preset cards all have sharp corners. | Everything keeps the rounded corners of the other themes. | `pairs2\stage-play.png`, `pairs2\stage-delay.png`, `pairs2\stage-presets.png` |
| A7-15 | Visual | Minor | EQ analyser button is a grey tile; the add-effect button is a dark circle with "+". | EQ button is a bare icon with no tile; the add-effect button is a bare "+" with no circle. | `pairs2\stage-play.png` |

#### Eleven (high-gain)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-16 | Visual | Moderate | Backdrop: dark honeycomb grille with dim tubes at mid height. | The grille and tubes are drawn larger, lower and much brighter. | `pairs2\high-gain-play.png` |
| A7-17 | Visual | Moderate | IN/OUT meters sit in black framed LED housings. | Plain grey segment bars on the bar surface. | `pairs2\high-gain-play.png` |
| A7-18 | Visual | Minor | Selected node is dark with a red glowing border. | Selected node has a red-tinted fill. | `pairs2\high-gain-play.png`, `pairs2\high-gain-delay.png` |

#### Studio

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-19 | Visual | Major | IN/OUT meters are black recessed LED ladders. | Pale grey bars with no housing, hard to see on the white bar. The housings came back for Studio 2003 only. | `pairs2\studio-play.png` |
| A7-20 | Visual | Major | Knobs carry an orange value arc. | Plain grey rings with no value arc, in the control bar and in the amp panel. | `pairs2\studio-play.png` |
| A7-21 | Visual | Moderate | Primary buttons (Load, Sign in with Tone3000) are orange. | They are charcoal. | `pairs2\studio-presets.png`, `pairs2\studio-settings.png` |
| A7-22 | Visual | Moderate | On the green LCD preset display the "Factory • Unsaved" badge is a dark chip with dark text. | The badge is orange text on the green LCD, low contrast (Studio and Studio 2003). | `pairs2\studio-play.png`, `pairs2\studio-2003-play.png` |
| A7-23 | Visual | Minor | Preset cards are grey with a darker footer band; the Metronome modal keeps a dark slate surface. | Cards are near white with no band; the Metronome modal is white. | `pairs2\studio-presets.png`, `pairs2\studio-metro.png` |

#### Studio 2003

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-24 | Visual | Minor | The chain strip is a darker brushed-metal band. | Same pale tone as the rest of the page. | `pairs2\studio-2003-play.png` |
| A7-25 | Visual | Minor | Knob caps are dark with a white pointer; Load is bright orange; cards are a darker grey. | Knob caps are pale with a dark ring; Load is burnt orange; cards are lighter. | `pairs2\studio-2003-delay.png`, `pairs2\studio-2003-presets.png` |

#### Studio 1973

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-26 | Visual | Major | Control-bar labels (IN, GATE, TRANSPOSE, EQ, DOUBLER, OUT) are cream on the wood. | The labels are dark brown on dark wood and barely readable. | `pairs2\studio-1973-play.png` |
| A7-27 | Visual | Major | Knobs carry an amber value arc. | Plain silver caps with no value arc, in the control bar and the effect panel. | `pairs2\studio-1973-play.png`, `pairs2\studio-1973-delay.png` |
| A7-28 | Visual | Moderate | Backdrop is a sharp, dark mixing console with visible faders. | The photo is zoomed in, blurred and brighter (amber blobs). | `pairs2\studio-1973-play.png` |
| A7-29 | Visual | Moderate | Tones > Library toolbar: All kinds, star, Tags, Name, Filters and "..." are all cream raised keys. | Only the star is a cream key; the dropdowns are dark ghost controls. | `pairs2\studio-1973-library.png` |
| A7-30 | Visual | Minor | Preset card titles and headings such as Setlist use the sans face. | They use the serif display face. | `pairs2\studio-1973-presets.png` |
| A7-31 | Visual | Minor | "Details" is ghost text; the selected Tones tab is a cream filled pill with dark text. | "Details" is a cream key; the selected tab is outlined with cream text (the tab is on purpose per 2026-12-14 review). | `pairs2\studio-1973-presets.png` |

#### 1920x1080

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-32 | Layout | Minor | Your Presets shows five card columns; the footer tools carry text labels (Setlists, Tuner, MIDI, Rec). | Three columns of 550 px wide cards; footer tools stay as 28 px icons with no labels. | `pairs2\z1920x1080-presets.png`, `rune\tree-z1920x1080-presets.json` |

#### 1000x640

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-33 | Layout | Minor | The preset display keeps its "Factory" source badge; the action buttons wrap onto two rows. | The action buttons stay on one row as icons (control bar fitting, on purpose per 2026-12-14 review), but the "Factory" badge is dropped from the preset display. | `pairs2\z1000x640-play.png` |

#### Compact rail: 980x620, 979x619, 900x600, 800x600 (and 600x800)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-34 | Layout | Moderate | In the amp panel the image shrinks to a small thumbnail beside the title; LEVEL and TONE sit side by side, above the footer. | The large amp image stays and LEVEL is stacked over TONE although there is room beside it; the TONE values end at the footer, and under it at 600x800. Same at 150% zoom. | `pairs2\z980x620-play.png`, `pairs2\z900x600-play.png`, `pairs2\z600x800-play.png`, `rn2\zoom150-play.png` |
| A7-35 | Layout | Moderate | Rail: PLAY, TONES, JAM, with Setlists as a footer icon. Portrait stage tabs: Chain, Effect. | Rail adds a SETLIST entry; portrait adds a third Setlist stage tab; no Setlists icon in the footer. | `pairs2\z980x620-play.png`, `pairs2\z390x844-play.png` |
| A7-36 | Missing | Moderate | Compact footer has the metronome start button and reads "120.0 BPM"; the Options sheet has Tap tempo. | Compact footer has only the button that opens the Metronome modal, no start button; no Tap tempo in the footer or in Options (keys `cft/*`, `opt/*`); BPM reads "120 BPM"; at phone width OPTIONS becomes a "..." icon. | `pairs2\z980x620-options.png`, `rune\keys-z980x620-options.txt` |
| A7-37 | Layout | Minor | CONTROLS opens a strip under the top bar; OPTIONS opens a small popover. | CONTROLS opens a centred "Global Controls" dialog over a scrim, with extra buttons (Input Mode, Input Levelling, Gate & Learn, 4-Band EQ, Output Status, Mute); OPTIONS is a card of labelled buttons. Both sheets are on purpose per 2026-12-14 review. | `pairs2\z980x620-controls.png`, `pairs2\z980x620-options.png` |

#### 740x360 (short rail) and the Setlist panel

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-38 | Broken | Critical | The Setlist panel shares the page with the preset list and its toggle always closes it. | At 740x360 and 320x640, opening the Setlist panel removes the preset cards, and the PADS dropdown is drawn on top of the toggle (toggle 696,148 30x30 under PADS 672,145 56x28; at 320 wide 276,398 under 252,401). A second tap on the toggle does not close the panel; at 320x640 it opens the PADS menu. At 740x360 the panel also covers the folders, search and filters. The open state is saved, so it survives a restart; widening the window is the only way back to the presets. | `rn2\z740x360-presets-toggle2.png`, `rn2\z320x640-presets-toggle2.png`, `rune\tree-z740x360-presets-toggle2.json` (13 `sl/*` keys, no `tl/card/*` after two taps); before: `rn2\z740x360-presets.png` |
| A7-39 | Layout | Moderate | Scale Guide at 740x360 uses a two-row header and shows the whole fretboard; at 320x640 all six strings are in view. | The header takes four rows, so at 740x360 only about the top 45 px of the 224 px fretboard is above the footer (`sg/neck` y 280 to 504, footer at 330); at 320x640 about 60% of it (y 475 to 699, footer at 610). | `pairs2\z740x360-scales.png`, `pairs2\z320x640-scales.png` |
| A7-40 | Layout | Minor | Effect page and Metronome modal use a short layout and fit. | Effect knob values touch the footer; the Metronome status line and hint are cut by the bottom edge of the card. | `pairs2\z740x360-effect.png`, `pairs2\z740x360-metro.png` |

#### Phone widths: 390x844 and 320x640

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-41 | Broken | Critical | Effect page fits: the title is shortened, Presets and the ON switch stay visible, the model row keeps previous / next / clear, and PRESENCE wraps to a new row at 320. | The effect shell is 448 pt wide whatever the window (82 pt past its parent at 390, 152 pt at 320). The DSP button, Presets button and the ON (bypass) switch are off the right edge (x 402, 435, 517), as is the model clear button (x 418); the model next button is cut. At 320 the PRESENCE knob is cut too. No horizontal scroll bar is drawn. | `pairs2\z390x844-effect.png`, `pairs2\z320x640-effect.png`, `rune\tree-z390x844-effect.json` |
| A7-42 | Broken | Critical | Metronome modal fits at both sizes. | The card is a fixed 440 px and does not scroll (rects unchanged after a wheel step). At 390x844 the beat-accent dots and status line fall outside it (dots at y 650, card ends at 642). At 320x640 the card ends at y 540: TAP (y 504 to 566) is cut, Play (y 596 to 660) and the beat dots (y 680) are below the card and partly below the window. | `pairs2\z390x844-metro.png`, `pairs2\z320x640-metro.png`, `rune\tree-z320x640-metro.json`, `rn2\z320x640-metro-wheel.png` |
| A7-43 | Layout | Minor | Scale Guide header is three to four rows. | The header takes six to seven rows, and the position-hint chips run off the right edge (fifth chip at x 506 to 623: cut at 600 wide, off-screen with the fourth at 390 and 320). The POSITION buttons above still reach every position. | `pairs2\z390x844-scales.png`, `pairs2\z320x640-scales.png` |

#### Forced layout (Rune's Layout switch)

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| A7-44 | Layout | Moderate | Not captured (see the last section). | With Layout forced to Full at 800x600 the control bar runs off the window: the OUT knob, OUT meter and Mute are past the right edge (`ctrl/out-gain` at x 806), the footer is cut after the click button and loses the Theme button, which holds the Layout switch. | `rn2\forced-full-800.png`, `rune\tree-forced-full-800.json` |

### Fixed since the first pass

- Metronome modal was a 93 px sliver at every size; it is now the full modal from 600 px wide up: `rn\dark-metro.png` to `rn2\dark-metro.png` (card 760x93 to 760x440). Still broken at phone widths, A7-42.
- NAM pedal node showed a generic dark pedal; it now shows the model's own thumbnail: `rn\dark-play.png` to `rn2\dark-play.png`.
- Digital Delay STEREO / DIRECTION / SYNC were switches; they are knobs again and the TIMING block is back above the footer: `rn\dark-delay.png` to `rn2\dark-delay.png`. The wrapping remains, A7-01.
- Studio 2003 black meter housings, orange knob arcs and raised EQ key are back: `rn\studio-2003-play.png` to `rn2\studio-2003-play.png`.
- Studio 1973 cream EQ key and cream add-effect button are back, and the preset display text is amber: `rn\studio-1973-play.png` to `rn2\studio-1973-play.png`.
- Scale Guide summary card fits at 1280x820, note dots are hollow dark with a white ring, and the fretboard is no longer cut at 1000x640: `rn\dark-scales.png`, `rn\z1000x640-scales.png` to the same names in `rn2`.
- Your Presets at 740x360 and 320x640 no longer opens with the Setlist panel covering the list: `rn\z740x360-presets.png` to `rn2\z740x360-presets.png`. Opening the panel still breaks the page, A7-38.
- A2 badges are green and the chain wrap toggle is no longer a bright orange box: `rn\dark-play.png` to `rn2\dark-play.png`.
- The selected compact tile no longer draws its remove and power circles over the artwork: `rn\z900x600-play.png` to `rn2\z980x620-play.png`.

Claims in `docs/reviews/rune-webview-audit-2026-12-19.md` that touch this area, checked by capture:

| Audit row | Result on `8064febb` |
|---|---|
| 11.2 Metronome collapsed | Partly: fixed from 600 px wide up, clipped at 390x844 and 320x640 (A7-42) |
| 2.1 EQ key skin, Studio 1973 and 2003 | Fixed |
| 2.2 Studio 2003 meter housings | Fixed (Studio and Eleven still lack theirs: A7-19, A7-17) |
| 2.3 knob value arcs ("Studio 1973 & Studio 2003" in the summary) | Partly: present in Studio 2003, absent in Studio 1973 (A7-27) and Studio (A7-20) |
| 2.4 Studio 1973 add-effect button | Fixed |
| 2.5 Studio 2003 chain band | Not fixed (A7-24) |
| 2.6 green A2 badge | Fixed |
| 3.1 first-frame desktop flash | Not checked (settled frames only) |
| 3.2 forced Compact at 390x844 | Fixed: stack layout, nothing off-screen (`rn2\forced-compact-390.png`) |
| 3.3 compact navigation | Not fixed: SETLIST rail entry and Setlist stage tab remain (A7-35) |
| 3.4 compact footer | Not fixed (A7-36) |
| 3.5 compact tile controls over artwork | Fixed |
| 4.2 Theme flyout grid | Not fixed (A7-02) |
| Phase 5: Scale Guide fits 1280x820, hollow dots | Fixed |

### New since the fixes

- Effect page at 390x844: the title no longer shortens, so the Presets button is now wholly off-screen along with the ON switch (first pass: Presets was half visible). `rn\z390x844-effect.png` to `rn2\z390x844-effect.png` (A7-41).
- Metronome at phone widths: no longer a sliver, but a fixed-height card whose lower controls are cut off with no scrolling (A7-42); and an empty band at the bottom of the card at wide sizes (A7-09).
- Setlist panel: with the panel now closed at start, the fault at 740x360 and 320x640 moved from "list hidden on arrival" to "list hidden with no way back once the panel is opened" (A7-38).

### Could not reach or verify

- Sideways scrolling of the effect page at 390 and 320 wide: the Rune driver sends only vertical wheel steps. A vertical wheel does not move the page and no scroll bar is drawn. If a sideways drag works there, A7-41 drops to Major.
- The WebView is not a clean reference at 390x844 and 320x640: its own OPTIONS button is clipped at the right edge, and after opening Options the page sits about 25 px to the left. WebView sizes were set by CDP viewport emulation, not by resizing the host window. Other WebView-side faults seen: at 125% zoom its control bar wraps with overlapping buttons; at 980x620 its preset Load buttons are clipped.
- APP UI row of the Theme flyout: only shown when Rune is embedded in the plugin, and the Rune harness is the standalone exe. The App UI setting was not touched on either side.
- First-frame layout flash (audit 3.1): all captures are settled frames.
- Zoom 80% does not exist on either side (options are 75, 90, 100, 110, 125, 135, 150, 175, 200%); 75% and 90% were used.
- Second-pass Rune images not viewed, only checked by tree geometry: 1920x1080, 1100x700, 981x621, 979x619, 900x600, 600x800, and most of 800x600 and 1000x640. Theme pairs for flyout, chooser, FX library, Library, Scale Guide, Settings and Metronome were viewed only in Dark, Studio and Studio 1973; the Light, Classic, Stage, Eleven and Studio 2003 versions are captured on both sides but not compared.
- WebView with its Layout set to Full at 800x600 was not captured, so A7-44 has no reference.
- BPM popover in compact mode was not opened; Tap tempo may live there (A7-36).
- A7-06 (bright cable segments) may follow the live signal rather than the theme; the two hosts carry different signals.
- A7-08: the WebView's open Setlist panel may be saved state rather than its default. The same holds for the first-pass Rune state cited under "Fixed".
- No finding rests on a `key:` step.

End state: WebView sandbox on Dark, zoom 100%, 1280x820, Play page, six chain nodes (the Digital Delay added for the theme captures was removed, nothing saved). Rune sandbox profile: Dark, Layout Auto, 100%, Setlist panel closed (read back from a fresh run, `rn2\final-rune.png`).

Jam > Search: the WebView auto-search fired once, on the first Jam open of the first pass, before the instruction to avoid it; every later Scale Guide capture stayed on Scales, and the WebView Jam page was not opened in the second pass. Rune landed on Jam > Search eight times in the first pass, always without `rt`, so no request completed; zero times in the second pass (the `jam-scales` scene starts on Scales).

## 8. Rune inside a DAW (plugin window)

The seven areas above were compared with Rune run on its own. This section is Rune as the plugin's editor inside
REAPER (VST3, 1280x800 points at 175% scaling), against the WebView editor of the same plugin in the same host.
Driven with posted mouse and key messages and captured with `PrintWindow`, so the user's keyboard focus was never
taken. Shots: `D:\t\rr\a8\n\` (Rune at `8064febb`), `D:\t\rr\a9\wv\` (WebView plugin).

What works the same: the editor draws correctly and matches the stand-alone captures (effect artwork, A2 badges,
Tuner and Metronome all as fixed); mouse clicks, wheel, typing into a search field and resizing the host window all
work; the Metronome shows HOST TEMPO and is read-only, as in the WebView.

| ID | Kind | Severity | WebView | Rune | Evidence |
|---|---|---|---|---|---|
| E-01 | Broken | Major | Escape closes the open modal or flyout and the plugin window stays. | With the Metronome modal open, Escape closed the whole plugin window (the FX window went away; reopening it showed the editor again). Seen twice at `2cdc533f` and again at `8064febb`. The key was posted to the Rune child window, not pressed on a keyboard, so this needs one check by hand. Likely cause: the key message reaches the host's own shortcut handling before the editor, while the WebView's keys go to its own process. | `e5-metro.png`, then no plugin window; `juce/source/RuneUiEditor.cpp` (key handling in the child's window procedure) |
| E-02 | Behaviour | Moderate | TONES opens on Community Presets. | TONES opens on Your Presets, on a new profile too. (The Setlist panel was open on that new profile and closed on the profile used for A7-08, so its state follows what was saved.) | `D:\t\rr\a9\wv\p-tones-default.png`, `e1-tones.png`, `D:\t\rr\shots\rune\n-fresh-tones.png` |
| E-03 | Behaviour | Moderate | JAM opens on Search and runs the default search. | JAM opens on Scales (same as A5-01). | `D:\t\rr\a9\wv\p-jam-default.png`, `D:\t\rr\shots\rune\n-fresh-jam.png` |
| E-04 | Layout | Minor | (Input Mode flyout: see W-01 below.) | The INPUT ROUTING flyout (Track / Dual mono) cuts its hint line at the right edge: "Your DAW track decides mono or stereo. Dual mono runs a stere". | `e3-inputmode.png` |
| E-05 | Text | Moderate | Theme flyout, APP UI row in a plugin: says a change takes effect when the plugin window is next opened, for every instance. | The APP UI text has no such line, and describes "Native (Nano)" as "the native UI from Soundshed Nano Q", which is not what is on screen. The switch does need the window reopened. | `e4-theme.png`, `D:\t\rr\a8\x-theme.png` |
| E-06 | Behaviour | Minor | Plugin editor opens at 1600x949 points. | After switching to Rune the editor reopens at 1280x800 points. | window sizes read from the host |
| E-07 | Layout | Minor | n/a | On Your Presets, when the count text grows ("4 of 21 presets") the Setlist toggle loses its label and becomes an icon-only button. | `f1-typed.png` against `e1-tones.png` |

WebView-side faults seen while taking the reference shots (not Rune findings):

| ID | Where | What |
|---|---|---|
| W-01 | Plugin in a DAW, input mode control | The control reads "Mono In 1" and its INPUT MODE flyout opens empty (header only). Rune shows "Track" with a working Track / Dual mono list. `D:\t\rr\a9\wv\p-inputmode.png` |
| W-02 | Metronome in a DAW | Sound shows the raw id "kit1"; Rune shows the name. |
| W-03 | 390 and 320 wide | The OPTIONS button is cut at the right edge and the page shifts left after Options opens (from the themes and sizes review). |

Not compared here: a host window smaller than the editor's minimum size (the host clips either editor), other hosts,
macOS and Linux.
