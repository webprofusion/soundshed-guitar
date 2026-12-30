# Practice
Recording and keeping riffs, and practising along with an audio file.

- **Opens from**: **Riff Library** and **Practice Tool** in the section rail of the Jam view.
- **See also**: [jam.md](jam.md) for the Jam view, [common-controls.md](common-controls.md) for selecting a range on a
  waveform, [settings.md](settings.md) for the feature switches.

## Riff Library
The list of recorded and imported riffs, each a take of dry guitar that plays through any preset.

- **Available**: when the feature switch **Recording and Looper** is on (the default).
- **Rules**:
  - A riff holds one or more takes. The list shows, plays and edits one of them, the preferred one.
  - Riffs marked as favourites are also offered as demo audio when previewing presets.
  - The folder the riffs are stored in is set in the settings under **Riff Library Storage**.
- **See also**: [settings.md](settings.md), [shell.md](shell.md) for the demo audio selector.

### Riff Library header
The title, the number of riffs and the buttons that add to the library.

- **Shows**: "{n} riffs", or "{shown} of {total}" while a search or filter is active. Nothing while the library is empty.
- **Actions**:
  - **New Riff**: opens the [New Riff dialog](#new-riff-dialog).
  - **Import**: chooses an audio file to add. See [Riff import](#riff-import).
  - **Refresh library**: reads the library from disk again.

### Riff search and filters
Narrows the list by words, by tag and by state.

- **Shows**:
  - The number of chosen tags on the **Tags** button.
  - A chip for each chosen tag, which removes it when pressed, and a button that clears them all.
  - "Tip: Press the heart on a riff to make it available in the Demo Audio selector when previewing presets."
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search field | Finds words in the title, notes, tags, categories and stored preset name. Placeholder "Search riffs, tags, notes…" | Empty |
| **Tags** | Opens a flyout with every category and tag, how many riffs have each, and a search. See [Tag filter](common-controls.md#tag-filter) | None chosen |
| **All** / **Favourites** / **Unused** | Shows every riff, only favourites, or only those not marked as used | **All** |
| **Use Riff Preset** | Plays riffs through the preset stored with them | Off; remembered |

- **Rules**:
  - A riff must match the search, the filter and all chosen tags.
  - Categories and tags are one list, sorted by name. Upper and lower case count as the same tag.
  - The search, the filter and the tags are kept for the session only.
  - The order is that of the library. There is no sort control.
- **Small windows**: on a phone these are on the [page bar](common-controls.md#page-bar-on-a-phone). **Filter** has the
  three choices, **Tags** and **Use Riff Preset**; "..." has importing and refreshing. The tip is left out.

### Riff card
One riff in the list, with its details and actions.

- **Shows**:
  - A play button and the title.
  - Badges: "{n} takes" when there is more than one, "Used" or "Used · {song}", and the stored preset's name.
  - The length in bars, the tempo, the time signature and the duration. The tooltip gives the file's location.
  - The categories, then the tags, then the note.
- **Actions**:
  - **Preview** / **Stop preview** (the play button): plays the riff, or stops it.
  - **Press a category or tag**: adds it to the filter, or removes it if it is already chosen.
  - **Heart**: adds the riff to favourites or removes it.
  - **Mark as used** / **Mark as unused**: records whether the riff has been used in a song.
  - **Add to Looper**: adds the riff to the looper as a layer. Only while the looper is available.
  - **Edit riff**: opens the [Edit Riff dialog](#edit-riff-dialog).
  - **Delete riff**: asks `Delete "{title}"? This cannot be undone.` and then deletes it.
- **States**:
  - **Playing**: the card is highlighted and its button is a stop button.
  - **No takes**: shown in place of the details. Playing and adding to the looper are disabled.
  - **Empty library**: "No riffs yet", "Click New Riff to record, or import / drop a WAV, AIFF, or MP3 file."
  - **No match**: "No matching riffs", "Try clearing your search, tags, or switching the filter."
- **See also**: [tools.md](tools.md) for the looper.

### Riff preview
Plays a riff through a preset.

- **Rules**:
  - It repeats until it is stopped. Starting another riff stops the first.
  - Only the part between the riff's start and end marks plays.
  - It plays through the current preset. With **Use Riff Preset** on, the app switches to the riff's stored preset.
  - The metronome clicks along if the riff was saved with its click on.

### Riff import
Adds an audio file to the library as a new riff.

- **Opens from**: **Import**, or an audio file dropped on the window.
- **States**:
  - **Importing**: the notification "Importing audio into current take" with the file's name, then "Riff WAV imported".
- **Rules**:
  - WAV, AIFF and MP3 files are accepted. Others show "Only WAV, AIFF, and MP3 files are supported for riff import".
  - One file is imported at a time. Of several dropped files the first audio file is used.
  - The [Import Riff dialog](#import-riff-dialog) opens when the file has been read.
  - The tempo and time signature start from those last set in the New Riff dialog.
- **See also**: [shell.md](shell.md) for which part of the app gets a dropped file.

## Riff recording
Records what the guitar plays, before any effects, and saves it as a riff.

- **Available**: when the feature switch **Recording and Looper** is on.

### New Riff dialog
A modal with the recording settings and the recorder and, once there is a take, the trim marks and the save fields.

- **Opens from**:
  - **New Riff** in the Riff Library: opens ready to set up.
  - **Record riff** in the footer's **Rec** menu: opens and starts at once. Standalone only.
  - **Keep Last Recording** in the same menu: opens on [what Auto Record held](#auto-record-takes).
- **Shows**: one page with the settings and the recorder. Once there is a take, also **Trim + Loop** with the waveform,
  and the save fields.
- **Actions**:
  - **Save**: saves the part between the marks as a new riff and closes the dialog. Disabled until there is a take, and
    while the title is empty.
  - **Cancel** or ×: closes the dialog. With an unsaved take it [asks whether to save](shell.md#save-question) first; **Save**
    there does what the dialog's own does. While recording it asks "Discard this take?", with **Discard** to go ahead.
- **Rules**:
  - Closing it while waiting or recording cancels the recording and turns the metronome off.
  - A take that was saved or discarded is forgotten, so the dialog opens empty the next time.
  - A take that was already there when it opened is not asked about.
  - It does not close on a press outside it, so that a recording is not lost by accident.
- **Keys**: Escape does what **Cancel** does.

#### Recording settings
The tempo and the click a take is recorded with.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Tempo** | The tempo to record at | 30 to 300 BPM; the metronome's tempo |
| **Use metronome tempo** | Copies the metronome's current tempo | "Metronome is not active" when there is none |
| **Count-in** | Bars of click before recording | 0 to 8; default 1 |
| **Click** | Clicks during the count-in, the recording and the riff's preview | Off at first, then as last recorded |
| **Beat and sound…** | Opens the metronome. A tempo set there is copied back | |

- **Rules**: a take is recorded with the metronome's own time signature and beat pattern.

#### Recording a take
Arms the recorder, which starts by itself when the guitar is played.

- **Shows**: the record button, and beside it a line that says what the recorder is doing.
- **Actions**:
  - **● Record**: counts in and then waits for the first note.
  - **Stop**: ends the take and keeps it. Before the first note it cancels.
- **States**:
  - **No take**: "Press Record and play". The waveform, its marks and what works on them are not shown.
  - **Waiting for the first note**: "● REC" in the header, and "Play to start. Listening to Input 1.", naming what is
    recorded: **Input 1**, **Input 2**, **Inputs 1 and 2**, or in a plugin **the track**. When no input can be heard, the
    line says that instead, such as "No input is selected, so the amp hears nothing."
  - **Recording**: the waveform appears and grows as the user plays, and the line reads "Recording · ~{n} bars @
    {tempo} BPM".
  - **Finished**: "Recorded · {seconds} s, {n} bars", or "Nothing was recorded".
- **Rules**:
  - The recording starts at the first note, not at the end of the count-in.
  - A take is at most 64 bars long and then ends by itself.
  - Recording again replaces an unsaved take.
  - After recording, the start mark is moved to line up with the bar.
  - Notifications report "Recording started", "Recording finished" and "Recording cancelled".

#### Take trimming
Marks the part of the take to keep, listens to it, and can cut the rest away.

- **Available**: once there is a take. The marks cannot be moved while recording.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Start** and **End** marks | Set the part to keep, by dragging them in the waveform. Their times are shown in seconds | The whole take |
| Play | Plays the marked part, or stops it | |
| **Repeat** | Repeats the marked part | Off |
| **Crop to Markers** | Cuts the take to the marks | |

- **Rules**:
  - Moving **Start** during playback jumps to the new start as soon as the mark rests or is let go.
  - Moving **End** or changing **Repeat** while it plays takes effect without starting again.
  - Without cropping, saving keeps the whole recording and stores the marks with it.
- **Keys**: Left and Right move the selected mark by 0.01 seconds, with Shift by 0.1 seconds.
- **See also**: [common-controls.md](common-controls.md)

#### Take details
The fields that name and describe the take before it is saved.

- **Available**: once there is a take.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Title** | The riff's name | "riff-{n}", selected for typing over |
| **Favourite** | Adds it to favourites | Off |
| **Categories** | Labels added one by one, with suggestions | Empty |
| **Tags** | Labels added one by one, with suggestions | Empty |
| **Notes** | Free text | Empty |
| **Preset** | The preset stored with the riff, or **None (use active preset)** | The current preset |

- **Rules**: these are the same fields as in the forms for [editing a riff](#riff-details).

### Auto Record takes
What Auto Record held arrives as a take waiting to be saved, in the New Riff dialog.

- **Opens from**: **Keep Last Recording** in the footer's [Auto Record menu](shell.md#auto-record-menu).
- **Rules**:
  - The take is everything held, with the marks round the last performance. Earlier playing is outside the marks.
  - Saving keeps the marked part with up to 2 seconds either side, not the whole take.
  - It is not lined up with the bar.
  - Saving or discarding the take clears it from Auto Record. A discarded take is gone: the dialog opens without it.
- **See also**: [Keep and Continue](#keep-and-continue)

### Keep and Continue
Saves the last performance as a new riff in whole bars, without the dialog, while the user plays on.

- **Opens from**: **Keep and Continue** in the footer's [Auto Record menu](shell.md#auto-record-menu), or the MIDI target
  of the same name.
- **States**:
  - **Saved**: the notification "Riff saved".
  - **Nothing to keep**: "Nothing to keep yet. Turn Auto Record on, play, then try again."
- **Rules**:
  - The bars are those of the metronome's tempo and time signature. When its click ran through the performance they are
    the click's own; otherwise they are counted from the first note.
  - It ends at the nearest bar line. When that is still to come, up to half a bar away, the riff is saved when it is
    reached.
  - The next recording starts at that bar line, so two in a row join without a gap. When the performance was over,
    everything is cleared.
  - The marks are on the bar lines, and up to 2 seconds are kept outside them.
  - The riff is named "Auto Record" with the date and time, and tagged "auto-record". It is saved with its click on when
    the click was on.
  - A take waiting in the New Riff dialog is left alone.

### Looper layers as riffs
A layer sent from the looper arrives as a take waiting to be saved.

- **Opens from**: the looper's action that sends a layer to the riff library.
- **Rules**: the notification "Loop layer ready to save as a riff (Jam › Riff Library)" appears. The take is then in the
  New Riff dialog, ready to trim and save.
- **See also**: [tools.md](tools.md)

## Riff editing
One form describes a riff, whether it is an imported file or one already saved.

### Import Riff dialog
Names and describes an imported file before it becomes a riff.

- **Opens from**: a finished [Riff import](#riff-import).
- **Shows**: the title **Import riff**, the [riff details](#riff-details) and the [riff timing](#riff-timing).
- **Actions**:
  - **Save**: adds the riff to the library and closes. Disabled without a title.
  - **Cancel**, × or a press outside: closes without adding it. If something was changed it
    [asks whether to save](shell.md#save-question) first.
- **Rules**:
  - The title starts as the file's name without its ending.
  - The categories and tags start as those of the most recent riff.
  - The preset starts as the current one.
- **Keys**: Escape does what **Cancel** does.

### Edit Riff dialog
Changes a saved riff's details, timing and marks, and exports it.

- **Opens from**: **Edit riff** on a riff card.
- **Shows**: the title **Edit riff**, the riff details with the **Used** row, the riff timing, and an **Advanced** part,
  open at first, with the marks and the export.
- **Actions**:
  - **Save**: saves and closes, with the notification "Riff updated". Disabled without a title.
  - **Cancel** or ×: closes without saving. If something was changed it [asks whether to save](shell.md#save-question)
    first.
- **Rules**: a press outside does what **Cancel** does, but only while **Advanced** is folded, so that a mark can be
  dragged past the edge.
- **Keys**: Escape does what **Cancel** does.

#### Riff details
The fields that name and describe a riff.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Title** | The riff's name | Required |
| **Favourite** | Adds it to favourites and to the demo audio selector | |
| **Categories** | Labels added one by one, with suggestions | Suggestions: those in use, and Rhythm, Lead, Clean, Metal, Rock, Blues, Acoustic |
| **Tags** | Labels added one by one, with suggestions | Suggestions: those in use, and intro, verse, chorus, bridge, solo, breakdown, drop d, drop c, palm-muted, arpeggio |
| **Notes** | Free text | |
| **Used** | Marks the riff as used, with an optional song or project title | The title is disabled while off. Edit Riff only |
| **Preset** | The preset stored with the riff, or **None (use active preset)** | The current one reads "{name} (Active)" |
| **Use Active** | Chooses the current preset | Disabled when there is none or it is already chosen |

- **Rules**: a stored preset that is no longer in the library is kept and reads "{name} (saved)".

#### Riff timing
The tempo and time signature the riff was played at.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Tempo | The riff's tempo | 30 to 300 BPM |
| Time signature | The bar length | 1 to 16 / 1 to 16 |
| **Click** | Clicks along when the riff plays, and turns the metronome on or off now | |
| **Metronome…** | Opens the metronome to fine-tune. Its changes are copied back here | |

- **See also**: [tools.md](tools.md) for the metronome.

#### Riff start and end marks
Choose the part of the saved recording that plays, without cutting it.

- **Shows**: the waveform with its marks, the **Start** and **End** times, and the length in seconds and bars.
- **Actions**:
  - **Preview trimmed range**: plays the marked part, or stops it.
  - **Repeat**: repeats the marked part. On at first.
  - **Reset Bounds**: marks the whole recording again. Disabled when it already is.
- **States**: "Loading waveform…" while it is read, "Waveform unavailable" if it cannot be.
- **Rules**: "Non-destructive — full recording stays on disk."
- **Keys**: Left and Right move the selected mark by 0.01 seconds, with Shift by 0.1 seconds.

#### Riff export
Writes the marked part of the riff to a 16-bit WAV file.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Render Rate** | The sample rate of the rendered file | **Device rate**, 44.1, 48, 88.2, 96, 176.4, 192 kHz; default Device rate |

- **Actions**:
  - **Export DI**: writes the dry guitar.
  - **Export Rendered**: writes the guitar played through the current preset.
- **States**:
  - A hint says which sound is used: "Rendered uses active preset: {name}", or "Current signal chain".
  - Both buttons are disabled while an export runs.
  - **Done**: "Riff DI exported" or "Riff rendered", with the rate and the file's location.
  - **Failed**: "Riff DI export failed" or "Riff render failed", with the reason.
- **Rules**: the app asks where to save the file. Cancelling that ends the export without a message.

## Practice Tool
Plays an audio file at any speed and pitch, with loops, tablature, stems and saved projects.

- **Available**: when the feature switch **Jam** is on (the default).
- **Shows**: the project bar, the waveform, the transport, and tabs for **Loops**, **Tablature**, **Stems & Beat** and
  **Links**.
- **States**: **Nothing open** (no track, project, tablature or video): only the drop area is shown, with the saved
  projects when there are any. See [Backing track file](#backing-track-file).
- **Rules**:
  - The track keeps playing when the user leaves the section or the Jam view.
  - The track's settings never change the sound of the guitar.
- **Small windows**: the title and the explaining hint line are hidden and the waveform is lower. On a phone the saved
  projects are on the page bar, and its **Save** opens the name, **Preset**, **Delete** and **Save**.
- **See also**: [Practice Tool keys](#practice-tool-keys).

### Backing track file
Loads the audio file to practise with.

- **Actions**:
  - **Browse File…**: chooses a file.
  - **Open Tab…**: opens a [tablature file](#tablature-file) without a track. Shown only while nothing is open.
  - **Drop a file on the waveform**: loads it.
- **States**:
  - **Empty**: "Drop a WAV, AIFF, or MP3 file here, or use Browse File…" in the drop area.
  - **Loaded**: the file's name over the waveform.
  - **Wrong kind of file**: "Unsupported file", "Drop a WAV, AIFF, or MP3 file".
  - **Unreadable**: "Unable to load audio file", with the reason.
- **Rules**:
  - With a track already loaded the app asks first: "Load New File", "Loading a new file will reset the current session
    — Volume, Balance, Speed, and Pitch will return to their defaults. Save it as a project first if you want it back.
    Continue?"
  - A new track starts stopped at 0:00 with every fader and the EQ at their defaults.
  - The loops saved for that file come back by themselves. So does the tablature last used with it.
  - The project name is filled in with the file's name without its ending, and no project is selected.

### Practice waveform
The track's waveform, used to move through the track and to mark loops.

- **Shows**: the left and right channels, the playhead, the active loop or the new selection with its two edges, and a
  mark at the jump-back point.
- **Actions**:
  - **Press a point**: moves playback there and sets the jump-back point.
  - **Press outside the active loop**: also ends the loop, and offers a new 4-second selection from that point.
  - **Drag across empty waveform**: selects a range for a new loop and ends an active loop the drag began outside of.
  - **Drag an edge**: resizes the active loop or the selection.
  - **+ Add Loop**: appears beside a finished selection and makes a loop of it.
- **Rules**:
  - A drag that starts inside the active loop does not make a new selection.
  - A range is at least 0.25 seconds long.
  - A selection is drawn dashed until it becomes a loop.
- **Keys**: with the waveform focused, Left and Right move the selected edge by 0.05 seconds, with Shift by 0.5 seconds.
- **See also**: [common-controls.md](common-controls.md)

### Practice transport
Plays, pauses, stops and goes back in the track.

- **Shows**: the position and the length, as "0:00 / 3:45". While a loop is active, a pill reads `Looping "{name}"`.
- **Actions**:
  - **Play** / **Pause**: starts or holds the track.
  - **Stop**: stops and returns to the start of the active loop, or of the track.
  - **Jump back**: returns to the jump-back point and goes on playing if it was playing.
  - **Stop looping this section** (✕ on the pill): ends the loop. Playback goes on.
  - **EQ**: opens the [Backing Track EQ](#backing-track-eq). Lit while the EQ changes the sound.
- **States**: disabled until a track is loaded.
- **Rules**:
  - The jump-back point is the last place pressed on the waveform. Without one it is the start of the active loop, or of
    the track.
  - A point outside the active loop is ignored. Choosing a loop or loading a file clears the point.
  - At the end of the track, with no loop, playback stops and returns to the start.

### Speed and pitch
Changes the speed without the pitch, and the pitch without the speed.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Speed** | Playback speed | 25% to 200%; default 100% |
| **50%**, **75%**, **85%**, **100%** | Set the speed in one press | Lit when the speed is exactly that |
| **Pitch** | Shifts the track up or down | -12.0 to +12.0 st; default 0.0 st |

- **See also**: [Practice faders](#practice-faders).

### Practice mix
A flyout with the track's volume and balance.

- **Opens from**: **Mix** in the transport bar.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Volume** | The track's level | 0% to 150%; default 100% |
| **Balance** | Left and right balance, shown as L100 to C to R100 | Default C |

- **Rules**: a dot on **Mix** shows that the volume or the balance differs from its default.

### Practice faders
How Speed, Pitch, Volume and Balance behave alike.

- **Shows**: a slider with its default always in the middle, and a value that can be typed over.
- **Actions**:
  - **Double-click the slider**: returns to the default.
  - **Type a value**: accepts it with or without its unit. Balance takes "L35", "R35", "C" or a number.
- **Rules**:
  - A typed value outside the range is brought to the nearest end. Text that is not a value is ignored.
  - While a loop is active, a change is also stored in that loop.
- **Keys**: Enter accepts a typed value, Escape puts the old one back.

### Backing Track EQ
A modal equaliser that changes only the backing track.

- **Opens from**: **EQ** beside **Mix** in the transport bar.
- **Shows**: a curve over ±18 dB and four bands with the same controls as the global EQ has for its first four.
- **Actions**:
  - The switch in the header: turns the EQ on or off, and reads **On** or **Off**. Off at first.
  - **Reset**: returns every band to flat.
  - **Drag a band's handle on the curve** or turn its knobs: shapes the sound.
  - ×, Escape or a press outside: closes it.
- **Rules**: it returns to off and flat with each new track. A project keeps its settings.
- **See also**: [control-bar.md](control-bar.md) for the global EQ, [common-controls.md](common-controls.md).

### Practice Tool keys
Keyboard shortcuts while the Practice Tool is on screen.

- **Rules**: they do nothing while a text field, a list or a button has the focus, or while a dialog is open.
- **Keys**:

| Key | What it does |
|---|---|
| Space | Play or pause |
| R | Jump back |
| [ and ] | Speed down or up by 5% |
| Escape | Closes the **Mix** flyout, or else ends the active loop |
| T | Marks a bar while editing the tablature's sync |
| Left and Right on the tabs | Move to the previous or next tab |

## Practice loops
Named sections of the track that repeat, each with its own speed, pitch, volume and balance.

- **Opens from**: the **Loops** tab, which shows how many there are.

### Loop list
The track's loops in the order they were made.

- **Shows**:
  - For each loop its name, start and end, and where it lies in the track.
  - Its speed and pitch when they are not the defaults.
  - ● for the active loop and ○ for the others.
- **Actions**:
  - **+ New Loop**: makes a loop of the selection. Without one, of the next 4 seconds from the playhead.
  - **Press a row or its ○**: makes the loop active. Pressing the active loop ends it.
  - **Double-click a row** or press its ▶: plays the loop from its start. ■ stops it.
  - **✎**: edits the name, start and end in place.
  - **✕**: deletes the loop at once. See [Loop deletion](#loop-deletion).
- **States**:
  - **Empty**: "No loops saved for this track yet — drag across the waveform or click **+ New Loop** to mark a riff,
    solo, or section."
  - **No track**: **+ New Loop** shows "Load an audio file first".
- **Rules**: loops are remembered for each file, without a project.

### Active loop
The loop that is repeating now.

- **Rules**:
  - At most one loop is active. There is no separate loop switch.
  - Choosing a loop moves playback to its start, and starts nothing if the track is stopped.
  - Choosing a loop applies its own speed, pitch, volume and balance.
  - A new loop starts with the current settings. Changes made while it is active are kept in it.
  - Moving an edge while it plays changes the repeat at once.

### Loop naming
Edits a loop's name and times in its row.

- **Opens from**: **✎**, and by itself for a new loop.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Loop name** | The name, with suggestions | "New Loop {n}" |
| Start | Start time in seconds | From 0, at least 0.25 before the end |
| End | End time in seconds | To the track's length, at least 0.25 after the start |

- **Rules**:
  - The suggestions are Intro, Verse, Pre-Chorus, Chorus, Bridge, Solo, Outro, Turnaround and Breakdown.
  - A suggested name gets the first free number, such as "Verse 2".
  - An empty name keeps the old one.
  - Leaving a field stores it. Leaving the row ends editing.
- **Keys**: Enter and Escape end editing. Tab moves between the fields.

### Loop deletion
Deletes without asking, with a short time to change one's mind.

- **Shows**: `Deleted "{name}".` with **Undo**, above the list, for 10 seconds.
- **Actions**:
  - **Undo**: puts the loop back in its place.
- **Rules**: only the last deletion can be undone. Loading another file ends the chance.

## Practice projects
Named practice sessions that bring back a track with its loops, settings, tablature and links.

### Project bar
Chooses, saves and deletes projects.

- **Shows**: one line about the chosen project: its track, number of loops, tablature and preset. With none chosen it
  explains what to do.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Project list | Loads the chosen project at once. ♪ marks one that has a preset | "Saved projects…", or "No saved projects" |
| **Delete** | Deletes the chosen project | Disabled when none is chosen |
| **Project name** | The name to save under | The file's name, or the chosen project's |
| **Preset** | Also saves the current preset, and loads it with the project | Off; follows the chosen project. Disabled with no preset |
| **Save** | Saves the session | Disabled without a name, or without a track or video |

- **Rules**: projects are listed with the last saved first.
- **Small windows**: the explaining line is hidden. The line about a chosen project stays.

### Saving a project
Stores the session under the typed name.

- **Rules**:
  - It keeps the track, the loops and the active one, speed, pitch, volume, balance, EQ, tablature and video, and the
    preset if **Preset** is on.
  - A name already in use, in upper or lower case, asks `Overwrite the saved project "{name}"?`. Its links are kept.
  - Up to 200 projects can be saved. After that: "Too many saved projects", "Delete one before saving another".
  - While a project is chosen, opening, closing or changing its tablature is saved to it at once. Everything else waits
    for **Save**.
  - `Project "{name}" saved` or `Project "{name}" updated` confirms it.
- **Keys**: Enter in the name field saves.

### Loading a project
Brings back everything the project holds.

- **States**:
  - **Track was dropped in**: only its name is known, so it cannot be reopened. "Track file unavailable" says to open the
    file again and then choose the project again.
- **Rules**:
  - It replaces the current track, loops and settings without asking.
  - If the track is already open, only the loops and settings change.
  - The active loop is active again.
  - A stored preset is loaded too, unless it is already the current one. Unsaved changes to the current preset are asked
    about as usual.
  - On the first visit in a session, with nothing loaded, the last used project loads by itself. The current preset stays,
    and saving the project keeps the project's own preset until another preset is chosen or **Preset** is pressed.
  - A project that loads by itself keeps the loops last left on its track, which can be newer than the project's.
    Choosing it brings back the loops it was saved with.

### Deleting a project
Removes the project and leaves its track alone.

- **Rules**: asks `Delete the saved project "{name}"? The track file and its loops are not affected.`, and mentions the
  number of links that go with it.

## Practice tablature
Shows a score or tab that follows the backing track or a YouTube video.

- **Opens from**: the **Tablature** tab, which has a dot while a tab or a video is open.

### Tablature file
Opens a score to show under the transport.

- **Actions**:
  - **Open Tab…**: chooses a file.
  - **Drop a file on the tab section**: opens it.
  - **Close the tab** (✕): closes it.
- **States**:
  - **Empty**: "Open or drop a Guitar Pro, MusicXML or alphaTex file to show its tab and follow it with the reference."
  - **Opening**: "Opening {file}…"
  - **Wrong kind of file**: "Not a tab file", with the kinds it accepts.
  - **Unreadable**: the reason is shown in place of the hint.
  - **No longer stored**: `"{file}" is no longer in the library. Open the file again to bring it back.`
- **Rules**:
  - Guitar Pro 3 to 8, MusicXML, Capella and alphaTex files up to 16 MB are accepted.
  - The app keeps its own copy, so moving the original file does no harm.
  - Each track and each video remembers the tab last used with it.
  - Loading a track that has no tab of its own closes a tab synced to another track. A tab with no sync stays open.

### Score view
The notation with a cursor at the current beat.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Track | Which instrument of the score to show | The first; hidden when there is only one |
| Notation | **Tab**, **Notation + Tab** or **Notation** | Default **Tab**; remembered |

- **Actions**:
  - **Press a beat**: moves the track or video to it. While editing sync it chooses the note instead.
- **Rules**:
  - The score scrolls to follow the cursor.
  - It makes no sound of its own.
  - The credit line drawn with the score must stay visible.

### Tablature reference
What the cursor follows.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Sync to** | **Backing track** or **YouTube video** | Default **Backing track** |
| YouTube link | The video's address. Placeholder "Paste a YouTube link" | For a video only |
| **Load Video** | Shows the video beside the score, with YouTube's own controls | For a video only |

- **States**:
  - **No track**: "Load a backing track to play the tab along with it."
  - **No video**: "Paste a YouTube link and load it to play the tab along with the video."
  - **Not a video link**: "Not a YouTube link", "Paste a link to a YouTube video, like https://youtu.be/…".
  - **Video cannot be played**: "YouTube video unavailable", with the reason, such as the owner not allowing it.
- **Rules**:
  - A start time in the link is used when the video opens.
  - Loops, speed, pitch and mix act on the backing track only. A video has YouTube's own speed control.
  - Going back to **Backing track** closes the video.
  - A video that has no tab of its own keeps the open one, with its sync cleared.
- **Keys**: Enter in the link field loads the video.

### Tablature sync
Lines notes of the score up with where they sound in the track or video, so that the cursor keeps with it.

- **Opens from**: **Edit Sync**, which stays lit while editing. It is disabled until a score is shown.
- **Shows**: a flag on each synced note, the number of sync points, and the time of the outlined note's own.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Previous note** / **Next note** | Outlines the note before or after, in the order the score plays | |
| **Sync {bar or note} here** | Syncs the outlined note to where the track or video is now | |
| **Remove** | Removes the outlined note's sync point | Disabled when it has none |
| **Audio** −20 ms / +20 ms | Moves the track or video a little, to place it on the note | |
| **Shift all** −10 ms / +10 ms | Moves every sync point earlier or later | Never before the start |
| **Clear All** | Removes every sync point, without asking | |

- **Actions**:
  - **Press a note**: outlines it, in place of moving playback there.
- **States**:
  - **Not synced**: the cursor follows the score's own tempo from 0:00.
  - **Synced**: "The cursor follows {the backing track or the video}. Click a beat to jump there."
- **Rules**:
  - Editing starts at the first bar when nothing is synced, and at the note under the cursor otherwise.
  - Syncing while paused keeps the note outlined, so the audio can be moved and the note synced again. Syncing while
    playing outlines the next bar, for tapping along on the first beat of each.
  - Between sync points the cursor moves evenly. After the last one it keeps the last tempo.
  - A bar that repeats has its own sync points each time it is played.
  - A sync point that would put notes out of order removes those it conflicts with.
  - The sync points are kept with the track or video, and with the project that is picked.
- **Keys**: T does the same as **Sync {bar or note} here**.

## Practice stems and beat
Splits the track into instruments and makes the metronome follow it.

- **Opens from**: the **Stems & Beat** tab, which has a dot while stems are ready or being made, or the metronome is
  synced.

### Smart Metronome
Finds the track's tempo and beat, and sets the metronome and the tempo-synced effects to them.

- **Shows**: "{tempo} BPM · {time signature}". With a changed speed, both tempos: "120 BPM → 90 BPM". "Drums stem" is
  added when the drums were used to find the beat.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Sync Metronome & Effects** | Makes the app follow the track. Reads **Synced to Track** while on | Off |
| **½×** / **2×** | Halve or double the found tempo | |
| Time signature | Corrects the found time signature | 4/4, 3/4, 6/8, 5/4, 7/8 |
| **−1 Beat** / **+1 Beat** | Move the first beat of the bar | |
| **Re-detect** | Finds the tempo and beat again | |

- **States**:
  - **No track**: "Load a backing track to detect BPM & time signature". Sync is disabled.
  - **Not found**: "Could not detect a steady beat grid". Sync is disabled and the corrections are hidden.
- **Rules**:
  - The beat is found by itself when a track loads, and again with the drums stem once there are stems.
  - While synced, the tempo follows the speed fader.
- **See also**: [tools.md](tools.md) for the metronome.

### Stem separation
Splits the track into guitar, drums, bass, vocals, piano and other.

- **Actions**:
  - **Download Model & Split (55 MB)**: the first time, downloads what is needed and then splits.
  - **Split into 6 Stems**: after that, splits.
  - **Load Cached Stems**: takes its place for a track split before, and is ready at once.
  - **Cancel**: stops the download or the split.
- **States**:
  - **Before**: a hint says what it does and that the download happens once.
  - **Working**: a progress bar with the current stage. The track can still be played.
  - **Failed**: the reason, in place of the hint. The button can be pressed again.
  - **Not in this build**: "Local stem separation engine is not enabled in this build.", and the button is disabled.
- **Rules**:
  - The split is done on the user's own computer. Results are kept for the next time the file is loaded.
  - It uses up to four processor cores, fewer when memory is short, at a low priority. The stems are the same however
    many it uses.

### Stem mixer
Sets the level of each stem.

- **Available**: when the stems are ready.
- **Shows**: a row each for Guitar, Drums, Bass, Vocals, Piano and Other, with its waveform, the playhead and the active
  loop. Silenced rows are dimmed.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **M** | Mutes the stem | Off |
| **S** | Plays only soloed stems. Several can be soloed | Off |
| Volume | The stem's level. Double-click returns to the default | 0% to 200%; default 100% |
| **Play Along (No Guitar)** | Mutes the guitar only | |
| **Isolate Guitar** | Solos the guitar | |
| **Drums & Bass** | Mutes all but drums and bass | |
| **Full Mix** or **Reset Mix** | Plays every stem at 100% | |

- **Actions**:
  - **Press a stem's waveform**: moves playback there.
- **Rules**:
  - Solo wins over mute.
  - The quick mix that matches the current mix is lit.

## Practice links
Web pages kept with a saved project, such as a lesson, the tab or the lyrics.

- **Available**: when a saved project is chosen. Without one the fields are disabled and a hint says to save the track as
  a project first.
- **Opens from**: the **Links** tab, which shows how many there are.

### Link list
The chosen project's links and the fields to add one.

- **Shows**: each link's title and address. A link without a title shows its site's name.
- **Actions**:
  - **Press a link**: opens it in the web browser.
  - **Add Link**: adds the typed **Title (optional)** and address.
  - **Remove link** (✕): asks `Remove the link "{title}" from this project?` and removes it.
- **States**:
  - **Empty**: "No links for this project yet."
  - **Not an address**: "Not a web address", "Paste a link that starts with https://, or a site address like
    songsterr.com/…".
- **Rules**:
  - Links are saved with the project at once, without **Save**.
  - Only web addresses are accepted. One without "https://" gets it added.
  - A title has up to 200 characters and a project up to 30 links. **Add Link** is disabled at the limit.
- **Keys**: Enter in either field adds the link.
