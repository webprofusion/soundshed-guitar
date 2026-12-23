# Rune and WebView review, 2026-12-23

What still differs between the Rune UI (`nano-rune/`) and the WebView UI (`core/ui/`, the reference) at commit
`b923e3fb`, with a separate check of custom effect layouts. It follows the
[parity catalog of 2026-12-20](rune-webview-parity-catalog-2026-12-20.md), whose rows (A1-01 to A7-44) are re-checked here.

**The review itself changed no source file.** The findings were fixed later the same day: see the next section.

## Outcome of the fix pass

> **Fixed the same day.** The sections below describe the state *before* it. A row not named here was
> fixed. Sections 2 to 8 were worked through row by row.

**Not a listed finding, fixed with them:**

- **Blurred theme pictures.** Rune shrank theme artwork (Stage's floor, the studio themes' wood and metal) as it loaded and then
  stretched it to fill the panel. Theme artwork now keeps its own size.
- **One place for settings.** Rune and Nano Q kept their own copies of zoom, window bounds, collapsed bars, favourites, recents and the open page.
  All three UIs now read and write the same `uiSettings` and `uiViewState` keys and send only what changed (`{patch}`); the
  engine holds the state. Nothing reads the old Rune-only or Nano-only entries, and the WebView no longer keeps the
  collapsed bars in `localStorage`. So the first start after this shows the WebView's zoom, bars and page.

**Found in the last side-by-side and fixed:**

- Rune: footer tool names on wide windows; the compact, centred model box over a layout; setlist pads; rating stars in the accent colour; the
  favourite heart in the display's ink in the Studio themes.
- Rune and Nano Q: a layout's default labels were the page's text colour, so black on black in light themes. They use
  `--text-dark-secondary`, as the WebView does (new theme token `textOnDarkSecondary`).
- WebView: the composite list stayed empty if the page was drawn before the list arrived; the favourite heart had no colour in Light.

**Left as they are:**

| ID | Why |
|---|---|
| L-23 | The engine does not tell a second open UI that a setting changed. It only shows in the debug comparison window. |
| A6-02 | Not possible: the Rune toolkit has no sticky scrolling. |
| A4-33 | Partly fixed: WAV only, and no Play for the chosen snippet. |
| A5-83 | Partly fixed: the rest depends on what the engine reports. |
| A5-81 | The YouTube and sync tools stay in the WebView only. |
| A2-31 | Load time was not measured. |
| A4-27, A5-10, A6-90, A6-93, A3-13 | Rune extras or choices kept on purpose. |

**Not checked live:** anything that writes to a server (publishing, packs, profile), dragging files in from the desktop, a
finished recording, Rune in a DAW, macOS and Linux. These are covered by unit tests or by reading the code only.

## How it was done

- **Live.** The Standalone ran in comparison mode (`ui.compareEditors`): the WebView and Rune in tabs over one engine, on a
  copy of a real profile. Both were driven with mouse and keys and captured at the same sizes, mostly 1290x900 and 1290x1200.
  Findings marked **seen live** come from this.
- **From source.** Every open Critical, Major and Moderate row of catalog sections 1 to 6 was checked against the current
  code on both sides, and new differences were looked for. These carry file and line references and were **not** run,
  unless marked seen live.
- **Layouts.** Seven existing layouts plus 14 made for the test, one per feature (each background size mode, gradients, image
  knobs and switches, filmstrips, overlays, text labels, shadows, default controls, light container, resource picker, alignment).

## The short version

**Custom effect layouts did not work properly in Rune** (since fixed, see section 1). They were drawn differently enough that controls miss the artwork,
and saving one from Rune's designer damages it for the WebView too. Fix that first.

Then, in order:

1. **Library folders never show their subfolders** (V-01), in the Library page and the model picker. A one-word fix.
2. **Data loss** in Multi-Rig save, riff edit, practice projects, Manage tags and "Remove from index" (V-05, V-06, tables 3 and 5).
3. **Publishing to Tone Sharing looks impossible from Rune** (T-2 to T-8): it calls API routes that do not exist. From
   source only; needs a signed-in check.
4. **A Sweep blend has no control at all in Rune** (E-N1, from source).
5. **Things that quietly do nothing**: the standard-controls button (L-22), files and effects dragged to a chain tile
   (E-N17, E-N18), custom MIDI slots once per-preset slots exist (V-02).

**The rest of the UI is close.** All eight themes, the settings tabs, tuner, metronome, Global EQ, gate, MIDI and theme
flyouts match apart from small wording and spacing. The composite editor (A2-67, A2-68), rated Critical last time, now works.

| Catalog rows re-checked (sections 1 to 6) | Fixed | Partly | Still open | Can't tell from source |
|---|---|---|---|---|
| Section 1 and 6, Major and Moderate (43) | 27 | 4 | 11 | 1 |
| Section 2 and 3, Critical to Moderate (57) | 23 | 15 | 15 | 4 |
| Section 4 and 5, Major and Moderate (66) | 30 | 12 | 22 | 2 |

No Critical or Major row is wholly open; the two Critical ones left in part are layouts (A3-41, A3-43). Section 7 (themes and sizes) was looked at live only: see "Themes and window sizes".

## 1. Custom effect layouts (all seen live unless marked)

> **Fixed the same day**, except L-23. Every other row below describes the state before the fix.
>
> Checked by drawing eight real layouts and five made-up ones, which between them use most layout
> features, in both UIs at the same size, and by saving eleven of them unchanged from Rune's
> designer (two built-in ones become copies) and comparing the stored JSON: only the save time, the feature list, and a name for a
> layout without one change. The feature list Rune writes matched the WebView's on the three real
> layouts compared.
>
> Found and fixed on the way: a blend's knob ran from 0 to 10 whatever its models were captured
> at (now their range, as in the WebView), and a layout wider than 1240 px was shrunk to fit the
> panel (now the panel widens).
>
> For L-10, the model row, the gate's Learn section and the blend card were seen working. The other
> panels in that row (analyzer, EQ curve, radar, cabinet response, mixer, splitter, IR alignment)
> are drawn by the same code but were not looked at with a layout on.
>
> **Left as they are:**
> - L-23: the engine does not tell the other open UI about a changed setting. Neither UI picks up
>   the other's change, and it only shows in the debug comparison window.
> - Rune does not redraw a layout's thumbnail on save (section 6, row 6); the old one is kept.
> - Rune's designer still draws plain stand-ins for the controls while editing; Preview draws the
>   real ones. The designer features listed as missing in section 6 are still missing.
> - Rune's generated shadows are built from stacked outlines, so a very low, very soft light shows
>   faint steps where the WebView's blur is smooth.
>
> **Where Rune now looks better than the WebView, on purpose** (WebView faults, not fixed):
> - In a layout with the light container, the WebView keeps the app theme's dark knobs, with
>   pointers too dark to see. Rune draws the light theme's knobs.
> - The WebView does not stretch SVG artwork set to `stretch`, nor an SVG slider track: both keep
>   their shape inside the box. Rune stretches them.
> - The `pedal` knob's dark pointer cannot be seen on a dark theme's knob. Rune uses the theme's.

Files: `nano-rune/src/ui/layout_view.rs`, `src/layouts.rs`, `src/ui/effect_panel.rs` and `src/ui/designers/`, against
`core/ui/ts/layoutRenderer.ts`, `layoutScaling.ts`, `layoutControlsArea.ts` and `signalPath/paramsPanel/panel.ts`.

### 1.1 Saving from Rune's designer damages the layout

| ID | Severity | What happens | Cause |
|---|---|---|---|
| L-01 | Critical | A layout larger than 900x520 is shrunk. A 1064x768 pedal opened from Collections and saved with no other change became 900x520. The WebView then drew it with the wrong size and its controls over the artwork's edge. | `designers/open_actions.rs:161-162` clamps on open; the WebView allows up to 4096. |
| L-02 | Major | The same save added an opaque `#181B22` colour layer that the layout did not have. | `designers/layout_serialization.rs:170-181` |
| L-03 | Major | It also added a `controlShadow` object. The WebView has no `enabled` field and treats any object as on, so shadows appear there. | `layout_serialization.rs:320-334`; `layoutShadows.ts:30-39` |
| L-04 | Major | A model picker added in Rune does not appear in the WebView, and the WebView hides its own MODEL row because the layout claims to have one. No model can be chosen. | Rune writes `__resource__:nam`; the WebView needs `__resource__:primary:0` (`designers/layout_picker.rs:108`). |
| L-05 | Major | "Open Layout Designer…" in the layout picker always starts a new layout, whatever is selected. An existing one can be edited only from Settings > Collections. The WebView has edit and duplicate buttons on each layout. | `effect_panel.rs:3164` passes an empty layout id. |
| L-06 | Moderate | Saved rules carry a stray `keyword` or `presetId` and a numeric `createdAt`. The WebView writes an ISO date and ignores a number; Rune reads the WebView's date as 0. | `layouts.rs:241-285` |

Section 6 lists what else a save changes and what the WebView's designer can do that Rune's cannot, from source.

### 1.2 Drawing

| ID | Severity | What differs | Cause |
|---|---|---|---|
| L-07 | Critical | `cover` artwork is fitted and centred instead of filling the canvas. On an amp-head layout the artwork shrinks and every knob lands on the grille, one of them outside the amp. | `layout_view.rs`, background layer: `cover` maps to a fit |
| L-08 | Critical | `contain` and `custom` artwork is centred; the WebView puts it at the top left. On the Auto Arpeggiator pedal the picture sits about 100 px lower than its controls, so **the drawn footswitch does nothing**: the working spot is above it. | same |
| L-09 | Critical | Default controls ignore the layout's scale and group panels. The Harmonizer's groups become two overlapping rows; the Auto Arpeggiator's Envelope group and everything after it are cut off. | same, `use_default_controls` branch |
| L-10 | Major | The model or IR row, the gate's NOISE FLOOR and Learn section, and the blend card are dropped whenever a layout with positioned controls is active. From source, so are the analyzer, EQ curve, graphic EQ, radar, cabinet response, mixer, splitter and IR alignment panels. | `effect_panel.rs:169-213` against `panel.ts:510-527` |
| L-11 | Major | A blend's knob shows 0..1 (0.15) where the WebView shows the blend's own scale (1.5). | the blend binding is not read |
| L-12 | Major | Filmstrip knobs, grid strips and slider strips draw as a flat block of colour. The strip's `aspect` is dropped. | `pixels_wrap`; `layouts.rs:291` |
| L-13 | Major | Control shadows draw as a square dark box behind the control and its label. | Rune reads offset, blur and colour; the format is angle, elevation, softness, opacity (`layouts.rs:435`) |
| L-14 | Major | Layout width stops at 912 px; the WebView uses about 1200 at the same window size. | `effect_panel.rs`, `clamp(260.0, 912.0)` |
| L-15 | Moderate | `stretch` crops, `tile` uses the wrong tile size, and gradients ignore their angle and any colour after the second. | background layer |
| L-16 | Moderate | Label position, label and value colours, font sizes and family, and knob style are ignored on standard knobs. Labels are forced to upper case and not shortened. On image controls the default label goes below instead of above. | control drawing |
| L-17 | Moderate | Sliders are a filled bar, toggles have no On/Off text, `dropdown` controls draw as dropdowns where the WebView draws a knob, and default knobs are 32 px instead of 38. | control drawing |
| L-18 | Moderate | A panel fill shows round the artwork; the WebView's canvas is transparent. | canvas surface |
| L-19 | Moderate | Overlays without a style get no fill or border; centred and right-aligned text labels are shifted; a light container keeps dark default controls. | overlay and label drawing |
| L-20 | Moderate | `defaultControlsPanels: false`, `controlLabelMaxWidth` and `knobImage.clip` are not honoured. | not parsed or not used |
| L-21 | Minor | `scaling.align: start` puts the layout at the far left of the full-width shell. | shell width, see A3-10 |

### 1.3 Choosing a layout

| ID | Severity | What differs | Cause |
|---|---|---|---|
| L-22 | Major | The standard-controls button does nothing when a preset or keyword rule chose the layout. It always writes an effect-wide rule, which is weaker. It also has no tooltip. | `effect_panel.rs:934-951` |
| L-23 | Moderate | A rule or layout changed in the other UI is not picked up, not even on the next preset load. Matters mostly in the comparison window. | `ui.effectLayoutPreferences` is read once |
| L-24 | Minor | The picker is a centred dialog without the "Currently set by a preset rule" note, keyword suggestions or control counts. | `effect_panel.rs`, layout picker |

**What works:** knob drag and value entry, the bypass overlay itself, visibility modes, image knobs that turn, the picker's
list and rules tab, and layouts at small window sizes (with the same faults as at full size).

## 2. Found live outside layouts

| ID | Severity | Where | WebView | Rune | Cause |
|---|---|---|---|---|---|
| V-01 | Major | Tones > Library, and the model picker's folder view | Lists a folder's subfolders | Never shows one; a folder with 11 subfolders shows only a flat list of files | The engine sends `dirs`; Rune reads `directories` or `folders` (`protocol_ext/msg_collections.rs:397`). `resourceFolderListingFailed` is not handled either. |
| V-02 | Major | MIDI & Automation | "Custom Slots (2/16)" | "23/16" in red, Add Mapping disabled, with the same profile | Per-preset slots are counted (`ui/tools_modals/midi.rs:37`, `midi_mappings_footer.rs:189`) |
| V-03 | Major | Effect header, Rename | Opening and leaving changes nothing | Fixes the automatic name as a title and marks the preset Unsaved | `effect_panel.rs:681-721` |
| V-04 | Major | Collections, Edit composite with unsaved work | Asks first | Replaces the preset without asking | see E-N15 |
| V-05 | Major | Multi-Rig, Save on a loaded mix (read in source) | Opens a filled-in dialog | Saves at once with an empty description and no tags | `ui/chain/multi_rig.rs:372` |
| V-06 | Major | Library row, Remove from index (read in source) | Removes that entry | Removes every missing entry | `ui/resource_rows.rs:880` |
| V-07 | Moderate | Jam | Waits for a search | Sends a YouTube search for "backing track" on first opening, using the user's API quota | `app_state/overlays_and_sync.rs:198-215` |
| V-08 | Moderate | Signal chain | Nine blocks fit one row at 1290 | Wider tiles and gaps wrap the last block to a second row, taking about 90 px from the effect panel | chain tile width |
| V-09 | Moderate | Effect panel | The shell hugs its content | Always full width, controls packed left, empty space on the right | A3-10, still open |
| V-10 | Moderate | Tones > TONE3000, Discover hero | Clean | Torn black and white blocks behind the first letters of the title, in every capture | not traced |
| V-11 | Moderate | Community, Latest packs | Avatar and three action buttons on each card | Neither | A4-03 |
| V-12 | Moderate | Settings > Collections | Export on a blend; Duplicate on a layout | Neither on the row. Blend export is inside the editor | `ui/settings/collections*.rs` |
| V-13 | Moderate | FX library, blends | Blend icon | An empty circle | missing icon |
| V-14 | Moderate | Riff Library | A riff with two takes shows one preset name | Shows a different preset (its selected take's), with takes listed inline | take choice differs |
| V-15 | Moderate | Preset chooser | Opens scrolled to the current preset | Opens at the top; the current preset is not in view | no scroll to selection |
| V-16 | Minor | Global EQ | The -12 dB point sits above the plot's edge | It touches the edge; adds frequency labels and Reset Flat | plot range |
| V-17 | Minor | Gate flyout | "Attack", "Hold", "Hysteresis" | "ATTACK", "HOLD", "HYSTERESIS" beside "Threshold", "Release" | mixed case from the parameter names |
| V-18 | Minor | Output status | Headroom 120.0 dB with no signal | Infinity | formatting |
| V-19 | Minor | Effect tile, NAM with a photo | The model's own picture | A generic amp picture on the tile (the panel shows the photo) | tile artwork |
| V-20 | Minor | Stage theme | The A2 badge is readable on the selected tile | Green on amber, close to unreadable; the EQ button loses its tile | theme colours |
| V-21 | Minor | Studio 2003, Studio 1973 | The chain has its own darker strip | Uses the panel's background | theme surface |
| V-22 | Minor | Any debug snapshot | Toast only for the footer button | Toast for every snapshot, including the other UI's | `protocol_ext/msg_remote.rs:363` |

**WebView faults seen on the way:**

- Input levelling said "No active levelling" with eight stored profiles. Asking the engine again filled the list, so the
  first request can go out too early at startup (`settings/inputCalibration.ts:676`). Seen in the comparison window only.
- Settings > Collections said there were no composite effects on first opening; they appeared after switching tabs.

## Themes and window sizes

- **All eight themes** were compared on Play with a NAM block. Square corners in Stage (A7-14), meter housings and value arcs in
  Studio (A7-19, A7-20), and readable labels and arcs in Studio 1973 (A7-26, A7-27) now look right.
- **390x780:** the effect header fits, with the ON switch and model row reachable (A7-41 fixed). The phone toolbar has no
  Publish button. A7-42 (Metronome at phone widths) was not re-checked.
- **740x420:** usable. A7-38 (Setlist panel trapping the page) was not re-checked. BPM reads "154.0", the WebView "154".

## Not covered

- Anything behind a sign-in: Tone Sharing publish, packs and profile; TONE3000 favourites and downloads.
- Native file dialogs, dragging files in from the desktop, and hosted plugins.
- Live audio: a tuned note, MIDI learn completing, riff recording, the looper with loops, stem splitting.
- Rune inside a DAW (catalog section 8), macOS and Linux, and Nano Q.
- Themes other than Dark away from the Play page.
- Special effect panels were re-checked from source, not side by side.
- The blend and composite editors were opened in Rune only.

## 3. New differences: Play page, settings, tools

From source, not run, unless a row says otherwise. `file:line` paths are under `nano-rune/src` for Rune and `core/ui/ts` for the WebView.

| no. | where | WebView does (file:line) | Rune does (file:line) | severity | confidence |
|---|---|---|---|---|---|
| P-1 | Multi-Rig, Save on a loaded mix | Opens the pre-filled "Edit" modal, sends name, description, tags and id (multiPresetMixer.ts:118-164) | Saves at once with description "" and no tags (ui/chain/multi_rig.rs:372, protocol_ext/cmd_chain.rs:311-318); the engine writes both empty (controller/PluginControllerCustomEffects.cpp:1180-1235). The mix loses its description and tags, and cannot be renamed there | Major | high |
| P-2 | Preset chooser | Right-click a preset: "Move to" folders; right-click a folder: "Create Pack…" (presets/folderContextMenu.ts:61-184). Drag a preset onto a folder or a setlist pad (presets/drag.ts:101-137, setlistPadDrop.ts:13-19). Drag a folder to nest it (presets/folderDrag.ts:62-85) | None of these in the chooser. Preset drag exists only on the Tones page (ui/tones/local_folders.rs:226) | Moderate | high |
| P-3 | Preset folder choice | The chosen folder is stored with the engine and restored (presets/folderControls.ts:54-64), and new presets go into it (presets/saveModal.ts:136-162) | `selectPresetFolder` is never sent; the chooser always opens on All (app_state/init.rs:131). The Save dialog defaults to the engine's old folder, not the one open in Rune (preset_menus.rs:52-60) | Moderate | high |
| P-4 | Preset Details, audition play button | Asks before dropping unsaved changes (presets/localDetails.ts:101-104, presets/load.ts:179-187) | Loads the other preset with no question (ui/preset_details.rs:1116-1120), so unsaved edits are lost | Major | high |
| P-5 | Settings, Audio & MIDI | Shows the real sample rate and block size (settings/audioDevice.ts:187-196,269-276) | `sample_rate.max(48000)` and `block_size.max(512)` (ui/settings/audio_midi.rs:661-662; ms figures :394,:459). Wrong at 44.1 kHz and at blocks under 512 | Moderate | high |
| P-6 | Settings, Full Level on Mono Outputs | "This instance" uses the instance's own value and is hidden in the standalone (settings/monoOutputUnity.ts:17-70) | Shows the app setting instead, in the standalone too (ui/settings/dsp_perf.rs:528-532) | Moderate | high |
| P-7 | Audio device menus (standalone) | "No output" / "No device", "None" for channels, "(disconnected)" entry (settings/audioDevice.ts:161-172,406-427) | None of these (audio_midi.rs:144-147,204-208,248-252,310-314) | Moderate | high |
| P-8 | MIDI slot limit | Per-preset slots have their own limit (midiMapping.ts:296-302, automationPanel.ts:336-345) | They count toward the 16 custom slots (ui/tools_modals/midi.rs:37-39, midi_mappings_footer.rs:189) | Moderate | high |
| P-9 | MIDI Test button | Shown for triggers, any custom slot and the tuner; triggers always send 1 (automationPanel.ts:372,429-447) | Missing on custom slots for ordinary controls (ui/tools_modals/midi_mappings.rs:238-249). On triggers it sends 0 whenever the slot last showed over 0.5 (`next_test_val`, :300), and the engine fires a trigger only at 0.5 or more (automation/AutomationSlotTable.cpp:1093), so a press can do nothing | Minor | high for the missing button, medium for the dead press |
| P-10 | Setlist page, Delete key | Clears the current pad, with a question (performancePads.ts:677-691) | No handler; Delete works on the Chain and Effect pages only (lib.rs:521) | Minor | high |
| P-11 | Setlist pad save button | Hold 500 ms to assign; a short press loads the pad, or shows a hint if it is empty (performancePads.ts:639-674) | One click assigns, or asks to replace (ui/setlist.rs:1216-1245) | Minor | high |
| P-12 | Save Multi-Rig Mix modal | Escape closes it (modalEscape.ts:85-111; index.html:3921) | Escape does not: only closed when the preset save modal is open too (popovers_and_presets.rs:264-269) | Minor | high |
| P-13 | Docked FX library | Undo, redo and Space keep working beside the docked panel (signalPath/history.ts:384-389) | It counts as a modal (popovers_and_presets.rs:485), which blocks Ctrl+Z, Ctrl+Y, Space, Delete and F2 (lib.rs:400-599). Enter with nothing focused adds the first effect (lib.rs:282) | Moderate | high for the blocked keys, medium for Enter |
| P-14 | Dropping a preset pack on the window | Names the pack and asks before importing (presets/archive.ts:243-275) | Imports at once (app_state/file_drop.rs:11-18); the engine does not ask either (controller/PluginControllerArchiveImport.cpp:39-91) | Minor | high |
| P-15 | Settings, Collections | No toast on opening | Raises a usage toast each time (ui/settings/mod.rs:71-73, msg_collections.rs:558-562) | Minor | high |
| P-16 | Settings, Riff Library Storage | Hidden when the Riff Library feature is off (settings/features.ts:159) | Always shown (ui/settings/general.rs:330-410) | Minor | high |
| P-17 | Settings, "Resource Library" feature row | Shown only with Blend Tools on (settings/features.ts:96-107) | Always shown (ui/settings/user_interface.rs:373-400) | Minor | high |
| P-18 | Right-click MIDI learn | "For this preset" only for effect controls and input/output trim (midiMapping.ts:272-274); items disabled with a hint when slots are full (:404-429) | Offered for every target, never disabled (ui/tools_modals/midi.rs:564-573) | Minor | high |
| P-19 | Metronome BPM | Shift with the arrows or wheel steps by 10; the wheel works on the number (metronome.ts:568-592) | Steps of 1 only, no wheel on the number (ui/tools_modals/metronome.rs:407-424,490-504) | Minor | high |

## 4. New differences: effects, blends, composites

From source, not run, unless a row says otherwise. `file:line` paths are under `nano-rune/src` for Rune and `core/ui/ts` for the WebView.

| id | where | WebView does | Rune does | severity | confidence |
|---|---|---|---|---|---|
| E-N1 | Blend node, Sweep blend | Keeps one Blend knob when no parameters are captured (signalPath/paramsPanel/panel.ts:146-151) | No control at all: `blend` is hidden for any known blend (ui/effect_panel.rs:1335-1339, 1389) and the card only draws captured parameters (ui/custom_effects/amp_and_pitch.rs:157-172) | Critical | High |
| E-N2 | Effect with a custom layout | Also draws resource selector, analyzer, EQ curve, radar, graphic EQ, cab response, mixer and splitter controls, IR alignment (panel.ts:510-527) | The body is the layout view alone (ui/effect_panel.rs:169-213, 372); special panels only in the no-layout branch | Major | High; seen live for the model row, gate and blend card (L-10) |
| E-N3 | Rename without a change | Sends "" when the text equals the automatic name, nothing if unchanged (paramsPanel/nodeActions.ts:41-92) | Blur or Enter always sends the shown name (ui/effect_panel.rs:681-694, 716-721), stored as a fixed title: the tile stops following the loaded model, preset goes dirty | Major | High |
| E-N8 | Blend editor, Tone3000 | Opens a picker over the editor and adds the picks (blendEditor.ts pickFromTone3000) | Closes the editor without asking and goes to Tones; the draft is lost (ui/designers/blend_editor.rs:564) | Major | High |
| E-N9 | Blend editor, Try | Writes only to the node the editor was opened from (blendEditor.ts getActiveNode) | Writes to the first blend node in the preset, whichever blend it plays (ui/designers/blend_editor_matrix.rs:395-445) | Major | High |
| E-N10 | Blend editor, Sweep | Drops the parameters so it saves a sweep (editState.ts definitionFromEditState) | Sends only an `axis` field and keeps the parameters (protocol_ext/cmd_collections.rs:5-70). The engine never reads `axis` (BlendSupport.cpp), so it stays a parameter blend | Major | High |
| E-N15 | Composite Edit, Clone, Exit Edit | Asks before discarding changes (compositeEditor.ts:78-83) | No check: ui/collections.rs:321, 338; ui/custom_effects/pitch_and_custom.rs:359; ui/chain/scene_bar.rs:411-414. Exit Edit drops the composite edits silently | Major | High |
| E-N18 | Drag a model or IR onto a chain effect | Works from Library and Tone3000, highlights compatible tiles (signalPath/resourceItemDrag.ts, resourceDropStrip.ts) | The drag is accepted only by the library bar (ui/tones/library_bar.rs:88-102) | Major | High |
| E-N19 | File dropped from the OS | Loads into the slot or tile under the pointer (paramsPanel/resourceControls.ts:478-520, signalPath.ts:905-945) | Message has paths, no position (protocol/apply.rs:374-386); goes to slot 0. Dropping on IR B replaces IR A | Major | High |
| E-N14 | Composite Author field | Sent and stored | Editable but never sent (protocol_ext/cmd_collections.rs); edits are lost | Moderate | High |
| E-N17 | Effect dragged from the FX Library onto a tile | Replaces that effect (signalPath.ts:167-208) | Tiles accept only chain drags (ui/chain/node_card.rs:285, 648), nothing happens | Moderate | High |
| E-N20 | FX Library, Enter with an empty search | Does nothing (fxBrowser.ts onSearchKey) | Inserts, or replaces with, the first visible effect (ui/chain/fx_picker_data.rs:431-442; lib.rs:282); the search has focus on open. Also no arrow keys through the list | Moderate | High |
| E-N5 | Blend knobs | Range is captured min..max, with marks at the captured points, unset = median (signalPathBlend.ts) | Range 0..10, no marks, unset drawn at 0.5 (amp_and_pitch.rs:178-194, 250) | Moderate | High |
| E-N6 | Blend that no longer exists | "Blend not found", no edit | "Unassigned", and Edit opens a new draft (amp_and_pitch.rs:12, 53, 84-98) | Moderate | High |
| E-N7 | Old-format blends | Mappings built from the single parameter or model list | No knobs or mappings (amp_and_pitch.rs:161-165; protocol_ext/settings_sync.rs:287-344) | Moderate | Medium |
| E-N10b | Blend edits | Audible while editing (saved 400 ms after a change, Cancel restores) | Applied only on Save (ui/designers/blend_editor.rs:645-655) | Moderate | High |
| E-N16 | Composite editor | Each change goes to the engine | Nothing until Save; closing always asks to discard, even with no edits (ui/designers/open_actions.rs:45-60). The blend editor does the same (29-43) | Moderate | High |
| E-N21 | Double-click to replace | Opens on the effect's own category, search cleared (replaceChooser.ts) | Keeps the last category and search (ui/chain/fx_picker.rs:101, 160) | Minor | High |
| E-N22 | Enum picker (Pickup Match) | Pictures, group counts, arrows/Home/End, Enter takes the first match (paramsPanel/enumPicker.ts) | Text rows and text group buttons, no pictures, counts or list keys (ui/effect_panel.rs:2100-2330) | Moderate | High (keys: no handler found) |
| E-N23 | IR alignment and 3D radar | Arrow keys nudge the offset, Shift for coarse (irAlignmentPanel.ts:516); radar has keys (spatialPanner.ts:190) | Drag only (ir_cab_post.rs:191, 344; analysis_and_spatial.rs:372, 499) | Minor | High |
| E-N24 | Dimmed IR cab controls | Tooltip says why (irAbPanel.ts:306-325) | Dimmed with no reason (ui/custom_effects/ir_cab.rs:305-330; only Invert has help text, 153) | Minor | High |
| E-N4 | Renamed effect | Tooltip gives the automatic name | None (ui/effect_panel.rs:745-750) | Minor | High |

Rune only: node right-click menu (ui/chain/context_menu.rs); Delete removes the selected effect, F2 renames, and in the Standalone Space
bypasses it (lib.rs:492-650).

E-N16 was not reproduced for the blend editor: closing one without edits asked nothing.

## 5. New differences: Tones and Jam

From source, not run, unless a row says otherwise. `file:line` paths are under `nano-rune/src` for Rune and `core/ui/ts` for the WebView.

`API` below means the Soundshed API route list in the local source of the API repo; the deployed service was not checked. Items marked (sign-in) can only be confirmed live with a signed-in account.

| # | where | WebView does | Rune does | severity | confidence |
|---|---|---|---|---|---|
| T-1 | Edit Riff, Save | Fills tempo, time signature and click from the take, and sends those (`riffEditorModal.ts:381,732-752`) | Reads only `tempoBpm` from the edit reply, not `timeSigNum/Den` (`protocol_ext/msg_jam_tools.rs`, "riffCaptureStopped"; engine sends them, `PluginControllerRiffs.cpp:583-585`), yet Save always sends its own capture time signature (`ui/jam/riff_capture_fields.rs:746-765`). The engine stores it and works out bars again (`PluginControllerRiffEdit.cpp:154-162,299-307`). Changing only the title of a 3/4 riff turns it into 4/4 | Major, data loss | High |
| T-2 | Publish preset | `/share-consent/status` and `/accept` (`toneSharingPanel/consent.ts:103,121`) | `getConsent` (`ui/tones/ts_auth.rs:41`) goes to `/consent` (`core/src/controller/ToneSharingBackendService.cpp:455-462`), which the API lacks. Consent stays `None`; the accept row needs `Some(false)` (`ts_publish.rs:350`) and Publish Now needs `Some(true)` (`:427`), so nothing can be published | Critical | High from source (sign-in) |
| T-3 | Publish a new pack | Creates the pack, then publishes (`toneSharingPanel/packEditor.ts:297` onward) | `publishPack` with an empty id (`protocol_ext/cmd_collections.rs:179-189`) becomes `POST /packs//publish` (`ToneSharingBackendService.cpp:503-515`); title and text are dropped, no message | Major | High (sign-in) |
| T-4 | Edit a pack | `PATCH` (`packEditor.ts:297`) | `PUT /packs/:id`; API has only PATCH; fails with no message | Major | High (sign-in) |
| T-5 | Pack editor | Choose which presets are in it (`packEditor.ts:323-327,356-377`) | No preset chooser (`ui/tones/ts_packs_profile.rs:10-49`) | Major | High |
| T-6 | Pack image | Browses for a file | Sends action `choosePackImage` (`ts_packs_profile.rs:183`), which nothing in `core/src` handles; the real handler is `PluginControllerArchiveExport.cpp:1892` | Major | High |
| T-7 | My Content | Presets and packs (`toneSharingPanel/browse.ts:104-131`, `/packs/me/list`) | Presets only (`protocol_ext/cmd_remote.rs:83-90`), so a user's packs cannot be found or managed | Major | High |
| T-8 | Save profile | `/auth/profile` (`toneSharingPanel/account.ts:360`) | `PUT /me`, which the API lacks | Major | High (sign-in) |
| T-9 | Library row "Remove from index" | Removes that one entry (`resourceBrowser/rowActions.ts:78`) | Removes EVERY missing entry, no question (`ui/resource_rows.rs:880-882`, `protocol_ext/cmd_chain.rs:394`) | Major | High |
| T-10 | Missing or moved library file | "Locate file… / Change path…" (`tonesPanel/models/rowEvents.ts:339`) | Never sends `browseLibraryResourcePath`; no way to relink | Major | High |
| T-11 | Manage tags | Rename, merge, search, asks before delete (`resourceBrowser/tagManagerModal.ts:161-188,282-283`) | × deletes the tag across the library at once; no rename, merge or search; first 24 tags only (`ui/tones_library.rs:1196-1310`) | Major | High |
| T-12 | Practice project, save over | Keeps and recalls the tab and YouTube binding (`practiceTool/projects.ts:245`, `practiceTool/tab.ts:42-47`) | Rebuilds the project without `tab`/`youtube`, keeping only links (`practice_projects.rs:113` onward); recall never reopens them (`:226-246`) | Major, data loss | High |
| T-13 | Practice, drag the handles of an active saved loop | Edits and saves the loop (`practiceTool.ts:473,1004-1010`) | Changes only the playing region (`ui/jam/practice_tool.rs:257-311`); the only writers of saved loop bounds are the row's text fields (`practice_loops.rs:340`). The edit is lost | Major | High |
| T-14 | Files dropped on the Tones library list | Imported to the library (`tonesPanel/models/rowEvents.ts:468`); elsewhere a file goes only to a *selected* NAM/IR block (`signalPath.ts:1082-1103`) | A NAM, IR or WAV is loaded into the selected or else the FIRST NAM/IR block of the current preset, on any page; added to the library only when the preset has none (`app_state/file_drop.rs:60-160`) | Major | High |
| T-15 | Practice, sweep or click outside the active loop | Lets go of the loop (`practiceTool.ts:978-1002`) | Active loop stays set (`practice_tool.rs:212-231`): the pill names the old loop and fader changes are stored in it (`file_drop.rs:329-333`) | Moderate | High |
| T-16 | Practice, New Loop | New loop becomes active and loops (`practiceTool.ts:910`) | Only added to the list, 8 s long (`practice_loops.rs:204-232`) | Moderate | High |
| T-17 | Practice, recall a project | Leaves an already active preset alone; otherwise asks about unsaved edits (`practiceTool/projectsPanel.ts:221-227`) | Always reloads the preset, no question (`practice_projects.rs:237-239`) | Moderate | High |
| T-18 | Practice pitch | Steps of 0.1 semitone (`practiceTool/faders.ts`) | A loop's pitch is rounded to whole semitones on activation (`practice_loops.rs:41-55`); slider in whole semitones (`practice_tool.rs:657-665`) | Moderate | High |
| T-19 | Practice, replace the open track | Asks whenever a track is loaded, for Browse and drop (`practiceTool/trackImport.ts:44-54`) | Browse asks only if loops exist (`practice_tool.rs:155-167`); drop never asks (`file_drop.rs`) | Moderate | High |
| T-20 | Riff capture, take that waited for a signal | Trim starts on the next bar line (`riffLibrary.ts:254-261`) | Ignores `barAlignOffsetSamples`; trim starts at 0 | Moderate | High |
| T-21 | Riff save | Bars from the trimmed length, pattern type and id (`riffLibrary.ts:943-960,795`) | Always `"bars": 64`, no pattern (`riff_capture_fields.rs:768-788`); the engine stores 64 (`PluginControllerRiffs.cpp:643-645,728`), so the WebView shows "64 bars" | Moderate | High |
| T-22 | Export from Edit Riff | Exports the trim on screen (`riffEditorModal.ts:662,679`) | Sends no trim, so unsaved trim markers are ignored (`riff_capture_fields.rs:362-393`) | Moderate | High |
| T-23 | Riff preview in the modal | Stop state and moving playhead (`riffLibrary.ts:294`) | Neither (`riff_capture_fields.rs:86-118`) | Moderate | High |
| T-24 | TONE3000 cards and model rows | Can be dragged to the chain (`tone3000Browser.ts:519-538`, `tone3000TonePage.ts:630-659`) | No drag code in `ui/tones_t3k/*` | Moderate | High |
| T-25 | TONE3000 card "Import" | Fetches the models and imports (`tone3000BrowserActions.ts:22`) | Only opens the tone page if models are not loaded (`ui/tones_t3k/search.rs:678-681`, `discover.rs:377-380`) | Moderate | High |
| T-26 | TONE3000 tone page | Preselects models not yet owned (`tone3000TonePageModel.ts:101`) | Preselects all, owned ones too (`app_state/poll.rs:426-440`) | Moderate | High |
| T-27 | Library list | Right-click menu, arrows/Home/End/Space, Shift range (`tonesPanel/models/rowEvents.ts:248,384-436`) | None of these (`ui/resource_rows.rs`) | Moderate | High |
| T-28 | Library details | Identify a file on TONE3000 (`resourceBrowser/folderTone3000.ts:81,119`) | `hashResourceFile` and `saveLocalIndexExternalMetadata` never sent | Moderate | High |
| T-29 | Library "Remove missing" | Asks (`tonesPanel/models/tools.ts:90`) | No question (`ui/tones_library.rs:922-925`) | Moderate | High |
| T-30 | Library bulk Set category | List from the catalog, own entries only (`tonesPanel/models/rowEvents.ts:496-500`) | Fixed raw list, no reverb, applied to built-ins too (`ui/tones_library.rs:1952-2036`) | Moderate | Medium |
| T-31 | Community, switch to Packs | Packs are fetched without search text or tag (`toneSharingPanel/feed.ts:478`) | Hidden search text and tag still filter the packs (`ui/tones/community.rs:36-42`, `protocol_ext/cmd_remote.rs:98-104`) | Moderate | High |
| T-32 | Latest packs strip | Featured packs from `/home` (`toneSharingPanel/feed.ts:436-443,545`) | Newest from `/packs` (`cmd_remote.rs:108-114`) | Moderate | High |
| T-33 | Pack page | Installed presets show as installed | Can be installed again (`ui/tones/ts_pack_detail.rs:137-151,365-381`) | Moderate | Medium |
| T-34 | Publish preset | Asks about unsaved edits and about updating an existing item, checks the chain, offers the link (`toneSharingPanel/publish.ts`) | None of these; the modal stays open (`ts_auth.rs:3-43`, `ts_publish.rs:182-199,428-441`) | Moderate | High |
| T-35 | Preset folder menu | "Create Pack from Folder" (`presets/folderContextMenu.ts:120,205`) | Text exists (`strings_en.rs:5731`), nothing uses it | Moderate | High |
| T-36 | Moderator tools (moderators only) | Review tab, approve/reject/feature (`toneSharingPanel/feed.ts:196-199`, `adminEdit.ts`) | None. The moderator's note shows only in the details window (`ui/preset_details.rs:813`), not on the card as in WebView `feed.ts:151-153` | Moderate | High |
| T-37 | Looper | Removes a layer at once; Enter saves the loop name (`looper.ts:472`); "bar x of y"; open project marked (`looper/strip.ts:142`) | Asks first (`ui/tools_modals/looper_layers.rs:422-429`); Enter does nothing (`looper.rs:414-421`); no readout (`looper.barOf` unused); not marked (`looper_options.rs:409-447`) | Minor | High |
| T-38 | Looper bar grid | Shifted by the click's bar offset (`looper/waveform.ts`) | Ignores it (`ui/tools_modals/looper.rs:135-144`) | Minor | Medium |
| T-39 | Riff list | Search also matches the preset name; Used badge names the song (`riffLibraryList.ts:84`) | Neither (`ui/jam/riff_library.rs:29-33,231-243`) | Minor | High |
| T-40 | Riff capture | Clicking outside does not close it; closing turns the metronome off (`riffLibrary.ts:125-131`) | Clicking outside can close it (`ui/jam/riff_capture.rs:759-781`) | Minor | Medium |
| T-41 | Practice links | Checks the address and explains (`practiceTool/projectLinksPanel.ts:86`); Enter adds (`:147`) | Takes any text (`ui/jam/practice_tabs.rs:239-252`); Enter does nothing | Minor | High |
| T-42 | Jump Back, no loop | Returns to the clicked point (`practiceTool/jumpBack.ts`) | Goes back 5 s (`ui/jam/practice_tool.rs:373-387`) | Minor | High |
| T-43 | Uninstall a pack | Says how many resources go | Says 0 (`ui/tones/community_card.rs:78-84`) | Minor | High |

Checked and not a difference: the last practice project is reopened on the first visit (`app_state/poll.rs:402-424`); looper notices reach a toast (`protocol_ext/msg_tools.rs`); the footer record button opens and arms (`app_state/popovers_and_presets.rs:621-645`).

## 6. The layout designer, from source

### Opening a web-made layout in Rune and saving it

Rows 1 to 5 and 7 were fixed on 2026-12-23. Of row 6, the features are recomputed; the thumbnail is not.

| # | change | evidence | severity |
|---|---|---|---|
| 1 | Size is clamped to 280-900 x 180-520; web allows 200-4096 x 150-4096. Controls past the edge are not moved. | ui/designers/open_actions.rs:157-158; layoutTypes.ts:368-373 | Critical |
| 2 | Shadows get switched on in the WebView. Rune always writes a `controlShadow` object with `enabled`; the web treats any object as on and has no `enabled`. Turning them off in Rune does not turn them off in the web either. | layout_serialization.rs:320-334; layoutShadows.ts:30-39; layoutDesigner/shadowProperties.ts:72-73 | Major |
| 3 | A layout with no colour layer gets an opaque #181B22 one at the bottom. | layout_serialization.rs:170-181 | Major |
| 4 | Text label `fontFamily` is lost. | layout_serialization.rs:290-306 | Moderate |
| 5 | A removed resource control comes back on save. New ones use the key `__resource__:<type>`, not the web's `__resource__:<id>:<index>`. | layout_serialization.rs:253-257; layoutDesigner.ts:1425-1455 | Major |
| 6 | Thumbnail is not re-captured, required features are not recomputed. | layout_serialization.rs | Minor |
| 7 | A copy of a factory layout always gets the id `<id>-copy`, so a second copy overwrites the first. | ui/designers/open_actions.rs:143-147 | Major |

Kept: per-control styles and images, scaling limits, container theme, default-controls area/offset/scale, grid size. Only the first
image, gradient and colour layers can be edited; the others are kept.

Also: undo and the unsaved-changes check cover controls only (open_actions.rs:62-78), so name, size, label, overlay and background edits
are discarded without asking. An imported layout is saved to the library at once (layout_serialization.rs:86-97).

### What the web designer can do and Rune's cannot

- Layout: type width and height; choose preview sizes; grid size; scaling min, max and align; container theme; default-controls
  area, offset, scale, main-only.
- Backgrounds: list of layers with opacity, size mode, scale and offset; select and delete layers.
- Controls: X/Y, size, own label, label position, show value and its position, label and value colours and sizes, accent, knob diameter,
  slider length, toggle size, knob style, knob/switch/slider images and strips, per-control shadow; resource slot index.
- Whole layout: text colours, sizes, font and label width; shared knob and switch images; shadow angle, elevation, softness, darkness.
- Overlays: fill, border, radius, opacity, image; resize by handles. Rune has visibility, click-bypass, size steps, z-order, remove.
- Labels: font family and colour, edit in place by double-click.
- Keyboard (layoutDesigner.ts:1740-1822): Delete, arrows, Ctrl+Z/Y, Ctrl+C/V, G, P, +/-/0, Escape to deselect. None in Rune.

## 7. Catalog rows still open, Critical to Moderate

Rows not listed were found fixed.

| ID | Severity | Status | Evidence in Rune |
|---|---|---|---|
| A1-20 | Moderate | PARTLY | protocol/commands_chain.rs:22-53 is alphabetical and follows the source filter, but ignores the chooser's folder, tags and search; WebView steps `filteredPresets`, presets/controls.ts:34-66 |
| A1-21 | Moderate | STILL | ui/tones/ts_auth.rs:20-24 opens the e-mail dialog and stays on Play; WebView presets/actions.ts:48-52 goes to Tones first |
| A1-22 | Moderate | STILL | popovers_and_presets.rs:575-580 and protocol/apply_state.rs:209 only set the "New" flag: no "Preset created" toast, no library row or folder until saved; WebView presets/saveModal.ts:154-168 |
| A1-23 | Moderate | STILL | unsaved_and_update.rs:57-124, three buttons and another question |
| A1-24 | Moderate | STILL | preset_menus.rs:182-286, Duplicate, Preset Details, Add to Mixer, icons and dividers extra |
| A1-32 | Moderate | STILL | ui/footer/preset_chooser.rs:80-85 ignores case, so "lead" also matches "Lead"; WebView is exact, presets/filter.ts:106-110. "Clear" chip still at :547 |
| A1-33 | Moderate | PARTLY | preset_chooser_body.rs:336-510 has description, tags, path and rating; extra heart at :382 |
| A1-47 | Moderate | STILL | chain_strip.rs:495-497, shell.rs:263-268: centred modal; WebView is a flyout at the "+", signalPath/addEffectDropdown.ts:99-126 |
| A1-53 | Moderate | CAN'T TELL | chain_strip.rs:519-531 now uses small icon tiles in branches; height and wrapping at 1280 need a live look |
| A1-54 | Moderate | STILL | ui/chain/context_menu.rs; chain_strip.rs:499 right-click on "+" splits at once |
| A1-55 | Moderate | PARTLY | shell.rs:1192-1229 free drag 104-420, tiles under 104 |
| A1-58 | Moderate | STILL | ui/footer/compact_and_popovers.rs:526 four per row, 58 px previews at :483, tick at the far right |
| A2-05 | Moderate | STILL | ui/effect_panel.rs:347 shell max width = viewport-48 clamped 640..1240, `w_full`; groups packed left (1743-1765). |
| A2-16 | Moderate | PARTLY | Boundary header now has Presets and On, but Presets is a disabled no-op (ui/effect_panel.rs:562-574) and On is a dead switch, handler `\|_\| {}` (575-581). |
| A2-18 | Moderate | STILL | Library tab pack header only expands to rows (ui/resource_picker.rs:1660-1740). Models/Details tabs exist only in the Tone3000 tab (2258). |
| A2-19 | Moderate | STILL | Tag menu = "All tags" + tags (ui/resource_picker.rs:971-985); tools menu = Rescan, Add folder (1221-1222). No Manage tags. |
| A2-20 | Moderate | STILL | ui/resource_rows.rs:1086-1240: size/calibration/origin line, cut path, text buttons; no description, no All metadata. |
| A2-21 | Moderate | STILL | ui/resource_rows.rs:1245-1361: inline unlabelled Name/Category/Tags row. |
| A2-31 | Moderate | CAN'T TELL | Timing of the Tone3000 load. |
| A2-48 | Moderate | STILL | Tone3000 tab hidden for a cab match (ui/resource_picker.rs:113-115); one click on a row applies and closes (1604-1621, ui/resource_rows.rs:1006-1021); OK is enabled but does nothing. |
| A2-50 | Moderate | STILL | ui/custom_effects/graphic_eq.rs ~538-546. |
| A2-54 | Moderate | STILL, worse for Sweep blends | See N1. |
| A2-55 | Moderate | STILL | ui/designers/blend_editor.rs and blend_editor_matrix.rs: layout still differs from blendEditor.ts. |
| A2-56 | Moderate | STILL | Models are added from a flat list in the editor, no add-models picker over it (see N8). |
| A2-62 | Major | PARTLY | Three panes now, but Properties has only type, z-order, align, remove (ui/designers/layout_inspector.rs). See section 4. |
| A2-63 | Major | PARTLY | Canvas draws control shapes, names and defaults (ui/designers/layout_stage.rs:85-110, 194-330), not the layout's images, sizes or colours. "Default controls" shows a text label only (185-196). |
| A2-64 | Moderate | STILL | ui/designers/open_actions.rs:239-272: 560x300, first 10 non-advanced parameters on a 5-column grid. |
| A2-65 | Moderate | PARTLY | 1:1, Undo/Redo and Grid exist; size is still W-/W+/H-/H+ steppers. |
| A2-69 | Major | PARTLY | id/label/min/max/default/unit/taper/reorder editable (composite_param_row.rs). Still missing: retarget node or parameter; resource rows have only Browse toggle and remove (composite_editor.rs:268-345). |
| A2-71 | Moderate | PARTLY | Taller card, but exposed list still max 190 px, candidates min 140 (composite_editor.rs). |
| A2-72 | Moderate | PARTLY | Missing badge on tiles (ui/chain/node_card.rs:40,164,337,470-478); toast wording "{count} models are missing" remains (app_state/confirm_and_filters.rs:203). |
| A2-75 | Moderate | STILL | ui/custom_effects/pitch_and_custom.rs. |
| A2-77 | Moderate | CAN'T TELL | No UI filter on Plugin Host (ui/chain/fx_picker_data.rs), so it depends on the engine build's catalog. |
| A3-03 | Major | CAN'T TELL | As A2-77: no UI filter, depends on the engine catalog. |
| A3-07 | Moderate | PARTLY | Add is docked under the chain (ui/shell.rs:1244-1248, ui/chain/fx_picker.rs:9,41); insert, replace and non-split views are still modal. |
| A3-10 | Major | PARTLY | Groups wrap and the shell follows the window, but full-width shell and left packing remain (ui/effect_panel.rs:347, 1743-1765). |
| A3-11 | Moderate | PARTLY | Cap raised from 78 to 116 px (ui/widgets.rs:1165, 1181) in cells of 78..120 px (ui/effect_panel.rs:1687), but labels and values still use `.truncate()`. Web never cuts. Which names are cut now: live. |
| A3-24 | Major | PARTLY | BANDS title, IN/OUT/depth legend, handles and band strips present (ui/custom_effects/dynamics_and_mb.rs:275-720). Extra "x · x · x Hz" text, level lines and tint strips; plot style not compared pixel by pixel. |
| A3-29 | Moderate | PARTLY | ui/custom_effects/graphic_eq.rs: values and frequencies still text to click, not always-visible number boxes. |
| A3-31 | Moderate | STILL | ui/custom_effects/analysis_and_spatial.rs. |
| A3-38 | Moderate | STILL | ui/custom_effects/pitch_and_custom.rs. |
| A3-41 | Critical | FIXED | Fixed 2026-12-23. Before: Seen live: every control can be reached now, but MIX and OUTPUT wrap to an extra row and HOLD and MACHINE run past the faceplate's inset (L-09). |
| A3-42 | Moderate | STILL | Seen live: faceplate boxed, smaller and offset from its controls; the Machine picker has no icon. |
| A3-43 | Critical | FIXED | Fixed 2026-12-23. Before: Seen live: no longer runs off the side, but there is one group per row, so Envelope and everything after it need scrolling inside the pedal face (L-09). |
| A3-44 | Major | FIXED | Fixed 2026-12-23. Before: Seen live: the picture is no longer cropped, but it is offset (L-08) and the controls keep the default size and colours. |
| A3-53 | Major | CAN'T TELL | `stage_height_cap` in ui/chain/mod.rs falls back to icon tiles when the strip is too tall. |
| A4-03 | Moderate | PARTLY | prev/next arrows added (`ui/tones/community_feed.rs`, keys `com/packs-prev`/`next`); still 240x106 darkened banners, no avatar or action buttons |
| A4-04 | Moderate | STILL | `ui/tones/community_feed.rs:126-127` works out at 4 columns at 1280 and 5 at 1526 (WebView 5 and 7) |
| A4-08 | Moderate | PARTLY | "Load More / N loaded" footer added; still a scrim over the cover and a one-line title (`ui/tones/community_card.rs:558-573`) |
| A4-14 | Moderate | CAN'T TELL | strip still scrolls on overflow (`ui/chain_strip.rs:732-960`, `ui/chain/readonly_card.rs:1-130`); whether a chain now fits the modal needs a look |
| A4-17 | Major | PARTLY | hero art, PACK badge, count, share icon added (`ui/tones/ts_pack_detail.rs:73,158-281`); still text buttons, Tone3000 tip line (`:297-311`) and bottom Share/Close/Install Full Pack row |
| A4-19 | Moderate | STILL | `ui/tones/ts_auth.rs:47-265` two steps (e-mail, then code) and a separate profile modal |
| A4-20 | Moderate | STILL | `ui/tones/ts_packs_profile.rs:363-390` one-line bio, no avatar |
| A4-21 | Moderate | STILL | inline accept button `ui/tones/ts_publish.rs:350-383` |
| A4-25 | Moderate | STILL | `ui/tones/local_presets.rs:340-348` max 3 columns, 2 with the setlist under 1300 px |
| A4-26 | Moderate | STILL | `ui/tones/local_presets.rs:117-137,191` |
| A4-27 | Moderate | PARTLY | factory folders have no tools now (`ui/tones/local_folders.rs:485-493`); "New folder…" box and hover tools remain |
| A4-33 | Moderate | STILL | `ui/tones_t3k/audio_search.rs:93-330` path field and Browse, Start/End buttons, no drop zone; WAV only (`protocol_ext/archive.rs:219-222`) |
| A4-35 | Moderate | PARTLY | chart link opens Pedals + trending (`ui/tones_t3k/discover.rs:210-233`); rail still "GEAR CATEGORY" with an "All Gear" default (`search.rs:13-21,70`) |
| A4-42 | Moderate | STILL | `ui/tones_t3k/detail.rs:61-121,317`, `detail_body.rs:32,128,138,360-435` |
| A4-44 | Moderate | STILL | `ui/resource_rows.rs:331-405` pack header has no menu, right-click or Models/Details sub-tabs |
| A4-46 | Moderate | STILL | `ui/resource_rows.rs:1088-1246`; badge not clickable `:556-564` |
| A4-47 | Moderate | STILL | `ui/resource_rows.rs:1248-1425`, no suggested tags |
| A4-48 | Moderate | STILL | `ui/tones_library.rs:678-710,745-852,1137-1190` |
| A4-51 | Moderate | PARTLY | "Clear filters" added `ui/tones_library.rs:1786-1826`; one text for every case, no "No folders yet" + Add folder |
| A5-11 | Moderate | STILL | `ui/scale_guide.rs:867-883` with "All" draws a "Pick a position" strip with chips |
| A5-16 | Moderate | STILL | `ui/jam/scale_guide.rs:186-226` flat list, "★ name", separate "+ Custom" button; `protocol_ext/msg_scale_guide.rs:26-46,60` drops the `numerals` the engine sends (`core/src/music/ScaleGuideRequest.cpp:140`) |
| A5-17 | Moderate | STILL | `ui/jam/scale_guide.rs:321-395` chips show the chord only, no round counter |
| A5-35 | Moderate | PARTLY | star icon now; still 114 px thumb, star on the thumbnail, play badge always shown, no footer row `ui/jam/backing_tracks.rs:301-377` |
| A5-36 | Moderate | STILL | `ui/jam/backing_tracks.rs:280-286` max 4 columns |
| A5-39 | Moderate | STILL | `ui/jam/youtube_overlay.rs:23-25,82-168` 380 px, one-line title, no channel, extra open-in-browser button |
| A5-55 | Moderate | PARTLY | delete icon added `ui/jam/riff_library.rs:360-367`; "More" menu remains `:165-222` |
| A5-60 | Major | PARTLY | 740 px, Main/Advanced tabs (`ui/jam/riff_capture.rs:7,159-167`); save fields are always there, WebView shows them once a take exists |
| A5-62 | Moderate | PARTLY | REC/Armed/Idle badge `ui/jam/riff_capture.rs:143-157`; no line with BPM, bars, "waiting for signal" |
| A5-63 | Moderate | PARTLY | "No capture yet" and 110 px waveform (`ui/jam/riff_capture.rs:98-104,688`); one "Trim…" text line, "Crop Audio" wording |
| A5-67 | Major | PARTLY | bounds, bars, Repeat, Reset, exports, rate present (`ui/jam/riff_capture_fields.rs:122-400`) but collapsed at first (`riff_library.rs:353`), and no tempo / time signature / click in Edit (`riff_capture.rs:504`); see new item 1 |
| A5-70 | Moderate | STILL | `ui/jam/practice_tool.rs:314-496,566-712` two rows, text buttons, Loop toggle |
| A5-71 | Moderate | STILL | `ui/jam/practice_tool.rs:572,598` read-only labels, step buttons |
| A5-72 | Moderate | STILL | `ui/jam/practice_tool.rs:456-564` inline VOL/BAL, separate EQ button |
| A5-75 | Moderate | STILL | `ui/jam/practice_loops.rs:611-626` asks, no Undo (`practiceTool.ts:806`) |
| A5-82 | Moderate | STILL | `ui/jam/practice_stems.rs:55-275,538-640` rows and Quick Mix drawn disabled before a split, no hint |
| A5-83 | Moderate | CAN'T TELL | depends on the engine/host; Rune shows the same "could not detect" text and disables rather than hides (`practice_stems.rs:278-466`) |
| A6-08 | Moderate | STILL | ui/settings/general.rs:264-298 two buttons, no hint or file type |
| A6-71 | Moderate | STILL | midi_mappings_footer.rs:206-235,296-549 "Add Mapping" picker that arms learn at once |
| A6-74 | Moderate | PARTLY | midi_mappings.rs:100-160 name, badge, address; no keyboard entry or range |
| A6-76 | Moderate | STILL | midi_mappings.rs:417-431 free-text "Target address" |

## 8. Catalog rows still open, Minor

### Sections 1 and 6

| id | severity | status | evidence |
|---|---|---|---|
| A1-01, A1-13 | Minor | STILL (on purpose) | kept by the 2026-12-14 review |
| A1-02 | Minor | STILL | shorter tooltips, wide_bar.rs:61,283, wide_bar_sections.rs:65-292 |
| A1-06 | Minor | PARTLY | captions match; width 500, label and placeholders differ, input_flyouts.rs:347,466-510 |
| A1-07 | Minor | STILL | "INPUT ROUTING", input_flyouts.rs:125 |
| A1-09 | Minor | PARTLY | hints, gate_flyout.rs:29,48 |
| A1-10 | Minor | STILL | three across, "+ Add", output_status.rs:278-312 |
| A1-16 | Minor | STILL | 180 px for the full range, widgets.rs:1017; one click edits the value |
| A1-17 | Minor | PARTLY | title "Global · Input Trim"; extra "Open MIDI Mappings…", midi.rs:587 |
| A1-25, A1-30 | Minor | STILL | preset_menus.rs:109,115 / :279 |
| A1-27 | Minor | STILL | save modal |
| A1-28, A1-29 | Minor | STILL | save_modal_tabs.rs:91,131,258 / save_modal.rs:552 |
| A1-34, A1-36, A1-37 | Minor | STILL | preset_chooser_body.rs:469,565; preset_chooser.rs:307 |
| A1-43, A1-44, A1-45 | Minor | STILL | scene_bar.rs:22-243 |
| A1-51 | Minor | STILL | fx_picker.rs:201-205 |
| A1-56, A1-57 | Minor | STILL | node_card.rs:486,543-573 / chain/mod.rs:326 |
| A1-60, A1-62 | Minor | STILL | BPM panel extras, demo menu wording, compact_and_popovers.rs:302-452,732-743 |
| A1-61 | Minor | PARTLY | redo keys fixed; tooltip does not name the edit, one A/B tooltip, footer/mod.rs:245,271-303 |
| A1-63 | Minor | PARTLY | toasts exist but name no pad or preset, setlist.rs:1052,1244 |
| A1-64, A1-65 | Minor | STILL | setlist.rs:967,1205 / :862 |
| A1-66 | Minor | STILL | shell.rs:479 |
| A1-67 | Minor | STILL | drag hint tooltip, widgets.rs:1000 |

Minor fixed: A1-11, 12, 14, 15, 39, 50.

| id | severity | status | evidence |
|---|---|---|---|
| A6-01 to 06, 09, 10, 13, 15, 16 | Minor | STILL | settings/mod.rs:214, general.rs:35,71, audio_midi.rs:719 |
| A6-07, 11 | Minor | PARTLY | label "Active Local Folder Indexing", general.rs:318 |
| A6-14 | Minor | STILL | toast gives output level, not audio length and speed, msg_system.rs:479-492 |
| A6-19, 21, 22, 26, 31, 32 | Minor | STILL | DSP Performance wording and columns |
| A6-27, 34, 36 | Minor | PARTLY | columns; limiter hint dsp_perf.rs:516; see New 6 |
| A6-40, 41, 43, 45 | Minor | STILL | user_interface.rs:176,447,461 |
| A6-44 | Minor | PARTLY | user_interface.rs:373 |
| A6-47, 48, 49, 50, 52, 54, 56, 58, 59, 61, 62 | Minor | STILL | wording and layout, collections and help tabs |
| A6-65 | Minor | STILL | tuner.rs:406-448 |
| A6-68 | Minor | STILL | 25 time signatures, metronome.rs:78-103 |
| A6-69 | Minor | PARTLY | tooltip fixed :439; BPM still a click-to-edit button :407 |
| A6-72, 79, 84, 85, 89 | Minor | STILL | midi.rs:26-35,306-329; shell.rs:458-489,1260-1420 |
| A6-73, 75, 77, 81, 88 | Minor | PARTLY | midi_mappings.rs:238-306,359; midi.rs:587; unsaved_and_update.rs:387 |
| A6-90, 93 | Minor | STILL (on purpose) | |
| A6-91 | Minor | CAN'T TELL | border lines in the Intonation panel need a live look |

Minor fixed: A6-12, 29, 30, 33, 39, 42, 66, 78, 80, 82, 92 (card height 395 and beat dot sizes, metronome.rs:243-247,603).

### Sections 2 and 3

- STILL: A2-07 (DSP drawer), A2-09 (preset menu), A2-12 (confirm wording), A2-13 (four-item MIDI menu), A2-15 (header buttons),
  A2-22 (row meta line), A2-26 (sort order and wording), A2-27 (filters are a dropdown), A2-32 (gear opens "amp"),
  A2-33/34/35 (Tone3000 text and extras), A2-39/40/42/43 (IR cab), A2-49, A2-52, A2-58, A2-61, A2-66 (designer header words),
  A2-73, A2-76, A3-01 ("All Effects" row), A3-04 (upper-case category), A3-05 (NAM/IR chips), A3-08 (star and dot on every card),
  A3-13 to A3-18, A3-20 ("Mute strings..."), A3-21, A3-23, A3-27, A3-28, A3-37, A3-40, A3-45, A3-46 ("n Branches"),
  A3-48, A3-49, A3-52, A3-54, A3-55.
- PARTLY: A2-03 (tick and x remain), A2-23, A2-36 (Primary/Cancel styles swapped), A2-45, A2-74, A3-22, A3-34, A3-51.
- FIXED: A2-06, A2-08, A2-11, A2-28, A2-29, A2-44, A2-57, A3-32, A3-33, A3-39 (likely).
- Not checked: A2-17, A2-24, A2-25, A2-46, A2-51, A3-06. A3-56 follows A3-10. A2-14: a single click still opens the value editor (ui/widgets.rs:1141).

### Sections 4 and 5

| id | status | left |
|---|---|---|
| A4-09, A4-10, A4-11, A4-15, A4-18, A4-22, A4-23, A4-28, A4-41 | STILL | as the catalog says |
| A4-36 | STILL | `ui/tones_t3k/search.rs:340-417` |
| A4-37 | STILL | `ui/tones_t3k/mod.rs:472-499` |
| A4-38 | STILL | `ui/tones_t3k/discover.rs:291-360` |
| A4-39, A4-40 | STILL | `ui/tones_t3k/search.rs:445-711`; `:79-119,428` |
| A4-49, A4-53 | STILL | `ui/tones_library.rs:605-643`; `:1829-2175` |
| A4-52 | STILL | `app_state/init.rs:251` |
| A4-16, A4-32, A4-50 | PARTLY | A4-16: `ui/preset_details.rs:1415`, no toast from the card (`community_card.rs:242-245`) |
| A5-10 | STILL | Listen toggle and wheel; looks deliberate |
| A5-14, A5-25, A5-26, A5-27 | STILL | `ui/jam/scale_guide_fretboard.rs:309-347`, `:186`, `:21,71-80`, `:141` |
| A5-23 | STILL | `ui/scale_guide.rs:666` falls back to the first shape |
| A5-29, A5-30 | STILL | `ui/jam/scale_guide.rs:506-531` |
| A5-33, A5-34, A5-37, A5-38 | STILL | `ui/jam/backing_tracks.rs` |
| A5-58, A5-64, A5-66, A5-73, A5-84 | STILL | as the catalog says |
| A5-21 | PARTLY | question names the item; title still "Delete Current" |
| A5-22 | PARTLY | dots all accent colour, "7fr", name above |
| A5-57 | PARTLY | wording |
| A5-78 | PARTLY | file and loops only `ui/jam/practice_project_bar.rs:45-59` |
| A5-80 | PARTLY | right text, asks only when loops exist `ui/jam/practice_tool.rs:155-167` |
| A5-81 | PARTLY | score drawn, no Sync to / YouTube / Edit Sync |
| A5-85 | PARTLY | no "Links are kept with…" line |
| A4-31, A4-54, A5-02, A5-28, A5-65, A5-86 | CAN'T TELL | need a look; A5-86 also because `ui/eq_panel.rs` was not read |

FIXED: A4-07, A4-29, A5-56, A5-76, A5-79.
