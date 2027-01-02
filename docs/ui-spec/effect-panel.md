# Effect panel

The view of the effect selected in the chain: who it is, whether it is on, its controls and its displays.

- **Opens from**: selecting an effect in the chain. See [signal-chain.md](signal-chain.md).
- **Rules**:
  - One effect is shown at a time.
  - Ordinary effects are not listed in this document. Their parameters, groups, ranges and defaults come from the
    effect catalogue, and [Standard controls](#standard-controls) says how a panel is made from it.
  - An effect has its own entry here only when it has a display, a control or a rule of its own.
- **See also**: [common-controls.md](common-controls.md), [designers.md](designers.md), [resources.md](resources.md).

## Panel shell

The parts every effect's panel has, whatever the effect.

- **Rules**:
  - From top to bottom: header, any warning note, the model or IR slot, the effect's own display, its controls.
  - The panel's background tint follows the effect's category. The user's own background picture, when one is set,
    shows behind it.
  - A change made elsewhere (engine, MIDI, host automation, a scene or preset change) shows on the panel at once.
  - A control the user is holding keeps the user's value until it is let go.
  - A bypassed effect's panel is dimmed. Its controls still work.

### No effect selected

What the panel shows while no effect is selected.

- **Shows**: the title **No Effect Selected** and the text **Pick an effect in the signal chain above to see its
  display and controls.**

### Header

The line at the top that names the effect and holds the actions that apply to all of it.

- **Shows**:
  - Status light: lit while the effect is on.
  - The effect's name.
  - Category and effect type, such as "Amp · Neural Amp (NAM)".
  - Architecture of the loaded model (such as A1 or A2), for effects that play one model.
  - Level meter, and the DSP status figures when open.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Rename** (pencil) | Renames the effect | Not on Input or Output |
| Level meter | Shows the output peak; pressing it opens or closes DSP status | -48 to 0 dBFS |
| DSP status button | Opens or closes DSP status | Closed |
| **Edit Composite** | Opens the composite's inner chain for editing | Composites, with Composite Effects switched on |
| **Presets** | Opens the effect's presets | Every effect with at least one parameter. Not on Input or Output |
| **Calibrated** | Marks a calibrated model; not a button | Shown when it applies |
| Channels | How the effect takes a stereo input | **Follow** |
| **On** / **Off** switch | Turns the effect on or bypasses it | On. Not on Input, Output, Splitter or Mixer |
| Layout button | Standard controls or a custom layout | See [Layout menu](#layout-menu) |

- **Rules**:
  - A splitter or mixer that a preset holds switched off does show the switch, so that it can be turned on again.
  - **Calibrated** shows only when every loaded model states both its input and its output level.
  - There is no description of the effect and no actions menu in the panel. Replace, split and delete are chain actions.
- **Small windows**:
  - Name and type share one line. When it is narrow, the type words go first; the architecture stays.
  - The level meter is left out, and the DSP status button remains.
- **See also**: [signal-chain.md](signal-chain.md), [designers.md](designers.md).

### Effect name

How an effect gets its name, and how the user changes it.

- **Opens from**: **Rename** beside the name.
- **Shows**: a text field in place of the name, holding the current name, selected.
- **Actions**: Enter, or leaving the field, keeps the name.
- **Rules**:
  - The automatic name is the first of these that exists: Input or Output; the blend's name; the saved custom effect's
    name; the names of the loaded models and IRs joined with " + "; the effect type's name.
  - A name typed by the user takes the place of the automatic name.
  - Clearing the field, or typing the automatic name, returns to the automatic name.
  - At most 64 characters.
  - A renamed effect's automatic name is in the name's tooltip.
  - A missing model or IR keeps its saved name.
- **Keys**: Enter keeps the name; Escape abandons the change.

### Effect picture

A picture of the equipment, beside the controls.

- **Shows**: the capture author's own artwork for the loaded model or IR, or else a stock picture for the effect type,
  or else one for its category.
- **States**: artwork that cannot be loaded is replaced by the stock picture.
- **Rules**:
  - Left out while a custom layout is shown.
  - Left out for the IR Cabinet, whose two cards each have their own picture.
- **Small windows**: left out when the window is too short to show the chain and the panel together.

### On and off switch

Turns the effect on, or bypasses it, from its own panel.

- **Actions**:
  - Press to switch. The chain shows the same state.
  - Right-click or long press opens the [Control menu](#control-menu).
- **Rules**: switching is an edit to the preset and can be undone.
- **See also**: [signal-chain.md](signal-chain.md).

### Level meter

A strip in the header showing the effect's output peak while sound plays.

- **Shows**: the peak from -48 to 0 dBFS. The tooltip gives the peak and the headroom.
- **Actions**: press to open or close [DSP status](#dsp-status).
- **States**:
  - Clipping: marked when the effect clips, or its peak reaches -0.3 dBFS.
  - No figures: empty, with the tooltip **No diagnostics data for this effect**.

### DSP status

Live level, loudness and processing figures for the selected effect, one per tile.

- **Opens from**: the DSP status button or the level meter.
- **Controls**:

| Figure | What it gives | Shown by default |
|---|---|---|
| **Peak avg** | Peak level, averaged, dBFS | Yes |
| **RMS avg** | RMS level, averaged, dBFS | Yes |
| **Headroom avg** | Room left below 0 dBFS, averaged, dB | No |
| **Momentary** | Loudness of the last 400 ms, LUFS | No |
| **Short-term** | Loudness of the last 3 seconds, LUFS | No |
| **Integrated** | Loudness since the figure opened, LUFS | No |
| **Processing avg** | Time per block and its share of all processing | Yes |
| **Latency** | Delay the effect adds, in samples and ms | Yes |

- **Actions**:
  - × on a tile removes it.
  - **+** (**Add a figure**) lists the figures not shown, under **Levels**, **Loudness** and DSP.
  - × on the readout closes it.
- **States**: a dash stands for no figure, and for no latency.
- **Rules**:
  - Which figures are shown, and their order, are remembered.
  - Open or closed is kept for the session while other effects are selected. It starts closed.
  - Figures change at most twice a second and start again when another effect is selected.
  - The integrated figure's tooltip says how long it has measured. Closing and reopening starts it again.
- **See also**: [control-bar.md](control-bar.md) for the output's figures.

### Channels

Chooses how one effect takes a stereo input.

- **Available**: when turned on in the audio settings. Not on Input, Output or Splitter.
- **Controls**: **Follow** (default), **Mono (sum)**, **Mono (left)**, **Mono (right)**.
- **Rules**:
  - Saved with the preset.
  - Hiding the control in settings does not change a mode already chosen.
- **See also**: [settings.md](settings.md).

### Files dropped on the panel

Loads a model or IR file by dropping it on the panel.

- **Available**: effects with a slot of the file's kind.
- **Actions**:
  - Drop a model file (.nam) or an IR file (.wav, .flac, .ir) anywhere on the panel to import it and load it.
  - Drop it on one slot to load that slot.
- **Rules**:
  - Only the first file is loaded.
  - A file the effect cannot use goes to the app-wide import.
- **See also**: [resources.md](resources.md).

### Second cabinet warning

A note telling the user that two cabinets are in the chain.

- **Available**: on an IR Cabinet whose chain also holds a model that includes a cabinet.
- **Shows**: **Signal chain already includes a Cabinet Model (a "Full Rig").**

## Standard controls

The controls made for any effect from its catalogue description, used whenever no custom layout is chosen.

- **Rules**:
  - Controls appear in catalogue order.
  - A parameter with no value yet shows its default.
  - An effect with no parameters shows no controls.

### Control kinds

Which control each kind of parameter gets, and how its value reads.

- **Controls**:

| Parameter kind | Control | Value shown |
|---|---|---|
| Number | Knob | Number, with its unit |
| Choice | Knob that steps through the choices | Name of the choice |
| Long list of choices | Choice picker | Picture and name |
| On or off | Switch | **On** / **Off** |
| Blend of A and B | Slider from A to B | A, B, or both shares as "70/30" |
| Pan | Knob | L, C or R with the amount |
| Captured setting of a blend | Knob with the captured points marked | One decimal |

- **Rules**:
  - A choice with only two values is still a stepping knob unless the catalogue calls it on or off.
  - A parameter that moves in whole steps shows whole numbers.
  - A frequency, time or other wide range moves in equal ratios and shows about three figures.
  - The label is the parameter's name, or its identifier made readable when it has no name.
- **See also**: [common-controls.md](common-controls.md) for turning, typing and resetting.

### Control groups

Boxes that hold related controls under a title.

- **Rules**:
  - Groups come in the order their first control appears.
  - Controls with no group share an untitled box.
  - The title is left out when the group holds one control with the same name.
  - A group whose controls are all hidden is hidden too.

### Main and Advanced tabs

Splits an effect's controls into everyday ones and the rest.

- **Available**: when some of the effect's controls are marked advanced and some are not.
- **Controls**: tabs **Main** (default) and **Advanced**.
- **Rules**:
  - The panel returns to **Main** when another effect is selected.
  - The model or IR slot, displays and alignment section stay in view under both tabs.
- **Small windows**: the tabs share a line with the model or IR slot when it fits. On a phone on its side an effect's
  only slot has no caption.

### Controls that depend on another setting

A control that means nothing under the current setting is hidden, not disabled.

- **Rules**:
  - It appears as soon as the setting it depends on makes it useful, whoever changed the setting.
  - A hidden control keeps its value. Presets and automation still set it.
- **See also**: [Reverbs with modes](#reverbs-with-modes) and [Splitter modes](#splitter-modes), which use it.

### Dimmed controls

A control that has no effect for now is dimmed and says why.

- **Shows**: the reason in the control's tooltip.
- **Rules**: a dimmed control can still be moved, so it can be set ahead of time.
- **See also**: [IR Cabinet](#ir-cabinet), which uses it.

### Choice picker

A searchable list for a setting with too many choices to step through.

- **Opens from**: pressing the setting's current choice.
- **Shows**:
  - The setting's name.
  - Search field, **Search {count} choices**.
  - A tile per group with its picture and count, and **All**. Left out when there is one group.
  - The choices under subgroup headings, each with picture, name and a line of detail. The current one is ticked.
- **Actions**:
  - Press a group to show only its choices.
  - Press a choice to apply it and close the picker.
- **States**: **Nothing matches** when the search finds nothing.
- **Rules**:
  - Opens on the current choice's group, scrolled to that choice, with the search field ready for typing.
  - Every word typed must appear in the name, the subgroup or the group.
  - Opens above the setting when there is little room below.
- **Keys**:
  - In the search field: Down moves to the first choice; Enter picks the first choice.
  - In the list: Up, Down, Home and End move; Enter picks; Up from the first returns to the search field.
  - Escape closes and returns to the setting.

### Tempo-synced controls

The controls that lock an effect's time or rate to the tempo.

- **Available**: delays, modulation and other effects whose catalogue entry has them.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Sync** | Sets the time by hand, or from the tempo | Free / Tempo; Free |
| **Division** | Note length used under Tempo | 1/1 to 1/32, with dotted and triplet; 1/4 |

- **Rules**:
  - They are ordinary choice controls with no display of their own.
  - **Division** stays in view while **Sync** is Free, except where [Reverbs with modes](#reverbs-with-modes) says so.
  - The free time or rate keeps its value while the tempo is used.
- **See also**: [shell.md](shell.md) for the tempo.

## Control menu

The menu a control opens to map it to MIDI.

- **Opens from**: right-click or long press on a parameter control or the on and off switch.
- **Shows**: the control's name, then the actions that apply.
- **Controls**:

| Action | What it does | When it is offered |
|---|---|---|
| **MIDI Learn (all presets)…** | Maps the next MIDI control moved, in every preset. Reads **MIDI Learn…** where only that is possible | Always |
| **MIDI Learn (this preset)…** | Maps it in the loaded preset only | A preset is loaded |
| **MIDI Learn latch (this preset)…** | 127 turns the effect on, 0 turns it off | On and off switch only |
| **MIDI Learn toggle (this preset)…** | Each press switches the effect | On and off switch only |
| **Cancel MIDI Learn** | Stops waiting | While this control is waiting |
| **Clear Mapping** | Removes the mapping and names it | The control is mapped |

- **States**: an action is disabled, with the reason beside it, when every mapping of its kind is in use.
- **Rules**:
  - **Clear Mapping** removes this preset's mapping first. A second use clears the one for every preset.
  - Not offered on controls inside a composite that is being edited.
  - Closes on a choice, a press outside it, scrolling, or a change of window size.
  - Reset and typed values are not in this menu. They are gestures on the control itself.
- **Keys**: Up and Down move; Enter picks; Escape closes.
- **See also**: [tools.md](tools.md), [common-controls.md](common-controls.md).

### Waiting for a MIDI control

A message bar shown while MIDI Learn waits.

- **Shows**: **Move a MIDI control to map** and the control's name, the preset's name when it is for one preset, and
  a cancel button.
- **Actions**: moving a MIDI control maps it and shows a notification with the MIDI control and what it now drives.
- **Rules**: starting another learn takes its place.
- **Keys**: Escape cancels.

## Effect presets

Saved settings for one effect type, apart from the preset of the whole chain.

- **Opens from**: **Presets** in the header.
- **Shows**:
  - A list, **Select a preset…**, with two groups: **Factory** and **My presets**.
  - A name field, **Save current as…**, with **Save**.
  - **Delete selected**, when the user has presets for this effect.
- **States**: with no presets at all, only the name field and **Save** are shown.
- **Rules**:
  - Each effect type has its own list.
  - **Factory** is in natural alphabetical order, ignoring case. **My presets** is in the order saved.
  - The flyout stays open while one of its confirmations is showing, and closes when another effect is selected.
  - An effect preset cannot be exported on its own.
- **See also**: [settings.md](settings.md) for including effect presets in preset exports.

### Applying an effect preset

Gives the effect the settings of a chosen preset.

- **Actions**: choose a preset in the list. It is applied at once.
- **Rules**:
  - A user preset restores everything the effect had: parameters, models, IRs, blend and hosted plugin state.
  - A factory preset sets the effect's parameters. Some also choose a model, an IR or a blend.
  - Applying one is an edit to the chain and can be undone.

### Saving an effect preset

Keeps the effect's current settings under a name.

- **Actions**: type a name, then **Save** or Enter. The new preset becomes the selected one, with the notification
  **Effect preset saved**.
- **States**: an empty name shows **Name required**, "Enter a name for this effect preset."
- **Rules**: a name already in **My presets** asks **Overwrite preset** before replacing it.

### Deleting an effect preset

Removes one of the user's effect presets.

- **Available**: enabled only while one of the user's own presets is selected.
- **Actions**: **Delete selected** asks **Delete preset**, `Delete "{name}"? This cannot be undone.`, and then shows
  **Effect preset deleted**.
- **Rules**: factory presets cannot be deleted. The effect's current settings do not change.

## Layouts

The choice between an effect's standard controls and a designed face.

- **Rules**:
  - A layout changes only how the effect looks. It does not change its settings.
  - Layout choices belong to the user and not to the preset. They are remembered.
- **See also**: [designers.md](designers.md) for making a layout.

### Layout menu

One button in the header whose icon shows which kind of face is in use, opening a short menu.

- **Available**: when the effect has a custom layout, or the Effect Layout Editor feature is on.
- **Actions**:
  - **Standard controls**: shows the generated controls.
  - **Custom layout**: shows the effect's custom layout, whose name is beside the choice.
  - **Choose…**: opens the [Layout picker](#layout-picker).
- **States**:
  - The face in use is ticked, and the button's tooltip names it.
  - **Custom layout** is disabled when the effect has none.
- **Rules**:
  - **Custom layout** uses the first [rule](#which-layout-is-used) that fits and names a layout, passing over rules for
    the standard controls, then the layout library's default, then the first layout there is.
  - A choice is recorded where the current one was made: for the same preset or keyword, or else for the effect type.
  - Choosing what is already shown changes nothing.

### Layout picker

A flyout that chooses a layout and says how widely the choice applies.

- **Opens from**: **Choose…** in the [Layout menu](#layout-menu).
- **Shows**:
  - Title **Effect layout**, the effect's name, and a close button.
  - Tabs **Layout** (default) and **Rules**, the second with its count.
  - Under **Layout**: what set the current layout, the layout choice, and how widely to remember it.
- **Actions**:
  - **Apply** keeps the choice, closes the flyout and shows **Layout set to** and the layout's name.
  - **New layout…** opens the layout designer for this effect, when the Effect Layout Editor feature is on.
- **Rules**: nothing changes until **Apply**. A choice not yet applied survives a visit to the other tab.

#### Layout choice

The part of the picker that says what to show.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Standard controls** | Uses the generated controls | Chosen when nothing else applies |
| **Custom layout** | Uses the layout chosen in the list below it | Disabled with no layouts |
| Layout list | Picks one layout | Thumbnail, name, **Factory** mark, size, control count and author |
| Duplicate | Starts a new layout from this one | With the Effect Layout Editor feature |
| **Edit in designer** | Opens this layout in the designer | With the Effect Layout Editor feature |

- **States**: **No custom layouts for this effect yet.** when there are none.
- **Rules**: editing a factory layout edits a copy.

#### Layout scope

The part of the picker headed **Remember this for**, which says where the choice applies.

- **Controls**:

| Scope | Applies to |
|---|---|
| **Every use of this effect** (default) | Every effect of this type |
| **Only the preset** and its name | This effect in the loaded preset |
| **Amps and effects matching a keyword** | Effects of this type whose names contain the keyword |

- **Actions**: type a keyword, or press one of up to six suggestions taken from the effect's names. Either selects the
  keyword scope.
- **States**:
  - The preset scope is disabled as **Only this preset (save the preset first)** until the preset is saved.
  - An empty keyword shows **Enter a make or model keyword to match**.
- **Rules**: suggestions leave out numbers, words under three letters and general words such as "amp".

#### Saved layout rules

The **Rules** tab: every layout choice remembered for this effect.

- **Shows**: one line per rule, giving where it applies and the layout it chooses.
- **Actions**: × removes a rule at once, without asking.
- **States**:
  - **No saved rules for this effect yet.**
  - A rule whose layout has been deleted says the layout is missing.
- **Rules**: one rule per preset, per keyword and per effect type. Applying again replaces it.

### Which layout is used

The order in which layout choices are tried.

- **Rules**:
  - The first that fits wins: the rule for this preset, a keyword rule, the rule for the effect type, the layout
    library's default, the standard controls.
  - Among keyword rules that fit, the longest keyword wins.
  - A keyword fits when it is contained, ignoring case, in the effect's name, its automatic name, the names of its
    models and IRs or the effect's name.
  - For a blend, rules made for that blend come before rules for blends in general.
  - Saving a layout in the designer makes the effect it was opened from show it, and deleting one removes the rules that
    name it.

### Custom layout on the panel

How a designed face is shown and behaves.

- **Shows**: the layout's backgrounds, pictures, text and controls, in the places the designer gave them.
- **Rules**:
  - A control on a layout behaves as the standard one does: same gestures, same menu, same live updates.
  - A control for a parameter the effect no longer has is left out.
  - A picture can be set to show always, only while the effect is on, or only while it is bypassed. It can also act as
    the on and off switch.
  - A model or IR slot on the layout replaces the standard one. If the layout has none, the standard slot is shown
    above.
  - The effect's own displays (curves, meters, spectrum, alignment, mixer inputs, branches) stay on the panel, outside
    the layout.
  - The effect's picture and the IR Cabinet's two cards are left out.
- **See also**: [designers.md](designers.md).

#### Standard controls on a backdrop

A layout that draws a background and keeps the standard controls on top.

- **Rules**:
  - The controls can be moved, scaled, and held inside an area of the background, where they shrink to fit.
  - The layout can leave out the **Advanced** tab.

#### Layout scaling

How a layout fits the panel's size.

- **Rules**:
  - By default it is drawn at its design size, centred, and shrinks when the panel is narrower. It does not grow.
  - A layout can choose to fit the width, fit width and height, or stay fixed, with a smallest and largest scale.
  - When it cannot shrink further, the panel scrolls sideways.

## Model and IR slot

The row that shows the model or IR an effect plays, and changes it.

- **Available**: effects that play a model, an IR or another file. A composite shows one per slot it exposes.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Name | Shows what is loaded; opens the picker | |
| **Previous in the list** / **Next in the list** | Loads the neighbour in the list last browsed | Disabled at the list's ends |
| Browse | Opens the picker | Left out where the name alone opens it |
| **Empty the slot** (×) | Empties the slot | Disabled when empty |

- **Actions**: drop a model or IR from a list, or a file, on the slot to load it.
- **States**:
  - Empty: "Choose a model, or drop a .nam file here" or "Choose an IR, or drop a .wav file here".
  - Missing: the saved name, marked as missing.
  - Loaded from a file outside the library: the file's name. Pointing at it shows where the file is.
  - Playing in a community preview: the model's own name, never the temporary file behind it.
  - Fetching: the arrows are busy while the next one downloads from TONE3000.
- **Rules**:
  - A choice in the picker loads at once.
  - The picker opens filtered to what fits: pedal models for a pedal effect; amp models for an amp followed or preceded
    by an IR Cabinet, full rigs otherwise; cabinet IRs or reverb IRs for an IR.
  - The arrows step through the list last used for this kind of effect: the library, a folder or a TONE3000 result.
    The TONE3000 list wraps round.
  - Slots of a composite have no arrows.
- **Small windows**: the caption sits beside the slot, and the drop hint is left out.
- **See also**: [resources.md](resources.md), [tone3000.md](tone3000.md).

## Amps and models

Effects that play a neural capture, or model an amp.

### Neural Amp and Neural FX

Play one captured amp, full rig or pedal.

- **Shows**: the model slot above the controls, and the model's architecture in the header.
- **Actions**: load, step through, clear or drop a model, as in [Model and IR slot](#model-and-ir-slot).
- **Rules**: the picture is the model's artwork when its author supplied one.
- **See also**: [resources.md](resources.md).

### Blend

Plays several captures of one amp or pedal, chosen or mixed by its knobs.

- **Shows**:
  - The blend's name, with its number of models in the tooltip.
  - What is playing: **Playing: {name}**, or **Mix:** with two models and their shares. It follows the knobs.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| One knob per captured setting, such as Gain | Chooses the setting to play | Lowest to highest captured value; middle |
| **Blend** | Sweeps through the models in order; shown when no settings are mapped | First to last |
| **Blend mode** | **Default** (the blend's own), **Interpolate** or **Snap** | **Default** |
| **Edit blend** (pencil) | Opens the blend editor | Always |

- **States**: **Blend not found**, "This effect plays its input dry until it is given a blend.", when the blend is no
  longer in the library.
- **Rules**:
  - Each knob marks the captured values. Marks that can be reached with the other knobs as they are stand out.
  - **Interpolate** mixes the two nearest models, and the knobs move freely.
  - **Snap** plays the nearest model, and the knobs move to its captured settings.
- **See also**: [designers.md](designers.md) for the blend editor.

### Modelled amps

An amp built into the app, with no model to load.

- **Rules**: it has no slot and no display of its own. Its controls are standard ones, and its look comes from its
  custom layout where it has one.

## IR Cabinet

Plays one or two cabinet IRs, blended or split left and right.

- **Shows**: a card per IR with the blend controls between them, then the standard controls, then the response section.
- **Rules**: with a custom layout the cards are replaced by the layout's slots, or by two plain slots.
- **Small windows**: the cards narrow, then stack.

### IR cards

One card for IR A and one for IR B, each with that IR's own controls.

- **Shows**: picture, "IR A" or "IR B", and its share of the sound: **Empty**, **Alone**, **Left**, **Right** or a
  percentage.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Model or IR slot | Loads the IR. The second reads **Add a second IR** while empty | |
| Ø | Inverts this IR's polarity | Off |
| **Level** | This IR's level | ±24 dB; 0 |
| **Pan** | This IR's position | Centre |
| **Radial** / **Proximity** | Move the mic across the speaker, and away from it | |

- **States**:
  - An empty slot's card is dimmed.
  - **Pan** is dimmed under **L/R Split**, which already plays A left and B right.
  - **Radial** and **Proximity** are dimmed until **Mics** is on.

### IR blend controls

The controls between the cards, which decide how the two IRs combine.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Blend** | Moves from all A to all B | A |
| **L/R Split** | Plays A on the left and B on the right, both in full | Off |
| **Mics** | Turns on the mic position controls for both IRs | Off |

- **States**:
  - **Blend** and **L/R Split** are dimmed until both IRs are loaded.
  - **Blend** is dimmed under **L/R Split**.

### IR list

A list between the cards for trying IRs without opening the picker.

- **Opens from**: the list button between the cards, "Show the IR list". While open it reads "Hide the IR list".
- **Shows**:
  - A tab per slot, naming the slot and where its list comes from: Library, Folder or TONE3000.
  - The list's title and count, and a **Filter** field.
  - A row per IR with name, detail, marks for the slot it is loaded in, and buttons **A** and **B**.
- **Actions**:
  - **A** or **B** loads the IR into that slot. The arrows of that slot then step through this list.
  - Drag a row onto a card to load it there.
  - A TONE3000 tone whose IRs are not fetched yet is pressed to show them.
- **States**:
  - **No IRs in this list.** and **No IRs match the filter.**
  - Over 300 matches: the first 300, with a line asking to filter.
- **Rules**:
  - Open or closed is one state for every IR Cabinet, kept for the session.
  - The filter and scroll position are kept per cabinet for the session.
- **Small windows**: on touch, hold a row before dragging it.

### IR alignment

Lines up IR B with IR A in time and polarity, and shows what the pair sounds like.

- **Available**: with both IRs loaded. It stays in view under both control tabs.
- **Shows**:
  - The offset in ms, with the distance it stands for: B so many cm **closer** or **further away**, or **B where it was
    recorded**.
  - The match at this offset in percent, marked when the two cancel.
  - On the strip, a dashed line at the best offset and a solid one at the current offset. Above the middle the IRs
    reinforce; below it they cancel.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Waveforms | Both IRs over each other; drag to move B | |
| Match strip | How alike A and B are at each offset; press or drag to move B there | ±10 ms |
| **Offset** | B's offset, typed | ±10 ms in steps of 0.01; 0 |
| Nudge buttons | Move B by 0.1 or 0.01 ms either way | |
| **Auto Align** | Moves B, and flips it if needed, to line up best with A | Disabled until analysed |
| **Zero** | Puts B back where its file starts it | |
| **Invert A** / **Invert B** | Same as Ø on the cards. Shown only when the cards are not, as with a custom layout | Off |

- **States**:
  - **Analysing…**, then **Lined up** or **Lines up at** and the best offset.
  - Under **L/R Split**, a note that the offset sets the stereo width.
  - With **Blend** fully on one IR, a note that the offset is not heard yet.
- **Rules**: **Auto Align** never flips A. An offset that is not a number returns to the last value.
- **Keys**:
  - On the waveforms: Left and Right move B by 0.01 ms, with Shift by 0.1 ms.
  - Shift while dragging moves B at a tenth of the speed.

### IR response

A frequency plot of what the cabinet's IRs do to the sound.

- **Shows**:
  - One IR: **IR Response**.
  - Two IRs: **A + B Response**, with a dashed curve of the two without interference.
- **States**: left out while no IR is loaded.
- **Rules**: runs from -36 to +18 dB.

## Simple Cabinet

A modelled speaker cabinet with its own response plot and two IR tools.

- **Shows**: **Cabinet Response**, from -36 to +18 dB, over the live input spectrum. It follows every control.
- **Rules**: the plot leaves out the drive of the speaker, which depends on how loud the signal is.

### Matching an IR

Sets the cabinet, mic and tone to the closest shape this cabinet can make to a chosen IR.

- **Opens from**: **Match an IR…** under the plot.
- **Actions**: choose a cabinet IR in the picker, by double-press or by selecting it and confirming.
- **States**:
  - **Matching…** while it works; the buttons wait.
  - Success: **Cabinet matched** with the IR's name and how closely the shape fits, in dB.
  - Failure: **Match failed** with the reason.
- **Rules**:
  - The IR is only read. It is neither loaded nor played.
  - The picker reopens on the IR last matched.
  - The match changes ordinary controls and can be undone.
- **See also**: [resources.md](resources.md).

### Exporting as an IR

Saves the cabinet's current sound as an IR for use elsewhere.

- **Opens from**: **Export as IR** under the plot.
- **States**: **Exporting…**, then **IR saved to your library** with its name, or **IR export failed** with the reason.
- **Rules**: the IR joins the library, named "Simple Cab" with the cabinet and the mic.

## Reverbs

Reverbs with something beyond standard controls.

### Convolution Reverb

Plays a recorded room from an IR.

- **Shows**: one IR slot above the standard controls.
- **Rules**: the picker opens on reverb IRs, and its arrows keep a list of their own, apart from cabinet IRs.
- **See also**: [Model and IR slot](#model-and-ir-slot).

### Reverbs with modes

Reverbs that hold several machines and show only the controls the chosen one uses.

- **Rules**:
  - Verbal chooses its **Machine** with a [Choice picker](#choice-picker) that describes each one. Controls that belong
    to other machines are hidden.
  - Reverse & Gated Reverb shows its gate controls in its two gate modes, and **Division** only while **Sync** is on
    Tempo.

## EQs and analysis

Effects drawn as a curve or a readout over frequency.

- **Shows**: every EQ curve has the live input spectrum behind it while sound plays.

### Parametric EQ

Four, six or eight bands set by dragging points on a curve or by turning knobs.

- **Shows**: **EQ Curve** from -18 to +18 dB, the share of each band shaded in its own colour, and a point per band.
- **Controls**:

| Band | Frequency | Gain | Q | Shape |
|---|---|---|---|---|
| **Low** | 20–500 Hz; 100 | ±12 dB; 0 | 0.1–10; 0.71 | Shelf (default), bell or low cut |
| **Low Mid** | 100–2,000 Hz; 400 | ±12 dB; 0 | 0.1–10; 1 | Bell |
| **High Mid** | 500–8,000 Hz; 2,000 | ±12 dB; 0 | 0.1–10; 1 | Bell |
| **High** | 2,000–16,000 Hz; 8,000 | ±12 dB; 0 | 0.1–10; 0.71 | Shelf (default), bell or high cut |
| **Band 5** to **Band 8** | 20–20,000 Hz; 200, 1,000, 4,000 and 12,000 | ±12 dB; 0 | 0.1–10; 1 | Bell (default), low shelf, high shelf, low cut, high cut or notch |

  - **Bands**: a dropdown with **4** (default), **6** or **8**.
  - A band's shape is picked in a flyout, with each shape's curve beside its name.

- **Actions**:
  - Drag a point sideways for frequency and up or down for gain.
  - Tap a point to show the small handles beside it, and drag those to set its Q. One band has them at a time, and none
    does until a point or its button is tapped.
  - Double-press a point to return the band to its frequency, gain and Q defaults.
- **Rules**:
  - A tooltip on the point gives its frequency and gain, or its Q.
  - Gain settles on 0 dB when within 0.3 dB of it.
  - The knobs and the curve always agree.
  - With more than four bands, one band's knobs show: a row of buttons under the curve, or the band's point, picks it.
    A custom layout shows whichever controls it was given.
  - The curve stays as wide as with four bands, and picking a band does not move its points.
  - A cut and a notch have no gain knob, and their points stay on 0 dB.
- **See also**: [control-bar.md](control-bar.md) for the global EQ, which has the same curve.

### Graphic Equalizer

A row of gain sliders, one per band, under a curve.

- **Shows**: the curve and live spectrum, lined up over the sliders. There are no standard controls.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Band slider | Sets the band's gain | ±18 dB in steps of 0.1; 0 |
| Gain value | Types the band's gain | Same |
| Frequency value | Types the band's frequency | Between its neighbours, 20–20,000 Hz |
| **Reset** | Sets every gain to 0 dB | |

- **Actions**: double-press a slider to set that band to 0 dB.
- **Rules**:
  - Up to ten bands. The number of bands comes from the effect's presets.
  - The bands are always one row and never wrap: they share the panel's width. Where they
    are narrow, the units go first, then the type of the numbers gets smaller.
  - **Reset** keeps the number of bands and their frequencies.
  - A typed value outside the range is brought inside it. One that is not a number is put back.
- **Keys**: in a value field, Enter keeps the value and Escape restores it.

### Pitch Tracking EQ

An EQ whose bands follow the note being played.

- **Rules**: it has standard controls and no curve, because its frequencies move with the notes.

### Signal Analyzer

Shows what the signal looks like at one point in the chain, without changing it.

- **Shows**:
  - **Peak** and **RMS** in dBFS and as a share of full scale; RMS in dBu, dBV and volts.
  - **Momentary**, **Short-term** and **Integrated** loudness in LUFS.
  - **Channels**: **Mono** or **Stereo**, with **one side silent** or **sides identical** when that is so.
  - A scrolling spectrogram.
  - **Bark Perception**: the level in each band of hearing.
  - When the figures were last updated.
- **States**: **Waiting for live analyzer data…** and dashes until sound arrives.

## Dynamics and distortion

Effects that act on level, shown with what they are doing to it.

- **Rules**: single-band compressors, the limiter, noise reduction and the drive pedals have standard controls only.

### Noise Gate

A gate with a noise meter, and a button that sets its threshold by listening.

- **Shows**: **Noise Floor**, a meter over the threshold's range, with the measured noise shaded, a line at the
  threshold, and a band down to the level where the gate closes.
- **Actions**: see [Learning a gate threshold](#learning-a-gate-threshold).

### Multi-band Gate

A gate in six bands, each with its own threshold and meter.

- **Shows**: **Noise Floor by Band**, a meter for each: under 150 Hz, 150–400, 400–1k, 1k–2.5k, 2.5k–6k and over
  6 kHz.
- **Actions**: **Learn** sets all six thresholds from one listen.
- **Rules**: **Offset** moves every threshold shown on the meters.

### Learning a gate threshold

Measures the noise while the strings are muted and sets the threshold just above it.

- **Opens from**: **Learn** on the noise gate or the multi-band gate.
- **Actions**:
  - Mute the strings and press **Learn**. It listens for about two seconds.
  - Press **Cancel** to stop.
- **States**:
  - Ready: **Mute the strings, then Learn.**
  - Listening: **Listening… keep the strings quiet**, with the live level and the progress on the meter.
  - Done: the noise found and the threshold set.
  - Failed: **Heard playing. Mute the strings and try again.**, **No audio reached the gate. Is the audio device
    running?** or **This gate is not in the running chain.**
  - **Learn cancelled.**
- **Rules**:
  - A bypassed gate is turned on first.
  - The new threshold is an ordinary edit: it can be undone and is saved with the preset.
  - If the preset changes while listening, nothing is set.
  - The last measured noise stays on the meter.

### Multi-band Compressor

Four compressors in one, shown over the spectrum so each band's work can be seen.

- **Shows**: the [Band plot](#band-plot), with each band's gain reduction and the knee around its threshold.

### Multi-band Distortion

Four drives in one, shown over the spectrum.

- **Shows**: the [Band plot](#band-plot), with how hard each band is driven.

### Band plot

The plot shared by the multi-band compressor and the multi-band distortion.

- **Shows**:
  - The input spectrum shaded, and the output spectrum as a line over it.
  - Four columns, **Low**, **Low Mid**, **High Mid** and **High**, divided at the crossovers.
  - In each column, the reduction or drive hanging from the top, with its figure in dB, up to 24 dB.
  - Under each column, the band's level from -60 to 0 dBFS against its threshold.
  - The frequency of each crossover.
- **Actions**: drag a crossover line to move it. The knob follows.
- **States**: a band that is off is marked **Off**. A band silenced by another's solo is dimmed. A soloed band is marked
  **Solo**.
- **Rules**: a dragged crossover stops a third of an octave from its neighbours and at its own limits: 40–1,000 Hz,
  150–5,000 Hz and 600–12,000 Hz.
- **Small windows**: on touch, a line can be picked up from further away.

## Pitch and space

Effects that shift notes, follow notes, or place the sound around the listener.

- **Rules**:
  - Harmonizer, Ring Modulator, Transpose, Octave, Synth Voice and Auto Arpeggiator have standard controls only, and
    no display.
  - **Smooth Chords**, off by default, is a switch on Transpose, Pitch Shift, Octave and Harmonizer. It plays held
    chords more smoothly at 3 semitones or more, for more CPU. On the first three it needs the **Low Latency** engine.
  - **Tone Correction**, 0 to 200%, is on Transpose. It starts at 30%, and 0 is off. It keeps a guitar's tone where it was before
    the shift. 100% suits the average guitar, and more is stronger.

### Pitch Shift

Shifts the pitch by an amount set on a knob or with an expression pedal.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Semitones** | The shift | **Range Min** to **Range Max**; 0 |
| **Range Min** / **Range Max** | The ends of the **Semitones** control | -12 to +12; -12 and +12 |
| **Snap to Semitone** | Moves the shift in whole semitones | On |

- **Rules**:
  - **Semitones** turns between the two range ends, so a pedal covers just that range.
  - The two ends stay at least one semitone apart. The one just changed wins and moves the other.
  - The shift is brought inside the range when the range changes.

### Harmonizer

Plays up to four extra voices, in a key and scale or at fixed intervals.

- **Rules**:
  - It has standard controls only: a group per voice, and the key and scale for all of them.
  - A voice uses **Interval** in the scale mode and **Semitones** in the fixed mode. Both stay in view in both modes.

### Guitar to MIDI

Turns the guitar into notes for an instrument in a plugin host further down the chain, or outside the app.

- **Controls**: **Send MIDI Out**, off by default, also sends the notes to the DAW, or to the standalone app's MIDI
  output.
- **Rules**:
  - It has standard controls only, and shows no notes.
  - It makes no sound without an instrument to play: in a plugin host after it, or one the DAW or MIDI output feeds.
    The panel does not say so.
  - Bypassing it, switching **Send MIDI Out** off, muting its preset or changing preset stops the notes it sent.
- **See also**: [Hosted plugins](#hosted-plugins).

### Spatial 3D

Places the sound around the listener by moving a point on two displays.

- **Shows**:
  - **Source Position** and **Best on headphones**, or **Speaker mode — height and behind are reduced**.
  - A radar seen from above: direction all round, distance 0.2 to 10 m with rings, front, behind, left and right.
  - An arc for height, from -90° to +90°.
  - Angle, height and distance as figures.
  - While motion runs: a dot with a trail where the sound is heard, and a dashed ring at the set position.
- **Actions**:
  - Drag on the radar to set direction and distance.
  - Drag on the arc to set height.
  - Double-press the radar to return to straight ahead at 1.5 m; double-press the arc to return to ear level.
- **States**: in speaker mode, the rear half and the height arc are dimmed.
- **Rules**: the knobs and the displays always agree.
- **Keys**:
  - Shift while dragging: a quarter of the speed.
  - Left and Right: direction by 5°, with Shift by 1°.
  - Up and Down: height by 5°, with Shift by 1°.
  - Alt with Up and Down: distance by 0.25 m, with Shift by 0.05 m.
  - Home: back to straight ahead at ear level.

## Input, output and routing

The parts of the chain that carry the signal rather than change its sound.

- **See also**: [signal-chain.md](signal-chain.md) for adding, moving and removing splits.

### Input and Output

The two ends of the chain, each with one level control.

- **Controls**: **Gain**, -24 to +24 dB, default 0.
- **Rules**:
  - They cannot be renamed, removed, replaced or switched off, and have no effect presets.
  - They belong to the preset. The control bar's input and output levels are separate.
- **See also**: [control-bar.md](control-bar.md).

### Splitter

Divides the chain into two to four parallel branches and says how the signal is shared between them.

- **Shows**: a line saying what the current mode sends to each branch.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Branches** | Number of branches | 2, 3 or 4 |
| **Mode** | How the signal is shared; see [Splitter modes](#splitter-modes) | **Copy** |

- **States**: a number that would remove a branch holding effects is disabled, with **Take the effects off a branch
  first: only empty branches are removed**.
- **Rules**: new branches start empty.

#### Splitter modes

What each mode sends where, and the controls it uses.

- **Controls**:

| Mode | What it does | Controls shown |
|---|---|---|
| **Copy** | Sends the whole signal to every branch | None |
| **Blend** | A position moves the signal from the first branch to the last | **Position**, **Curve**, **Crossfade** |
| **Switch** | Only the chosen branch plays; the others ring out | **Branch**, **Crossfade** |
| **Dynamics** | Soft playing to branch 1, hard to branch 2, everything to the rest | **Detect**, **Threshold**, **Width**, **Release**, **Crossfade** |
| **Pitch** | Notes by range, divided at the split notes | Split notes, **Lowest Note**, **Unpitched**, **Crossfade** |
| **Stereo** | Left to branch 1, right to branch 2, both to the rest | None |

- **Rules**: there is one split note fewer than there are branches.

### Mixer

Brings the branches of a split back together, with a strip per branch.

- **Shows**: **Input Channels**, one strip per connected branch, named after the last effect on it.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Mute | Switches the branch between **Active** and **Muted** | **Active** |
| **Level** | The branch's level | -60 to +12 dB; 0 |
| **Pan** | The branch's position | L to R; C |
| **Delay** | Delays the branch | 0–60 ms; 0 |

- **States**: **No inputs connected. Connect effects to the mixer to control per-input levels.**

## Hosted plugins

An effect that runs another maker's plugin, or an instrument, inside the chain.

- **Shows**:
  - The name of the loaded plugin, or **No plugin selected**.
  - The user's plugin list, sorted by name: name, format, file path, a favourite heart and a remove button.
  - Standard controls for the host effect itself.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **+** | Browses for a plugin file, adds it to the list, loads it and opens its window | |
| **Open Plugin** | Opens the plugin's own window | Disabled with nothing loaded |
| **All Plugins** / **Favourites** | Filters the list; the second has its count | **All Plugins** |
| Heart | Adds to or removes from favourites | Remembered |
| × | Removes the plugin from the list | Asks first |

- **Actions**:
  - Press a plugin to load it.
  - Double-press a plugin to load it and open its window.
- **Rules**:
  - The plugin's settings are saved with the preset.
  - The chosen filter is kept for the session.
  - Removing a plugin asks **Remove Plugin** and leaves its file alone. If it was loaded, the slot is emptied.
- **Keys**: in the list, Up, Down, Home and End move; Enter or Space loads.
- **See also**: [settings.md](settings.md).

### Hosted plugin states

What the panel says while a plugin loads or when it cannot.

- **States**:
  - Loading: **Loading plugin…**; the list waits.
  - Empty list: **No plugins added yet. Use the folder button to browse for a plugin.**
  - No favourites: **No favourite plugins yet. Click the heart on a plugin to favourite it.**
  - Failed: **Plugin Load Error** with the reason.
  - Wrong kind: **Selected Plugin Type Not Supported**, with the formats this system cannot host.
  - Blocked: **Blocked plugin**. The app cannot host itself.
- **Rules**: formats offered depend on the system. Audio Units are for macOS only. AAX and CLAP are never hosted.

## Composites and custom effects

Effects made by the user from other effects or from a module.

- **See also**: [designers.md](designers.md) for making them.

### Composite effect

Several effects shown as one, with the controls its author exposed.

- **Shows**: a model or IR slot for each one exposed, and the exposed parameters as standard controls or a custom
  layout.
- **Actions**: **Edit Composite** opens its inner chain, with Composite Effects switched on.
- **Rules**:
  - An exposed control has the name, range, default and unit its author gave it.
  - Effects inside it that are not exposed cannot be seen from the panel.

### Custom effect

Runs an effect from a module file.

- **Shows**: a slot to choose the module, then the parameters the module declares as standard controls.
- **Actions**: choose a module from the library list, browse for a module file, or clear the slot.
- **States**: with no module loaded there is nothing to control.

## Pickup Match

Makes one guitar pickup sound like another, by a chosen or a designed pickup on each side.

- **Available**: in the chain, only in a preset that already holds one. It is not offered in the effect library. The
  global pickup match has the same controls.
- **Shows**: **Pickup Conversion**, a plot of ±24 dB of what the change does at each frequency, over the live spectrum.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Your Pickup** | The pickup in the guitar | Choice picker |
| **Sound Like** | The pickup to hear | Choice picker |
| **Amount** | How far to go | |
| **Level**, **Output**, **Max Treble Boost** | The level after the change, and a limit on added treble | |

- **See also**: [control-bar.md](control-bar.md).

### Pickup design

A block that describes a pickup by its construction, in place of one from the list.

- **Available**: for a side set to Custom Design. Each side has its own block.
- **Shows**: the predicted wire length, inductance, resistance, capacitance, resonant peak, Q and output, and a note on
  how far the prediction can be trusted.
- **Controls**: Type, DC Resistance, Wire Gauge, Magnet, Cover, Coil Wiring and Capacitance Trim.
- **Rules**: the block is in view on both control tabs.
