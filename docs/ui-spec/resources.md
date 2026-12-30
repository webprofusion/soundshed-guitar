# Models and IRs
How the user finds, previews, organises and looks after the models and IRs the effects play.

## Model and IR basics
Ideas and pieces shared by the model or IR picker and the Models & IRs page.

- **Rules**:
  - There are **models** and **IRs**. Every list, filter and slot treats the two as separate kinds.
  - The **library** holds the models and IRs presets and blends refer to. **Folders** are places on disk whose files are
    listed where they are; nothing is copied until a file is added to the library.
  - A file and its library entry are recognised as the same thing by content, whatever the file is called.
  - Names sort without regard to case, and numbers sort by value: "Amp 2" comes before "Amp 10".

### Categories
Every model or IR has one category, used to filter lists and to match models and IRs to slots.

- **Shows**:
  - **Models**: **Amps**, **Pedals**, **Preamps**, **Full rigs**.
  - **IRs**: **Cabs**, **Reverbs**.
  - Any other category the user has given a model, by its own name.
- **Rules**:
  - Category lists use the order above, then the user's own categories A–Z.
  - An IR is only ever a cab or a reverb. A model can have any category.
  - A model or IR with no category stays without one until the user sets it.

### Built-in models and IRs
Models and IRs that come with the app can be used and marked as favourites but not changed.

- **Rules**:
  - They cannot be edited, tagged, moved to another category or deleted.
  - Trying to edit one says "Built-in models and IRs cannot be edited."

### Favourites
A heart keeps a model or IR in the Favourites list, and is shared by the picker and the page.

- **Controls**:
  - **♥ on a row**: adds the model or IR to favourites, or takes it off.
  - **♥ in the toolbar** (**Favourites only**): lists only favourites; hidden while the source is Favourites.
- **Rules**:
  - Favouriting an indexed file in a folder does not add it to the library.
  - Favouriting a file that has not been indexed adds it to the library first, and says "Added to your library and
    favourites".
  - Remembered.

### Pictures
Every row has a fixed place for a picture, taken from the TONE3000 tone the model or IR came from.

- **Available**: pictures need the **Online Tones** feature switch.
- **States**:
  - **No picture**: an empty box marked **NAM** or **IR**.
  - **Found later**: the picture appears in place without moving the row.
- **Rules**:
  - A picture is downloaded once and kept.
  - A few missing pictures are looked up in each session, not all at once.

### Tone groups
Models and IRs from one TONE3000 tone, or from one factory archive, are listed together under one header, called a pack.

- **Shows**: picture, title, number of models or IRs, and the creator.
- **Actions**:
  - **Press the header**: opens or closes the group. The arrow at its right end shows which.
  - **Models**, **IRs** or **Models & IRs**: a tab that lists the members. In the picker it always reads **Models**.
  - **Details**: a tab with what is known about the tone.
  - **Create Blend**, at the far end of the tabs while the models are listed: opens the blend editor with them,
    closing the picker first. Not offered in the blend editor's own picker.
- **Rules**:
  - A group needs at least two listed members. The user's own files are never grouped by folder.
  - A group with no title is named from what its members' names have in common.
  - A member's name is shown without the group's title when it starts with it. The tooltip has the full name.
  - A blend is made of the models listed after the search and filters, and needs two or more.
  - Groups are placed by title when the list is sorted by name.
  - This "pack" is not a pack of presets.
- **See also**: [Filters flyout](#filters-flyout)

### Model and IR details
An expanding section under a row that shows everything known about the model or IR.

- **Opens from**: **Details** in the row's menu, which reads **Hide details** while they show. On the page, a double
  press on the row does the same.
- **Shows**:
  - A TONE3000 card when the tone is known: picture, title, creator, model and tone numbers, licence, and **Found by
    content hash** when it was matched by content.
  - The description.
  - **All metadata**: a closed section with every stored detail.
- **Controls**:

| Item | What it does | Shown when |
|---|---|---|
| **Kind** | Model or IR, and its category | Always |
| **File** | Shows the file's name, with the full path in its tooltip, and buttons to show it in its folder and copy the path | The model or IR has a file |
| **Change path…** / **Locate file…** | Points the entry at another file on disk | Library entry whose file the app does not store |
| **Size** | File size, marked when the app stores the file | Known |
| **Used by** | **View N items →** opens the Used by tab | In use |
| **Other copies** | Lists only the copies of the same file | There are copies |
| **Tags** | Pressing a tag filters by it | It has tags |
| **Creator**, **Gear**, **Tone type** | Shows the detail; the creator can be pressed to list everything by them | Known |
| **Architecture**, **Sample rate**, **Date** | Shows the detail | Known |
| **Open on TONE3000** | Opens the tone with the rest of its models | The tone is known and TONE3000 is on |
| **Identify on TONE3000** / **Look up on TONE3000** | Looks the file up by content | TONE3000 is on |

- **Rules**:
  - One row is expanded at a time.
  - In the picker, **Open on TONE3000** goes to the picker's own TONE3000 tab.

### Used by list
A tab in the details that lists everything that uses the model or IR.

- **Available**: when at least one thing uses it.
- **Opens from**: the **Used by** tab, or the **In use** badge on a row of the Models & IRs page.
- **Shows**: for each user of the model or IR, its kind (preset, blend, composite, effect preset, custom effect or
  global chain), its name, and an **Active** badge on the loaded preset.
- **Actions**:
  - **▶** or the name: loads the preset; asks first when there are unsaved changes.
  - **Edit**: loads the preset and shows its chain, opens the editor for a blend or a composite, or shows the chain for
    the global chain.

### File states
A badge on a row says when its file cannot be used as it is.

- **States**:
  - **Not found**: the file is not where it was; its details are kept until the user removes the entry.
  - **Moved**: the file is gone from here, and the same file is elsewhere in the user's folders.
  - **Drive not connected**: the drive or folder the file is on is not available.
  - **Not indexed**: the file is there but has not been scanned, so its details are not searchable.
- **Rules**:
  - A file that is not available cannot be previewed or chosen.

### Folder scanning
Saved folders are scanned so that their files can be searched and matched without opening each one.

- **Available**: only the standalone app scans. A plugin uses what the standalone app found, and shows "Folders are
  scanned by the standalone app" in place of the scan command.
- **Actions**:
  - **Rescan folders**: scans all saved folders now.
- **States**:
  - **Scanning…**: shown in place of the command while a scan runs.
- **Rules**:
  - A scan runs when the app starts, when a folder is added or removed, and on request.
  - An option keeps watching the folders while the app is open. See [settings.md](settings.md).
  - Tags, favourites and TONE3000 matches stay with a file when it is moved or renamed.

### Identify on TONE3000
Looks files up by their content on TONE3000, whatever they are called, and takes the matching tone's details.

- **Available**: with the **Online Tones** feature switch, for models and WAV IRs with no known tone.
- **Opens from**: the tools menu, the bulk bar, or the details of a model or IR.
- **States**:
  - **Working**: the button reads "Identifying…".
  - **Found**: "Found on TONE3000" for one file, or the number matched out of the number looked up.
  - **Not found**: "Not on TONE3000", or "No details found" for several.
  - **Failed**: "Could not identify on TONE3000"; the rest of the batch is stopped.
- **Rules**:
  - Up to 50 files are looked up at a time. The menu says how many of the total are next.
  - A file that has been looked up is not asked about again in the session.
  - A match is kept with the file. It adds the picture, creator, gear and tone group.

## Editing and tags
Ways to change what a model or IR is called, how it is filed and how it is tagged.

- **Rules**:
  - Tags differ only by letters: case is ignored, and the spelling already in use is kept.
  - A change to a file and to its library entry is one change.

### Edit Model or IR
A flyout for the name, category and tags of one model or IR.

- **Opens from**: **Edit…** in a row's menu.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Name** | The name shown in lists | Its current name |
| **Category** | The category, typed or picked from suggestions | IRs: cab or reverb |
| **Tags** | Its tags. See [Tag box](#tag-box) | Its current tags |
| Suggested tags | Adds a tag. See [Tag suggestions](#tag-suggestions) | Up to 6 |
| **Cancel** / **Save** | Closes, or applies the changes | |

- **Rules**:
  - A category left empty stays empty. A name left empty is replaced by one from the file or entry.
  - A folder file that is not in the library can be edited; the changes are kept with the file.
  - Built-in models and IRs cannot be edited, here or in the bulk bar.
  - **Cancel** and a press outside [ask whether to save](shell.md#save-question) when something was changed.
  - If the entry has been deleted meanwhile, saving says "It is no longer in your library."
- **Keys**: Escape does what **Cancel** does.

### Tag box
The entry box used wherever tags are typed, showing each tag as a removable pill.

- **Shows**: the current tags as pills, then a box reading **Type or pick tags…**.
- **Actions**:
  - **Typing**: lists up to 10 existing tags that match.
  - **Pasting a list**: splits it at commas, semicolons, slashes and vertical bars.
  - **Leaving the box**: adds what has been typed.
- **Rules**: a tag already present is not added twice.
- **Keys**:

| Key | Action |
|---|---|
| Enter or comma | Adds the typed or highlighted tag |
| Up, Down | Moves through the matching tags |
| Backspace in an empty box | Removes the last tag |

### Tag suggestions
A row of up to six tags that may suit the model or IR, each added by pressing it.

- **Shows**: chips such as `+ clean`.
- **Rules**:
  - Nothing is added until the user presses it.
  - Suggestions come, in order, from: tags of other members of the tone group; the user's own tags that appear in the
    name, gear or folder; the tone type; the gear; a speaker layout in the name such as 4x12; and words such as clean,
    crunch, high gain, lead, rhythm, boost, fuzz, acoustic or stereo.
  - Tags the model or IR already has are left out.

### Tag manager
A modal that lists every tag across the library and folders, to filter by, rename, merge or delete.

- **Opens from**: **Manage tags…** in a tools menu or a tags flyout.
- **Shows**: each tag with how many models and IRs carry it, a **Built-in** badge where it applies, and the number of
  tags and active filters.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Search tags…** | Narrows the list | Empty |
| Sort | Orders the list | **Name (A–Z)** or **Most Used** |
| **Clear Filters** | Turns off every tag filter | Disabled when none is on |
| A tag | Turns the filter by that tag on or off in the list behind | Marked when on |
| **Rename / Merge…** | Asks for a new name; an existing name merges the two | Not for built-in tags |
| **Delete** | Asks to confirm, then takes the tag off everything | Not for built-in tags |
| **Done** | Closes | |

- **States**:
  - **No match**: says that no tags match the search.
  - **No tags at all**: "No tags yet. Add one from a model's Edit.", without **Clear Filters**.
  - **Similar tags detected**: up to four sets of near-identical tags, each with a **Merge into "X"** button that asks
    to confirm.
- **Rules**: a change applies to library entries and folder files alike.
- **Keys**: Escape closes.

## Model and IR picker
The modal that chooses a model or IR for one slot, with previews through the live chain.

- **Opens from**:
  - **Browse** or the name in an effect's model or IR slot. See [effect-panel.md](effect-panel.md).
  - The blend editor, to add models. See [designers.md](designers.md).
  - **Match an IR…** in the Simple Cabinet effect, to pick an IR to copy the response of.
- **Shows**:
  - A title: **Choose a pedal**, **Choose a model**, **Choose a cab IR**, **Choose a reverb IR** or, where neither fits,
    **Choose an IR**; or the opener's own title, such as
    **Add Models to the Blend** or **Match an IR**.
  - Two tabs, **Library** and **TONE3000**. The tab strip is hidden when TONE3000 is off.
- **Rules**: it lists only the kind the slot takes, models or IRs.
- **See also**: [Models & IRs page](#models--irs-page)

### Opening position
The picker opens on the item in the slot, or where the user left it for that kind of slot.

- **Rules**:
  - If the slot's model or IR came from a TONE3000 tone, it opens on the TONE3000 tab with that tone expanded.
  - If that tone cannot be loaded, it opens on the Library tab with the notice "TONE3000 pack unavailable" and the
    reason.
  - Otherwise it opens on the last tab used for that kind of slot.
  - The blend editor always opens it on the TONE3000 tab.
  - The category starts as the slot's own: amps for an amp, pedals for a pedal, cabs or reverbs for an IR. It follows
    the current model or IR when that has another category, and is **All Categories** when nothing fits or a folder is
    shown.
  - The current item is selected and scrolled into view.

### Preview and confirm
Selecting an item plays it in the slot at once; nothing is settled until the user confirms.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Row, or **▶** on it | Loads the item into the slot as a preview | |
| Double press on a row | Chooses the item and closes | |
| **Use this model**, or **Use this IR** | Chooses the selected item and closes | Library tab only; needs a selection |
| **Cancel**, **×**, a press outside | Closes and puts back what the slot held, also a file outside the library or a missing model | |

- **States**:
  - **Previewing**: a notice names the item and says which button keeps it.
  - **Importing**: a chosen folder file that is not in the library is added to it first, then chosen.
- **Rules**:
  - The Library tab shows a hint about previewing and double pressing beside the buttons. An opener can replace it.
  - When it was opened to pick only (blend editor, Match an IR), nothing is loaded into the chain.
- **Keys**: Escape cancels.

### What the picker remembers
Each kind of slot keeps its own place, so browsing cabs does not move where pedals start.

- **Rules**:
  - Kinds: amp models, pedal models, IR cabinets, reverb IRs, blend models and IR matching.
  - Remembered for the session: tab, source, search, filters, sort, and the TONE3000 search, page and open tone.
  - Remembered: the default folder and the last folder.
  - An IR cabinet's second IR keeps its own folder and its own list for previous and next.

### Next and previous in a slot
After the picker closes, the slot's previous and next buttons walk the list it was last picked from.

- **Rules**:
  - The list keeps the order and filters it had in the picker, whether it was the library, a folder or TONE3000.
  - Stepping wraps at the ends and skips files that are missing.
  - Before anything has been picked, the list is the library in the slot's category, or the whole library when that
    category is empty.
  - For TONE3000 results it goes model by model, tone by tone. Each is downloaded and added to the library when it is
    reached; one already in the library is used as it is.
  - A download that fails says "Load failed" and leaves the slot as it was.
- **See also**: [effect-panel.md](effect-panel.md)

## Picker Library tab
The picker's list of library entries and folder files, with the same sources, filters and rows as the page.

### Picker sources
A rail titled "Where to look" chooses which models and IRs are listed.

- **Controls**:

| Item | What it lists or does | Shown when |
|---|---|---|
| **All** | The library and indexed folders together, without duplicates | Always |
| **All library** | Every library entry | Always |
| **Favourites** | Favourite models and IRs | Always |
| Saved filters | The library with those filters; **✕** deletes it after a confirmation | They suit this kind |
| **＋ Add file…** | Asks for one file on disk and loads it into the slot | The slot is in the chain |
| **All folders** | Every file in the saved folders | Always |
| A saved folder | That folder, one level at a time | Always |
| **＋ Add folder…** | Adds a folder to the list | Always |

- **Actions**:
  - **⋯ on a folder**: **Rescan**, **Show in file manager**, **Remove from list…** (asks
    first; files stay on disk).
- **States**:
  - **⚠ on a folder**: its drive is not connected.
- **Small windows**: the rail becomes one button that shows the current source and opens the same items as a menu. No
  filter is lost for want of room: those that don't fit take another line, or go into **Filters**.

### Picker toolbar
Search, filters and stepping above the picker's list.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search | Matches name, category, tags, gear, creator, tone and file name | Empty |
| **Category** | Lists one category; only those present, with counts | The slot's category |
| **♥** | Favourites only | Off |
| **Tags** | See [Tags flyout](#tags-flyout) | None |
| **Sort** | See [Sort orders](#sort-orders) | **Name (A–Z)** |
| **Filters** | See [Filters flyout](#filters-flyout); filters cannot be saved here | None |
| **Previous in the list**, **Next in the list** | Previews the next item, wrapping at the ends | Disabled with nothing to step to |
| **⋯** | **Rescan folders**, **Identify on TONE3000**, **Manage tags…** | |
| Count | How many are listed | |

- **Rules**:
  - A library search acts as the user types; a folder search acts after a short pause.
- **Keys**: Enter in the search box searches at once.

### Folder path row
A row above the list that shows where the user is in a saved folder and moves around it.

- **Available**: when a saved folder is the source.
- **Controls**:

| Control | What it does | Shown when |
|---|---|---|
| **Up** | Goes to the folder above, keeping the scroll position it had | Not at the top |
| **Go to default folder** | Jumps to the default folder for this kind of slot | One is set and is not here |
| **Set as default folder** | Makes this folder the default for this kind of slot, or clears it | Always |
| Path | Each part goes to that folder | Always |
| **⚠ N not found** | Lists missing files in the saved folders | There are some |
| **⚠ Drive not connected** | Lists files on drives that are not connected | There are some |

- **Rules**:
  - Folders start at the last one used this session, then the default folder, then the last one ever used.
  - While searching, the path says "and its subfolders", because the search covers them.
  - Default folders are remembered separately for amps, pedals, cabs, reverbs and blend models.

### Picker list
Rows of models and IRs, and of subfolders in a folder, one of which can be selected.

- **Shows**: the same row as the [Models & IRs page](#model-and-ir-row), without a tick box. The category is left out
  when the list is of one category.
- **Actions**:
  - **Press a tag**: filters by it, or stops.
  - **Press "by" and a name**: filters by that creator in the library; searches for the name in folders.
  - **Press "in" and a folder**: opens that folder.
  - **⋯ or a secondary press**: the row's menu.
  - **Drag a folder file**: drops it on an effect in the chain.
- **States**:
  - **Loading**: "Loading…".
  - **Nothing matches**: "Nothing matches. Clear the search or the filters above."
  - **Empty library**: says so, and points to adding a folder or a file.
  - **No folders**: says so, with an **Add folder…** button.
  - **Folder cannot be read**: "This folder could not be read."
- **Rules**:
  - Library copies of one file are shown once. The one in the slot is kept, then one whose file exists, then A2 over
    A1, then the one with more details.
  - Tone groups open by themselves while searching, with favourites only, and when they hold the selection.
  - In a folder, subfolders come first. The one just left is marked. Files of the same tone are grouped.
  - A file added to the library while the picker is open is selected and shown.

## Picker TONE3000 tab
Finds, previews and imports TONE3000 models or IRs without leaving the slot.

- **Available**: with the **Online Tones** feature switch.
- **Shows**: the view buttons **Browse**, **By Audio** and **Favourites**; the view's controls; a list of tones; and a
  "Powered by TONE3000" link to the TONE3000 site.
- **See also**: [tone3000.md](tone3000.md) for the full TONE3000 page, accounts and sign-in.

### Browsing tones
Searches TONE3000 by text, category, popularity and architecture.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search box and **Search** | Searches for the text | Empty |
| Category, models | Limits the gear | **Amps**, **Pedals**, **Preamps**, **Full Rigs** |
| Category, IRs | Limits the kind of IR | **Cab IRs**, **Room & Reverb IRs**, **All IRs** |
| Sort | Orders the results | **Popular** (default), **Recent**, **Trending** |
| **Architecture** | Limits the model architecture | **A2** (default), **A1**, **Custom**, **Any**; IRs: Any only |
| **Prev**, **Next** | Changes page | 20 tones a page |
| **Refresh** | Fetches the results again | Shows how long ago they were fetched |

- **States**:
  - **Loading**: "Loading...", or "Looking up model on TONE3000..." while it looks for the slot's own model.
  - **No results**: "No tones found. Try a different search."
  - **Not set up**: "Add a TONE3000 API key in Settings to browse."
  - **Error**: the message is shown in the list's place.
- **Rules**:
  - The first opening searches at once. If the slot's model can be recognised by content, its tone is opened instead.
  - Changing a list box searches at once; the text waits for **Search** or Enter.
  - The default category follows the slot. An amp slot with a cab IR after it starts on **Amps**, and without one on
    **Full Rigs**. A pedal slot starts on **Pedals**.
  - Results are kept, so reopening the picker shows the same page without asking TONE3000 again.

### TONE3000 favourites in the picker
Lists the tones the user has favourited on TONE3000.

- **Available**: when signed in to TONE3000; otherwise it shows a **Sign in with TONE3000** button.
- **States**:
  - **Empty**: says to favourite tones on TONE3000 first, then refresh.
- **Rules**: it refreshes when the user signs in or out.

### Matching by audio
Finds models that sound like a short guitar recording, or like another model.

- **Available**: model slots only. On Android and iOS only through **Similar**, as a recording cannot be browsed to.
- **Shows**: up to 20 tones, each with a match percentage and the model that matched, and **Show all models in pack**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Choose Audio File…**, or drop a file | Loads a recording | WAV, MP3, M4A, FLAC, OGG or AIFF |
| Range handles on the waveform | Choose the snippet to match | 2–60 s; starts on a loud part |
| Press inside the snippet | Plays from there | |
| **Play Snippet** | Plays or stops the snippet | |
| **Change File…** | Loads another recording | |
| Gear | Limits the matches | **All NAM Gear** (default), **Amps**, **Full Rigs (Amp + Cab)**, pedals, preamps |
| **Verified creators only** | Leaves out other creators | Off |
| **Find Matching Tones** | Sends the snippet and lists the matches | |

- **States**:
  - **Nothing chosen**: says to choose an audio file, or to press **Similar** on any A2 model.
  - **Matching a model**: a banner names the model, with **Search by Audio File Instead**; the search button reads
    **Refresh Similar**.
- **Rules**:
  - A note says that TONE3000 stores uploaded snippets to compute the match.
  - Changing the gear or **Verified creators only** searches again.

### Tone cards
One tone in the results, which opens to show its models and details.

- **Shows**:
  - Picture, title, creator, number of models, downloads and platform.
  - How many of its models are in the library, or **Imported** when all are.
- **Actions**:
  - **Press the card or its arrow**: shows or hides its models. One tone is open at a time.
  - **Heart**: adds the tone to the user's TONE3000 favourites, or removes it. Shown when signed in.
  - **Models** and **Details**: tabs in the open tone. Details has gear, platform, counts, author, licence, description,
    tags and a link to the tone's page on TONE3000.
- **States**:
  - **Loading**: "Loading models...".
  - **None**: "No models available."

### Tone card models
The models or IRs of an open tone, each of which can be previewed or put in the slot.

- **Shows**: name, architecture, and **In library** when it is there already.
- **Actions**:
  - **Press the row or ▶**: downloads the model and plays it in the slot; pressing the button again stops it.
  - **Select**, or a double press: adds the model to the library, puts it in the slot and closes the picker.
  - **Similar**: finds models that sound like this one. See [Matching by audio](#matching-by-audio). A2 models only.
- **States**:
  - **Downloading**: "Downloading for preview...", then "Preview active - playing downloaded model".
  - **Preview failed**: a notice gives the reason.
- **Rules**:
  - A previewed model is not in the library until it is selected.
  - Cancelling the picker puts the slot's original back.
  - There is no preview when the picker was opened to pick only.
  - A model already in the library is used at once, without a download.
  - An imported IR is filed as a cab or a reverb to suit the slot.

### Importing a whole tone
Adds every model of an open tone to the library, and can make a blend of them.

- **Available**: when the tone has two or more models.
- **Shows**: how many of the tone's models are imported.
- **Actions**:
  - **Import All**, or **Import Remaining** when some are there: imports the models not in the library.
  - **Create Blend**: imports what is missing, closes the picker and opens the blend editor. An existing blend of the
    tone is opened instead of a new one. Models only.
  - **Add All to Blend**: replaces **Create Blend** when the blend editor opened the picker; adds every model to it.
- **States**:
  - **Importing**: "Importing x of y...".
  - **Done**: a notice gives the number imported.
- **Rules**:
  - One tone is imported at a time. Closing the picker stops the rest; models already imported are kept.
  - A blend needs at least two imported models.
- **See also**: [designers.md](designers.md)

## Models & IRs page
A tab of the Tones area that manages the whole library and the user's folders in one place.

- **Opens from**: the **Models & IRs** tab of Tones. See [tones.md](tones.md).
- **Shows**: a rail of sources, a toolbar, filter chips, a folder path row when in a folder, the list, and a bulk bar
  while rows are ticked.
- **Rules**: it reopens on the source, folder or list it was left on. The first time it opens on **All library**.

### Page sources
The rail on the page, which chooses what the list holds.

- **Shows**: **All**; **All library**, **Favourites** and saved filters under Library; **All folders**, each saved folder
  and **＋ Add folder…** under Folders; and the lists under [Collections](#collections). Counts are shown where they are known.
- **Actions**:
  - **＋ Add folder…**: adds a folder, shows it, and says that its files are listed where they are. Choosing a folder
    that is already there just selects it.
  - **⋯ on a folder**, or a secondary press: **Rescan**, **Show in file manager**, **Remove from list…**.
  - **✕ on a saved filter**: deletes it after a confirmation.
- **Rules**:
  - Removing a folder keeps its files on disk, and keeps anything from it that is in the library.
  - Changing between library and folders drops the filters the new source cannot apply.
  - Opening a folder clears the search, tags, status and favourites filters.
- **Small windows**: the rail becomes one button that shows the current source and opens the same items as a menu.

### What each source lists
The list is a flat list of models and IRs, or one level of a folder, depending on the source and filters.

- **Rules**:
  - **All**: library entries and folder files together; a file that is also in the library is one row.
  - **Library sources**: every library entry, copies included.
  - **A folder with no filter on**: its subfolders, then its own files.
  - **A folder with a search or filter on**: matching files in it and in everything below it.
  - **All folders**: every file the folders hold.
  - More rows load as the user nears the end, with "Loading more…".
  - A folder too large to list says so, and says to search for the rest.

### Page toolbar
Search, filters and tools above the page's list.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Search models and IRs…** | Matches name, category, tags, gear, creator, tone and file name | Empty |
| **Kind** | Lists one kind or one category, with counts | **All kinds** |
| **♥** | Favourites only | Off |
| **Tags** | See [Tags flyout](#tags-flyout); shows how many are on | None |
| **Sort** | See [Sort orders](#sort-orders) | **Name (A–Z)** |
| **Filters** | See [Filters flyout](#filters-flyout); shows how many are on | None |
| **⋯** | See [Tools menu](#tools-menu) | |
| Count | "728", or "12 of 728" while filtered | |

- **Rules**:
  - The search acts after a short pause.
  - The kind menu has all kinds, then models with their categories, then IRs with theirs.
  - Choosing an IR kind clears the architecture filter.
- **Keys**: Down in the search box moves to the list.
- **Small windows**: on a phone it is the [page bar](common-controls.md#page-bar-on-a-phone), with the sources in a menu.
  **Filters** there also has **Favourites only**, **Tags** and the sort, and the count is left out.

### Sort orders
The orders a list can be put in, from the Sort menu.

- **Controls**:

| Order | What it does | Offered for |
|---|---|---|
| **Name (A–Z)** | By name | Every source; the default |
| **Newest first** | By date added to the library, or by file date for a folder file | Every source |
| **Largest first** | By file size | Every source |
| **Creator** | By creator, then name | Library sources |
| **In use first** | Those used by presets or blends first | Library sources |

### Tags flyout
Filters the list by one or more tags. See [Tag filter](common-controls.md#tag-filter).

- **Opens from**: **Tags** in the toolbar of the page or the picker.
- **Shows**: a **Find a tag…** box, the tags in the current source with counts, and **Manage tags…**.
- **Actions**:
  - **Press a tag**: turns it on or off. The flyout stays open.
- **States**: "No tag matches." or "No tags yet."
- **Rules**:
  - A model or IR must have every chosen tag.
  - A chosen tag stays in the list when nothing has it any more, so that it can be turned off.
- **Keys**: Up and Down move through the tags.

### Filters flyout
Less common filters and the pack grouping option.

- **Opens from**: **Filters** in the toolbar of the page or the picker.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Architecture** | Limits models by architecture; library sources, not for IRs | **Any** (default), **A1**, **A2** |
| **Source** | Limits by origin; library sources | **Any** (default), **Built-in**, **Local**, **TONE3000**, **Imported** |
| **Status**, library | Limits by use | **Any** (default), **In use**, **Unused**, **File not found** |
| **Status**, folders and All | Limits by whether it is in the library | **Any** (default), **In library**, **Not in library** |
| **Group packs** | Shows the models of a tone under one header; library sources | On |
| **Save these filters…** | See [Saved filters](#saved-filters); page only | Needs a filter set |
| **Reset** | Clears the search and every filter; keeps the sort | |

- **Rules**: **Group packs** is shared by the page and the picker, and is remembered.

### Saved filters
A named set of filters that appears as a source under Library.

- **Actions**:
  - **Save these filters…**: asks for a name, offering one that describes the filters, and switches to the new source.
  - **✕ beside its name**: deletes it after a confirmation. No model or IR is touched.
- **Rules**:
  - It keeps the search, kind, favourites, tags, status, architecture, source, creator and sort.
  - Saving under an existing name replaces it.
  - Up to 24 filters, with names of up to 40 characters.
  - Leaving a saved filter clears its filters but keeps its sort.
  - Shared by the page and the picker, and remembered. The picker leaves out those for the other kind.

### Filter chips
A row under the toolbar that shows which filters are on and removes them.

- **Shows**: a chip for each tag, creator, status, architecture and source, and for **Copies of** a model or IR.
- **Actions**:
  - **✕ on a chip**: removes that filter.
  - **Clear all**: removes them all.
- **Rules**: kind, favourites and search have no chip, because their own controls show them.

### Problem chips
Warnings beside the folder path that lead to files needing attention.

- **Available**: in folder sources and All, when there is a problem.
- **Actions**:
  - **⚠ N not found**: lists the files that are not where they were; pressing it again goes back.
  - **⚠ Drive not connected**: lists the files on drives that are not connected; pressing it again goes back.

### Tools menu
Actions on the whole library or on all folders.

- **Opens from**: **⋯** in the page's toolbar.
- **Controls**:

| Item | What it does | Shown when |
|---|---|---|
| **Import files…** | Adds chosen model and IR files to the library | Library sources and All |
| **Rescan folders** | Scans the saved folders now | Standalone |
| **Remove not-found entries (N)…** | Forgets files that are gone. See below | There are some |
| **Identify on TONE3000 (N)** | See [Identify on TONE3000](#identify-on-tone3000) | There are files to look up |
| **Remove unused (N, size)…** | See [Removing unused models and IRs](#removing-unused-models-and-irs) | There are some |
| **Manage tags…** | See [Tag manager](#tag-manager) | Always |
| **Stored by the app: X** | A note of the space the app's own copies take | Known |

- **Rules**:
  - Removing not-found entries asks to confirm. Their tags and TONE3000 matches are forgotten, and no file is touched.

### Page empty states
What the page's list says when it has nothing to show.

- **States**:
  - **Loading**: "Loading…".
  - **Empty library**: "Nothing in your library yet. Add a folder on the left, or import files from the ⋯ menu."
  - **Nothing matches**: "Nothing matches." with a **Clear filters** button.
  - **Empty folder**: "This folder has no models or IRs in it."
  - **No folders**: says that a folder can be added without copying its files, with an **Add folder…** button.
  - **Folders not scanned**: "Nothing has been found in your folders yet. Rescan folders from the ⋯ menu."
  - **Folder cannot be read**: "This folder could not be read."

### Collections
What the player has made in the app, listed beside the models and IRs: blends, effect layouts and composite effects.

- **Available**: **Blends** always. **Effect Layouts** and **Composite Effects** while the **Effect Layout Editor** and
  **Composite Effects** feature switches are on.
- **Opens from**: **Blends**, **Effect Layouts** and **Composite Effects**, under Collections at the end of the page's rail.
- **Rules**:
  - The list takes the place of the files and their toolbar. It has its own search, which narrows it as the player types.
  - Each list is sorted by name.
- **See also**: [designers.md](designers.md)

### Composite effects list
The list of composite effects, with buttons to make, edit, copy and delete them.

- **Available**: while **Composite Effects** is on.
- **Shows**: each row has the name, **In use** when it is, the category, the number of effects, controls, models and
  IRs, and the description.
- **Actions**:
  - **Search composites…**: searches the name, category, description and tags.
  - **+ New Composite**: starts an empty composite effect on the chain.
  - **Edit**: opens the composite effect on the chain in place of the active preset.
  - **Clone**: opens a copy as a new composite effect.
  - **Delete**: asks `Delete "{name}"? This cannot be undone.`
- **States**:
  - **Empty**: "No composite effects defined yet. Click **+ New Composite** or save any preset as a composite."
  - **No match**: "No composites match your search."
  - **In use**: **Delete** is disabled, with "In use — remove from presets or chains before deleting".
- **Rules**: **+ New Composite**, **Edit** and **Clone** first ask about changes to the active preset that are not saved.

### Blends list
The list of blends, with buttons to make, edit, import, export and delete them.

- **Shows**: each row has the name, **Factory** or **In use** where it applies, the category, the number of models and
  controls, how it blends, and the tone group it came from.
- **Actions**:
  - **Search blends…**: searches the name, category, tone group and controls.
  - **+ New Blend**: opens the blend editor. The blend is added when it is saved.
  - **Import .namz**: adds a blend with its models from a file, and says "Blend imported" or "Import failed".
  - **Edit**: opens the blend editor.
  - **Export**: saves the blend with its models as a .namz file.
  - **Delete**: asks `Delete "{name}"? This cannot be undone.`
- **States**:
  - **Empty**: "No blends defined yet."
  - **No match**: "No blends match your search."
  - **In use**: **Delete** is disabled, and its tooltip says where the blend is used.
- **Rules**: a factory blend has no **Delete**.

### Effect layouts list
The list of custom effect layouts, with buttons to edit, copy and delete them.

- **Available**: while **Effect Layout Editor** is on.
- **Shows**: each row has a picture of the layout, its name, its effect or blend, the number of controls, its size, its
  author, and **In use**, **Default** or **Factory** where they apply.
- **Actions**:
  - **Search layouts…**: searches the name, effect and author.
  - **Edit**: opens the [layout designer](designers.md#layout-designer). A blend's layout opens with that blend's controls
    and name.
  - **Duplicate**: opens a copy in the layout designer.
  - **Delete**: [deletes the layout](designers.md#deleting-a-layout) as the designer does, also one that is in use.
- **States**:
  - **Empty**: "No effect layouts defined yet. Use the layout designer on an effect to create one."
  - **No match**: "No layouts match your search."
  - **Not loaded**: "Layout library not loaded."
- **Rules**: a factory layout has no **Delete**. A new layout is made from an effect, and not from this list.

## Model and IR rows
How one model or IR looks in a list, and what can be done with it or with several at once.

### Model and IR row
One line for one model or IR, with its state, main details and actions.

- **Shows**:
  - A tick box (page only), the picture, and the name.
  - Badges: **N copies**, a [file state](#file-states), and **In use**.
  - Kind and category, creator, architecture, gear, tone type, tags, and the folder it is in.
  - For an IR file in a folder: channels, length and sample rate.
- **Controls**:

| Control | What it does | Shown when |
|---|---|---|
| **＋** | Adds the file to the library; becomes **✓ In library** | Folder file that is available |
| **▶** | Page: starts an [audition](#auditioning). Picker: previews in the slot | The file is available |
| **♥** | See [Favourites](#favourites) | Always, unless the folder file is missing |
| **⋯** | Opens the [row menu](#row-menu) | Always |
| **N copies** badge | Lists only the copies | Page |
| **In use** badge | Opens the [Used by list](#used-by-list) | Page |
| A tag, creator or folder | Filters by it, or opens the folder | Always |

- **States**:
  - **Details not read yet**: "…" in place of the details.
- **Rules**:
  - The creator is left out for built-in models and IRs.
  - Gear and tone type are left out when they are only placeholders. Gear is left out when it is part of the name.
  - Long tags are cut short.

### Row menu
Every action for one model or IR, including the less common ones.

- **Opens from**: **⋯** on the row, or a secondary press.
- **Controls**:

| Item | What it does | Shown when |
|---|---|---|
| **Details** / **Hide details** | Shows or hides the [details](#model-and-ir-details) | Always |
| **Edit…** | See [Edit Model or IR](#edit-model-or-ir) | Not built-in |
| **Add to library** | Adds the folder file to the library | Not in the library |
| **Show in folder** | Opens the file's folder in the system's file manager | It has a file; disabled if it is missing |
| **Copy path** | Copies the file's path | It has a file |
| **Delete…** | See [Deleting from the library](#deleting-from-the-library) | Library entry, not built-in; marked **In use** when it is |
| **Remove from index…** | Forgets a missing file, after a confirmation | Folder file that is not found or has moved |

### Tone group menu
Actions for a whole tone group on the page.

- **Opens from**: **⋯** on the group's header.
- **Actions**:
  - **Delete unused (N)…**: deletes the members no preset or blend uses, after a confirmation; the rest are kept.
- **States**: no **⋯** when no member is unused.
- **Rules**: groups are closed on the page until opened, or while searching.

### Page list keys
Keyboard and pointer use of the page's list.

- **Keys**:

| Input | Action |
|---|---|
| Up, Down, Home, End | Moves the highlight |
| Enter | Auditions the row, opens the folder, or opens the tone group |
| Space | Ticks the row |
| Shift with a press or Space | Ticks a range |
| Context menu key or Shift+F10 | Opens the row menu |
| Press a row | Highlights it |
| Double press a row | Shows or hides its details |

### Bulk actions
Ticking rows opens a bar with actions for all of them.

- **Available**: on the page.
- **Shows**: "N selected" and the actions that apply.
- **Controls**:

| Action | What it does | Shown when |
|---|---|---|
| **Select all M** | Ticks everything listed | Not all are ticked |
| **Tags…** | See [Bulk tags](#bulk-tags) | Any can be tagged |
| **Set category…** | See [Bulk category](#bulk-category) | Library entries that are not built-in |
| **♥ Favourite** | Adds them all to favourites; it never takes one off | Always |
| **Add to library (N)** | Adds the folder files that are not there | There are some |
| **Identify on TONE3000 (N)** | Looks them up | There are some to look up |
| **Create Blend** | Opens the blend editor with the models | Two or more library models |
| **Delete…** | See [Deleting from the library](#deleting-from-the-library) | Library entries |
| **Clear** | Unticks everything | Always |

- **Rules**:
  - A row that leaves the list is unticked.
  - A folder file that is not available cannot be ticked. A library entry always can.

### Bulk tags
A modal that adds and removes tags across the ticked models and IRs.

- **Shows**: the tags on the selection. A tag that only some have says how many.
- **Actions**:
  - **Press a tag**: marks it to be taken off; pressing it again keeps it.
  - **Add to all of them**: a [tag box](#tag-box) with suggestions.
  - **Apply** or **Cancel**.
- **Rules**: built-in entries are left out, and the result says so.

### Bulk category
A modal that sets one category for the ticked library entries.

- **Controls**:
  - **Models, or a mix**: a box to choose or type a category.
  - **IRs only**: a choice of **Cabs** or **Reverbs**.
  - **Apply** or **Cancel**.
- **Rules**: in a mix, a category that is not cab or reverb is set on the models only, and a note says so.

### Deleting from the library
Takes entries out of the library without breaking anything that uses them.

- **Opens from**: **Delete…** in a row menu or the bulk bar.
- **Rules**:
  - It always asks to confirm.
  - One entry that presets use is not deleted. **In use** says `"{name}" is used by {count} presets, so it cannot be
    deleted: …`, with up to three of their names. **Show presets** goes to Your Presets and searches for the first.
  - Entries used by a preset, a blend or anything else are kept, and the prompt says how many.
  - Built-in entries are never deleted.
  - Files the app stores are deleted, and the prompt gives their size. Files in the user's own folders stay on disk.
  - If nothing can be deleted, a notice gives the reason and nothing is asked.
  - The result says how many were removed and how many were skipped.

### Finding copies
Shows library entries that are the same file, so that extra copies can be removed.

- **Opens from**: the **N copies** badge, or **Other copies** in the details.
- **Shows**: only the entries with the same content, with a **Copies of** chip.
- **Rules**: tone grouping is off in this view, and deletion follows the usual rules.

### Removing unused models and IRs
Deletes the files the app stores that nothing uses, to free space.

- **Available**: with the **Model and IR Cleanup Tools** feature switch.
- **Opens from**: **Remove unused (N, size)…** in the [Tools menu](#tools-menu).
- **Rules**:
  - It asks to confirm, with the number and size.
  - Anything a preset or a blend uses, the built-in ones, and files in the user's own folders are never removed.
  - With nothing to remove it says "Nothing to remove."

## Adding models and IRs
The ways a model or IR gets from disk into the library or the chain.

### Importing files
Adds files to the library from the page.

- **Opens from**: **Import files…** in the [Tools menu](#tools-menu), or files dropped on the page's list.
- **States**:
  - **Failed**: a notice names the file that could not be imported.
- **Rules**:
  - It takes model files and IR files, several at once.
  - Dropping works in library sources and **All**.
  - A file whose content is already in the library is not added twice.

### Adding folder files
Puts files listed from a folder into the library, one at a time or together.

- **Actions**:
  - **＋ on a row**, or **Add to library** in its menu or the bulk bar: adds the file.
  - **Choosing it in the picker**, or **Keep** after an audition: adds it as well.
- **Rules**: the file's name, category, tags, favourite and TONE3000 match go with it.

### Dragging a row to the chain
Loads a model or IR into an effect by dropping it there.

- **Available**: on the page, and for folder files in the picker.
- **Shows**: while dragging, the chain appears over the page, with the effects that can take the item highlighted and
  the text "Drop on a highlighted effect to load this model" or "…this IR".
- **States**:
  - **Nothing fits**: names the effects to add first, such as an IR Cabinet or IR Reverb for an IR.
- **Rules**:
  - A library entry is loaded at once.
  - A file that is not in the library starts an [audition](#auditioning) on that effect.
  - The drop strip does not appear while the chain area shows the Multi-Rig tab.
- **See also**: [signal-chain.md](signal-chain.md)

## Auditioning
Playing models and IRs from the Models & IRs page through the current preset, before keeping one.

- **Opens from**: **▶** or Enter on a row, or dropping a file that is not in the library on an effect.
- **Rules**:
  - It uses the effect already being auditioned, else the selected effect if it takes that kind, else the first in the
    chain that does.
  - If none does, a notice says "No effect to load it into".

### Audition bar
A bar that names what is playing and offers to step, keep or go back.

- **Shows**: "Auditioning on" and the effect, the item's name, and its place in the list, such as "3 of 40".
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **‹**, **›** | Plays the previous or next item of the same kind | Stops at the ends; hidden without a list |
| **Revert** | Puts back what the slot had, or empties it again | |
| **Keep** | Leaves the item in the slot | |

- **Rules**:
  - A file that is not in the library is played from its folder, and added to the library only on **Keep**.
  - The playing row is marked and kept in view.
  - Doing neither leaves the chain as it sounds.
  - The audition ends when another preset is loaded or the effect is removed.
- **Keys**:

| Key | Action |
|---|---|
| Up, Down | Previous, next |
| Enter | Keep |
| Escape | Revert |

## Missing models and IRs
What the user sees when a preset or project needs a model or IR that is no longer in the library.

- **Rules**: each missing model or IR is reported once a session.

### Download again prompt
Offers to fetch missing models from TONE3000.

- **Available**: when the missing models and IRs came from TONE3000 and TONE3000 is on.
- **Opens from**: loading a preset, or a DAW project, that needs them.
- **Shows**: a modal titled **Missing TONE3000 models** with how many the tone uses and up to six names.
- **Actions**:
  - **Download**: fetches them, adds them to the library, and puts them in place.
  - **Not now**: leaves the effects without them.
- **States**:
  - **Done**: "Models downloaded".
  - **Partly done**: "Some models could not be downloaded", with their names.

### Missing model notice
Names missing models and IRs that cannot be fetched.

- **Shows**: a notice, "A model is missing" or "N models are missing", with their names.
- **See also**: [presets.md](presets.md) and [tones.md](tones.md) for the list shown after installing a preset or tone.
