# Designers

The tools for building blends, composite effects, custom effects and custom effect layouts.

- **Available**: blends always are. Each other tool has its own feature switch in [settings.md](settings.md):
  **Composite Effects**, **Custom Effects** and **Effect Layout Editor**.
- **Rules**: turning a switch off hides the tool. It does not delete anything made with it.
- **See also**:
  - [effect-panel.md](effect-panel.md) for how blends, composites and custom layouts look in use.
  - [resources.md](resources.md#collections) for the lists of them.

## Blend editor

A modal that builds one effect from several captures of the same amp or pedal.

- **Opens from**:
  - **Edit blend** on a blend in the effect panel.
  - **+ New Blend** and **Edit** in the blend list in Settings.
  - The ways to start a blend from models, under [Starting a blend](#starting-a-blend).
- **Shows**: from top to bottom, the name and mode, the way models are placed, the model table, the table tools,
  warnings, the **Try** strip, and the footer buttons.
- **Rules**: the title is **New Blend** until the blend is first saved, then **Edit Blend**.
- **Small windows**: on a phone on its side the page itself does not scroll.
  - The name stands where the title was, with the mode and the way models are placed beside it.
  - The model table fills the left, over its tools. It scrolls by itself, and sideways when it has many knobs.
  - The warnings, the **Try** strip and its hint are in a narrow column at the right that also scrolls by itself, over the
    footer buttons.

### Blend name and mode

The blend's name and how the captures are combined.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Name | Names the blend | Text, placeholder **Blend name** |
| **Interpolate** | Crossfades between the two nearest models | Default for a new blend |
| **Snap** | Plays only the nearest model | |

- **Rules**: an effect can override the mode for itself in the effect panel.

### Placing models

**Place models by** chooses whether models sit at knob settings or in a simple row.

- **Controls**:

| Control | What it does |
|---|---|
| **Parameters** | Each model is placed at the settings it was captured at. The effect gets one knob for each parameter |
| **Sweep** | The models are placed in list order. The effect gets one **Blend** knob that sweeps through them |

- **Rules**:
  - Switching to **Sweep** and back keeps the values already entered.
  - Switching to **Parameters** with none chosen picks those found in the models' names, or **Gain** if none is found.
  - Removing the last parameter switches to **Sweep**.

### Blend parameters

The knobs the blend offers, each shown as a column in the model table.

- **Available**: when placing models by **Parameters**.
- **Actions**:
  - **+** (**Add a parameter**): lists the parameters not yet used. Adding one fills its empty values from the models'
    names.
  - **×** on a column heading: removes that parameter.
- **Rules**:
  - The parameters are Gain, Drive, Contour, Treble, Middle, Bass, Presence, Tone, Level, Custom A, Custom B and
    Custom C.
  - Each runs from 0 to 10.

### Model table

One row for each capture, with its position and level.

- **Shows**: the columns **Model**, one for each parameter, and **Level**, then the row's buttons.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Model** | The model's name and its architecture badge | Read only |
| Parameter value | The setting the model was captured at | 0 to 10, step 0.1. May be empty |
| **Level** | **Level trim in dB** for this model | -24 to +24 dB, step 0.5. Empty is 0 |
| **↑** **↓** | Moves the model in the sweep | **Sweep** only |
| **×** | **Remove from blend** | |

- **States**:
  - **Empty**: "No models yet. Add models to start the blend."
  - **Model not in the library**: the row reads "Missing: " and the model's identifier.
- **Rules**:
  - A value takes effect when the user presses Enter or leaves the field.
  - With **Parameters**, rows are sorted by the first parameter, then the next, and so on. A row with no value goes
    last.
  - Rows are sorted when the editor opens, when models are added and after **Fill from Names**, but not while typing.

### Add Models dialog

Picks library models to add to the blend, several at a time.

- **Opens from**: **+ Add Models**.
- **Shows**: "{n} shown" and a row for each model with a tick box, its name, pack and architecture, sorted by name.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Search models** | Filters by name, pack or category | Has focus when the dialog opens |
| Pack list | Limits the list to one pack | **All packs**, packs already in the blend (marked "(in blend)"), other packs by name, then **Not from a pack** |
| **TONE3000…** | Opens the model or IR picker on TONE3000 to import more models | Hidden when TONE3000 is off |
| **Select all shown** | Ticks every model shown that can be added | Disabled when there is none |
| **Cancel** | Closes without adding | |
| **Add {n}** | Adds the ticked models | Disabled at none |

- **States**:
  - A model already in the blend is ticked, cannot be changed, and reads **In blend**.
  - No match: "No models match."
- **Rules**:
  - Ticks are kept while the search or pack changes.
  - Duplicates are shown once. Models whose file is missing are left out.
  - In the TONE3000 picker, selecting a model adds that one. **Add All to Blend** adds the whole tone.
  - A notice says how many models were added.
- **See also**: [resources.md](resources.md), [tone3000.md](tone3000.md)

### Values from names

Captures often carry their settings in their names, and the editor reads them.

- **Actions**: **Fill from Names** fills empty values from the models' names.
- **States**: **Fill from Names** is disabled with **Sweep** or when there are no models.
- **Rules**:
  - A parameter is read from a short token with a number, such as "G5" or "Gain 5" for Gain 5, "T6" for Treble 6 or
    "Mid 4" for Middle 4.
  - "T" means Tone on a pedal and Treble on anything else.
  - Values the user has entered are never overwritten.
  - When the first models go into an empty blend, the parameters that differ between at least two of them are chosen.
    If there are none, the blend uses **Sweep**.
  - The three custom parameters are never read from names.

### Match Levels

Evens out how loud the models are by setting their level trims.

- **Actions**: **Match Levels** sets each trim from the loudness stated in the model's file.
- **States**:
  - Disabled with fewer than two models.
  - Busy: "Matching…".
  - Done: "Matched {n} model levels", and how many models state no loudness and kept their trim.
  - Not possible: "Levels not matched. Fewer than two of these model files state their loudness. Set the Level trims by
    ear."
- **Rules**: each model is brought to the middle loudness of the set, to the nearest 0.5 dB.

### Blend warnings

A live list of things that will stop the blend working as expected.

- **Shows**:
  - "A blend needs at least two models."
  - "{n} models are not in your library, so they will not play."
  - "{n} models have no {parameter} value."
  - "{n} models share {position}: the knobs reach only one model at each."
- **Rules**: warnings do not prevent saving.

### Split by voicing

Turns a blend that mixes several voicings of an amp into one blend for each.

- **Available**: on the shared-position warning, when the models' names show more than one voicing. A voicing is what is
  left of the name without its settings.
- **Actions**: **Split by voicing** asks 'Split "{name}" into {n} blends, one for each voicing ({names})? Each is saved
  now.'
  - **Split**: saves the blends as "{name} – {voicing}" and shows "Saved {n} blends".
  - **Keep One Blend**: changes nothing.
- **Rules**: the editor stays open on the first of the new blends, which takes the place of the original.

### Try strip

Knobs for moving through the blend and seeing, or hearing, which models play.

- **Shows**:
  - The label **Try** and one knob for each parameter that has a value on some model. With none, one **Blend** knob.
  - "Playing: {model}", or "Mix: {model} {x}% / {model} {y}%" while two are crossfading. A model with under 2% is left
    out.
  - A note saying whether the changes can be heard.
- **Rules**:
  - Parameter knobs run from 0 to 10 in steps of 0.1. The **Blend** knob runs from 0 to 1 in steps of 0.01.
  - Knobs start at the effect's own values. Without an effect, parameters start in the middle of the captured values and
    **Blend** starts at 0.
  - When the editor was opened from an effect, the **Try** knobs move that effect's knobs. **Save** keeps them there.
    Leaving without saving moves them back, without asking.

### Hearing blend edits

A blend opened from an effect plays on that effect while it is edited.

- **States**:
  - From an effect, own blend: "Changes play in the chain as you make them. Cancel puts the saved blend back."
  - From an effect, factory blend: "Save to hear the changes in the chain."
  - Not from an effect: "The Try knobs show which models play. To hear the blend, open it from its effect in the chain."
- **Rules**: each edit is heard about half a second after it is made.

### Saving a blend

Checks the blend, then stores it for every preset that uses it.

- **Actions**:
  - **Save**: stores the blend and closes the editor.
  - **Cancel**, **×**, Escape or a press outside: closes the editor. If anything changed, it
    [asks whether to save](shell.md#save-question) first. A blend that cannot be saved keeps the editor open.
- **States**: saving is refused with a message when:
  - the name is empty: "A blend needs a name to be saved."
  - another blend has the name, ignoring case: 'A blend named "{name}" already exists. Choose a different name.'
  - there are no models: "A blend needs models to be saved."
- **Rules**:
  - The blend's category is that of most of its models: pedal, preamp, amp, full rig or cab.
  - The blend remembers the pack its models came from, when they all came from one.

### Deleting a blend

Removes a saved blend that nothing uses.

- **Available**: **Delete** is shown for a saved blend that is not a factory blend.
- **Actions**: **Delete** asks 'Delete "{name}"? This cannot be undone.'
- **States**: in use: "Delete blocked. Blend is used by …", naming the current chain, up to three presets, composite
  effects and the global effects that use it.

### Factory blends

Blends that come with the app can be edited but not deleted.

- **Rules**:
  - Saving an edit keeps the user's version in place of the factory one.
  - Deleting the user's version brings the factory one back.

### Starting a blend

The ways to begin a blend from models the user already has or has found.

#### Blend from a pack or selection

Makes a blend from a library pack or from selected models.

- **Opens from**:
  - **Create Blend** in a pack's **Models** tab, in the library or the picker, for packs with two or more models.
  - **Create Blend** with two or more library models selected.
- **Rules**:
  - The editor opens with a new, unsaved blend, its models placed from their names. A blend from a selection is named
    "Selected ({n})".
  - If a blend with exactly the same pack and models exists, it opens instead.
- **See also**: [resources.md](resources.md)

#### Blend from a TONE3000 tone

Imports a tone's models and makes a blend of them.

- **Opens from**: **Create Blend** on a tone with two or more models.
- **Actions**: when it was started from a model's effect, saving the blend asks 'Replace "{effect}" with the blend
  "{name}"? The blend takes its place in the chain.' with **Replace** and **Keep**.
- **States**:
  - Needs a TONE3000 sign-in when models have to be imported.
  - Fewer than two models imported: "Blend creation failed. A blend needs at least two imported models."
- **Rules**:
  - The editor opens with a new, unsaved blend named "{tone} Blend". Leaving without saving keeps the imported models
    but no blend.
  - If the same blend was made before, that one opens.
- **See also**: [tone3000.md](tone3000.md)

#### Blend from a drop on the chain

Dragging a pack onto the chain adds it as a blend, without opening the editor.

- **Actions**:
  - Drop on an effect: replaces the effect with the blend.
  - Drop on a connection: adds the blend there.
- **Rules**: a blend already made from the same pack and models is used again. Otherwise a new one is saved.
- **Keys**: on touch, hold the pack before dragging.
- **See also**: [signal-chain.md](signal-chain.md)

### Sharing blends

Blends can be saved to a file with their models and brought in again.

- **Opens from**: the blend list in Settings.
- **Actions**:
  - **Export**: asks where to save a .namz file holding the blend and its models. Missing models are left out.
  - **Import .namz**: adds the file's models and saves its blend as a new one.
- **States**:
  - Done: "Blend imported" and the blend's name.
  - Wrong file: "Import failed. The file is not a blend archive."
- **Rules**: models already in the library are used again rather than copied.
- **See also**: [settings.md](settings.md)

## Composite effects

A composite is a whole chain saved as one effect, with only the chosen controls showing.

- **Available**: when **Composite Effects** is on. Composites already in presets play either way.
- **Rules**: a composite is edited as if it were a preset: it becomes the current sound and its chain can be heard and
  changed.
- **See also**: [effect-panel.md](effect-panel.md), [signal-chain.md](signal-chain.md)

### Starting a composite

Begins a composite from nothing, from another composite or from the current chain.

- **Actions**:
  - **+ New Composite** in Settings: opens an empty composite named "New Composite Effect".
  - **Clone** in Settings: opens a copy of an existing composite.
  - **Create Composite Effect…** in the preset menu: saves the current chain as "{preset} Composite" and opens its
    properties.
- **States**: creating one from the current chain is refused when:
  - there is no preset: "No active preset. Load or build a signal chain first."
  - the chain is empty: "Signal chain is empty. Add at least one effect before saving as a composite."
- **Rules**:
  - Unsaved preset changes are [asked about](presets.md#unsaved-changes-question) before a composite opens for editing.
  - **Create Composite Effect…** is hidden while a composite is being edited.

### Opening a composite

Opens an existing composite for editing in place of the current preset.

- **Opens from**:
  - **Edit** in the composite list in Settings.
  - **Edit Composite** in the effect panel of a composite effect.
  - A composite named in the list of uses of a model or IR.
- **Rules**:
  - Unsaved preset changes are [asked about](presets.md#unsaved-changes-question) first.
  - It opens on the **Signal Chain** tab of the Play view.

### Composite editing banner

A bar in the chain area that shows a composite is being edited.

- **Shows**: "Composite Effect:" and the name.
- **Controls**:

| Control | What it does |
|---|---|
| **Signal Chain** | Shows the inner chain and the selected effect |
| **Properties** | Shows the composite's details and exposed controls |
| **Save** | Saves the composite |
| **Save As** | Saves it as a new composite |
| **Cancel** | Leaves composite editing, asking first about unsaved changes |

- **Rules**: while a composite is being edited:
  - there are no scenes and no Multi-Rig.
  - the preset toolbar's save saves the composite, and its edit button opens **Properties**.
  - the effect picker leaves out this composite and any that contains it.
  - undo and redo work as they do for a preset.

### Composite details

The composite's name and description, on the **Properties** tab.

- **Shows**: the heading "Composite: {name}".
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Design** | Opens the [layout designer](#layout-designer) for the composite | |
| **Name** | Names the effect | Empty becomes "Untitled" |
| **Effect Category** | The kind of effect | **Channel Strip** (default), Amplifier, Cabinet, Dynamics, Equalizer, Modulation, Delay, Reverb, Utility |
| **Description** | Free text | |
| **Author** | Free text | |
| **Tags** | Words for searching, separated by commas | |

- **States**: **Design** on a composite never saved: "Save composite first. Save the composite so its exposed controls
  are registered, then design its layout."
- **Rules**: changes apply at once and mark the composite unsaved.

### Exposed parameters

Chooses which inner controls appear on the composite.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Param ID** | A fixed identifier | param1, param2 and so on. Must be unique |
| **Display name** | The control's label | The inner parameter's name |
| **Target effect** | The inner effect it controls | |
| **Effect parameter** | The parameter it controls | |
| **Min**, **Max**, **Default** | The range offered and the starting value | The inner parameter's own |
| **Unit** | The unit shown | The inner parameter's own |
| **Taper curve** | How the control's travel maps to the value | **Linear**, **Log**, **Exp** |

- **Actions**:
  - **+ Expose Parameter**: adds a row set to the first effect's first parameter.
  - **↑** and **↓**: change the order the controls appear in.
  - **×**: removes the row.
- **States**:
  - Empty: "No exposed parameters. Click + Expose Parameter to surface an inner knob or switch."
  - The inner effect was removed: a **Missing effect** badge.
- **Rules**: choosing another effect or parameter fills in the name, range, default and unit again.

### Exposed models and IRs

Chooses which inner model or IR selectors appear on the composite.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Model or IR ID** | A fixed identifier | resource1, resource2 and so on. Must be unique |
| **Display name** | The selector's label | **Amp Model**, **Cabinet IR** or **File**, by type |
| **Target effect** | The inner effect | Only effects with a model, IR or module slot |
| Type | Model or IR | Follows the target effect |
| **Inner slot index** | Which slot of the inner effect | 0 or more |
| **Allow browsing local files** | Lets the user pick a file as well as a library item | On |

- **Actions**:
  - **+ Expose Model or IR**: adds a row.
  - **×**: removes the row.
- **States**: empty: "No exposed models or IRs. Click + Expose Model or IR to surface an inner model or IR slot."
- **Rules**:
  - Hosted plugins cannot be exposed.
  - Rows cannot be reordered.

### Saving a composite

Stores the composite and updates every preset that uses it.

- **States**:
  - Saved: 'Composite "{name}" saved'.
  - "Cannot save composite" when an exposed parameter, model or IR has no identifier, or shares one with another row.
- **Rules**: a saved composite is listed in the effect picker under its own Composite category.

### Deleting a composite

Removes a composite from the list in Settings.

- **Actions**: **Delete** asks 'Delete "{name}"? This cannot be undone.'
- **States**: disabled while in use: "In use — remove from presets or chains before deleting".

## Custom effects

Effects written by the user or others, loaded from a module file (.wasm).

- **Available**: when **Custom Effects** is on. While it is off, no module runs and none is listed.
- **Rules**: modules are not included in shared presets or packs. The person receiving one adds the module themselves.

### Loading a module

Adds an effect to the chain and gives it a module to run.

- **Opens from**: **Custom Effect** in the effect picker, then the module selector in its effect panel.
- **Actions**:
  - Choose a module from the library's list.
  - Browse for a module file. Its path is shown under the selector.
  - Clear the module.
- **States**: with no module, or one that was refused or stopped, the effect passes its input through unchanged.
- **Rules**:
  - A module that is stopped while playing stays stopped until the module or preset is loaded again.
  - A module on a network share is refused.

### Module controls

Once loaded, the effect takes its face from what the module declares.

- **Shows**:
  - The module's own name, category, description and picture. Without them, those of the plain **Custom Effect**.
  - A control for each parameter it declares, in its order. One with named values is a selector.
  - A selector for each extra file it needs, such as an IR.
  - The controls every custom effect has: **Mix**, and **Input Gain** and **Output Gain** among the advanced controls.
- **Rules**: the controls can be automated and mapped to MIDI like any other effect's.
- **See also**: [effect-panel.md](effect-panel.md)

### Saving a custom effect

Keeps a module as a named effect in the effect picker.

- **Available**: when the effect has a module.
- **Opens from**: **Save to Library…** under the module selector.
- **Shows**: a modal titled **Save Custom WASM Effect**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Custom effect name** | Names the effect | The effect's name |
| Category | Where the effect is listed | utility (default), drive, eq, modulation, delay, reverb, dynamics, amp |
| **Description** | Free text | |
| Tags | Words separated by commas | |
| **Export Bundle…** | Saves the module and these details as a file | Disabled without a name or a module file |
| **Cancel** | Closes without saving | |
| **Save to Library** | Saves it and links it to the effect in the chain | Disabled without a name |

### Saved custom effects

Saved custom effects can be added like any built-in effect.

- **Shows**: each is in the effect picker under its category, with a **Custom** badge.
- **Actions**:
  - Add it to the chain: loads its module and starting values.
  - Delete it in **Custom WASM Effects** in Settings, which asks 'Delete "{name}"? This cannot be undone.'
- **See also**: [settings.md](settings.md)

## Layout designer

A view that fills the window, for drawing a custom face for an effect.

- **Available**: when **Effect Layout Editor** is on.
- **Opens from**:
  - The layout picker in the effect panel: edit a layout, start from a copy, or **New layout…**.
  - **Edit** and **Duplicate** in the layout list in Collections.
  - **Design** in a composite's properties.
- **Shows**: a toolbar at the top, the [Add list](#adding-elements) on the left, the layout on a drawing surface in the
  middle, the layers above the properties on the right, and a status line at the bottom.
- **Rules**:
  - The surface takes all the room the panels leave. Each panel scrolls on its own, so the surface never scrolls away.
  - A blend can have a layout of its own. The designer then offers the blend's own controls and names the blend by name.
  - Which layout an effect shows is chosen in the layout picker. [Saving](#saving-a-layout) also chooses it.
- **Small windows**:
  - Narrower: the Add list becomes an **Add** button in the toolbar that opens the same list as a flyout, and the file
    actions move into a **More** menu.
  - Smallest: the surface stays at the top, with the tabs **Properties**, **Layers** and **Add** below it. Selecting an
    element opens **Properties**.
- **See also**: [effect-panel.md](effect-panel.md), [resources.md](resources.md), [open-questions.md](open-questions.md)
  for where a UI does not yet follow this

### New and factory layouts

What the designer starts from.

- **Rules**:
  - A new layout is named after the effect, with a number added when the effect already has a layout of that name.
  - It has the effect's main parameters in rows of four: toggles for on/off parameters, knobs for the rest. Advanced
    parameters and model and IR selectors are left out, and wait in the Add list.
  - A factory layout opens as a copy named "{name} (copy)", and says so. Saving makes a layout of the user's own. The
    factory one never changes.
  - An existing layout of the user's own is edited in place.

### Designer toolbar

The layout's name, and the tools that act on the whole design.

- **Controls**, from left to right:

| Control | What it does | Range / default |
|---|---|---|
| × | [Closes the designer](#closing-the-designer) | |
| **Name** | The name shown in the layout picker | Up to 60 characters. Empty uses the effect's name |
| Effect | The effect, and the blend for a blend | Read only |
| **Unsaved** | Shown while there are changes that have not been saved | |
| **Undo**, **Redo** | Step through changes. The tooltip gives the number of steps | Disabled when there are none |
| **Grid** | Shows the grid and turns snapping to it on | On each time the designer opens |
| **Preview** | Shows the layout as the effect panel draws it, and lets it be played | Off each time the designer opens |
| Zoom out, zoom in | Changes the zoom by 25%, with the zoom shown between them | 25% to 300% |
| **Fit** | Shows the whole layout | |
| **1:1** | Sets the zoom to 100% | |
| **Import…**, **Export…** | [Reads or writes a layout file](#exporting-and-importing-layouts) | |
| **Reset** | Replaces the design with a new layout's | |
| **Duplicate** | [Goes on with a copy](#duplicating-a-layout) | |
| **Delete** | [Deletes the layout](#deleting-a-layout) | Disabled for a layout that has never been saved |
| **Save** | [Saves the layout](#saving-a-layout). The main button | |

- **Rules**:
  - Every button that has a key names it in its tooltip.
  - **Reset** keeps the name and does not ask, as it can be undone. It shows "Layout reset to default".
  - When room is short, the actions from **Import…** to **Delete** move into the **More** menu. **Save** always stays.

### Adding elements

The Add list has everything that can be put on the layout.

- **Opens from**: the left of the designer, the **Add** button in a narrower window, and **Add…** in the surface's
  [menu](#element-menu).
- **Shows**: **Decoration** first, then the controls not yet on the layout, under **Controls**. Each control is marked
  **Slot**, **Switch**, **Knob**, or **Advanced** for an advanced one that is not a switch.
- **Controls**:

| Control | What it does |
|---|---|
| **Text Label** | Adds "New Label" in white |
| **Rectangle** | Adds a see-through black rectangle with a white border |
| **Bypass Footswitch** | Adds a round red rectangle that already switches the effect on and off |
| **Background Image** | Opens the [Image picker](#image-picker), and adds the image chosen there as the next background |
| **Background** | Adds a dark solid colour as the next background, which can be changed to a gradient |
| **All remaining controls** and their number | Places every control in the list as one step. Shown when there is more than one |
| A model or IR selector | Adds the selector |
| A parameter | Adds its control |

- **States**:
  - Every control is placed: "Every control is placed".
  - Two backgrounds already used: both background rows are disabled with "Both layers used".
  - The layout uses the [standard controls](#standard-controls-on-the-layout): the controls are replaced by a line that
    says so.
- **Rules**:
  - Each parameter, model selector and IR selector can be placed once.
  - Controls and text go to the first free place, so that nothing lands on top of another element. On a full layout they
    go to the middle, each a little further on. Rectangles go to the middle of what is in view.
  - What is added is selected. Adding never replaces the properties panel.

### Drawing surface

The layout itself, where elements are selected, moved and sized.

- **Shows**:
  - Controls, and the standard controls, as the effect panel draws them, at their default values.
  - An outline round the element under the pointer, and a stronger one round the selected element.
  - An outline where a rectangle is hidden just now by its **Visible** setting.
  - "Not shown in the panel: this effect has no such parameter" on a control the effect does not have.
  - A **PWR** badge on a rectangle that switches the effect on and off.
- **Actions**:
  - Press an element to select it. Press a background to select it when nothing is in front. Press outside the layout to
    select the layout itself.
  - Drag an element to move it.
  - Drag a corner of a selected rectangle, or of the standard controls, to size it. The opposite corner stays put.
  - Drag the right edge of a selected model or IR selector to set its width.
  - Double-press a text label to edit it in place. Enter or leaving it accepts, Escape cancels, and empty text is
    ignored.
- **Rules**:
  - Only one element is selected at a time.
  - A press that moves less than a few pixels selects and does not move.
  - Elements stay inside the layout, measured by the size they are drawn at. A rectangle is at least 16 by 16.
  - From back to front: backgrounds, rectangles, controls, text labels. A rectangle that switches the effect on and off
    is in front of everything in the effect panel.
  - Colours, sliders and sizes change the drawing while they are being changed, not only afterwards.

#### Snapping and guides

What a dragged element lines up with.

- **Shows**: a line across the surface wherever the dragged element lines up with something.
- **Rules**:
  - An element lines up with the edges and centres of the other elements and of the layout when it comes within a few
    pixels of them. This comes before the grid.
  - It snaps to the grid step only while the grid is on.
  - Escape during a drag puts the element back.
- **Keys**: hold Alt while dragging to place freely, without guides or grid.

#### Moving around the surface

Panning and zooming a layout that is larger than the room for it.

- **Actions**: drag an empty area or a background to pan.
- **Rules**:
  - The designer opens with the whole layout in view, at no more than 100%.
  - Zooming with the wheel or by pinching keeps the point under the pointer in place.
  - The grid's lines thin out when zoomed far out.
- **Keys**: the wheel pans up and down, with Shift sideways, and with Ctrl/Cmd it zooms.
- **Small windows**: pinch to zoom, and drag with two fingers to pan from anywhere.

#### Element menu

The menu of what can be done with the element under the pointer.

- **Opens from**: the secondary button, or a long press on touch.
- **Actions**:
  - On an element: **Cut**, **Copy**, **Paste**, **Duplicate**, **Bring forward**, **Send backward**, **Delete**.
  - On an empty area: **Paste** and **Add…**.
- **Rules**:
  - It selects the element first, and names each action's key.
  - An action that does not apply is left out: a control cannot be duplicated, and the standard controls cannot be
    copied.
- **See also**: [Copying elements](#copying-elements), [Stacking order](#stacking-order)

### Copying elements

Cut, copy, paste and duplicate for what is on the layout.

- **Available**: for controls, text labels and rectangles.
- **Rules**:
  - A copy lands two grid steps from the last one, and is selected. What was cut goes back to where it was.
  - A control can be on the layout once. Pasting one that is already there does nothing but say "That control is already
    on the layout".

### Stacking order

**Bring forward** and **Send backward** change what is in front.

- **Rules**:
  - An element moves one place among those of its own kind. Text is always in front of controls, controls in front of
    rectangles, and rectangles in front of backgrounds.
  - The two backgrounds change places.

### Layers list

A list of everything on the layout, for selecting what is hard to press on the surface.

- **Shows**: **Layout** first, then **Labels**, **Controls**, **Rectangles** and **Backgrounds**, front-most first in
  each. Every row has a name and a kind. Empty groups are left out.
- **Actions**:
  - Select a row to select that element. **Layout** shows the settings of the whole layout.
  - Open the [menu](#element-menu) on a row.
- **Rules**:
  - The row of the element selected on the surface is marked and scrolled into view.
  - With the standard controls in use, **Controls** has one row, **Standard controls**, which selects their block.
  - A control that the effect does not have is marked.

### Status line

One line at the bottom that says what is selected and what can be done with it.

- **Shows**:
  - With an element selected: its kind and name, its position, its size, and the keys that act on it.
  - With nothing selected: the layout's size, and how to add, pan and zoom.
  - In preview: that the controls play the effect, and how to go back to editing.
- **Rules**: the position and size follow a drag as it happens.
- **Small windows**: it leaves out the keys.

### Properties list

Shows the settings of whatever is selected, in groups that fold.

- **Actions**: press a group's title to fold or unfold it.
- **Rules**:
  - With nothing selected, it shows the settings of the whole layout.
  - Folded groups are remembered and apply to every element that has the same group.
  - A number is applied on Enter or on leaving the field, and is brought into its range. Clearing an optional number
    returns it to its default.
  - A typed position or size is used as typed. It does not snap to the grid.
  - Opacity and scale have a slider with the number beside it.
  - What is still being typed is kept when another element is selected, or the layout is saved, copied or exported.

#### Colour field

The way every colour in the designer is chosen.

- **Shows**: a swatch of the colour, its hex code, and **Default** or **Theme** where the colour can be handed back.
- **Actions**:
  - Press the swatch to open a picker with hue, saturation and lightness and a row of ready-made colours.
  - Type a hex code, with or without the #.
- **Rules**: the layout follows while a colour is being chosen, and the whole choice is one undo step.

### Aligning elements

**Align to Canvas** lines the selected element up with the edges or middle of the layout.

- **Available**: for a control, a text label, a rectangle or the standard controls.
- **Actions**: align left, centre horizontally, align right, align top, middle vertically, align bottom.
- **Rules**: the six buttons are pictures with tooltips, and use the size the element is drawn at.

### Control properties

The settings of one placed knob, toggle, slider, model selector or IR selector.

- **Actions**: **Remove from Layout** takes the control off the layout. It goes back to the Add list.

#### Control basics

What the control is and where it sits.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Binding** | The parameter, model or IR it controls | Read only |
| **Type** | How it is drawn | **Knob**, **Toggle**, **Slider**. A model or IR is always a dropdown |
| Position X, Y | Where it sits | In the layout's own pixels |
| **Width** | The room for the name of the model or IR. A longer name ends in "…" | Model or IR only, 120 or more. Empty fits the name |

- **States**: the effect has no such parameter: the control says that it is left out where the layout is shown.

#### Control labels

How the control's name and value are written.

- **Available**: for every control, model and IR selectors included. A selector has no value settings.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Hide Label** | Leaves the name out | Off |
| **Override** | A name to show instead of the parameter's | Empty |
| Position | Where the name goes | **Top**, **Bottom**, **Left**, **Right**, **Hidden** |
| **Color** | The name's colour | The layout's. **Default** returns to it |
| **Size** | The name's text size | 6 to 96. Empty uses the layout's |
| **Value Size** | The value's text size | 6 to 96. Empty uses the layout's |
| **Show Value** | Shows the value beside the control | |
| **Value Color** | The value's colour | The layout's. **Default** returns to it |

#### Knob style

How a knob is drawn when it does not use its own pictures.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Knob Style** | The built-in look | **Default**, **Pedal**, **Amp**, **Minimal**, **Custom Image** |
| Custom image | The picture for **Custom Image**, with browse and clear | |
| **Diameter** | The knob's size | 16 to 512, default 38 |
| **Cast Shadow** | Casts a shadow from the layout's light. Toggles have it too | On. Shown only when the layout casts shadows |

#### Image knobs

Draws a knob from pictures. The same settings exist for one knob and for the whole layout.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Image Knob** | How the picture is used | None, **turning face** (one picture that rotates) or **Filmstrip** (one picture of many frames) |
| **Face Image** / **Frames Image** | The picture | |
| **Frames** | Number of frames in the filmstrip | 2 to 1024, default 64 |
| **Columns** | Frames in each row | 1 to 1024, default 1 (a vertical strip) |
| **Min Angle**, **Max Angle** | Where a turning face starts and ends | -360 to 360, default -135 and 135 |
| **Clip Circle** | Cuts a turning face to a circle | On |
| **Base Image** | A still picture behind the knob | |
| **Glare Image** | A still picture in front of the knob | |

- **Rules**:
  - With no picture of its own, a knob uses the layout's, shown as **Layout's knob**. The layout's picture applies only
    to knobs whose style is **Default**.
  - Frames and columns are filled in when the picture is a strip of square frames.

#### Image toggles

The size and pictures of one toggle.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Width** | The toggle's width | 8 to 512, default 36 |
| **Height** | The toggle's height | 8 to 512, default 20 |
| **Off Image**, **On Image** | A picture for each state | |
| **Switch Strip** | One picture holding both states and any frames between | |
| **Strip Frames** | Frames in the strip: off is the first, on the last | 2 to 1024, default 2 |

#### Image sliders

The length and pictures of one slider.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Length** | The slider's length | 24 to 2048, default 80 |
| **Track Image** | The picture behind | |
| **Thumb Image** | The picture that moves | |
| **Slider Strip** | One picture of many frames, drawn whole for each position | |
| **Strip Frames** | Frames in the strip, first at the bottom of the travel | 2 to 1024, default 64 |

- **Rules**: a strip with tall frames makes the slider vertical.

### Text label properties

The settings of one piece of text.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Text** | The words | Empty becomes "Label" |
| Position X, Y | Where it sits | In the layout's own pixels |
| **Font** | The typeface | Default, one of eight common typefaces, or a name typed in |
| **Font Size** | The text size | 4 to 200, default 14 |
| **Weight** | How heavy the text is | **Normal** (default), **Semibold**, **Bold** |
| **Color** | The text colour | White |
| **Align** | **Left**, **Center** or **Right** | **Center** |

- **Actions**: **Delete Label** removes it.

### Rectangle properties

The settings of one rectangle, used as a panel, a light, a picture or a footswitch.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Visible** | When it is shown | **Always**, **When Enabled**, **When Bypassed** |
| **On Click**: **Toggle Bypass** | Pressing it switches the effect on or off | Off |
| Position X, Y | Where it sits | In the layout's own pixels |
| Size W, H | Its size | 16 or more, starts at 160 × 100 |
| **Fill** | The fill colour | Black |
| **Fill Opacity** | How solid the fill is | 0 to 100%, starts at 25% |
| **Border** | The border colour | White |
| Border width | The border's thickness | 0 to 40, starts at 1 |
| **Radius** | How round the corners are | 0 to 500, default 0 |
| **Image** | A picture inside it | None |
| **Fit** | How the picture fills it | **Contain** (default), **Cover**, **Stretch** |

- **Actions**: **Delete Rectangle** removes it.
- **Rules**: the first picture given to a rectangle clears its fill and border.

### Background properties

The settings of one of the layout's two background layers.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Type** | What the layer is | **Solid Color**, **Gradient** or **Image** |
| **Color** | The solid colour | Dark blue-grey |
| **Gradient** | The gradient, written as text | Dark, top to bottom |
| **Image** | The picture, for an image layer | |
| **Size Mode** | How the picture fills the layout | **Contain** (default), **Cover**, **Stretch**, **Tile**, **Custom Scale** |
| Scale | The picture's scale, for **Custom Scale** | 10 to 300%, default 100% |
| **Offset X**, **Offset Y** | Moves the picture | 0 |
| **Opacity** | How solid the layer is | 0 to 100%, default 100% |

- **Actions**: **Remove Background** removes the layer.
- **Rules**: changing the type and back again keeps the colour, gradient or picture it had.

### Layout properties

The settings of the whole layout, shown when nothing is selected.

- **Actions**: **Preview at panel size…** opens the [preview](#preview-at-panel-size).
- **See also**: [Image knobs](#image-knobs) for the **Knobs** group, which sets the picture for every knob without its
  own.

#### Canvas

The layout's size, its grid, and which controls it shows.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Width**, **Height** | The layout's own size | 200 to 4096 by 150 to 4096. At least 400 × 280 for a new layout |
| **Snap (px)** | The step that dragging and sizing snap to | 1 to 64, default 8 |
| **Controls** | Whether the layout has its own controls or is a backdrop behind the effect's | **Placed on the layout** (default), **Standard, on a backdrop** |

- **Rules**:
  - A smaller size moves nothing. Elements left outside can still be selected in the layers list.
  - The grid step is kept with the layout.
  - Changing to the standard controls keeps the controls already placed. They are not shown, and come back when it is
    changed back.

#### Layout theme and text

Colours and text shared by every control on the layout.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Theme** | The colour theme inside the layout | **Inherit (app theme)** (default), **Dark**, **Light**, **Classic** |
| **Label Color** | Colour of control names | The theme's. **Theme** returns to it |
| **Value Color** | Colour of control values | The theme's. **Theme** returns to it |
| **Label Size** | Text size of names | 6 to 96, default 10 |
| **Value Size** | Text size of values | 6 to 96, default 9 |
| **Font** | Typeface name for names and values | **Theme font** |
| **Label Width** | Widest a name may be before it is cut short | 16 to 2048, default 80 |

- **Rules**: a control's own colour or size wins over the layout's.

#### Layout switches

The picture used for every toggle that has none of its own.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Off Image**, **On Image** | A picture for each state | |
| **Switch Strip** | One picture holding all the frames | |
| **Strip Frames** | Frames in the strip | 2 to 1024, default 2 |
| **Width** | The switch's width | 8 to 512, default 36 |
| **Height** | The switch's height | 8 to 512. **Auto** keeps the picture's shape |

- **Rules**: this applies to the standard controls too when the layout uses the standard controls.

#### Layout shadows

One light that casts shadows from every knob and toggle.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Cast Shadows** | Turns shadows on | Off |
| **Light From** | Where the light is. Shadows fall the other way | Eight directions, default **Top left** |
| **Light Height (°)** | Lower casts longer shadows | 15 to 80, default 45 |
| **Softness (%)** | How blurred the shadows are | 0 to 100, default 40 |
| **Darkness (%)** | How dark the shadows are | 0 to 100, default 50 |

#### Fit to panel

How the layout is sized in the effect panel.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Mode** | **Fit width**, **Fit width and height** or **Fixed size** | **Fit width** |
| **Max Scale** | The largest it is drawn, as a multiple of its own size | 0.25 to 8, default 1 |
| **Min Scale** | The smallest it is drawn. Below that the panel scrolls sideways | 0 to 8, default 0 |
| **Align** | Where a layout narrower than the panel sits: **Centre** or **Left** | **Centre** |

#### Compatibility

Names the features in use that older versions of the app cannot draw.

- **Available**: when the layout uses any.
- **Rules**: those versions show the standard controls instead.

### Standard controls on the layout

The effect's own controls, drawn on the layout as one block that can be moved and sized.

- **Available**: when **Controls** is **Standard, on a backdrop** in the layout's properties.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Main Tab Only** | Shows only the main controls, with no tabs | Off |
| **Group Panels** | Draws each group's heading and panel | On |
| **Left (px)**, **Top (px)** | Where the controls start | 0 |
| **Width (px)** | The box the controls wrap within | Empty is the layout's width |
| **Height (px)** | The height the controls shrink to fit | Empty is any height |
| **Fit to Canvas** | Sizes the box to the layout with even margins | |
| **Clear** | Removes the box | Shown when there is one |
| **Scale X**, **Scale Y** | Stretches the controls | 0.1 to 3, default 1 |
| **Reset to 1:1** | Returns both scales to 1 | |

- **Actions**: drag the block on the surface to move it, or its corners to set its box.
- **Rules**:
  - Selecting the block shows these settings.
  - Setting only one side of the box takes the other from the space left on the layout.
  - The controls never shrink below 20%.

### Images

The pictures used in layouts, kept in one library shared by all layouts.

- **Rules**:
  - Images can be PNG, JPG, GIF, WebP or SVG.
  - Smaller copies of a large image are made in the background, and the one that suits the size on screen is used.
  - The app's own images are marked **Factory** and cannot be changed.

#### Image picker

A list of thumbnails for choosing an image wherever a property needs one.

- **Shows**:
  - The chosen image. Opening it shows the tabs **All**, **Knob**, **Background**, **Switch** and **Misc**, each with
    a count.
  - A thumbnail, file name, category and size for each image, with **Your images** above **Factory**.
- **Actions**:
  - Select an image to use it, or **No image** to clear the choice.
  - Browse at the foot of the list: adds an image file to the library, files it under the open tab, and uses it.
  - Choose a category for one of the user's own images: files it there. Dragging it onto a tab does the same.
- **States**: a tab with nothing in it: "No {category} images yet. Drag one onto this tab from All to file it here."
- **Rules**:
  - It opens on the chosen image's category, or the one the property is for, or **All** when that is empty.
  - An image not yet filed is shown in the category that matches how it is used.
- **Keys**: Up and Down move through the list. Escape or a press outside closes it.

#### Images in this layout

Lists the images the layout uses, with their sizes, problems and credits.

- **Available**: in the layout's properties, when it uses any image.
- **Shows**: for each image, a thumbnail, file name, pixel size, file size, size in memory, number of smaller copies and
  where it is used.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Replace** | Uses another library image everywhere this one is used | One undo step |
| **Licence** | The licence the image was shared under | **Not set**, CC0, the six CC BY licences, **My own work**, **Other** |
| **Credit** | The credit the licence asks for | Up to 300 characters |

- **States**: a warning is shown when an image:
  - is not in the image library, so nothing is drawn for it.
  - takes more than 64 MB in memory at full size.
  - is a filmstrip taller than 16,384 pixels, which should be laid out in columns.
- **Rules**:
  - **Licence** and **Credit** cannot be changed on factory images.
  - They are kept with the image, not the layout. They are stored at once, cannot be undone, and go with an exported
    layout.

### Designer preview

Shows the layout as it will look, without editing marks, and lets it be played.

- **Actions**:
  - **Preview** turns it on and off.
  - Turn a control, or choose a model or IR: it changes the effect, as it would in the effect panel.
- **States**: the effect is not in the active chain: "Add this effect to the active chain to interact with live
  preview.", and the controls do not move.
- **Rules**:
  - The Add list, layers and properties are hidden, which gives the surface their room.
  - Nothing can be selected, added or moved while it is on. The selection comes back afterwards.
  - What is played changes the effect's settings, not the design, and is no undo step of the designer.
- **Keys**: P or Escape goes back to editing.

#### Preview at panel size

Shows the layout in effect panels of different sizes.

- **Opens from**: **Preview at panel size…** in the layout's properties.
- **Shows**: "Drawn at {n}% on a {n}× screen", and which smaller image copies are used.
- **Actions**:
  - **Narrow** 360 × 480, **Laptop** 760 × 520, **Desktop** 1200 × 700 and **Large** 1800 × 1000 set the panel's size.
  - **Close** or Escape returns to the designer.
- **Rules**:
  - It opens on **Laptop**.
  - Model and IR selectors, and the standard controls, are drawn as the effect panel draws them.

### Undo in the designer

Every change to the design can be undone until the designer closes.

- **Rules**:
  - Up to 50 steps are kept.
  - A drag is one step. So is a run of arrow-key moves, and a run of changes to one property.
  - Changes to two properties are two steps, even on one element.
  - The name, **Reset** and importing are included.
  - Undoing or redoing keeps the selection while the element is still there.
  - Saving keeps the steps.

### Designer shortcuts

Keys that work in the designer while no text field has focus.

- **Keys**:

| Key | Action |
|---|---|
| Ctrl/Cmd+S | Save. Works in a text field too |
| Ctrl/Cmd+Z | Undo |
| Ctrl/Cmd+Shift+Z, Ctrl/Cmd+Y | Redo |
| Ctrl/Cmd+X, Ctrl/Cmd+C, Ctrl/Cmd+V | Cut, copy and paste the selected element |
| Ctrl/Cmd+D | Duplicate the selected element |
| Delete, Backspace | Remove the selected element |
| Arrow keys | Move the selected element by 1 |
| Shift + arrow keys | Move it by one grid step |
| ], [ | Bring forward, send backward |
| Alt while dragging | Place freely, without snapping |
| G | Turn the grid on or off |
| P | Turn preview on or off |
| +, - | Zoom in or out |
| F | Show the whole layout |
| 0 | Zoom to 100% |
| Escape | Goes back one step: an open picker or menu, the preview at panel size, a drag or text being edited, preview, the selection, then closes the designer |

### Saving a layout

Stores the layout and goes on editing.

- **Actions**: **Save** saves. It reads "Saving…" until the save is confirmed.
- **States**:
  - Saved: "Layout saved", and **Unsaved** goes.
  - Failed: "Layout not saved: {reason}", which stays in the designer until the next save.
  - No answer after 15 seconds: "The layout may not have saved: the engine did not answer. Save again to be sure."
- **Rules**:
  - The designer stays open, so the result can be seen and corrected. It closes only when the save was asked for by
    closing.
  - Changes made while a save is under way are kept, and stay unsaved.
  - The saved layout becomes the effect's default layout.
  - The effect the designer was opened from shows the saved layout from then on. If a saved choice named another face,
    that choice is changed where it was made, as in the [layout menu](effect-panel.md#layout-menu). Saving a layout
    opened from a list changes no saved choice.
  - A small picture of the layout is made for the layout picker, with its backgrounds, pictures and text as they are
    drawn.
  - A layout that uses features older versions of the app cannot draw is marked, and those versions show the standard
    controls instead. **Compatibility** in the layout's properties names those features.

### Duplicating a layout

**Duplicate** carries on editing as a new copy, leaving the original as last saved.

- **Shows**: "Now editing “{name}”. Save to keep it; the original keeps its last save."
- **Rules**:
  - Copies are named "{name} (copy)", then "{name} (copy 2)" and so on.
  - The undo steps are cleared.

### Deleting a layout

**Delete** removes a saved layout and closes the designer. The
[list of layouts](resources.md#effect-layouts-list) asks and deletes in the same way.

- **Available**: for a saved layout of the user's own. Disabled for new layouts and copies not yet saved.
- **Actions**: asks 'Delete "{name}"? This cannot be undone.', then shows 'Layout "{name}" deleted'.
- **Rules**:
  - Saved choices that name the layout are removed with it, so no effect is left pointing at a missing layout. The
    question says when there are any.
  - Those effects then show the [next layout that applies](effect-panel.md#which-layout-is-used).

### Exporting and importing layouts

Layouts can be saved to a file with their images and opened again.

- **Actions**:
  - **Export…**: saves the open design with its images, licences and credits as a .sgfxlayout.zip file. Placed controls
    that wait behind the standard controls are in it too.
  - **Import…**: replaces the open design with one from a file.
- **States**:
  - Done: "Layout imported", with notes such as "2 images could not be used" or "1 control doesn't match this effect".
  - Failed: "Import failed: {reason}".
- **Rules**:
  - An import can be undone and is kept only when the layout is saved.
  - It goes into the layout already open, for the effect already open.
  - The file's images are added to the image library. Each can be up to 64 MB.

### Closing the designer

Leaves the designer, asking first if there are changes to lose.

- **Actions**: × or Escape with nothing selected closes the designer.
- **States**: with unsaved changes it [asks whether to save](shell.md#save-question) first. A save that fails keeps the
  designer open.
- **Rules**:
  - A name or a value still being typed counts as a change.
  - It returns to where it was opened from.
