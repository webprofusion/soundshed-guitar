# UI open questions

Behaviour found while writing the specification that is inconsistent, looks unintended, or differs from what the UI
says. Each needs a decision: change the code, or keep it and leave the specification as it is.

This is not part of the outline. It names code so that each point can be checked. Paths are under `core/ui/ts` unless
they start with another folder. Points marked **checked** were read a second time against the code. Points marked
**seen** were confirmed in the running app (standalone, web UI, Windows). The rest are as first reported from the code.

Remove a point when it is settled, and update the area document if the behaviour changed.

## Could lose the user's work

- **The first visit to the Practice Tool opens the last project**, which can bring its own preset with it. Opening the
  project is checked. `maybeAutoLoadLastPracticeToolProject` in `practiceTool/projectsPanel.ts`.
- **The save dialog drops tags outside the standard set.** Checked. It saves only the lit tag chips.
  `getPresetTagsPickerValue` in `presets/saveModal.ts`.
- **Validate / Clean Up removes fields it does not know**, including the designed input level and the Tone Sharing
  origin. The allowed list is checked. `PRESET_ALLOWED_KEYS` in `presets/validate.ts`.
- **Cancel in the resource picker can empty a slot** that held a file which is not in the library: it puts back the
  resource id with an empty path. Checked. `close` in `resourceBrowser.ts`.
- **Cancel in the blend editor does not undo everything**: a blend made from Tone3000 stays, and so do knob changes made
  with Try. `tone3000BrowserActions.ts`, `resourceBrowser/tone3000BulkImport.ts`.

## Fails without telling the user, or tells them wrongly

- **Community Presets results and errors are written to an element that does not exist**, so a failed download, share or
  delete can look like nothing happened. The missing element is checked. `setUploadStatus` in `toneSharingPanel/dom.ts`.
- **A refused custom module gives no reason.** `core/src/controller/PluginControllerSignalPath.cpp`.
- **A blend import can fail silently.** `blendManager.ts`, `blendArchive.ts`.
- **A saved Multi-Rig whose presets no longer exist still says it loaded.** An error names each missing preset, but the
  mix is left empty and the header still names the earlier preset. Checked. `HandleLoadCompositePresetRequest` in
  `core/src/controller/PluginControllerCustomEffects.cpp`.

## Publishing and licences

- **Files whose licence does not allow passing them on are uploaded** when they came from a provider other than
  Tone3000. Checked: the licence is tested only for providers the app can download from, and Tone3000 is the only one.
  `shouldReferenceRemotely` in `presets/remoteArchiveResources.ts`.
- **A tone's page never shows its licence.** `tone3000TonePageModel.ts`.
- **Publish does not check the Tone Sharing feature switch.** Checked in the publish flow. `openPublishPresetFlow` in
  `presets/actions.ts`.

## Shell and common controls

- **The footer keeps Rec, BPM, Metronome and Click in a plugin.** They are marked as standalone-only, but the rule that
  hides them covers only the header and the main content (checked), so BPM and Click are shown disabled.
  `core/ui/css/base.css`.
- **TAP looks enabled in a plugin but does nothing.** Checked. `handleTapTempo` in `metronome.ts`.
- **Knobs have no fine-drag key.** Shift is a finer drag in IR alignment but a larger step in waveform ranges.
  `knob.ts`, `signalPath/paramsPanel/irAlignmentPanel.ts`, `waveform/rangeSelect.ts`.
- **Demo audio Repeat is not remembered**, though the clip and render rate are. `demoAudio.ts`.
- **Few places show that a dragged file can be dropped.** Only resource slots and the Riff Library are highlighted.
- **Favourites use hearts in some places and stars in others**, and the text mixes Favorite, Fav and Favourites.
- **Transition animations has no effect here**, and its hint names another UI. The hint is seen. `settings/appearance.ts`.
- **Escape closes a menu and the window under it at once.** Seen with a toolbar menu in the resource picker and with
  **Move to** on a preset card. `popupMenu.ts`, `modalEscape.ts`.
- **Several modals leave the keyboard focus behind them** when they open: Global EQ, Preset details, Account, New Riff,
  Backing Track EQ, Metronome, Tuner and the resource picker. Seen. The save dialog, questions and MIDI & Automation do
  take it.
- **Typing a knob's value loses the focus.** Seen. After Enter or Escape it goes to the page, not back to the knob.

## Presets, setlists and pads

- **The list filter resets after New or save** while the folder and search still show the old choice.
  `presets/saveModal.ts`, `presetLibraryStore.ts`.
- **The empty pads text points to a library that has no setlist editor.** `setlistPads/view.ts`.
- **Preset cards and folder rows cannot be reached from the keyboard.** `views.ts`.
- **Previous from a new draft skips the preset that was playing.** Seen.
- **Add bank opens the name for editing but does not put the cursor in it.** Seen.
- **Previous and Next follow the library's filter while the library is closed.** `presets/controls.ts`.
- **Dropping a favourite on Favourites removes it.** `presets/folderControls.ts`.
- **A .presetz file can be picked but not dropped.** `presets/archive.ts`.
- **The doubler's delay is heard only when the control is released.** `controls.ts`.

## Signal chain

- **A double-press on Input or Output opens the FX library to replace it.** Seen. Choosing an effect then changes
  nothing. Space, Delete and a flick had no effect either. Dropping a card on them was not tried. The specification says
  they cannot be moved, replaced, removed or switched off. `isProtectedSignalPathNode` in `signalPath/bypass.ts`, `signalPath.ts`.
- **After an effect is removed, another tile looks selected while its controls are hidden.** Seen. `signalPath.ts`.
- **The chain loses the keyboard focus after Space or an undo.** Seen. The next key does nothing until a tile is
  focused again.
- **Undo can name a setting by its internal key**, such as "Undo IR Cabinet slotBOffset". Seen. `labelFor` in
  `signalPath/historyModel.ts`.
- **Changing an effect's channel mode cannot be undone.** `signalPath/historyModel.ts`.
- **Selecting a card in the docked FX Library does nothing**; it can only be dragged, so there is no keyboard way to add
  from it. `choose` in `fxLibrary/fxBrowser.ts`.
- **Multi-Rig tabs are in slot order but the Mix strips are alphabetical.** `signalPath/mixer.ts`.
- **Only another UI has** a right-click menu on tiles, adding a split from **+**, and MIDI Learn from a scene badge.

## Effect panel

- **The Splitter, Input and Output panels show an On/Off switch**, and a presets button. Seen. `signalPath/paramsPanel/panel.ts`.
- **Toggle and latch MIDI mappings exist only per preset.** `midiMapping.ts`.
- **The empty plugin list says to use the folder button**, but the button is a plus. Seen. `signalPath/hostedPlugins.ts`.
- **The Harmonizer shows both Interval and Semitones** when only one applies. Seen.
- **Division is hidden while Sync is Free in only two effects**: Reverse and Gated Reverb.
- **A custom layout on the IR Cabinet drops the A and B cards.** `signalPath/paramsPanel/panel.ts`.
- **The FX Library ignores layout rules** when it picks a layout to draw. `fxLibrary/fxBrowser.ts`.
- **Guitar to MIDI does not say that it needs a plugin after it** to make a sound.

## Models and IRs

- **The library can be exported but not imported.** Checked: no import for that archive was found in the web UI or the
  engine.
- **A slot inside a composite is not sent on preview or cancel.** `resourceBrowser.ts`.
- **Pedal slots open a picker titled Select Amp Model.**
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
- **Layout thumbnails leave out gradients, size mode and offsets.** `layoutDesigner/layoutStore.ts`.

## Tones and Tone3000

- **Compact density hides the preview banner and its ×**, and the preset selector is hidden with it. Checked.
  `core/ui/css/compact/shell.css`, `toneSharingPanel/preview.ts`.
- **Sorting by name asks Tone3000 for best match.** Checked. `tone3000ResultCards.ts`.
- **Tone3000 result cards show UNKNOWN as the type.** Seen. `tone3000ResultCards.ts`.
- **Popular Captures lists trending tones.** `tone3000Discover.ts`.
- **My Published Presets also lists drafts and rejected presets.** `toneSharingPanel/packEditor.ts`.
- **Ratings and favourites are off on community cards but shown in the details.** `toneSharingPanel/state.ts`.

## Jam and practice

- **A WAV file dropped on the window goes to the selected cab first**, even with the Riff Library open. `main.ts`,
  `signalPath.ts`.
- **Practice Tool keys do nothing while a button has the focus.** `practiceTool/workspace.ts`.
- **A riff's other takes cannot be chosen.** `riffLibrary.ts`, `riffLibraryList.ts`.
- **The Drum (MIDI) pattern has no effect.** The control is seen in New Riff. `core/src/controller/PluginControllerMetronome.cpp`.
- **Searching for backing tracks replaces the Favourites list** while loading or after a failure. `jam/panel.ts`.
- **The Scale Guide has no feature switch of its own.** `jam/state.ts`.
- **The backing track player always opens full size**, though its minimised state is saved. `jam/player.ts`.
- **There is nowhere to enter a YouTube key**, though another UI has one.

## Tools and settings

- **Rec now does nothing during the looper's count-in**; it works only while waiting for the first note. Checked.
  `core/src/dsp/looper/LooperEngineActions.cpp`, `looper/state.ts`.
- **During a first take of a set number of bars the main button says Play but is ignored** until the last bar.
- **After a Bars take also decides what follows a Free take.** Checked. Same file.
- **The Resource Library switch is hidden while Blend Tools is off**, though the two are separate. Checked.
  `settings/features.ts`.
- **A learnt computer key always sets a parameter to half way.** `AutomationKeyboard.cpp`.
- **Nothing warns that two mappings use the same MIDI control or key.**
- **Saved loops cannot be renamed.**
- **The Nominal Operating Level control is switched off, but its hint is still shown.**
- **The tuner's choices are not remembered.** `tuner.ts`.

## Text that is not translated

Some labels are fixed English: `signalPath/graphRender.ts`, `blendEditor/addModels.ts`, `layoutManager.ts`,
`layoutPicker.ts`, `midiMapping.ts`, `resourcePickerLabel.ts`, `resourceBrowser/resourceRow.ts`,
`resourceBrowser/libraryDetails.ts`, `resourceBrowser/folderTone3000.ts`, `toneSharingPanel/feed.ts`,
`toneSharingPanel/bindings.ts`, `tone3000BrowserCache.ts`, `tone3000TonePage.ts`, `presets/localDetails.ts`,
`setlistPads/view.ts` and `inputModeHint.ts`.

## UI that nothing opens

Left out of the specification: the Tone3000 API key dialog, the Advanced panel with its log and demo controls, the
custom effect designer, the grouped library view in Settings, clearing all layout rules, the amp and cab power switches,
and theme cycling.
