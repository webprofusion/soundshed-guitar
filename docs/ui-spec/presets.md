# Presets

Presets are chosen, saved, organised, shared as files and played live from the views in this area.

- **Rules**:
  - A preset holds its chain, scenes and details. The global effects are never saved in a preset.
  - **Factory** presets come with the app. **User** presets are the user's own.
  - The presets and their folders, ratings, favourites and setlists are remembered.
- **See also**: [signal-chain.md](signal-chain.md) for scenes and Multi-Rig, [tones.md](tones.md) for the
  Tones page and shared presets.

## Preset bar

The middle of the control bar names the loaded preset and holds the commands for it.

- **Shows**, on two lines:
  - **New**, **Save** and "...", in the middle over the name. Every other command is in the "..." menu.
  - Previous, the heart and the preset's name with its badge, and next.
- **Small windows**: one line, with **New**, **Save** and "..." after next, as it is wherever the control bar is one
  line. **New** and **Save** show their icons without the words. In a very narrow window the name has the first line to
  itself and the buttons go below it.
- **See also**: [control-bar.md](control-bar.md)

### Preset name

The name of the loaded preset doubles as the button that opens the preset library.

- **Shows**: the preset's name, or **Select Preset** when none is loaded.
- **Actions**:
  - Press: opens the preset library, or closes it.
  - Drag: takes the loaded preset to a folder in the library or to a setlist pad.
- **States**:
  - **Loading**: marked while a preset loads. The playing preset stays until the new one is ready.
  - **Unsaved changes**: the name and **Save** are both marked.
- **See also**: [Preset library](#preset-library)

### Favourite button

The heart beside the name adds the loaded preset to the favourites or takes it out.

- **States**: filled for a favourite. With no preset loaded it asks the user to select one.

### Status badge

A badge at the right of the name says what kind of preset is loaded.

- **States**: the first of these that applies:
  - **No preset**: nothing is loaded.
  - **Archive**: the preset belongs to a temporary archive session.
  - **Imported**: it came from Community, and needs **Save As** before it can be published.
  - **New**: a new draft that has not been saved yet.
  - **User**: the user's own preset.
  - **Factory**: a factory preset. **Save As** makes a copy that can be edited.
- **Rules**:
  - "Unsaved" is added to the badge when there are unsaved changes.
  - A preset counts as unsaved only while it differs from its saved copy. Putting a change back clears the mark.
- **Small windows**: the badge is left out where it would leave the name too little room.

### Previous and next preset

Two buttons step through the presets the library is listing.

- **Actions**: **Previous Preset** and **Next Preset** load the neighbour in the order of that list.
- **Rules**:
  - They follow the library's folder, source filter, tags, search and sort, even while the library is closed.
  - With Recents open they go through the whole library, since each load changes the order of Recents.
  - They wrap round at both ends. When the list is empty they go through every preset.
  - When the loaded preset is not in the list, **Next** starts at the first and **Previous** at the last.
  - Unsaved changes are asked about first.

### New preset

A small menu starts a new preset from nothing or from a basic chain.

- **Opens from**: **New**, the first button of the preset bar. It is always shown.
- **Actions**:
  - **Empty Preset**: the input goes straight to the output.
  - **Basic Signal Chain**: a starting chain with an amp and a cab, and a gate that is off.
- **Rules**:
  - The new preset is called "New Preset" and loads at once.
  - It goes in the folder open in the library, or in none when that is not one of the user's folders.
  - It is a draft until it is saved.
  - **Previous Preset** and **Next Preset** never fail on a draft that was left unsaved.
  - It asks the [Unsaved changes question](#unsaved-changes-question) first.
- **Keys**:
  - Up and Down move, wrapping at the ends. Home and End go to the first and last.
  - Escape closes it and returns to the **New** button.

### Save

**Save** stores the changes to the loaded preset.

- **Actions**: overwrites the user's preset at once, without asking.
- **States**:
  - **Nothing changed**: disabled. The tooltip says that there are no changes to save.
  - **Hosted plugin in the preset**: always enabled, as changes made in the plugin's own window are not seen.
  - **New draft**: opens the save dialog to ask for the details first.
  - **Factory preset**: opens the save dialog to keep the changes in a new copy, as **Save As** does.
  - **Composite effect open for editing**: saves the composite effect. See [designers.md](designers.md).
- **See also**: [Save dialog](#save-dialog)

### Save As

**Save As** stores the loaded preset, with its changes, as a new preset.

- **Available**: when a saved preset is loaded. A new draft uses **Save**.
- **Opens from**: the preset options menu.
- **Actions**: opens the save dialog for a new copy.
- **Rules**: this is also how a preset is duplicated and how a factory preset becomes editable.

### Edit details

**Edit details** changes the loaded preset's name, folder, tags and description, and nothing else.

- **Available**: hidden for a new draft and disabled for a factory preset.
- **Opens from**: the preset options menu.
- **Actions**: opens the save dialog on the preset. **Save** stores the details in the saved preset.
- **Rules**:
  - Changes to the sound are not stored. A preset with unsaved changes still has them afterwards.
  - With a composite effect open for editing, it opens that effect's details. See [designers.md](designers.md).

### Random preset

**Load random preset** loads a preset picked at random.

- **Opens from**: the preset options menu.
- **Rules**:
  - It picks from what the library is listing, or from every preset when that list is empty.
  - It does not pick the loaded preset when there is another.
  - Unsaved changes are asked about first. An empty library says so.

### Publish

**Publish to Community** starts sharing the loaded preset with the community.

- **Opens from**: the preset options menu.
- **States**:
  - **No preset**: disabled.
  - **Imported from Community**: explains that a copy must be made with **Save As** first.
  - **Signed out**: asks the user to sign in first, and then goes on to publish.
- **See also**: [tones.md](tones.md) for the publish dialog

### Preset options menu

The "..." button lists every preset command that has no button of its own on the bar.

- **Actions**: in this order, in groups with a line between them:
  - **Save As**
  - **Edit details**: left out for a new draft and disabled for a factory preset.
  - **Load random preset**
  - **Publish to Community**
  - **Create Composite Effect…**: only with the Composite Effects feature switch on. See [designers.md](designers.md).
  - **Export preset**
  - **Export archive session**: only during an archive session, with the number of presets.
  - **Import preset**
  - **Exit archive session**: only during an archive session.
  - **Delete preset**: left out for a factory preset and a new draft.
- **Rules**:
  - The menu and the preset library are never open together.
  - It scrolls when the window is too short for it.
- **Keys**:
  - Up or Down on the button opens the menu at its last or first command.
  - Up and Down move, passing over what is disabled and wrapping at the ends. Home and End go to the first and last.
  - Escape or a press outside closes it.

### Community preview

While a shared preset is being tried out, the preset name gives way to a preview label.

- **Shows**: "Previewing preset:" and the title.
- **Actions**: **×** (**Clear preview and restore original preset**) goes back to the preset loaded before.
- **Rules**: the first preview asks about unsaved changes, because the earlier preset comes back as it was saved.
- **See also**: [tones.md](tones.md)

## Loading a preset

Loading replaces the chain with another preset, after a check for unsaved changes.

- **Rules**:
  - A preset opens on its first scene. Loading the loaded preset again keeps the current scene.
  - Echo and reverb tails of the old preset ring on for a short time. See [settings.md](settings.md).
  - If a preset cannot be loaded, the user is told and the old one stays.

### Unsaved changes question

Before a load would lose changes, the app asks whether to save them.

- **Shows**: **Unsaved changes**, "Save the changes to {name} first?". In a Multi-Rig every preset with changes is named.
- **Actions**:
  - **Save** saves the changes, then goes ahead. A factory preset or a new draft opens the
    [save dialog](#save-dialog) first.
  - **Don't save** goes ahead and drops the changes.
  - **Cancel** keeps the loaded preset and its changes.
- **Rules**:
  - After **Save** nothing else happens until the changes are stored. Closing the save dialog, or a save that fails,
    keeps the loaded preset and its changes.
  - With several changed presets in a Multi-Rig, **Save** saves them one after another.
  - It is asked by the library, previous and next, random, loading a saved Multi-Rig and the first community
    preview. Loading the same preset again also asks.
  - It is also asked by a new preset, a setlist pad, an import that is about to load a preset, a temporary session,
    opening a composite effect for editing, and taking a preset out of a Multi-Rig.
  - In a Multi-Rig each preset keeps its own unsaved changes, on screen or not. Anything that loads asks when any of them
    has some. Taking a preset out asks only about that one.
  - A load that fails keeps the changes, and the next load asks about them again.
  - It is not asked by a delete, or by a footswitch or other MIDI control.

### Missing models

When a loaded preset or host project uses models or IRs that are not in the library, the user is told which.

- **Shows**: "A model is missing" or the number missing, with their names.
- **Actions**: for models that came from TONE3000:
  - **Download**: fetches them again, after which the preset plays as it did before.
  - **Not now**: leaves the slots empty.
- **States**: a message says whether all, some or none could be downloaded.
- **Rules**:
  - A community tone's preview does not show it: the preview fetches its own models and names any it could not get.
  - The question lists up to 6 names and counts the rest.
  - Each model is asked about once in a session.
  - An identical copy already in the library is used without asking.
  - Download is offered only while the **Online Tones** feature switch is on.
- **See also**: [resources.md](resources.md), [tone3000.md](tone3000.md)

## Preset library

A large flyout under the preset name lists every preset, by folder, for finding and loading.

- **Opens from**: the preset name. Other features also open it to pick a preset, and then it closes after the choice.
- **Shows**:
  - A header with the search box, source filter, export button and **×**.
  - A row with [New folder](#new-folder), the tag filter and the sort, the folder tree, and the list of presets.
  - The tabs **Presets** and **Multi-Rig** when the Multi-Rig feature switch is on.
- **Rules**:
  - It opens with the loaded preset and its folder in view. If the current list does not hold that preset, the library
    changes to a folder that does.
  - It stays open after a preset is loaded.
  - The folder, search, source, tags and sort are shared with **Your Presets** on the Tones page, which shows the same
    list full size. See [tones.md](tones.md#your-presets).
  - A press on the name again, on **×** or outside closes it.
- **Keys**: Escape closes it, unless a menu or dialog is open over it.

### Search presets

The search box narrows the list as the user types.

- **Rules**:
  - It looks in the name, description, tags and folder path, and in the names of the preset's effects and of the models
    and IRs they play.
  - Each word must be found, in any order, and not all in one place: "marshall lead" finds a preset tagged lead that
    plays a Marshall model.
  - Upper and lower case are the same.
  - It works together with the folder, source and tags.
  - On the **Multi-Rig** tab it searches the saved Multi-Rigs instead.

### Source filter

Three buttons choose between all presets, the user's own and the factory ones.

- **Controls**: **All** (default), **User**, **Factory**.
- **Rules**:
  - The choice is remembered.
  - Folder counts follow it.

### Tag filter

The **Tags** button narrows the list to presets that have the chosen tags. See
[Tag filter](common-controls.md#tag-filter).

- **Shows**: the tags of the presets in the folder, each with how many presets it finds. The tags that are on follow the
  button.
- **Rules**:
  - Only tags that find something are listed, so a press never leads to an empty list. With tags on, the others listed
    are those some preset has together with them.
  - The choice lasts for the session.
- **Small windows**: the tags that are on scroll sideways.

### Sort

A drop-down at the end of the tag filter's row sets the order of the list.

- **Controls**: **Name A-Z** (default) or **Top rated**.
- **Rules**:
  - The choice is remembered.
  - By name, numbers are in order of value, so "Preset 2" is before "Preset 10".
  - Top rated puts the highest rating first and the unrated last, by name within a rating.
  - Recents keeps its newest-first order when sorted by name.

### Preset list

The list shows one line for each preset that fits the folder and filters.

- **Shows**: on each line, the name, folder, tags, a heart and **⋯**. Pointing at a line shows the preset's description, and
  at its folder the whole path.
- **Actions**:
  - Press a line: loads the preset.
  - **Heart**: adds the preset to the favourites or takes it out.
  - **⋯**, or the secondary menu, opens the [preset's menu](#presets-menu).
  - Drag: files the preset, or puts it on a setlist pad.
- **States**:
  - **Loaded** and **loading** presets are marked.
  - **Nothing matches**: "No presets match this search."
  - **No favourites**: "No favourites yet. Use the heart on a preset to keep it here."
  - **No recent presets**: "Presets you load will show up here."
  - **Empty folder**: "This folder is empty."
  - **No presets at all**: "No presets on this machine yet." with **Browse Community Presets**, when Community is on.
- **Rules**: a redraw keeps the list where it was scrolled to. Another folder, search or sort starts at the top.
- **Keys**: Tab reaches each name, heart and **⋯**. Enter or Space presses it.
- **Small windows**: in a narrow list the tags are left out.

### Preset's menu

A menu on each line holds what is needed less often.

- **Opens from**: **⋯** on the line, or its secondary menu.
- **Actions**:
  - **Details**: opens the [Preset details](#preset-details) and closes the library.
  - **Move to folder...**: see [Move a preset to a folder](#move-a-preset-to-a-folder).
  - **Add to Multi-Rig**: adds the preset to the Multi-Rig. While it is there this reads **Remove from Multi-Rig**,
    which asks first when the preset has unsaved changes. A preset playing alone has neither. Only with the Multi-Rig
    feature switch on. See [signal-chain.md](signal-chain.md).

### Ratings

Five stars in the [Preset details](#preset-details) record how much the user likes a preset.

- **Actions**: press a star to give that rating. Press the same star again to clear it.
- **Rules**: rating or favouriting a preset that came from Community also tells the community. See
  [tones.md](tones.md).

### Library in small windows

On a small window the library fills the space it has and its parts scroll.

- **Small windows**:
  - In a narrow window the folder tree is above the list.
  - On a short screen the tree becomes a button showing the folder's name and count. It opens the tree over the list,
    and choosing a folder or pressing outside closes it.

## Preset folders

Folders group presets in the library without copying them.

- **Rules**:
  - A preset is in one folder at most.
  - Folders can be nested.
  - The selected folder is remembered.

### Folder tree

The tree lists the built-in groups first and then the user's folders in alphabetical order.

- **Shows**:
  - **Recents**: the last 4 presets loaded, newest first. Loading one already listed does not move it.
  - **Favourites**: every preset with its heart on.
  - **All Presets**: everything.
  - The user's folders, indented by level.
  - The number of presets beside each entry.
- **Actions**: a press on an entry lists its presets.
- **Rules**:
  - A folder lists the presets in its subfolders too.
  - Counts follow the source filter, but not the tags or the search.
- **Keys**: Tab reaches each folder and its **⋯**. Enter or Space presses it.

### Folder menu

A menu on each of the user's folders holds what can be done to it.

- **Opens from**: **⋯** on the folder, or its secondary menu.
- **Actions**:
  - **New folder inside...**: asks for a name, makes the folder and selects it.
  - **Rename folder**: asks for the new name.
  - **Create Pack…**: closes the library and starts a pack with the folder's presets.
  - **Delete folder**: removes the folder and the folders in it, after a question that says its presets stay in the
    library, and goes to **All Presets**.
- **States**:
  - **Empty folder**: **Create Pack…** is disabled.
  - **Signed out**: **Create Pack…** explains that packs need an account and goes to sign in.
- **Rules**:
  - A name is required.
  - Deleting a folder never deletes presets.
  - **Recents**, **Favourites** and **All Presets** have no menu.
- **See also**: [tones.md](tones.md)

### New folder

A folder is made from the row over the list, from the foot of the tree, or from a folder's menu.

- **Controls**:
  - The folder button with a plus, at the start of the tag filter's row, makes a folder inside the selected one. Its
    tooltip names that folder. With **Recents**, **Favourites** or **All Presets** selected, the folder goes at the top
    level.
  - **＋ New folder**, at the foot of the tree, makes a folder at the top level, after asking for its name.
- **Actions**: the button in the row opens a flyout with a title that says where the folder goes, the name and
  **Create**.
- **States**: **Create** is disabled until there is a name.
- **Rules**: the new folder is selected.
- **Keys**: the name has the focus when the flyout opens. Enter creates the folder. Escape closes the flyout and leaves
  the library open.

### Move a preset to a folder

A preset is filed by dragging it or from its secondary menu.

- **Actions**:
  - **Move to folder...** in the preset's menu lists **No folder** and every folder. The present one is marked "Here now".
  - Drag a line of the list, or the preset name on the control bar, to a folder.
- **Rules**:
  - A drop on **Favourites** turns the favourite on or off.
  - A drop on **All Presets** takes the preset out of its folder.
  - **Recents** takes no drops.
  - A drag starts after a short movement with a mouse, or after a short hold with touch, so that touch can still scroll.
  - When a drag leaves the library, the library fades so that the pads behind it can take the drop.

### Move a folder

Dragging a folder changes where it is in the tree.

- **Actions**:
  - Drop on another folder: puts it inside.
  - Drop on the indent at the left of a nested folder: puts it beside that folder.
  - Drop on **All Presets**: puts it at the top level.
- **Rules**:
  - A folder cannot go inside itself or one of its subfolders.
  - The tree scrolls when the drag is near its top or bottom.

## Saved Multi-Rig presets

A Multi-Rig preset stores several presets playing at once, and is loaded from its own tab in the library.

- **Available**: when the Multi-Rig feature switch is on.
- **Rules**:
  - It refers to its presets and does not copy them, so later changes to a preset are heard in the Multi-Rig.
  - It stores each preset's level, pan, mute and solo, and the level of them together.
  - It is not part of preset export, packs or setlists.
- **See also**: [signal-chain.md](signal-chain.md) for making and saving a Multi-Rig

### Multi-Rig list

The **Multi-Rig** tab shows a card for each one saved.

- **Shows**: on each card, name, number of presets, their names, description and tags. The loaded one is marked.
- **Actions**:
  - Press a card: loads it in place of everything playing.
  - **×**: deletes it, after a question. This cannot be undone.
- **States**:
  - **None saved**: "A Multi-Rig plays two or more presets together, each with its own level and pan.", with one button.
    There is no search box, tag filter or sort.
    - Two or more presets playing: **Save Multi-Rig…** saves them.
    - Otherwise **Add to Multi-Rig** opens a list of presets with a search box. Those already playing are left out.
  - **Nothing matches**: says so, with the search text.
- **Rules**:
  - Unsaved changes are asked about before loading.
  - A preset that no longer exists is left out and reported. The rest load.
  - Search looks in the name, description, tags and the names of the presets inside.
- **Keys**: Enter or Space loads the focused card. Delete deletes it.

## Save dialog

One dialog names a preset, files it, tags it and describes it.

- **Opens from**: **Edit details**, **Save As**, or **Save** on a new draft or a factory preset with changes.
- **Actions**: **Save**, whatever the title. **Cancel**, **×** or a press outside closes the dialog without saving and
  without asking.
- **States**: the title says what is saved.
  - **Save Preset**: a new draft, for the first time.
  - **Save Preset As**: a new copy.
  - **Edit details**: only the details of the loaded preset. See [Edit details](#edit-details).
- **Keys**: Escape closes it without saving.

### Save details

The four fields are always shown, with the name first.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Name** | Names the preset; focused and selected on opening | Required. A copy starts on a free name, such as "Crunch 2" |
| **Folder** | The folder to file it in, or **No folder** | See below |
| **Tags** | Turns each standard tag, and any other the preset has, on or off | The preset's own |
| **Description** | Free text | Optional |

- **States**: **No name**: **Save** is disabled.
- **Rules**:
  - A preset being changed starts on its own folder. A copy, or a preset in no folder, starts on the folder last saved
    to, or on **No folder**.
  - The folders of factory packs are not listed, as an update rebuilds them. One is listed only for a preset that is
    already in it.
  - A tag outside the standard set can be kept or taken off here, but not added.

### Save input level

The **Input Peak Level** block records the input level the preset was designed for.

- **Available**: with the Save Debug State feature switch on, and not in **Edit details**.
- **Shows**:
  - **Raw Input Peak (10s)**: the live peak of the last 10 seconds, before any trim.
  - **Designed Peak**: the level stored with the preset, or "—".
- **Actions**: **Apply Current** copies the live peak to the designed peak. It is stored when the preset is saved.
- **States**: with no signal measured yet, it says no peak is available.

### Save checks

The end of the dialog shows the preset's own data and can check and tidy it.

- **Available**: with the Save Debug State feature switch on, and not in **Edit details**.
- **Shows**: the preset's data as text that can be read but not changed.
- **Actions**:
  - **Validate**: reports "No issues found." or lists what is wrong.
  - **Clean Up**: removes unknown, empty and outdated entries and reports what was removed. Everything the app itself
    stores in a preset stays.
- **Rules**: a cleaned preset is stored only if the dialog is then saved.

### After saving

A saved preset becomes the loaded one, with no unsaved changes.

- **Rules**:
  - A message confirms the save.
  - A copy made with **Save As** is a user preset, whatever it was copied from.
  - A copy of a preset from Community no longer counts as imported, so it can be published.

## Preset details

A modal gives everything known about one preset without loading it.

- **Opens from**: **Details** on a preset card. Shared presets use the same dialog with other buttons. See
  [tones.md](tones.md).
- **Rules**: **Close**, **×** or a press outside closes it.
- **Keys**: Escape closes it.

### Details information

The top of the dialog describes the preset.

- **Shows**:
  - Badges: **Factory Preset** or **Local Preset**, and **Composite** when it uses composite effects.
  - The title, description and tags.
  - The creator, when known.
  - The rating, as five stars to press. See [Ratings](#ratings).
  - The folder path, favourite and Community source, where they apply.
  - The number of effects, and of scenes when there is more than one.
  - The designed input level, and the input and output trims when they are not zero.

### Details signal chain

A picture of the preset's chain shows its effects and how they connect.

- **Shows**: the chain, for viewing only, and a tab for each scene when there is more than one.
- **Actions**: choosing a scene shows that scene. If the preset is the loaded one, the scene also changes in the sound.
- **States**:
  - **Loading**: "Loading signal chain…"
  - **Not available**: says that there is no chain data, or why it could not load.
- **Rules**: for the loaded preset it opens on the current scene.

### Models and IRs in the details

A list names each model, IR, blend and plugin the preset uses.

- **Shows**: each one once, with its kind and name.
- **States**: **Missing**: marks one that is not in the library.
- **Rules**: the list is left out when the preset uses none.

### Details demo audio

A clip can be played through the preset from the dialog.

- **Available**: when there are demo clips.
- **Controls**:
  - Clip list: chooses the clip. A change while playing starts the new one.
  - Play and stop: loads the preset first, on the scene shown, after asking about unsaved changes.
  - Repeat: plays the clip over and over.
- **See also**: [shell.md](shell.md) for the demo audio in the footer

### Details buttons

The buttons at the foot load the preset or mark it.

- **Actions**:
  - **Favourite**: turns the favourite on or off. It reads **Favourited** when on.
  - **Load Preset**: loads the preset on the scene shown and closes the dialog. It reads **Loaded**, and is disabled,
    for the loaded preset.
  - **Close**

## Managing presets

Presets are renamed, copied and deleted from the preset bar.

### Rename a preset

A preset is renamed by changing its name in **Edit details**.

- **Opens from**: **Edit details** in the preset options menu.
- **Rules**: a factory preset cannot be renamed. Two presets can have the same name.

### Duplicate a preset

A copy of a preset is made with **Save As**.

- **Opens from**: **Save As** in the preset options menu.

### Delete a preset

The loaded preset can be deleted from the preset options menu.

- **Available**: for the user's own saved presets, and for any preset during an archive session.
- **Opens from**: **Delete preset** in the preset options menu.
- **Actions**: asks `Delete "{name}"? This cannot be undone.`, then deletes it and says so.
- **Rules**:
  - It is also taken out of its folder and the favourites.
  - The first preset in the library is then loaded.

### Factory preset rules

Factory presets can be used in every way except changed.

- **Rules**:
  - They cannot be edited, overwritten, renamed or deleted. Edits can be heard, and **Save** keeps them in a new copy.
  - They can be rated, made favourites, filed in folders, put on pads and exported.
  - The Factory Preset Archive Tools feature switch, meant for development, lets them be changed.
  - During an archive session every preset can be changed.

## Preset files

Presets move between computers as files that carry the models and IRs they need.

### Export one preset

The loaded preset is saved to a file with everything it uses.

- **Opens from**: **Export preset** in the preset options menu.
- **Actions**: asks where to save, then says where the file went.
- **States**:
  - **Something left out**: a warning names each item that could not be included.
  - **Failed**: says why. Cancelling is silent.
- **Rules**: the file name ends in ".soundshed.preset".

### Export several presets

A whole folder or library is saved to one archive file.

- **Opens from**: the export button in the preset library.
- **Actions**: exports the selected folder, or every preset when **All Presets** is selected.
- **States**: disabled when there is nothing to export. The tooltip gives the folder and the number of presets.
- **Rules**:
  - Subfolders and their structure are included.
  - The search, tags and source filter are not taken into account.
  - The file is named after the folder and ends in ".soundshed.presets".

### Import presets

A preset file, an archive or a generated pack is added to the library.

- **Opens from**: **Import preset** in the preset options menu.
- **Shows**: a question with the pack's title, kind and number of presets, models, IRs and blends, and whether models
  will come from TONE3000.
- **Actions**: **Import**. **Cancel** changes nothing.
- **States**: a message gives the number imported, or the reason it failed.
- **Rules**:
  - Imported presets are always added as new ones and never replace any.
  - They go in a top-level folder named after the pack, with the archive's own folders inside it. A folder with that
    name already there is used.
  - Models and IRs already in the library are used again.
  - Models that must come from TONE3000 are downloaded.
  - One of the imported presets is loaded at the end. With unsaved changes the app asks first. **Cancel** keeps the
    current preset, and the imported ones stay in the library.
  - The pack is listed with the installed packs. See [tones.md](tones.md).

### Models missing after import

A dialog lists the models that could not be brought in with a pack.

- **Shows**: "Some models are missing" and their names.
- **Rules**:
  - The presets are still imported. Their slots for those models are empty.
  - Code for custom effects is never imported from a preset file.

### Drop a preset file

A preset file dropped anywhere on the window offers to import it.

- **Shows**: **Preset Pack Drop**, asking whether to import the pack to the library.
- **Actions**:
  - **Import** imports it as above.
  - **Open without importing**, for a preset archive only, starts an [archive session](#archive-session).
  - **Cancel** changes nothing.
- **Rules**: when several files are dropped, the first preset file is used.
- **See also**: [Archive session](#archive-session), [shell.md](shell.md) for other dropped files

### Archive session

An archive can be opened in place of the library for a while, without importing it.

- **Opens from**: **Open without importing** in the question about a dropped archive.
- **Shows**: only the archive's presets, each with the **Archive** badge.
- **Actions**: in the preset options menu:
  - **Export archive session**: saves the presets, with any changes, to an archive.
  - **Exit archive session**: brings the normal library back.
- **States**: messages tell the user when a session is loading, started, ended or failed.
- **Rules**:
  - The user's own library is not changed.
  - Every preset in the session can be edited, saved and deleted.
  - A restart also ends the session. Changes that were not exported are lost.

## Setlists

A setlist is an ordered list of presets for playing live, chosen by number.

- **Rules**:
  - A setlist has a name, a number and numbered pads.
  - No two setlists have the same number.
  - A pad holds one preset or none. A preset can be on several pads.
  - One setlist is current, and one of its pads is current. Both are remembered.
- **See also**: [Performance pads](#performance-pads), [Setlist builder](#setlist-builder)

### Current setlist and pad

The app keeps its place as setlists and pads are chosen.

- **Rules**:
  - Choosing a setlist goes to its first pad and loads nothing.
  - Choosing a pad loads its preset alone, in place of any Multi-Rig.
  - Choosing a pad whose preset already plays alone keeps its unsaved changes.
  - Unsaved changes are not asked about.
  - When the current setlist is deleted, the next one becomes current, or the one before.

### Setlist remote control

Pedals, MIDI and the host can step through pads and setlists.

- **Rules**:
  - The views follow a pad or setlist chosen from outside.
  - The app can also send the setlist's number and the pad to a MIDI device when they are chosen in the app. This is off
    by default.
- **See also**: [tools.md](tools.md) for mappings and MIDI output

## Performance pads

Large pads for playing live take the place of the effect panel on the Play view. The setlist chooses the preset, the
stomps switch its effects, and the scene pads choose its scene.

- **Opens from**: **Perform** in the header, on the compact navigation rail, or in the footer of a small window without a rail.
- **Shows**: one line with the setlist and its controls, then the setlist's pads, the [stomps](#stomps) and the
  [scene pads](#scene-pads).
- **Rules**:
  - Every pad fits in the space there is. Nothing here scrolls: the pads get smaller, and a small pad leaves out what
    matters least and keeps the preset's name.
  - The stomps and the scene pads keep their room when the preset has none, so the setlist's pads stay the same size
    and in the same place from one preset to the next. Seven or more in a window at most 560 wide take a taller row.
  - Four pads are always in one row. Six and eight are in two rows, or in one where the space is wide and short.
  - Whether the pads show, how many, and their mode are all remembered.
- **See also**: [shell.md](shell.md)

### Pads header

One line names the current setlist and moves to the ones on each side. What is seldom changed is in its options menu.

- **Shows**: in the middle, **Previous** and **Next** and then the setlist's name. At the right, **Setlist** / **Effects**
  when there is a choice, **Edit**, **Add setlist** and **Options**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Previous** / **Next** | Go to the setlist before or after. Disabled at the ends | |
| **Edit** | Opens the setlist's name for editing | |
| **Add setlist** | Adds an empty setlist with the next number and opens its name for editing | |
| **Setlist** / **Effects** | Whether pads load presets or switch effects | **Setlist** |
| **Options** (**…**) | Opens a menu with **Pads per setlist**: how many pads are shown | 4, 6 or 8 / 4 |

- **States**: **No setlist selected**: a message says to add one.
- **Rules**:
  - Until a number of pads is chosen there are 4, or 6 or 8 when the setlist has presets that far along.
  - The number of pads is shared with the setlist builder. Pads beyond it stay in the setlist.
  - **Setlist** / **Effects** shows only with its feature switch on.
  - The app starts with one empty setlist, **Setlist 1**.

### Edit a setlist

The setlist's name can be changed, and the setlist deleted, in the header line.

- **Opens from**: **Edit** or **Add setlist** in the pads header.
- **Actions**:
  - **Save**: keeps the new name.
  - **Cancel**: puts the old name back.
  - **Delete**: deletes the setlist, after a question. Its presets are not deleted.
- **Rules**: a name is required. The number is given automatically and cannot be changed.
- **Keys**: Enter saves. Escape cancels.

### Setlist pads

Each pad loads its preset.

- **Shows**: the pad's number, the preset's name or **Empty**, and what a press will do. An empty pad says "Press to add"
  and the name of the preset playing.
- **Actions**:
  - Press a pad: loads the preset. On an empty pad it puts the preset playing there.
  - Drag a pad onto another: the two trade presets. Onto an empty pad, the preset moves there.
- **States**:
  - **Current**: the pad last chosen is marked. The mark goes with its preset when pads are dragged. It is still
    there when the app is opened again.
  - While a pad is dragged the pads are outlined, and the one it would land on is marked.
- **Rules**: a press asks first when there are unsaved changes. The pad of the only preset playing changes nothing and
  does not ask. Dragging a pad asks nothing and loads nothing.
- **Keys**: on touch, hold a pad before dragging it.

### Assign a preset to a pad

A preset is put on a pad from the pad itself or by dropping it there.

- **Actions**:
  - Press an empty pad: puts the preset playing on it.
  - Hold a full pad's **Apply current preset** button for half a second: replaces its preset with the one playing.
  - Drop a preset on the pad from the preset library or from the name on the control bar.
- **States**: a short press on that button loads the pad's preset, and "Hold to assign" is shown.
- **Rules**:
  - Replacing another preset asks first. Dropping the same preset says that nothing changed.
  - A message confirms the change. After a press on an empty pad it has **Undo**, which empties the pad again.
  - A preset that was never saved, or one being previewed, cannot go on a pad. The message says to save it first.
- **Keys**: Enter or Space on that button assigns at once.

### Clear a pad

The current pad can be emptied from the keyboard.

- **Rules**: it asks first. The other pads keep their places.
- **Keys**: Delete clears the current pad, unless the user is typing or an effect in the chain has the focus.

### Stomps

A pad for each effect in the signal chain switches it on and off. Two delays have a pad each.

- **Shows**: a footswitch over the effect's name, as the chain names it, and the icon of its type, in the color the
  effect picker gives the type. The ring around the switch is lit while the effect is on.
- **Actions**:
  - A press switches the effect on or off, as its power button in the chain does.
  - A right-click, or a long press on touch, offers MIDI learn for the effect's on/off, in every preset or only in this
    one.
- **Rules**:
  - Effects of the types **Dynamics**, **Drive**, **EQ**, **Pitch**, **Modulation**, **Delay**, **Reverb** and
    **Synth** have a pad, in the order the signal reaches them. A Neural FX effect counts as **Drive**. Amps, cabs and
    utilities have none.
  - A long name takes a second line, and is cut short after that. The whole name is in the tooltip.
  - A pad too low for a name under the switch has them side by side, and a narrow one drops the icon.
  - Where one row would be too narrow to read, they stand in two.
  - It is an edit to the preset.
  - With no pads the row is left empty.

### Scene pads

A pad for each scene of the loaded preset changes to that scene.

- **Available**: when the preset has more than one scene. Their row is left empty when it has not.
- **Shows**: one strip with a segment for each scene, as only one plays at a time. A segment has the scene's number and
  title, and the current one is lit.
- **Actions**: a press changes to the scene.

## Setlist builder

A panel on the Your Presets tab of the Tones page builds a setlist by dragging.

- **Opens from**: **Setlist** on the **Your Presets** tab of the Tones page. It is shown by default and the choice is
  remembered.
- **Shows**:
  - A list of setlists when there is more than one, a strip with the current setlist and the ones on each side,
    **Add setlist** and the number of pads.
  - A hint on how to use it, and the pads with a count of the presets on them.
- **See also**: [tones.md](tones.md), [Performance pads](#performance-pads)

### Fill the setlist

Presets are dragged from the list to the pads.

- **Actions**:
  - Drop on a pad: puts the preset there. Replacing another preset asks first.
  - Drop elsewhere in the panel: puts it on the first empty pad.
  - Press a pad: loads its preset, asking first when there are unsaved changes. On an empty pad, puts the preset
    playing there.
- **States**: when every visible pad is full, the preset is added after them and a message says how to reach it.
- **Rules**: with no setlist yet, a drop makes the first one.

### Reorder the setlist

Pads are dragged to change the order, and cleared one at a time.

- **Actions**:
  - Drag a pad to a full pad: moves it there, and the ones between shift along.
  - Drag a pad to an empty pad: moves it there.
  - **×** on a pad: empties it without asking.
- **Rules**: the current slot stays with its preset when the order changes.

## Effects pads

In **Effects** mode each pad switches one effect in the loaded preset on or off.

- **Available**: when the Effects Performance Pads feature switch is on (experimental, off by default).
- **Rules**:
  - The assignments are remembered for each preset.
  - Turning the feature switch off returns the pads to **Setlist** mode.
  - Presets cannot be dropped on these pads.

### Use effects pads

A press on a pad switches its effect.

- **Shows**: the pad's number, the effect's name and its state, and the name of the loaded preset above the pads.
- **Actions**: a press turns the effect on or off. On an unassigned pad it selects the pad for assignment.
- **States**:
  - **On** and **Off**: the effect's state.
  - **Unassigned**: "Tap to assign".
  - **Missing**: the effect is no longer in the chain, and a press asks the user to assign the pad again.
  - **No preset** or **no effects**: a message says what is needed.

### Assign effects to pads

A panel by the pads links each pad to an effect in the chain.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Pad** | The pad to change | The selected pad |
| **Effect type** | Narrows the list of effects | |
| **Effect** | The effect in the chain | |
| **Assign** | Links the pad to the effect | |
| **Clear Pad** | Removes the link, without asking | |
