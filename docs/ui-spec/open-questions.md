# UI open questions

Behaviour found while writing the specification that is inconsistent, looks unintended, or differs from what the UI
says. Each needs a decision: change the code, or keep it and leave the specification as it is.

This is not part of the outline. It names code so that each point can be checked. Paths are under `core/ui/ts` unless
they start with another folder. Points marked **checked** were read a second time against the code. Points marked
**seen** were confirmed in the running app (standalone, web UI, Windows). The rest are as first reported from the code.

Remove a point when it is settled, and update the area document if the behaviour changed.

## Fails without telling the user, or tells them wrongly

- **Community Presets results and errors are written to an element that does not exist**, so a failed download, share or
  delete can look like nothing happened. The missing element is checked. `setUploadStatus` in `toneSharingPanel/dom.ts`.
- **A refused custom module gives no reason.** `core/src/controller/PluginControllerSignalPath.cpp`.
- **A blend import can fail silently.** `blendManager.ts`, `blendArchive.ts`.
- **A saved Multi-Rig whose presets no longer exist still says it loaded.** An error names each missing preset, but the
  Multi-Rig is left empty and the header still names the earlier preset. Checked. `HandleLoadCompositePresetRequest` in
  `core/src/controller/PluginControllerCustomEffects.cpp`.

## Publishing and licences

- **Files whose licence does not allow passing them on are uploaded** when they came from a provider other than
  TONE3000. Checked: the licence is tested only for providers the app can download from, and TONE3000 is the only one.
  `shouldReferenceRemotely` in `presets/remoteArchiveResources.ts`.
- **Publishing also uploads a private copy of the preset with every file in it**, TONE3000's and those under any licence
  included. Nobody who installs the preset is given it, as far as the app shows; what the server does with it was not
  checked. `uploadPresetArchives` in `toneSharingPanel/itemUpload.ts`, `upload_preset` in
  `nano-rune/src/app_state/sharing/jobs.rs`.
- **A tone's page never shows its licence.** `tone3000TonePageModel.ts`.
- **Publish does not check the Online Tones feature switch.** Checked in the publish flow. `openPublishPresetFlow` in
  `presets/actions.ts`.

## Shell and common controls

- **The footer keeps BPM, Metronome and Click in a plugin.** They are marked as standalone-only, but the rule that
  hides them covers only the header and the main content (checked), so BPM and Click are shown disabled. Rec and TAP are
  hidden there. `core/ui/css/base.css`.
- **The Metronome dialog keeps its TAP in a plugin**, disabled like the rest of its tempo controls. `metronome.ts`.
- **Knobs have no fine-drag key.** Shift is a finer drag in IR alignment but a larger step in waveform ranges.
  `knob.ts`, `signalPath/paramsPanel/irAlignmentPanel.ts`, `waveform/rangeSelect.ts`.
- **Demo audio Repeat is not remembered**, though the clip and render rate are. `demoAudio.ts`.
- **Few places show that a dragged file can be dropped.** Only model and IR slots and the Riff Library are highlighted.
- **Typing a knob's value loses the focus.** Seen. After Enter or Escape it goes to the page, not back to the knob.

## Presets, setlists and pads

- **Previous from a new draft skips the preset that was playing.** Seen.
- **Add setlist opens the name for editing but does not put the cursor in it.** Seen.
- **Previous and Next follow the library's filter while the library is closed.** `presets/controls.ts`.
- **Dropping a favourite on Favourites removes it.** `presets/folderControls.ts`.
- **A .presetz file can be picked but not dropped.** `presets/archive.ts`.
- **The doubler's delay is heard only when the control is released.** `controls.ts`.

## Signal chain

- **After an effect is removed, another tile looks selected while its controls are hidden.** Seen. `signalPath.ts`.
- **The chain loses the keyboard focus after Space or an undo.** Seen. The next key does nothing until a tile is
  focused again.
- **Undo can name a setting by its internal key**, such as "Undo IR Cabinet slotBOffset". Seen. `labelFor` in
  `signalPath/historyModel.ts`.
- **Changing an effect's channel mode cannot be undone.** `signalPath/historyModel.ts`.
- **Selecting a card in the docked Effect Library does nothing**; it can only be dragged, so there is no keyboard way to
  add from it. `choose` in `fxLibrary/fxBrowser.ts`.
- **Multi-Rig tabs are in slot order but the strips in the Multi-Rig tab are alphabetical.** `signalPath/mixer.ts`.
- **Only another UI has** a right-click menu on tiles, adding a split from **+**, and MIDI Learn from a scene badge.

## Effect panel

- **Toggle and latch MIDI mappings of one effect exist only per preset.** A stomp has both. `midiMapping.ts`.
- **The empty plugin list says to use the folder button**, but the button is a plus. Seen. `signalPath/hostedPlugins.ts`.
- **The Harmonizer shows both Interval and Semitones** when only one applies. Seen.
- **Division is hidden while Sync is Free in only two effects**: Reverse and Gated Reverb.
- **A custom layout on the IR Cabinet drops the A and B cards.** `signalPath/paramsPanel/panel.ts`.
- **The Effect Library ignores layout rules** when it picks a layout to draw. `fxLibrary/fxBrowser.ts`.
- **Guitar to MIDI does not say that it needs a plugin after it** to make a sound.

## Models and IRs

- **The library can be exported but not imported.** Checked: no import for that archive was found in the web UI or the
  engine.
- **A slot inside a composite is not sent on preview or cancel.** `resourceBrowser.ts`.
- **The picker's list has no arrow keys.** On the page, a double press shows details but Enter plays.
- **Previous and next ignore the slot's category** until something has been picked. `resourceBrowser.ts`.
- **The All folders count covers models and IRs together** in a picker that lists one kind.
- **The picker's tab for a pack of IRs reads Models.** Seen.
- **Bulk favourite only adds.** `tonesPanel/models/actions.ts`.
- **The UI says pack for a tone group**, the same word as a published pack of presets.

## Designers

- **Edit on a composite in Settings stays on Settings.** Seen. It switches to the Play view, then the next state message
  puts the saved view back, so the composite opens out of sight. `openCompositeForEdit` in `compositeEditor.ts`,
  `applyUiViewState` in `navigation.ts`.
- **All three factory composites name models and IRs that are not included**, so those effects open with a missing mark.
  Checked, and seen for two of them. `core/ui/assets/composites/factory/`.
- **The Auto Arpeggiator's factory layout has no name** and is listed as "(Unnamed)". Seen.
- **The web UI cannot save or delete a custom effect**, although the feature switch's text says it can. Checked: its
  actions are switched off. The specification describes the other UI. `buildCustomEffectActions` in
  `signalPath/nodeLabels.ts`.
- **Import Bundle… for custom effects cannot succeed** in the UI that has it. Checked: it sends only the effect's id, and
  the engine requires the module. `nano-rune/src/ui/designers/wasm_designer.rs`,
  `core/src/controller/PluginControllerCustomEffects.cpp`.
- **The composite editor offers an Exp taper that behaves as Linear.** Checked. `compositeEditor.ts`,
  `compositeEffects.ts`.

## Layout designer

The specification of the layout designer is one design made from the best of the three UIs, so **no UI follows it in full
yet**. What each one lacks, and why each choice was made, is in the
[comparison of 2026-12-29](../reviews/layout-designer-comparison-2026-12-29.md). These are the faults found on the way.
They need fixing whichever design is kept. None has been tried in a running app.

- **To decide: should the layout list delete a layout that is in use?** It refuses, while Delete in the designer asks and
  then drops the choices that name the layout. `isLayoutInUse` in `layoutManager.ts`.
- **The standard controls are always drawn at the layout's width in the designer.** Checked: the code looks for an
  element by id, and the page has that name only as a class. `renderDefaultControlsPreview` in `layoutDesigner.ts`.
- **The grid and preview buttons can show the wrong state when the designer is opened again.** Both settings are reset,
  but the buttons and the surface are not. `open` in `layoutDesigner.ts`.
- **Preview does not stop editing.** Backgrounds can still be selected, and the layers list and add tools still work.
  Escape closes the designer in place of leaving preview. `layoutDesigner.ts`.
- **Elements can hang off the edge.** Dragging takes every control and label to be 60 pixels in size, and the arrow keys
  20. The arrow keys are checked. Rune does the same. `layoutDesigner.ts`,
  `nano-rune/src/ui/designers/layout_stage.rs`, `nudge_selected` in `nano-rune/src/ui/designers/layout_serialization.rs`.
- **Sizing a rectangle at its smallest, or at the edge, can move its opposite corner.** Rune holds it.
  `layoutDesigner.ts`.
- **A typed position snaps to the grid**, so an exact one cannot be entered, though the arrow keys can reach it. Rune does
  the same. `layoutDesigner/elementProperties.ts`, `nano-rune/src/ui/designers/layout_props.rs`.
- **Several property edits are undone together**, when they were made without selecting anything else in between.
  `layoutDesigner.ts`.
- **The preview at panel size leaves out the model and IR selectors.** `layoutDesigner/sizePreview.ts`.
- **Rune takes a scale of up to 100 for the standard controls**, where the others stop at 3.
  `nano-rune/src/ui/designers/layout_inspector.rs`.
- **Nano Q draws the standard controls as an empty block** in the designer, so what they cover cannot be seen.
  `nanoq/src/ui/effects/LayoutEditor.cpp`.
- **Layout thumbnails leave out gradients, size mode and offsets.** `layoutDesigner/layoutStore.ts`.

## Tones and TONE3000

- **Compact density hides the preview banner and its ×**, and the preset selector is hidden with it. Checked.
  `core/ui/css/compact/shell.css`, `toneSharingPanel/preview.ts`.
- **Sorting by name asks TONE3000 for best match.** Checked. `tone3000ResultCards.ts`.
- **TONE3000 result cards show UNKNOWN as the type.** Seen. `tone3000ResultCards.ts`.
- **Popular Captures lists trending tones.** `tone3000Discover.ts`.
- **My Published Presets also lists drafts and rejected presets.** `toneSharingPanel/packEditor.ts`.
- **Ratings and favourites are off on community cards but shown in the details.** `toneSharingPanel/state.ts`.

## Jam and practice

- **A WAV file dropped on the window goes to the selected cab first**, even with the Riff Library open. `main.ts`,
  `signalPath.ts`.
- **Practice Tool keys do nothing while a button has the focus.** `practiceTool/workspace.ts`.
- **A riff's other takes cannot be chosen.** `riffLibrary.ts`, `riffLibraryList.ts`.
- **The backing track player always opens full size**, though its minimised state is saved. `jam/player.ts`.
- **There is nowhere to enter a YouTube key**, though another UI has one.

## Tools and settings

- **Rec now does nothing during the looper's count-in**; it works only while waiting for the first note. Checked.
  `core/src/dsp/looper/LooperEngineActions.cpp`, `looper/state.ts`.
- **During a first take of a set number of bars the main button says Play but is ignored** until the last bar.
- **After a Bars take also decides what follows a Free take.** Checked. Same file.
- **A learnt computer key always sets a parameter to half way.** `AutomationKeyboard.cpp`.
- **Nothing warns that two mappings use the same MIDI control or key.**
- **Saved loops cannot be renamed.**
- **The tuner's choices are not remembered.** `tuner.ts`.

## Text that is not translated

Some labels are fixed English: `signalPath/graphRender.ts`, `blendEditor/addModels.ts`, `layoutManager.ts`,
`layoutPicker.ts`, `midiMapping.ts`, `resourcePickerLabel.ts`, `resourceBrowser/resourceRow.ts`,
`resourceBrowser/libraryDetails.ts`, `resourceBrowser/folderTONE3000.ts`, `toneSharingPanel/feed.ts`,
`toneSharingPanel/bindings.ts`, `tone3000BrowserCache.ts`, `tone3000TonePage.ts`, `presets/localDetails.ts`,
`setlistPads/view.ts` and `inputModeHint.ts`.

## UI that nothing opens

Left out of the specification: the TONE3000 API key dialog, the Advanced panel with its log and demo controls, the
custom effect designer, the grouped library view in Settings, clearing all layout rules, the amp and cab power switches,
and theme cycling.
