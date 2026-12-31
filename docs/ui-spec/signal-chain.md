# Signal chain
The bar on the Play view that shows the active preset's effects in order and lets the player build and edit them.

- **Shows**: the scenes strip, the chain with its Input and Output, the wrap button and, on touch, the floating add
  button, above the selected effect's controls.
- **Rules**:
  - Every edit is heard at once and changes the active preset's playing copy only. It is kept by saving the preset.
  - Edits belong to the scene that is playing. Other scenes do not change, except for an effect's own name and its
    channel mode, which apply to that effect in every scene.
  - Effects have no copy, paste or duplicate, and no context menu.
- **See also**:
  - Effect controls, renaming, channel mode, levels and timing: [effect-panel.md](effect-panel.md)
  - Choosing models and IRs, and auditioning them: [resources.md](resources.md)
  - Loading and saving presets: [presets.md](presets.md)
  - Effects applied to every preset: [control-bar.md](control-bar.md)

## Chain display
How the chain is laid out and what each part of it tells the player.

### Chain layout
Input, the effects and Output are drawn left to right in signal order, joined by connectors with an arrow.

- **Shows**:
  - **Input** and **Output** at the ends, always.
  - One tile per effect.
  - A connector between each pair, with a **+** for adding an effect at that point.
  - Parallel branches stacked one above the other between a splitter and its mixer.
- **States**:
  - **No preset yet**: the chain is empty and nothing can be added to it.
  - **Preset loading**: the bar is dimmed and takes no input until the preset is ready.

### Effect tile
A card for one effect in the chain, showing what it is and whether it is on.

- **Shows**:
  - A picture or icon, the effect's name and a second line of detail.
  - A colour for its category.
  - Badges and a clip light.
  - **×** (remove) at the top left and a power button at the top right, on hover. On touch, **×** shows on the selected
    tile, and the power button on the selected tile and on every tile that is off.
- **Rules**:
  - The tooltip gives name, type and badge.
  - Screen readers also hear when the effect is bypassed.

#### Tile name
The name is chosen from what the effect is, what it has loaded and what the player called it.

- **Rules**:
  - First choice: the player's own name for the effect.
  - Next, for an effect that needs a model or IR: the name of the first one loaded (the file name when it is loaded
    straight from a file).
  - Next: the blend, composite effect or custom effect's name.
  - Otherwise: the effect type's name.
  - The second line gives the effect type when the name is something else.
  - When the player has named an effect that has a model or IR loaded, the second line gives the name of that model or
    IR instead.

#### Tile picture
The tile shows the most specific picture there is, else an icon.

- **Rules**:
  - First choice: the thumbnail of the custom layout chosen for the effect.
  - Next: the custom effect's own thumbnail.
  - Next: the stock equipment picture for the effect, or for its category.
  - Otherwise: the effect's icon.
  - The picture stands above the tile's top edge at full size, and fills the tile at compact size.

#### Tile category colours
The tile's colour says which family the effect belongs to.

- **Rules**:
  - Amp (also pedal, preamp, full-rig and channel models), cabinet, equalizer, dynamics, modulation, delay and reverb
    each have a colour.
  - Every other category shares the utility colour.

#### Tile badges
Small marks for the state of an effect and of what it has loaded.

- **Shows**:
  - **OFF**: the effect is bypassed. The tile is also faded and dashed.
  - **A1**, **A2** or **Custom**: the architecture of the loaded neural model, when known.
  - **Warning mark** with a red outline: a model or IR the effect uses is missing. The tooltip lists what is missing.
- **Rules**:
  - A model or IR counts as missing when it is not in the library or its file cannot be found.
  - One that a community preview brought with it is not missing, though the library does not have it.
- **See also**: replacing a missing model or IR, [resources.md](resources.md)

#### Clip light
A small light on every tile, and on Input and Output, that warns of clipping at that point.

- **States**:
  - **Green**: "No clipping".
  - **Red**: "Clipping detected".
  - **Grey**: "No diagnostics data" or "Waiting for diagnostics data".
- **See also**: the selected effect's peak level and timing, [effect-panel.md](effect-panel.md). Tiles show neither.

### Input and Output
The fixed ends of the chain, each with a name, an icon and a clip light.

- **Rules**:
  - They cannot be moved, removed, replaced or switched off.
  - They have no **+** on their outer side.
  - They can be selected. Each has a gain in the effect panel.
  - They cannot be reached with the Tab key.

### Signal flow
Connectors and tiles light up where signal is passing, so a silent point in the chain can be seen.

- **Shows**: lit parts turn light green, with pulses moving along the connectors in the signal's direction.
- **States**:
  - **Lit**: the signal is above about -54 dBFS. It stays lit for about 0.4 seconds after the signal drops.
  - **Unlit**: silence, or no level data from the engine.
- **Rules**:
  - It is on or off, and does not show level.
  - A connector shows the state of the effect it leaves.
  - An effect without a reading of its own is lit when anything feeding it is.
  - Branches keep their branch colour.
  - With reduced motion set on the system, parts light up without movement.

### Wrap button
Switches the chain between one line that scrolls sideways and as many lines as it needs.

- **Available**: hidden while the chain is collapsed and on the **Multi-Rig** tab.
- **Shows**: "Wrap the signal chain onto more lines" or "Show the signal chain on one line", whichever it will do.
- **Rules**:
  - A line breaks only between effects on the main path. A split is never broken across lines.
  - A route is drawn from the end of one line to the start of the next.
  - A chain with more than fits shows a scroll bar. In Rune a plain mouse wheel scrolls one line sideways too; in the
    other two it does not.
  - A wrapped chain grows to about half the window's height, then scrolls up and down.
  - While the pads show, it leaves them room for a row each of pads, stomps and scenes, and scrolls sooner.
  - One line is the default in full-size windows, wrapped in small windows. Each choice is remembered separately.

### Tile size
The chain has two sizes: full tiles, and compact tiles that show only a picture or icon.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Handle under the chain | Drag up for compact tiles, down for full tiles, double-click for full | Full |

- **Rules**:
  - The handle has only these two positions. It does not set a free height.
  - In full-size windows the choice is remembered.
- **Keys**: with the handle focused, Up, Left and Home give compact; Down, Right, End, Enter and Space give full.
- **Small windows**:
  - Starts at full tiles and is not remembered.
  - Where the chain and the effect show together, the chain changes to compact tiles by itself when full tiles would
    take too much of the height, and back when there is room.
  - A size the player picks is kept until the window changes between small and full size.

### Collapse chain
A chevron hides the chain, leaving a thin strip labelled **SIGNAL CHAIN**.

- **Actions**: **Collapse signal chain** and **Expand signal chain**.
- **Rules**:
  - Collapsing also hides the scenes, the wrap button and the floating add button.
  - The selected effect's controls stay on screen.
  - Remembered.

## Editing the chain
Selecting, switching, adding, replacing, moving and removing effects.

### Select an effect
One effect at a time is selected, and its controls show in the effect panel.

- **Shows**: the selected tile has an outline and glow in full colour.
- **Actions**: select a tile, or move keyboard focus to it.
- **Rules**:
  - On loading another preset, the first neural amp or blend is selected. Without one: the same type and category as
    the last selection, then the same type, then the same category, then the first effect.
  - On a scene change the selected effect stays selected when the new scene has it, now with that scene's settings.
  - An effect just added is selected by itself, unless the player selects something else first. A new splitter is not.
  - Removing the selected effect hides its controls. Another is marked by the same rules as on loading a preset, and its
    controls show when it is selected.
- **Small windows**: where the chain and the effect take turns on screen, selecting an effect opens it over the chain, with a way back in its
  header.

### Turn an effect on or off
Bypassing an effect lets the signal pass it unchanged and keeps its settings.

- **Actions**:
  - Press the power button on the tile: **Bypass effect** or **Enable effect**.
  - Use the switch in the effect panel.
  - Flick the tile up or down.
- **Rules**:
  - A flick is a drag that is mostly vertical and does not end on somewhere the effect could be dropped.
  - Input, Output, splitters and mixers cannot be bypassed.
- **Keys**: Space switches the selected effect while focus is in the chain or the effect panel. It does nothing with a
  modifier key held, while typing, or on a control that uses Space itself.
- **Small windows**: on touch, hold the tile briefly before flicking it.

### Add at a connector
The **+** on a connector opens a chooser that adds an effect at exactly that point.

- **Opens from**: **+** on any connector, inside branches as well. It shows on hover or keyboard focus.
- **Shows**: a flyout titled **Add Effect** with a search box, the category list and the effects.
- **Actions**:
  - Select an effect to add it there. The chooser closes.
  - Drag an effect out of the chooser to put it elsewhere.
- **Rules**:
  - Opens on **Favourites** when there are any, else **Recent** when there are any, else the category last looked at
    this session.
  - A new effect is on, with its default settings.
  - The flyout stays with its **+** when the chain changes, and closes if that point is gone.
- **Keys**: Escape closes it and returns focus to the **+**. Moving through the list is as in
  [effect library search](#effect-library-search).
- **Small windows**: on touch the search box is not focused on opening, so the on-screen keyboard stays away.

### Floating add button
A round **+** in the chain's corner with a small menu for adding effects and scenes.

- **Available**: when touch is the main pointer. With a mouse the **+** on a connector and the **+** after the scenes do the
  same. Disabled with no preset. Hidden on the **Multi-Rig** tab.
- **Actions**:
  - **Add Effect…**: opens the [effect library](#effect-library) with its search box focused.
  - **Add Scene…**: adds a scene, as in [Add a scene](#add-a-scene). Not offered while editing a composite effect.
- **Keys**: Escape closes the menu.
- **Small windows**: where the chain has the screen to itself, **Add Effect…** opens the add chooser at the end of the
  chain instead.

### Replace an effect
Puts a different effect in the same place in the chain.

- **Opens from**: double-clicking a tile.
- **Shows**:
  - The effect library, on the effect's own category (**Blends** for a blend).
  - The title "Replace {name}" and the hint "Click an effect to use it instead, or drag one anywhere in the chain."
  - A **Current** badge on the effect in use.
- **Actions**:
  - Select another effect to replace it. The library closes.
  - Select the current effect to close the library and change nothing.
  - Drag an effect from the library onto any tile to replace that one, without opening replace first.
- **Rules**:
  - The new effect is on and has its default settings.
  - If the effect being replaced goes away, the library stays open for adding.
  - Double-clicking Input, Output, a splitter or a mixer opens the library for adding.

### Use a new blend
After saving a blend that was started from an effect's model picker, the app offers to put it in the chain.

- **Shows**: a modal, "Use the New Blend?", asking whether to replace the effect with the blend.
- **Actions**:
  - **Replace**: the blend takes the effect's place.
  - **Keep**: the chain stays as it is.
- **See also**: making blends, [designers.md](designers.md)

### Move an effect
Effects are reordered by dragging their tiles.

- **Shows**: the place it would land is marked while dragging.
- **Actions**:
  - Drop on a connector: the effect goes to that point.
  - Drop on another tile: moving right puts it after that tile, moving left puts it before.
- **Rules**:
  - An effect can be moved into, out of and between branches.
  - In a wrapped chain, an earlier line counts as further left.
  - A tile that joins several branches always takes the dropped effect after it.
  - Splitters and mixers cannot be moved, and nothing can be dropped on them.
  - Dropping an effect on its own connector changes nothing.
  - A drag starts after a short movement, and never also selects or opens anything.
- **Small windows**: on touch, hold the tile for about a quarter of a second until it lifts, then drag. Moving sooner
  scrolls the chain.

### Remove an effect
Takes an effect out of the chain and joins its neighbours.

- **Actions**: press **×** on the tile.
- **Rules**:
  - There is no confirmation. Undo puts the effect back.
  - Input and Output cannot be removed.
  - On a mixer, **×** removes the split. See [Remove a split](#remove-a-split).
- **Keys**: Delete or Backspace on the focused tile.

## Splits
A splitter sends the signal down parallel branches, and a mixer joins them again.

- **Rules**:
  - A split has 2 to 4 branches.
  - A branch can hold a split of its own.
  - The splitter and its mixer come and go together, and cannot be moved or bypassed.

### Add a split
Adding the **Splitter** effect makes a split with two empty branches.

- **Opens from**: **Splitter** in the effect library's **Utility** category, added like any effect.
- **Rules**: the mixer is added with it. It is not offered in the library by itself.

### Branches
Each branch is a line of its own with connectors, tiles and **+** buttons like the main path.

- **Shows**: branches are coloured in order: orange, blue, green, pink.
- **Actions**:
  - Add to a branch with any **+** on it.
  - Drag effects into, out of and between branches.
  - Change how many there are with **Branches** in the splitter's own controls. New branches start empty.
- **Rules**: only empty branches can be taken away.

### Split routing
The splitter's mode decides what each branch gets.

- **Rules**:
  - **Copy**: every branch gets everything.
  - **Blend**: a position moves the signal from the first branch to the last.
  - **Switch**: only the chosen branch plays; the others ring out.
  - **Dynamics**: soft playing goes to branch 1 and hard to branch 2.
  - **Pitch**: notes go to branches by range, at the split notes.
  - **Stereo**: left goes to branch 1 and right to branch 2.
  - In Dynamics, branches 3 and 4 get everything. In Stereo they get both sides.
- **See also**: the splitter's and mixer's controls, [effect-panel.md](effect-panel.md)

### Remove a split
The **×** on the mixer takes the splitter and mixer away.

- **States**:
  - **No effects in any branch**: "Remove split". The split goes.
  - **Effects in one branch**: "Remove split: its effects move back into the main chain".
  - **Effects in more than one branch**: refused. "Remove split: first take the effects off all but one branch".
- **Rules**: there is no confirmation. Undo puts it back.

## Scenes
A preset can hold several versions of its chain, and the player switches between them while playing.

- **Rules**:
  - A preset always has at least one scene. The UI sets no upper limit.
  - Each scene has a chain of its own: effects, order, settings and which are on.
  - Scenes are saved with the preset.
- **See also**: switching scenes by MIDI or automation, [tools.md](tools.md); from pads, [presets.md](presets.md)

### Scenes strip
A row of scene badges over the top left of the chain.

- **Available**: hidden while the chain is collapsed and on the **Multi-Rig** tab.
- **Shows**:
  - One badge per scene, in order, with the playing one marked.
  - A **+** badge at the end.
- **Actions**: select a badge to switch to that scene.
- **States**: a preset with one scene shows only a **+ Scene** badge.
- **Rules**: a strip too long for the space scrolls sideways.

### Add a scene
Adds a copy of the playing scene at the end and switches to it.

- **Opens from**: **+** in the scenes strip, or **Add Scene…** in the floating add menu.
- **Rules**:
  - It is named "Scene" and its number.
  - Not available while editing a composite effect.

### Rename a scene
The badge turns into a text box in place.

- **Opens from**: double-clicking the badge.
- **Rules**:
  - Up to 80 characters.
  - Leaving the box keeps the name. An empty or unchanged name is ignored.
- **Keys**: F2 on the focused badge starts it, Enter keeps the name, Escape cancels.

### Move a scene
Dragging a badge changes the order of the scenes.

- **Shows**: a mark on the side of the badge where it would land. The **+** badge counts as the end.
- **Rules**: moving a scene does not change which one is playing.
- **Keys**: Alt+Left and Alt+Right move the focused badge one place.
- **Small windows**: on touch, hold the badge first, then drag.

### Remove a scene
The **×** on a badge removes that scene after a question.

- **Shows**: a modal titled **Remove scene** asking "Remove the "{title}" scene from this preset?"
- **Actions**: **Remove**, or cancel.
- **Rules**:
  - The last scene cannot be removed.
  - Removing the playing scene plays the one now in its place, else the last.

## Effect library
A panel under the chain with every effect that can be added.

- **Opens from**: double-clicking an effect to replace it, or **Add Effect…** in the floating add menu on touch.
- **Shows**: the title **Effect Library**, a hint, a search box, the categories and the effects of the chosen one.
- **Actions**: **Close (Esc)** closes it.
- **Rules**:
  - It covers the effect panel and leaves the chain in view, so effects can be dragged up into it.
  - Opened from the add menu it starts on **Amplifiers** the first time.
  - The add chooser on a connector has the same categories, effects and search.
- **Small windows**: opens over the effect, or over the chain when that has the screen to itself. On upright phones the
  categories are a row that scrolls sideways.

### Effect library categories
Effects are filed by kind, with two lists of the player's own at the top.

- **Shows**: **Favourites**, **Recent**, then the categories, each with an icon and a count.
- **States**: an empty category reads "No effects in this category".
- **Rules**:
  - Categories are in alphabetical order: **Amplifiers**, **Blends**, **Cabinets**, **Composite Effects**, **Delay**,
    **Drive**, **Dynamics**, **Equalizers**, **Modulation**, **Pitch**, **Reverb**, **Synth**, **Utility**.
  - A category with nothing in it is not shown. **Favourites** and **Recent** appear once they hold something, and stay
    while they are open.
  - Effects are in alphabetical order, with numbers in number order.
  - All blends are under **Blends** and all composite effects under **Composite Effects**.

### Effect card
One effect in the effect library or the add chooser.

- **Shows**:
  - A picture or icon and the name. Its category is under the name in a list of several kinds (a search, **Favourites**
    and **Recent**), unless it repeats the name.
  - Badges where they apply: **Current**, what it requires (a model or an IR), blend, composite, **Custom**.
  - A favourite heart.
- **Actions**:
  - Drag it onto a connector to add it there.
  - Drag it onto a tile to replace that effect.
  - Select it to add or replace, in the add chooser and while replacing. In the library opened for adding, selecting a
    card does nothing: drag it.
  - Press the heart to add it to or remove it from **Favourites**.
- **Small windows**: on touch, hold the card for about a quarter of a second before dragging. Moving sooner scrolls the
  list.

### Favourite effects
Favourite effects, in alphabetical order.

- **States**: when empty, "Press the heart on an effect to keep it here."
- **Rules**: remembered. A blend or custom effect that is deleted leaves the list, and returns if it is restored.

### Recent effects
The last 12 effects added or used as a replacement, most recent first.

- **States**: when empty, "Effects you add to the chain show up here."
- **Rules**: remembered.

### Effect library search
Finds effects in every category at once.

- **States**: "No effects match your search".
- **Rules**:
  - Looks in name, type, category and description.
  - Clearing the search returns to the chosen category.
- **Keys**: while an effect can be picked by selecting it:
  - Enter in the search box picks the first match, when something has been typed.
  - Down goes from the search box into the list. Up and Down move through it.
  - Enter or Space picks the focused effect.

### Which effects are listed
Some effects show only when their feature is on, and some are never listed.

- **Rules**:
  - Experimental effects need the **Experimental Effects** feature switch.
  - Custom effects need the **Custom Effects** feature switch.
  - Hosted plugins are one effect, **Plugin Host**. The plugin is chosen in its own controls.
  - The mixer is never listed.
  - While a composite effect is being edited, composites that contain it are not listed.
- **See also**: feature switches, [settings.md](settings.md); making custom and composite effects,
  [designers.md](designers.md)

## Drops on the chain
Models, IRs, tone groups and files can be dragged onto the chain as well as effects.

### Drop a model or IR
Dropping a model or IR on an effect that can use it loads it there.

- **Opens from**: dragging one from the model or IR picker, the Models & IRs page or TONE3000.
- **Shows**: its type and name while dragging, and an outline on every effect that can take it.
- **Rules**:
  - A model goes to neural amps and pedals. An IR goes to IR cabinets and IR reverbs.
  - Composite effects take either when they expose a slot for it.
  - It goes into the effect's first slot of that kind.
  - A file that is not in the library yet starts an audition on that effect. See [resources.md](resources.md).
  - A TONE3000 model is imported first, with a message while importing and when loaded or failed. It is not loaded if
    the preset or scene has changed meanwhile.

### Chain strip on other pages
While a model or IR is dragged on a page that does not show the chain, the chain floats in as a strip to drop on.

- **Shows**: "Drop on a highlighted effect to load this model", or the same for an IR.
- **States**:
  - **Nothing can take a model**: "Nothing here takes a model: add a NAM Amp or NAM Pedal first".
  - **Nothing can take an IR**: "Nothing here takes an IR: add an IR Cabinet or IR Reverb first".
- **Rules**: it goes away when the drag ends. It does not appear while the **Multi-Rig** tab is chosen.

### Drop a tone group
Dropping a group of captures on the chain adds them as one blend.

- **Actions**:
  - On a tile: the blend replaces that effect.
  - On a connector: the blend is added there.
- **Rules**: a blend already made from the same captures is used again. Otherwise a new one is made.

### Drop files
Model and IR files can be dropped from the system's file manager.

- **Rules**:
  - Accepts `.nam` models and `.wav`, `.flac` and `.ir` impulse responses.
  - Effects that can take the file are lit while it is over the app.
  - Dropped on a matching effect, it loads there and is added to the library.
  - Dropped elsewhere, it goes to the selected effect when that can use it.
  - Only the first of several files is used on an effect.
- **See also**: preset files and packs, [presets.md](presets.md)

## Undo and compare
Footer controls that step back through chain edits and compare two versions of the chain.

- **Rules**:
  - They cover the chain: effects, order, settings, on or off, models and IRs, names and branches.
  - Loading a preset or changing scene starts afresh, with **A** live.
- **Small windows**: the controls move from the footer into its sheet. See [shell.md](shell.md).

### Undo and redo
Steps back and forward through edits to the chain.

- **Shows**: the tooltip names the edit, for example "Undo Remove Reverb (Ctrl+Z)".
- **States**: disabled when there is nothing to undo or redo.
- **Rules**:
  - Up to 100 steps.
  - Changes made in quick succession, such as one knob turn, are one step.
  - A new edit after an undo drops the steps that could be redone.
- **Keys**: Ctrl+Z (Cmd+Z) undoes; Ctrl+Shift+Z or Ctrl+Y (Cmd) redoes. Not while typing or with a modal open.

### A and B
Two versions of the chain to switch between and compare.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **A** / **B** | Plays that version. The tooltip gives its number of edits | A |
| Copy | Copies the live version over the other one, and says so in a message | Disabled when they match |

- **Rules**:
  - Both start as the chain was loaded.
  - Edits go to the live version only.
  - Each has undo steps of its own. Copying is a step in the version copied to; switching is not a step.
  - Only the live version is saved with the preset.

## Multi-Rig on the chain
With two or more presets playing at once, tabs over the chain choose which one to edit and balance them.

- **Opens from**: **Add to Multi-Rig** in a preset's menu in the preset library.
- **Rules**:
  - Tabs show whenever two or more presets are playing, and go when there are fewer.
  - Tabs do not show while editing a composite effect.
- **See also**: adding presets, and the list of saved Multi-Rigs, [presets.md](presets.md)

### Preset tabs
One tab per preset in the Multi-Rig, in the order they were added.

- **Shows**: the preset's name, with marks for **In 1** or **In 2** (its input), **M** (muted) and **S** (solo).
- **Actions**:
  - Select a tab to edit that preset. The chain, scenes and preset name follow it.
  - **×** (**Remove from Multi-Rig**) takes the preset out. It [asks about unsaved
    changes](presets.md#unsaved-changes-question) first when that preset has any, whichever tab is chosen.
- **Rules**:
  - All presets keep playing whichever tab is chosen, and each keeps its unsaved edits.
  - When the chosen preset is removed, the first one left is chosen.
  - When the tabs do not fit they scroll, and the **Multi-Rig** tab stays in view at the right.

### Multi-Rig tab
Replaces the chain with one strip per preset and a master strip.

- **Opens from**: **⚖ Multi-Rig** at the right of the tabs. Pressing it again returns to the chain.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Mix** | The preset's level | 0 to 100%, default 100% |
| **Pan** | Its position from left to right | L100 to R100, default C |
| **Mute** | Silences the preset | Off |
| **Solo** | Plays only the presets that are soloed | Off |
| **Input** | Which input feeds the preset | **All Inputs** (default), **Input 1**, **Input 2** |

- **Rules**:
  - Strips are in alphabetical order.
  - The scenes strip, wrap button and floating add button are hidden here.

### Master strip
The level of the presets together, and saving them.

- **Available**: Save and Delete need the **Multi-Rig** feature switch. **Out** is always there.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Out** | The level of the Multi-Rig, ahead of the global effects and output | -24 to +12 dB, default 0 dB |
| Save | Opens [Save Multi-Rig](#save-multi-rig) | |
| Delete | Deletes the saved Multi-Rig, after a question | Disabled until it is saved or loaded |

- **States**: with fewer than two presets, saving is refused: "Add at least 2 presets to the Multi-Rig before
  saving it."
- **Rules**:
  - A Multi-Rig that was saved or loaded is updated when saved again.
  - Adding or removing a preset breaks that link, so the next save makes a new Multi-Rig.
  - **Out** is saved with the Multi-Rig and is separate from the output level in the control bar.

### Save Multi-Rig
A modal that names the presets playing and saves them as a Multi-Rig preset.

- **Opens from**: Save on the master strip.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Title** | The Multi-Rig's name | Required, up to 80 characters |
| **Description** | Free text | Optional |
| **Tags** | Standard tags, and tags other Multi-Rigs use | None |
| **Save Multi-Rig** / **Update Multi-Rig** | Saves and closes | |
| **Cancel**, **×** | Close without saving | |

- **States**:
  - **New**: titled **Save Multi-Rig**, empty.
  - **Updating**: titled **Edit Multi-Rig**, filled in with what was saved.
  - **No title**: the box is marked and the modal stays open.
- **Rules**: a message confirms the save.
- **Keys**: Enter in the title saves. Ctrl+Enter (Cmd+Enter) in the description saves. Escape closes.

## Composite edit mode
While a composite effect is open for editing, the chain shows the effects inside it in place of the preset's.

- **Shows**: a banner over the chain with **Composite Effect:** and its name.
- **Actions**:
  - **Signal Chain** and **Properties** switch between the inner chain and the composite's details.
  - **Save** saves the composite effect.
  - **Save As** saves it as a new one.
  - **Cancel** returns to the preset that was open. It asks first when there are unsaved changes.
- **Rules**:
  - Effects are added, moved, replaced and removed as in any chain, and undo works.
  - There are no scenes to add and no Multi-Rig tabs.
- **See also**: making and describing composite effects, [designers.md](designers.md)

## Chain in small windows
Where there is no room for the chain and the selected effect together, the effect opens in the chain's place.

- **Actions**:
  - Selecting, adding or replacing an effect shows its panel.
  - **Chain** (‹) in the effect's header, Escape, or **Play** in the navigation shows the chain again.
- **Rules**:
  - The chain shows first. The view last used is remembered.
  - Small windows with enough room show both, the chain above the effect.
- **See also**: when a window counts as small, [shell.md](shell.md)

## Chain keys
All the keys that act on the chain, in one place.

- **Keys**:

| Key | Where | What it does |
|---|---|---|
| Tab | Chain | Moves to the next tile or control, selecting each effect it reaches |
| Space | Chain or effect panel | Switches the selected effect on or off |
| Delete, Backspace | Focused effect | Removes it. On a mixer, removes the split |
| Ctrl/Cmd+Z | Anywhere but text boxes and modals | Undoes a chain edit |
| Ctrl/Cmd+Shift+Z, Ctrl/Cmd+Y | Anywhere but text boxes and modals | Redoes a chain edit |
| F2 | Focused scene badge | Renames the scene |
| Alt+Left, Alt+Right | Focused scene badge | Moves the scene |
| Escape | Effect library, add chooser, add menu, scene name | Closes or cancels |
| Arrows, Home, End, Enter, Space | Handle under the chain | Changes the tile size |

- **See also**: keys that work across the app, [shell.md](shell.md)
