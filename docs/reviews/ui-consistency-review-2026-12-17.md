# UI consistency review, 2026-12-17

Where the three UIs (WebView, Nano Q and Rune) do the same job differently, and what can be
simplified or removed. It follows two earlier reviews, which looked at other things: the
[duplication review](ui-duplication-review-2026-12-16.md) (code and text kept in more than one place)
and the [Rune and WebView screen review](rune-webview-screen-review-2026-12-14.md) (missing screens).

**How it was done.** The code of all three UIs was read, area by area: Play and the frame, Tones and
presets, Jam, Settings, and the tool windows. Nothing here was found by running the app. Items marked
✔ had their main claim checked a second time against the code. Line numbers are from this date.

**State of the fixes.** Only the looper was changed (last section). Everything else is open.

**Paths.** Rune files are in `nano-rune/src/ui/` unless a path is given, Nano Q files in
`nanoq/src/ui/`, WebView files in `core/ui/ts/`.

## The short version

- **Rune loses work or ignores a choice in about a dozen places** where the other two ask or save (A).
  Nearly all are small fixes that copy what the other UIs do.
- **WebView discards unsaved edits without asking** for New and for performance pads (A1).
- **Several switches and controls do nothing** where they are shown (B).
- **The same action has different names, rules or dialogs** in each UI (C).
- **About twenty things can be removed** with no loss (D).

Suggested order: A first, since those cost users work. Then B and D, which are small and mostly
deletions. Then C, which needs a decision on which version wins; a proposal is given for each.

## A. Work lost, or a wrong result

| # | Where | What happens | Fix | Size |
|---|---|---|---|---|
| A1 ✔ | WebView | New preset (`presets/newPresetMenu.ts:41`, `presets/saveModal.ts:145`) and a performance pad (`setlistPads/actions.ts:145`) replace an edited preset without asking. Nano Q and Rune ask. | Use the same unsaved-changes guard as the library | S |
| A2 ✔ | Nano Q, Rune | Other ways to load a preset that skip the question: Preset Details **Load** and demo play in Nano Q (`PresetDetailsView.cpp:1404, 1546`); demo play in Rune (`preset_details.rs:986`); opening a practice project in both (`core/src/uiclient/PracticeTool.cpp:1571`, `nano-rune/src/practice_projects.rs:196`); **Load** in Rune's riff editor (`jam.rs:3947`) | One guarded "load preset" call per UI that every caller uses | S |
| A3 ✔ | Rune | In **Edit Riff**, Preview and Crop act on the last recording, not the riff being edited. They send `previewCapturedRiff` and `trimCapturedRiff` (`jam.rs:3783, 3825`), and the engine's capture is not set by `loadRiffTakeForEdit`. | Send `previewRiffTake` with the take and trim range; hide Crop and Record while editing | S |
| A4 ✔ | Rune | The preset picked for a riff is never saved: `updateRiff` has no preset field and `saveRiffTake` always sends the active preset (`jam.rs:4006-4041`). | Send `presetId` and `presetName` in both | S |
| A5 ✔ | Rune | A riff recording stops after 4 bars by default (`nano-rune/src/model_ext.rs:1037`). The other two always ask for 64, the engine's limit. | Always send 64 and drop the bars button | S |
| A6 ✔ | Rune | Deleting a practice loop, removing a project link, and saving over a project of the same name all happen at once (`jam.rs:2554, 3019`, `practice_projects.rs:161`). Loading a file does not warn that the session resets (`jam.rs:3062`). The others ask or offer Undo. | `ask_confirm` with the WebView's strings; an Undo row for loops | S |
| A7 ✔ | Rune | **Save Mix** on a loaded Multi-Rig makes a second copy, because no id is sent (`chain.rs:2650`, engine `PluginControllerCustomEffects.cpp:1244`). | Send the loaded mix's id | S |
| A8 ✔ | Rune | **Replace Effect** with the effect already there resets its settings (`chain.rs:2199`). | Close the picker and do nothing | S |
| A9 ✔ | Rune | Community **Uninstall** removes the pack and its files with no question (`tones.rs:571`). | Ask, with the WebView's text | S |
| A10 ✔ | Nano Q | Saving an effect preset under an existing name overwrites it without asking (`EffectPage.cpp:2930`). Rune compares names ignoring case; the engine compares exactly. | Ask, and compare exactly everywhere | S |
| A11 | WebView | Edit and Save As drop any tag that is not in the standard list, because the picker only knows standard tags (`presets/saveModal.ts:180, 326, 380`). | Add chips for the preset's own tags | S |
| A12 ✔ | Rune | Deleting the preset that is playing leaves it loaded under a name that no longer exists (`nano-rune/src/app_state.rs:1557`). | Load the next one, as `protocol.rs:538` already does elsewhere | S |
| A13 | Rune | Presets installed from Tone Sharing can be published as your own (`tones.rs:3563`). The other two refuse. | The same check | S |
| A14 ✔ | Rune, engine | MIDI learn is offered for IN, OUT and gate threshold under addresses the engine has no parameter for: `global.inputGain`, `global.outputGain`, `global.noiseGate.threshold` (`control_bar.rs:498, 1305, 1336, 1427`). The real ones are `global.inputTrim` and `global.outputTrim`. The per-preset allow lists have the same wrong names (`UiBackendAutomationPractice.cpp:38`, `UiBackendService.cpp:88`). | Correct the names; take learn off the gate, or add a real parameter for it | S |
| A15 | Rune | **Export Folder** exports only what the current search shows (`footer.rs:1688`). | Export the whole folder, or label it "Export shown" | S |
| A16 | Rune | Adding a 17th MIDI mapping is refused by the engine, but Rune still reports "Added" and starts learning (`tools_modals.rs:1148, 1822`). | Show "n of 16" and block Add at the limit, as the others do | M |
| A17 | Rune | Input level training closes before the engine answers, so a refused save loses the name and the captured peak (`control_bar.rs:3512`). | Close on `inputLevellingSaved` | S |

## B. Controls that do nothing where they are shown

| # | Where | What | Fix | Size |
|---|---|---|---|---|
| B1 ✔ | WebView, Nano Q | **Transition animations** is stored and never read (`settings/appearance.ts:93`, `SettingsPage.cpp:826`). Only Rune animates. | Show it only in Rune | S |
| B2 | Nano Q, Rune | The **AI Tone Builder** switch is listed, but neither UI has the feature. Nano Q also lists **Capture Debug State**, which it has no button for. | A "which UIs" field in `features.json`; each list filters by it | S |
| B3 ✔ | WebView, Nano Q | Switching **Blend Tools** off hides the **Resource Library** switch (`settings/features.ts:96`, `SettingsPage.cpp:965`), so a library that is off cannot be put back on without Blend Tools. | Always show the row, as Rune does | S |
| B4 ✔ | All | During the looper's count-in the main button says **Rec now** and does nothing: the engine starts at once only when armed (`LooperEngineActions.cpp:100`). | Let the press skip the count-in, or label it Cancel | S |
| B5 | WebView, Nano Q | "Target level when auto levelling signal chain elements." is the hint of a setting that was removed, and now reads as if it described Output Protection Ceiling (`settings-performance.html:163`, `SettingsPage.cpp:708`). | Delete the hint and the code behind it (`settings/dspSettings.ts:76`) | S |
| B6 | WebView, Nano Q | **Publish** still shows when the Tone Sharing feature is off. | Hide it with the feature | S |
| B7 | WebView, Nano Q | TONE3000's **Name A-Z** does not sort by name: it is the site's best-match order. | Rename it, or sort the page | S |

## C. The same job, done differently

Each has a proposed winner.

| # | What differs | Proposal | Size |
|---|---|---|---|
| C1 | **Unsaved-changes dialog.** Three sets of buttons and wording. | Rune's Cancel / Discard / Save in all three | M |
| C2 | **Previous, Next and Random** walk a different list in each UI. | One rule, in shared logic with shared test cases: the list the chooser is showing | M |
| C3 | **Sorting names.** Rune's library and chooser sort "Preset 10" before "Preset 2" (`tones.rs:1196` ✔, `footer.rs:1185`). | `compare_names`, which Rune already has | S |
| C4 | **Keyboard shortcuts.** Space, F2, Alt+arrows, Delete, Ctrl+K, Ctrl+S, Ctrl+O, Ctrl+comma and zoom each work in some UIs only. | One table in `ui-shared.json` that each UI reads | M |
| C5 | **Save in Rune** behaves differently in the wide bar, the compact bar and Ctrl+S (`control_bar.rs:128, 576`, `lib.rs:359`). | One function | S |
| C6 | **Share** copies a link in WebView and Nano Q, and opens a browser in Rune (`tones.rs:651`). | Copy the link | S |
| C7 | **After picking a preset** the chooser closes only in Rune, and the page changes only in Nano Q. | Stay open, stay on the page | S |
| C8 | **Preset row menus** hold different items in a different order. | The WebView's list | M |
| C9 | **Delete wording.** Some dialogs say what is lost, some do not; WebView has several whose button is "OK". | The button names the action ("Delete folder"), and the text says what happens to the contents | M |
| C10 | **Riff recording.** Rune has "Arm (Wait Note)" and a Record that does not wait; the others have one Record that waits. Tempo is 40-260 in Rune and 30-300 elsewhere. | One Record that waits, 30-300 | S |
| C11 | **Practice loops.** Rune has Set A / Set B, name chips and a separate Loop switch, and a saved loop's times cannot be edited. | The WebView's loop list, which Nano Q already has | M |
| C12 | **Riff Library.** Rune filters by one tag and never by category; export is in each row's menu instead of Edit Riff. | The WebView's filter; export in Edit Riff | M |
| C13 | **Settings names in Rune**: "Fast NAM Engine (Fused SIMD)", "Output Protection Limiter", "NAM Slimmable Quality", "Save Path", "Test Tone", "AUDIO DEVICE (JUCE STANDALONE)". Its hints also drop two warnings: crackles with multi-core in a DAW, and mono output applying only to new instances. | The WebView's strings, then delete Rune's | M |
| C14 | **Check for updates** and **Open data folder** exist only in Rune. | Add both to Settings > General in the other two; the engine messages exist | S |
| C15 | **Input level training** tells Rune users to "strum hard open chords", and the others to play the loudest they expect to. | The shared text and status line | S |
| C16 | **Footer in a DAW** shows tempo controls that cannot be used, because the host owns the tempo. WebView has a rule to hide them that misses `.footer-bar` (`base.css:194`). | Show the host's tempo as text | S |
| C17 | **Adding a riff to the loop** is in the Layers panel in Rune, and in the Loops menu in the others. | Layers: a riff becomes a layer, and Loops is for whole loops | S |
| C18 | **MIDI wording.** "Assign Key" and "Add Mapping" in Rune; "Learn" and "Add Custom Slot" elsewhere. A target is typed as text in Rune and picked from a list elsewhere. | "Learn", "Add Mapping", and the list | M |
| C19 | **Chain wrap** and the demo player's **Repeat** have different defaults, and are remembered in some UIs only. | One default in `ui-shared.json`, saved as an app setting | S |
| C20 | **Rune's compact layout** has no Publish, Back or Forward, and a shorter Options sheet. | Add them to the sheet | M |

**Needs a decision.** The IN and OUT knobs run from -12 to +12 dB, but the same parameters from MIDI
or a DAW run from -40 to +20 dB. A controller can therefore set a level the knob cannot show. Changing
the mapped range changes how existing DAW automation plays back.

## D. Simplify or remove

| # | What | Why it can go |
|---|---|---|
| D1 | The tuner's **Live Tuner** switch, in all three | It is the Mute button reversed: two controls for one setting |
| D2 ✔ | WebView `bindLoadButtons`, `loadModelFromPath`, `loadIRFromPath` (`presets/load.ts:26-59`) and the `onBindLoadButtons` hook | Nothing on the page uses them |
| D3 | WebView `demoAudio.ts:471-548` and `controls.ts:289-317` | Never called |
| D4 | Rune Settings: second **Open Data Folder**, second **Check for Updates**, and "Import Archive…" against "Import Preset Archive…" | Each appears twice on the same page set (`settings.rs:202, 288, 303, 1750, 2165`) |
| D5 | Rune Settings: theme grid, zoom and **Use Native (Nano) Editor** | All three are in the Theme flyout, the only place the other UIs have the editor choice |
| D6 | Rune's "User Guide & Documentation" link | It opens the source code repository (`settings.rs:2210`) |
| D7 | Rune's riff **Arm** button, the **bars** button, the practice **Loop** switch and the loop name chips | Replaced by C10 and C11 |
| D8 | Rune's metronome +0.1 and -0.1 buttons | Shift on the arrows does it elsewhere |
| D9 | The session-import banner in Rune | Cannot be reached: nothing sends `startPresetArchiveSession` |
| D10 | Nano Q's three ways to add a scene | One is enough |
| D11 | Rune's own label keys for Settings, MIDI learn and the metronome | Become unused once C13 and C18 are done |

## Looper: changed on this date

Riffs, loading and export were worked on in all three UIs, and these differences were fixed with them.

- **Export.** The Loops menu now saves the mix (once round, or four times) or each layer as a WAV.
- **Adding a riff** shows how far it has come, and is refused with a message while the looper is off.
- **Rune** follows the feature switch at start-up, asks before Clear and Open only when there is
  something to lose, names its buttons as the others do, and reports through the same messages.
- **34 strings** that only Rune's looper used were replaced by the shared ones and removed.

Still open for the looper: B4 and C17.

## Not covered

- **Scale Guide, Pickup Match, DSP diagnostics**: labels only, or not opened.
- **The special effect panels** (IR cabinet, graphic EQ, blends) and the effect presets list.
- **Publishing forms, community preview, the TONE3000 tab and setlist editing**: partly.
- **Models & IRs**: partly. Rune has three sort orders where the others have five.
- **Drag, touch and the colour palette.**
- **Anything that only shows when running**, such as spacing, focus order and speed.
