# UI deep review, 2026-12-18

Bugs and usability problems in the three UIs (WebView, Nano Q and Rune), aimed at the areas the
[consistency review](ui-consistency-review-2026-12-17.md) listed as not covered: the effect panels
and effect presets, Scale Guide, Pickup Match, DSP diagnostics, publishing, community preview,
TONE3000, setlists and pads, Models & IRs, dialogs, focus and input. Nothing already listed in that
review or in the [Rune and WebView screen review](rune-webview-screen-review-2026-12-14.md) is repeated.

**How it was done.** The code of each UI was read area by area at `085df879`, and each finding was traced
through its callers and, where it depends on a reply, the engine's handler. Items marked ✔ were checked a
second time, by reading the code again for this page. Items marked *P* are plausible but were not traced to
the end. The app was started on macOS with a throwaway profile, but its web view cannot be clicked from
outside, so nothing here was found by running it.

**Paths.** Rune files are in `nano-rune/src/` (UI under `ui/`), Nano Q files in `nanoq/src/ui/`, WebView
files in `core/ui/ts/`, unless a path is given.

**Severity.** **High**: a crash, lost work or a wrong result most users would meet. **Bug**: wrong
behaviour with a narrower trigger. **Use**: works, but is hard or confusing to use. **Nit**: small.

**State of the fixes.** Every item was fixed on the same day, one commit per item or tight group,
except **R11** (IME and dead keys in Rune on macOS), which needs a JUCE `TextInputTarget` on
`RuneUiEditor` and a new Rune text-input ABI, and could not be tested here. Each commit names its
item. The checks that ran: `npm run verify` (WebView), `cargo test` (Rune), the `nanoq/build/Release`
build, `MissingModelsClientTests` and `Tone3000ResourceWorkflowTests`, and a compile of
`RuneUiEditor.cpp`. None of the fixes has been tried in the running app, and the changed C++ was not
put through `tools/format-cpp.mjs`, since its pinned clang-format and uncrustify were not installed.

## The short version

- **Two crashes**: Rune's multiband panel panics on its first frame (R1), and Nano Q's resource browser
  can use freed memory after it closes (N2, N3).
- **Publishing can run twice in all three UIs** (W5, N1, R20): the busy flag is set only after two
  network round trips, so a double-click uploads twice.
- **Previewing a community tone is fragile in WebView and Rune**: it drops unsaved edits, survives
  another preset being loaded, and a failed second preview strands the user (W1–W3, R21).
- **Async replies are applied to whatever is showing now**, not what they were asked for: Community
  sections, TONE3000 searches, IR matches and audio search (R18, R19, N5, N13, W-P1).
- **Rune on macOS swallows every key**, including Cmd+Q, and in a DAW, Space (R7).
- **Nano Q lists jump back to the top** after almost any change (N10, N11).
- **Dialog stacking**: Escape, focus and engine alerts don't respect which dialog is on top, in all
  three UIs (W9, W14, W15, N16, N17, N19, R8).

Suggested order: the crashes and lost work first (R1, R7, R12, R16, N2, N3, N9, W1, W4). Then the shared
patterns, each fixed once per UI: the publish busy flag, stale async replies, the preview state. Then
the rest.

## Patterns that recur across UIs

| Pattern | WebView | Nano Q | Rune | Fix in each |
|---|---|---|---|---|
| Publish can be pressed twice before it reports busy | W5 | N1 | R20 | Set busy and disable the button as the first thing the click does |
| A preview replaces the preset without the unsaved-changes guard, and its state outlives it | W1, W2, W3 | – | R21 | Guard the first preview; clear the preview when any other preset loads; on failure keep the way back |
| A reply lands on a list or node it was not asked for | W-P1 | N5, N13 | R18, R19, R21 | A request key or sequence per request; drop replies that don't match the current one |
| Escape, focus or a late alert acts on the wrong layer | W9, W14, W15 | N16, N17, N19 | R8 | Close and refocus by z-order; queue engine alerts behind an open confirm |

## WebView

| # | Sev | Where | What happens | Fix |
|---|---|---|---|---|
| W1 ✔ | High | `toneSharingPanel/preview.ts:85-89, 62-70` | Previewing a community preset replaces an edited preset without asking. Stopping the preview reloads the saved copy, so the edits are gone. | Run the library's unsaved-changes guard before the first preview |
| W2 | Bug | `toneSharingPanel/preview.ts` | The preview's state is cleared only by its own × or a failure. After the user loads another preset (library, pad, MIDI), "Previewing X" stays up, and × then reloads the preset from before the preview over the one they picked. | Clear `previewState` and the indicator when any other preset loads |
| W3 | Bug | `toneSharingPanel/preview.ts:160-175` | When a second preview fails, `priorPresetId` is set to null and the indicator hidden, while the first preview is still playing. The original preset can no longer be restored. | On failure, go back to the first preview's state |
| W4 | High | `toneSharingPanel/publish.ts:64, 153`; `presets/actions.ts:36` | Publish uploads `presetCache`, which holds the preset as last loaded, so unsaved edits are left out without warning. | Ask to save first when the preset is dirty |
| W5 | Bug | `toneSharingPanel/publish.ts:146, 195-224` | `publishItemInFlight` is set only after the consent check and the item list return; a double-click starts two uploads. | Set the flag and disable the button at the top of `uploadAndPublishItem` |
| W6 | Bug | `performancePads.ts:645-656`; `signalPath.ts:955` | Delete on a focused chain node removes the effect, then also asks "Clear pad assignment?", because the pads' document handler ignores `defaultPrevented`. | Return early on `event.defaultPrevented`, or act only when focus is in `#panel-performance` |
| W7 | Use | `performancePads.ts:509-559, 607-643` | A pad's save button is announced as "Save current preset to pad N" but works only by long-press; Enter and Space do nothing. | Assign after a confirm on keyboard activation |
| W8 | Nit | `performancePads.ts:173` | The bank name field in Performance ignores Enter and Escape and isn't focused when editing starts. The Tones setlist builder handles both. | Copy `tonesPanel/setlistBuilder.ts:233-246` |
| W9 | Use | `signalPath/effectPresets.ts:187-198` | The effect presets flyout closes on any click inside its own Overwrite or Delete confirm, and the first Escape closes the flyout, leaving the confirm open. | Ignore events inside `#dialog-modal`; do nothing while `isDialogOpen()` |
| W10 | Use | `blendEditor.ts:147-151, ~218` | Escape, Cancel or a backdrop click in the blend editor drops every table edit without asking. | Compare with `original` and confirm |
| W11 | Nit | `signalPath/paramsPanel/irAlignmentPanel.ts:595-598` | Clearing the IR B offset field and tabbing away moves IR B to 0 ms. The Graphic EQ puts the old value back instead. | Restore `offsetOf(node)` when the value isn't finite |
| W12 | Use | `multibandPlot.ts:55, 91-102` | Crossover lines can be grabbed only within ±6 px, whatever the pointer; on an iPad they are close to unusable. | A 16–20 px grab distance for `pointerType === "touch"` |
| W13 | Bug | `views.ts:746, 776-780`; `dspNodeTable.ts:256` | DSP diagnostics holds peaks by node id alone. Every chain has `__input__` and `__output__`, and Multi-Rig slots repeat ids, so those rows all show the loudest of them. Nano Q keys by scope and id. | Key the hold as `nodeDspPerformanceKey` does |
| W14 | Nit | `scaleGuide/panel.ts:328-341` | ← and → step the Scale Guide progression behind an open modal (the tuner, say). | Return early on `hasOpenModal()` |
| W15 | Use | `dialogs.ts:84-89`; `ui-components/modals/*` | Alerts and confirms don't take focus, so Enter doesn't answer them and focus stays on the page behind. 18 of 24 modal templates have no `role="dialog"` or `aria-modal`. | Focus the safe button; add the roles; trap focus |
| W16 | Nit | `tonesPanel/models/actions.ts:192` | One word of the tags notification, "removed", is typed in English. | `tr(...)` |
| W-P1 *P* | Bug | `signalPath/paramsPanel/irSlotList.ts:152-168` | Assigning a TONE3000 IR waits for a download, then sends `updateNodeResource` with no preset id; a preset switched meanwhile may get the IR. | Send the preset id, or drop the reply if the preset changed |
| W-P2 *P* | Bug | `gateLearnPanel.ts:48` | Gate learn on a preset gate with no draft id sends `presetId: ""`; the reply's key may then never match, leaving "Listening…". | Send the active id |

## Nano Q

| # | Sev | Where | What happens | Fix |
|---|---|---|---|---|
| N1 | High | `library/TonesPublish.cpp:533, 581-808` | `busy` is set only inside `runUpload`, after two round trips. A double-click uploads twice. Cancel or Esc in that time doesn't stop the upload, and when it finishes `CloseOverlay()` closes whatever dialog is open by then. | Busy at the start of the click; a `cancelled` flag checked in each callback |
| N2 ✔ | High | `library/ResourceBrowser.cpp:491, 703, 758, 1111` | TONE3000 search, audition, import and Import All callbacks capture a raw `Browser*`. The browser's only owner is the close handler (`:2064`), so a reply after the dialog closes uses freed memory. | Capture `b->self` and lock it, as `:929` already does |
| N3 | Bug | `library/ResourceBrowserLibraryList.cpp:304`; `ResourceMenus.cpp:919`; `ResourceBrowserLibrary.cpp:2114` | "Identify on Tone3000" and "Look up" check only the Shell's `mAlive`, then call into a `PickerLibraryPane` freed when the dialog closed. | `weak_from_this()` guards |
| N4 | Bug (other languages) | `effects/EqDialog.cpp:131` | The Shelf/Bell parameter key is built from the translated `effects.shape` string. In English it happens to be right; in any other language (the test one too) Shelf/Bell does nothing. ✔ | `band + "Shape"`, as `EqPlot.cpp:42` does, and drop the key from `en.json` |
| N5 *P* | Bug | `effects/EqPlot.cpp:720-738` | A Simple Cab "Match an IR" result (up to 20 s) can land on another preset's cab with the same node id after a preset switch. | Drop the reply if `activePresetId` changed |
| N6 | Bug | `effects/LiveSections.cpp:452-498` | The Signal Analyzer works out its height for the full width but, since c896be31, gets the narrow one; its tiles wrap and the spectrum draws below the panel. | Pass the real width, or put it back in `wideSection` |
| N7 | Use | `effects/IrAlignment.cpp:1118, 1146` | After one failed or timed-out analysis, that IR pair shows the error and Auto Align stays off for the rest of the session. | Retry on the next rebuild; clear `lastQuery` on failure |
| N8 | Use | `effects/EffectPage.cpp:2912-2958` | The effect presets menu doesn't mark the loaded preset, and Save and Delete give no feedback. | Mark it; toast as WebView does |
| N9 ✔ | High | `library/TonesLocal.cpp:551-563` | `mLoadingPresetId` is set before the unsaved-changes question. Cancel leaves that Your Presets card dimmed on "Loading…" until another preset loads. | Set it inside the proceed lambda |
| N10 | Use | `effects/NodeControls.cpp:1139` | The IR list jumps to the top after A/B on a lower row or a slot's prev/next. | `KeptVScroll`, position kept per node |
| N11 | Use | `library/TonesPage.cpp:806`; `TonesTone3000.cpp:1397`; `TonesLocal.cpp:846`; `TonePreview.cpp:434` | Load More, Preview, Install, a heart, a rating or each finished import scrolls the list back to the top; Load More loses the place exactly where new rows land. | `KeptVScroll` |
| N12 | Bug | `library/TonesTone3000.cpp:741-760`; `TonesTonePage.cpp:651-666` | "Importing 2/5…" never finishes and Import stays disabled when a model was already importing, because `ToneService::ImportTone3000` returns without a callback (`ToneService.cpp:1356`). | Count those as done |
| N13 | Bug | `library/Tone3000AudioPanel.cpp:668-675, 718-730` | After "Search by audio file" or Change file, the previous results come back under the new mode or file; filter changes made while busy are dropped. | Bump `requestSeq` and clear results in both paths |
| N14 | Bug | `library/TonesPage.cpp:894-904` | Signing in from My Content leaves "Nothing published yet"; the lists aren't fetched. | `LoadTones(false)` after sign-in and sign-out |
| N15 | Use | `library/TonesPage.cpp:672-676` | A failed Next on Packs shows "Page 3" over page 2's packs. | Change the page number on success |
| N16 | Bug | `dialogs/Dialogs.cpp:206-219`; `core/src/uiclient/ToneService.cpp:61-68` | The engine-started "missing models" offer stacks over the user's dialog; its Download runs `CloseOverlay`, closing the user's dialog too and losing what they typed. | `DismissOverlay` for confirms that aren't the dialog's own |
| N17 | Bug | `dialogs/Dialogs.cpp:37-47` | An engine alert arriving while a confirm is open over a dialog closes both, and the confirm's choice never runs. | Queue alerts, or keep a stack |
| N18 | Bug | `dialogs/FilePicker.cpp:445-451, 505-530, 595-602` | In the in-app Save picker (Linux and kiosk), Replace stays armed after changing folder, overwriting a same-named file there without warning. Enter in the name box does nothing. | Reset on navigation; add `on_enter` |
| N19 | Use | `dialogs/Dialogs.cpp:266`; `input/KeyRouter.h:393` | After choosing from a drop-down inside a dialog, focus jumps to the dialog's first text box. | Refocus the opener in `CloseDropdown` |
| N20 | Use | `shell/Shell.cpp:384` | Tooltips never show in drop-downs or dialogs, including those that explain disabled items. | Let the top layer's router draw them |
| N21 | Use | `widgets/Widgets.cpp:1104-1156` | Toasts are a fixed 480 px, one line, ellipsised; long errors and paths can't be read. | Wrap the detail to 2–3 lines |
| N22 *P* | Bug | `effects/GateLearn.cpp:325-351` | A Learn that finished while the editor was closed sets Threshold later, when the gate is next opened, over any manual change. | Apply the result in the status handler |
| N23 *P* | Use | `performance/PadsView.cpp:117-136` | After a refused Add bank, the next bank stepped to opens in the rename editor. | Send an id on `createSetlist` and match it |
| N24 *P* | Bug | `input/Keys.cpp:133`; `widgets/VirtualList.h:90`; `input/AccessBridge.cpp:296` | Esc closes the file picker under an alert; two rebuilds without a layout drop a list's scroll position; a screen reader's `SetValue` doesn't fire `on_text`. | Each needs a check at runtime |
| N25 | Nit | `jam/ScaleGuidePage.cpp:222` | A progression name over 40 bytes is cut in the middle of a UTF-8 character. | Cut on a character boundary and limit the box |

## Rune

| # | Sev | Where | What happens | Fix |
|---|---|---|---|---|
| R1 ✔ | High | `ui/custom_effects.rs:1692, 1765` | Selecting a Multiband Compressor or Distortion panics the view: `multiband_bands[i]` for `i` in 0..4 before any telemetry has filled the list (`model_ext.rs:2208`), or when a reply has fewer than four valid bands. | `.get(i)` with a default |
| R2 | Bug | `protocol_ext.rs:710` | When the engine can't analyse an IR pair, the alignment panel keeps the old pair's waveforms, shows "Match 0%" with no error, and Auto-Align sets 0 ms. | On `error`, clear the plot, show it, disable Auto-Align |
| R3 | Use | `ui/custom_effects.rs:381` | Typing "1" in the IR blend field (shown as a percent) sets 100 % IR B. | Always read it as a percent |
| R4 | Nit | `ui/plots.rs:620-629` | Mouse wheel on an EQ handle can't take Q below 0.4 or back up from it: 0.4 × 1.12 rounds to 0.4. | Round to 0.01 |
| R5 | Use | `ui/effect_panel.rs:2703, 2875` | The effect presets flyout has no empty state; in short windows its Save row can fall off-screen (*P*). | An empty row; open above when there's no room |
| R6 | Bug | `protocol_ext.rs:569-607`; `ui/custom_effects.rs:1861` | With two Signal Analyzers (say in two rigs), the readouts flicker between them and the spectrum mixes both. Before the first frame Peak reads 0.0 dBFS. | State per node id; "—" until data arrives |
| R7 ✔ | High | `juce/source/RuneUiEditor.cpp:1557`; `lib.rs:415` | `keyPressed` always returns `true`. On macOS, Cmd+Q, Cmd+H, Cmd+W and Cmd+\` do nothing while Rune has focus, which it takes on every click. In a DAW, Space never reaches the host and bypasses the selected effect instead. | Have `rune_ui_key` say whether it used the key and return that |
| R8 | Use | `lib.rs:297` | Escape closes every open layer at once: Details opened from the chooser closes the chooser too. | Close the top layer only |
| R9 | Use | `lib.rs:203`; `ui/shell.rs:1116, 1194` | Command palette: Down has no limit, so Up seems dead after over-pressing; typing doesn't reset the selection, so Enter runs an old row; the highlighted row isn't scrolled into view. | Clamp, reset to 0 on edit, scroll to it |
| R10 | Use | `ui/widgets.rs:590, 772` | Every wheel event moves a knob or slider 1 %, whatever its size; a macOS trackpad swipe (many small events) sweeps the whole range (*P*). | Scale by `wheel.dy` and read the value from state |
| R11 *P* (not fixed) | Bug | `juce/source/RuneUiSurface_mac.mm` | No `TextInputTarget`, so IME and dead-key input (é, ü, CJK) probably never reach Rune's text fields on macOS. | Check when the macOS build first runs |
| R12 ✔ | High | `ui/tones.rs:3530` | Browsing a watch folder in the Library shows no breadcrumbs, subfolder buttons or tag chips: they are all in `lib_tag_bar`, shown only when `resource_tag_facets` is filled, which only Manage Tags does. | Gate only the Manage Tags card |
| R13 | Bug | `ui/tones.rs:3337-3425` | Library Edit Name & Tags saves a category typed for a different row: `tones_lib_edit_category` isn't set from the row. | Seed it when Edit opens |
| R14 | Bug | `ui/tones.rs:3829-3866` | Publish's "Add to pack" does nothing: `ts_publish_pack_id` is never sent, or reset between opens. | Send it |
| R15 | Bug | `protocol_ext.rs:3719` | Double-clicking a TONE3000 Favourite leaves the heart opposite to the server: every reply flips it. | Set it from the reply; disable while pending |
| R16 ✔ | High | `ui/jam.rs:1394-1410` | Clicking a chord heard in Listen opens the wrong one: "Am" opens A major, because Rune sends `minor`/`major` where the engine's ids are `m`/`maj`; and "F♯m" opens F, because it tests for ASCII `#`. | Use the reply's chord id and root |
| R17 | Bug | `ui/jam.rs:1497`; `protocol_ext.rs:1531, 1591`; `ui/jam.rs:1173-1199` | The Chord Builder turns a dim chord into an unparseable `viiim`; the progression strip and chord box stay after changing mode; the chord box draws some dots a fret low, has no muted-string X, and ignores capo, left-handed and 7-string. | Each as described |
| R18 | Bug | `protocol_ext.rs:3438-3460` | Switching Community sections while a fetch is in flight fills one with another's list (Installed with the public feed). | Drop replies whose key is stale |
| R19 | Bug | `protocol_ext.rs:3794-3818`; `tones_t3k.rs:266` | TONE3000 Search shows Favourites (it fetches only when the shared list is empty), and a slow older search overwrites a newer one. | A list per mode; match replies to the latest key |
| R20 | Use | `ui/tones.rs:3899` | Publish Now stays enabled after "Published successfully"; pressing it again makes a duplicate. | Disable after success |
| R21 | Bug | `protocol_ext.rs:1886, 2795` | A community preview can start after Stop was pressed, and a failed preview leaves the earlier preview loaded with no way back. | Check the reply's `itemId`; keep `prior_preset_before_preview` on failure |
| R22 | Bug | `ui/setlist.rs:558-603` | Changing bank (▲▼ or MIDI) while renaming one saves the name onto the new bank. | Tie the editor to a bank id |
| R23 | Bug | `ui/setlist.rs:422-428` | In Effects pads, assigning one pad empties every auto-filled one: `entry().or_default()` skips the defaults. | Seed the defaults first |
| R24 | Bug | `ui/setlist.rs:768-778` | In the Setlist Builder, dropping a pad past the last filled one says "Moved" but saves nothing: the engine refuses `to >= size`. | Clamp to the last slot, or wait for the reply |

## Not covered

- **Anything that only shows when running**: layout at small sizes and high zoom, spacing, focus order and
  speed. The macOS app was started, but its web view can't be driven from outside it (`tools/agent-ui-debug`
  needs WebView2, so Windows), and Nano Q and Rune draw into a canvas.
- **WebView**: Simple Cab, the parametric EQ drag, the spatial panner, the Tone Sharing pack editor, the
  TONE3000 tone page, the resource browser's virtual list, the layout designer, touch long-press.
- **Nano Q**: the Practice Tool, the pack editor, chain drag and drop and touch.
- **Rune**: compact against wide overflow, lists keeping their scroll, riffs and Practice beyond the known
  items, TONE3000 By Audio, the community detail body, touch and the Linux surface.
- **Looper and riffs** in all three, since they were worked on the day before.
