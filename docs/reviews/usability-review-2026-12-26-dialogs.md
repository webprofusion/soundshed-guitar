# Usability review of dialogs and flyouts, 2026-12-26

The second and third levels of the app: what opens from a button, a menu or another dialog. It follows the
[main-screen review of 2026-12-25](usability-review-2026-12-25.md). The aim is the same: refine, merge or remove.
No new features are proposed.

**How it was done.** The standalone web UI (2.0.0, `c3978abd`) was run on Windows with a separate, empty profile.
The dialogs, flyouts and menus below were opened, used and closed at 1200×901. Four dialogs and the looper strip were also
looked at in 900×560 and 390×780. Causes were then looked up in the code.

- **Seen**: happened in the running app. **Code**: read, not run.
- **Size**: **S** up to half a day, **M** a few days, **L** more. Sizes are for one UI unless the fix is in shared text or the engine.
- Rune and Nano Q were not run. Where the code shows that they share a fault or are free of it, the item says so.
- Nothing was changed in the app during the review.

## Status: implemented

Every item below was implemented on 2026-12-26 in the web UI, Rune and Nano Q, with the engine and shared text they need. The
text of the review is left as it was written, so it describes the app *before* the change.

Where a UI differs from the item:

- **F6** does not apply to Nano Q, which has no "Create blend" from models and no blend editor.
- **Input level profiles** are chosen only in the control bar flyout, no longer in Settings.
- **Factory blends** keep Edit, because it makes a copy.
- **Looper layers and MIDI mappings** are still removed without a question.

Looked at in use: the web UI at 1280×860, 900×560 and 390×780, Rune at 1280, 900 and 390 wide, and Nano Q at 1280 to its minimum
of 640 wide. Not looked at: step 2 of signing in (the emailed code), publishing, a really recorded riff in Nano Q, and any of the
three inside a DAW.

## The short version

1. **Eight faults to fix first.** Two lose what the player typed, two offer an action that then fails, and one can boost
   the input by 24 dB. Most are small.
2. **The dialogs do not share one behaviour.** Escape has four different results, and focus goes missing in most of them.
   One shared open/close routine would settle it.
3. **Several dialogs show their workings.** The save dialog has raw JSON, the riff recorder asks for a "pattern id", and the MIDI
   target list has 820 entries.
4. **The good patterns are already here.** The shared question dialog, the Rec menu and the Input mode flyout are clear and
   friendly. Most of this review is about bringing the rest up to them.

## 1. Faults

**F1. Escape in the model picker closes too much.** Seen.
With the picker's **Edit** open, Escape throws away the typed name, closes the picker as well and drops the choice of model.
With one of its menus open, Escape closes the picker and leaves the menu floating over Play.
`modalEscape.ts` treats a key pressed outside the `.modal` element as meant for the modal, and both the menus and the Edit popover
are outside it. Escape should close only the top layer. This is worse than the entry in [open questions](../ui-spec/open-questions.md), which says both close. Size S.

**F2. Escape in Edit Riff loses the changes without asking.** Seen. A new title was gone after one key press. The layout designer asks
"Save the changes first?" in the same situation, and the blend editor does too (Code). Use the same question here. Size S.

**F3. New Riff opens on a take that is already saved.** Seen, after importing a riff and saving it. The dialog offered the same four seconds as a new recording,
titled "riff-2", over a solid yellow block instead of a waveform. **Save Take** then closed the dialog and said "No completed take to save".
Clear the take once it is saved. Whether it also happens after a recorded take was not checked. Size S.

**F4. Input training accepts silence.** Seen and Code. With no guitar signal it measured about −83 dBFS of noise and offered **+24.0 dB**.
Once a profile name is typed, nothing stops the save: the web dialog and the engine only check that a peak exists
(`inputCalibration.ts:262`, `HandleSaveInputLevellingProfile`). The next real note would then be boosted by 24 dB. Refuse anything below about −50 dBFS in the engine, which
covers all three UIs, and say "No signal yet. Play your hardest chord." Size S.

**F5. Factory models can be "edited", but nothing changes.** Seen. **Edit…** takes a new name, Save closes and a message says "Added to the library", with the
old name. `isBuiltInProvider` knows `built-in`, `builtin` and `factory`, but the pack's models come from `factory-archives`.
Hide Edit for them, or let the player's own name and tags be stored beside them. Size S to hide.

**F6. Create blend ignores the filter.** Seen. With the picker showing 7 pedals, **Create blend** made a blend of all 17 models, amps included, which opened with
two red warnings about missing Gain and Drive values. Blend what is on screen, and put the count on the button: **Blend these 7**. Size S.

**F7. "Edit preset details" opens "Overwrite Preset".** Seen. The title and the button both say **Overwrite Preset**, which sounds like a loss of work.
It also saves any unsaved sound changes, without saying so (Code, `saveModal.ts:209-218`). Call it **Edit details** with a **Save** button, and save only the details.
Rune shares the wording. Nano Q already has the right title. Size S for the words, M to save only the details.

**F8. The sign-in dialog does not say why it opened.** Seen. **Publish to Tone Sharing**, when signed out, opens a dialog called "Account" that says "Signed out".
The code box is shown before any code has been sent, the cursor is not in the Email box, and **Send Code** is not highlighted as the main button.
Use two steps: "Sign in to publish. We'll email you a code." with only the email, then the code. After signing in, carry on to Publish. Size M.

## 2. One behaviour for every dialog

**B1. Escape.** Seen. It has four results today:

| Result | Where |
|---|---|
| Closes, nothing to lose | EQ, tuner, metronome, preset details, tag manager |
| Asks about unsaved work | layout designer, blend editor (Code) |
| Loses unsaved work | Edit Riff, Edit in the picker |
| Does nothing | New Riff |

Rule to adopt: Escape does what **Cancel** does, closes only the top layer, and asks if something would be lost. New Riff can follow it too, because its Cancel already asks. Size M, together with B2.

**B2. Focus.** Seen. The preset details and Account dialogs leave the focus on the page behind, so a keyboard user types into the wrong place.
After closing the MIDI, metronome, riff and preset dialogs, it goes to the page rather than to the button that opened them. `dialogs.ts` already does this correctly.
Move its open, trap and restore code into one helper that every modal uses. Size M.

**B3. Headers.** Seen. The tuner, EQ, metronome, pack view and ordinary dialogs use four header styles. The metronome has square corners inside a rounded frame and a
"STANDALONE" tag. Use the ordinary header everywhere. 18 of the 25 dialogs in `index.html` give the × no spoken name (Code). Size S.

**B4. One main button.** Seen. Edit Riff shows three orange buttons: **Use Active**, **Metronome…** and **Save Changes**. Only the last should be. The same rule makes
**Send Code** orange (F8). Size S.

**B5. Say problems beside the field.** Seen. An empty preset name leaves the dialog open with no message at the field. New folder also opens with an empty box and **Create** enabled.
Disable the button while the name is empty, or put the message under the box. Size S.

**B6. Questions before deleting.** Seen. Deleting a riff says "This cannot be undone." Deleting a preset says only "Are you sure…?", and removing a scene uses a third form.
Use the riff's: *Delete "Name"? This cannot be undone.* Size S.

**B7. Menus.** Seen. 70 English texts end in "..." and 192 in "…". Capitals vary inside one menu ("Rename folder", "Create Pack…", "New folder inside..."). **In use** and
**Stored by the app: 6.4 MB** are listed like commands. The preset **⋯** menu can start with a loose divider line. Use "…", sentence case, and put facts in a caption. Size S, mostly in `strings/en.json`.

**B8. Small text and targets.** Seen. Popovers mostly use 10 to 11 px text, and the tuner goes down to 8 px. The tuner's pitch buttons are 24×13 px, the × on status tiles 11×11, and the
rating stars 12×14. Set a floor of 11 px for text and 24 px for anything pressed. Size M.

## 3. Dialog by dialog

### Presets

**D1. Save dialog: remove the workshop.** Seen. **More** shows the raw input peak, "Designed Peak", "Apply Current", the preset's JSON, **Validate** and **Clean Up**.
A player needs none of it to save a sound. Keep name, folder, tags, and description. Move the rest behind a developer setting. Size S.

**D2. Save As: suggest a new name.** Seen. It offers the original's own name, so pressing Enter makes two presets with the same name. Suggest "Name 2", selected. Size S.

**D3. Trim the ⋯ menu.** Seen. "Back to previous preset" and "Forward to next preset" read like the arrows beside the name but step through the presets played before.
Remove both, and hide **Delete preset** on a preset that was never saved. Size S.

**D4. Say one name for sharing.** Seen. The menu says **Publish to Tone Sharing**, but the page is **Community Presets**. "Tone Sharing" is in 38 texts, "Community Presets" in 2. Use
**Publish to Community**. In the same pass, choose one spelling of TONE3000: the app has three, and the picker's tab says "Tone 3000". Size S.

**D5. Multi-Rig tab.** Seen. With no Multi-Rigs it still shows preset tags and "Search presets…". Show one line on what a Multi-Rig is, and a button to make one. Size S.

### Model picker

**D6. Show the part of the name that differs.** Seen. Names are "Pack - Model", cut at the end, so three different models look identical. Under a pack heading, drop the pack's name from
the rows. "by factory-archives" is repeated on every row and means nothing to a player: leave it out for factory content. Size S.

**D7. Fewer controls per row.** Seen. Each row has play, heart, info and ⋯. Keep play and the heart, and move info into ⋯. Title the picker by slot: a pedal slot opens
"Select Amp Model" today. Details show a full disk path: put it behind **Show in folder**. Size S.

**D8. Tag manager with no tags.** Seen. It says `No tags match "".` beside a **Clear Filters** button. Say "No tags yet. Add one from a model's Edit." Rune already handles this. Size S.

**D9. Refused deletes.** Seen. Pressing **Delete…** on a model in use does nothing except show a message, which covers part of the selection bar. Name the presets that use it, and offer to show them. Size S.

### Riffs, looper and practice

**D10. New Riff: drop the Advanced tab.** Seen. It asks for a "pattern id" such as `rock_4_4_01` and a beat pattern typed as `HLLL`. The metronome dialog already sets the beat by clicking,
and follows the same tempo. Keep tempo, count-in and a click switch on one page, with a link to the metronome. "↩ Metro" becomes **Use metronome tempo**. Size M.

**D11. One riff form.** Seen. New Riff takes categories and tags as typed text, while Edit Riff uses chips. An imported file is saved with a button called **Save Take**. In Edit Riff the tempo box
falls on a line of its own, above its label. Use the Edit Riff form for all three, titled **New riff**, **Import riff** and **Edit riff**. Size M.

**D12. Looper strip: hide what cannot be used yet.** Seen. With an empty loop there are about 16 text buttons on two rows. Compact mode shows REC, Stop, Undo, Layers and ⋯, and is much clearer.
Use that at every size, and move Save, Export, Loops and the modes into ⋯ until there is a layer. In **Options**, memory limit and timing offset belong in Settings. "Press / Armed" would read better as
**Start: on press / when I play**. Size M.

**D13. Practice Tool.** Seen. An empty project shows Delete, Project name, Preset and Save before there is a track, and the drop hint is crossed by the waveform's centre line. Show only the drop area until a file is loaded.
**Mix** opens a popover that opens the EQ in a separate dialog: put an **EQ** button beside Mix. Size S.

### Sound tools

**D14. EQ.** Seen and Code. The switch says **ENABLED** when it is off. The plot is labelled ±12 dB but is drawn to ±18 (`eqCurve.ts:194`). The backing track's EQ has a Reset, the global one does not.
Label the switch **On/Off**, correct the scale, and give both a Reset. Size S.

**D15. Tuner.** Seen. "440.0" has no name or unit, and with no signal there are four bare dashes. Write **A4 = 440.0 Hz** and "Play a string". Size S.

**D16. Metronome.** Seen. Volume is at the far left, Pan and Play at the far right. Put Play in the centre by the tempo, with the rest below. Size S.

**D17. Noise gate flyout.** Seen. About ten controls, with Advanced always open. Show **Learn** and **Threshold**, and close the rest under **More**. Show **Swell** only in that mode: in Gate it does nothing (Code). Size S.

**D18. Input levelling.** Seen. "No active levelling" sits above "No levelling / ACTIVE", and a sentence is cut off mid-line. The same thing is called levelling, training, profile, trim and calibration.
Use **Input level** for the feature and **Measure** for the action. Size S.

**D19. MIDI targets.** Seen. **Add mapping** opens one list of **820** targets: about 30 for the app and presets, and the rest every control of every effect type, whether or not the preset uses it. Start with the chain on screen and the global controls, with a search box and **All effects** at the end.
"Bank Up" and "Setlist Preset 1" should use the word *pads*. Escape while it is listening should stop listening, not close the dialog. Size M.

**D20. MIDI Learn in the knob menu.** Seen. "MIDI Learn…" and "MIDI Learn for this preset…" do not say how they differ. Use **MIDI Learn (all presets)…** and **MIDI Learn (this preset)…**. Size S.

**D21. Status popovers.** Seen. They say "-120.0 dBFS" where the meters say "−∞ dB", and the tiles cover part of the Model box. Show −∞, show each × only on hover or keyboard focus, and keep the tiles inside the header. Size S.

**D22. Add Effect.** Seen. **Favourites 0** and **Recent 0** come first, and each item repeats the name of the category it is under. Hide empty groups and drop the repeat. Size S.

### Settings

**D23. Put sound settings under sound.** Seen. The output limiter, mono level and model calibration are in **DSP Performance > Levels & Switching**, where a player would not look. Move them to **Audio & MIDI**, and call the rest **Performance**. "Target
level when auto levelling signal chain elements." describes a control that is no longer there: delete it. Show the limiter switch above its ceiling. Size S.

**D24. Diagnostics last.** Seen. DSP Performance opens on eight signal readings, ahead of the settings people can change. Make **Processing** the first tab. Size S.

## Leave as they are

- **The shared question dialog.** It names the thing and the actions ("Save the changes to My layout first?" with Cancel, Don't save, Save).
- **The Rec menu and the Input mode flyout.** A picture, a name and one plain line each. The best pattern in the app for a choice.
- **The theme flyout**, apart from "native GPU UI instead of WebView", which needs plain words.
- **Preset details**, apart from the focus (B2).
- **The selection bar in Models & IRs**, the bulk tag and category dialogs, and the layout designer.
- **Fit in small windows.** The EQ, MIDI, save and New Riff dialogs and the looper strip stayed inside the window at 900×560 and 390×780.

## Suggested order

1. **Before 2.0:** F1 to F7 (only the words for F7), then D1, D2, D8 and D14. All small, and they remove the lost work, the failed actions and the wrong statements.
2. **Next:** B1 and B2 as one piece of work, then F8 and B3 to B7.
3. **Then the clearer dialogs:** D10 to D12 together, D19, and D6 with D7.
4. **The rest** can go in as each dialog is next touched.

## Decided

- **F5:** only a player's own models can be renamed and tagged. Factory models have no Edit.
- **D1:** the JSON tools stay for development, and show only while the diagnostics setting is on.
- **D3:** Back and Forward are gone from the menu, and Delete shows only for a preset of your own that has been saved.
- **D4:** the public name is Community, and TONE3000 has one spelling.
- **D12:** the compact looper strip is used at every size.

## Not covered

- Rune and Nano Q in use, a plugin in a DAW, macOS, Linux and real touch screens.
- The model picker in a small window: the script did not manage to open it there.
- Everything behind sign-in: the publish form, terms, creating a pack, profile editing. Signing in was not attempted.
- The composite and custom effect designers, AI Tone Builder, IR alignment, the Multi-Rig save dialog and the update dialog. The blend editor was opened but not worked through.
- The looper with layers, and the Practice Tool with a track, tab or saved project.
- With "No input" chosen the app still read about −83 dBFS. Why was not found.
- Real players. The order is a judgement from one careful walk.
