# Tools
Tools used alongside a preset: the tuner, the metronome, the looper, and control from MIDI or the keyboard.

- **Rules**:
  - The tuner, metronome, and MIDI & Automation open as dialogs over the current view. In a compact window the tuner is a
    view of its own, and MIDI & Automation a [page](shell.md#dialogs-as-pages).
  - The looper is a strip docked above the footer. It stays in place over every view.
- **See also**: [shell.md](shell.md) for the footer buttons, [jam.md](jam.md) for the Scale Guide,
  [practice.md](practice.md) for the Riff Library.

## Tuner
A chromatic tuner that shows the nearest note and how far off it is, with an optional intonation check.

- **Available**: always, in standalone and plugin.
- **Rules**:
  - The tuner is chromatic. There is no choice of instrument, string set or tuning.
  - The units, whether the output is muted, the reference pitch and the intonation results last for the session.

### Opening and closing the tuner
The tuner runs only while it is open.

- **Opens from**:
  - The **Tuner** button in the footer, or on the side rail in a small landscape window.
  - A MIDI control, a mapped key, or the DAW, through the **Tuner** automation mapping.
- **Actions**:
  - **Open**: starts the tuner.
  - **Close tuner** (×), Escape, a press outside the dialog, or the **Tuner** button again: closes and stops the tuner.
- **Rules**:
  - Turning the tuner on or off from MIDI, a key or the DAW opens or closes it to match.
  - Escape closes the tuner only when no other dialog is on top of it.
- **Small windows**: at compact density the tuner fills the main area like Tones or Jam, under one line with its title,
  the units, the reference pitch, **Intonation**, **Mute** and ×. The navigation stays in reach and **Tuner** is lit.
  - Closing it returns to the view it was opened over. Choosing another view stops the tuner.
  - It is never the view the app starts on.
  - Resizing between compact and full turns it into the dialog and back, still listening.
  - On a short window the intonation check is beside the reading, not under it.
- **See also**: [Mapping from a control's menu](#mapping-from-a-controls-menu)

### Tuner display
The display shows the detected note large, with its error as a number and as a moving marker.

- **Shows**:
  - The nearest note, by name and without its octave, in large type.
  - The notes one semitone below and above it, smaller, on the left and right.
  - The error in cents, or the frequency in Hz, with a direction sign.
  - A marker on a track from **-50** to **+50** cents, with the target at the centre.
- **States**:
  - **No signal**: "Play a string" in place of the notes and the value, and the marker at the centre.
  - **Flat**: the sign is **<** and the marker is left of centre.
  - **Sharp**: the sign is **>** and the marker is right of centre.
  - **In tune**: within 3 cents either way. The sign becomes a tick and the marker turns green.
- **Rules**:
  - The reading is averaged over the last 6 readings. The average starts again when the note changes.
  - The marker stops at the ends of the track when the error is larger.
  - While the intonation check has an open string set, the fret replaces the note.

### Tuner controls
The controls set the units, the reference pitch, and whether the guitar is heard while tuning.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Cents** / **Hz** | Chooses what the number shows: error in cents or frequency in Hz, both to one decimal | **Cents** |
| **Mute** | Silences the output while tuning. In the header, pressed while muted | Not muted |
| **A4 =** … **Hz** | The reference pitch: the frequency of A4 | 400 to 480 Hz, default 440.0 |
| **−** and **+** | Change the reference pitch by 0.1 Hz | |
| **Intonation** | Shows or hides the intonation check | Off |

- **Rules**:
  - A reference that is not a number, or is out of range, goes back to the last valid one.
  - Muting for the tuner also silences the looper, which keeps its place. A layer being recorded then stops.

### Intonation check
The check compares fretted notes with an open string, to show how the guitar's saddles and nut are set.

- **Available**: while **Intonation** is on in the tuner.
- **Opens from**: **Intonation** in the tuner's header.
- **Rules**:
  - The results stay until cleared or until the app closes, even when the check or the tuner is closed.

#### Setting the open string
The first step takes one open string as the reference for its frets.

- **Shows**: "Tune an open string, pick it gently and let it ring, then set it as the reference."
- **Actions**:
  - **Set open string**: takes the note heard as the reference, and moves on to checking frets.
- **States**:
  - **Nothing steady heard**: the button is **Set open string** and is disabled.
  - **Steady note heard**: the text is "Heard {name} ({cents}). Set it as the open string, or retune and play it again."
    The button becomes **Set {name} as open string**, with the note and octave, such as E2.
- **Rules**:
  - The start of a pick is ignored. The note counts once it has been steady for a moment.
  - Setting a string that already has results clears that string's frets.

#### Checking frets
Each steady note on the string is measured against the exact pitch of its fret.

- **Shows**:
  - "Play the {name} string at any fret, picking gently and letting it ring; the 12th is the usual check. The fret is
    found from the pitch."
  - The fret number in place of the large note, with the neighbouring frets either side.
  - A result line with **Open** or **Fret {n}**, the error in cents to one decimal, and a quality.
  - Advice below the result, when the quality is **Fair** or **Poor**.
- **Actions**:
  - **New string**: goes back to setting an open string, and keeps the results.
  - **Clear results**: removes every result at once, without asking. Shown once a string has been checked.
- **States**:
  - **Waiting**: the result line is **Fret –** and "Waiting for a steady note".
  - **Note off the string**: "That note isn't on the {name} string (below it, or past fret 24). Play this string, or
    start a new one."
- **Rules**:
  - **Quality**: **Excellent** up to 2 cents, **Good** up to 5, **Fair** up to 10, **Poor** beyond that.
  - The last result stays on screen after the note dies away. A new pick starts a new measurement.
  - Frets 1 to 24 can be checked.

#### Fret advice
The advice under a result names the likely cause for that part of the neck.

- **Rules**:
  - **Open string off**: retune it and set it again.
  - **Frets 1 to 3, sharp**: the nut slot may be too high.
  - **Frets 1 to 3, flat**: check the open string's tuning.
  - **Frets 4 to 6**: check the 12th fret.
  - **Fret 7 and above, sharp**: move the string's saddle further from the fretboard.
  - **Fret 7 and above, flat**: move the string's saddle closer to the fretboard.

#### String results
A list keeps the results of every string checked, with a verdict for each.

- **Shows**:
  - One row per string, lowest pitch first, with the string's name.
  - One chip per fret checked, lowest fret first, with its error in cents, coloured by quality.
  - A tooltip on each chip with the fret, the error and the quality.
  - The saddle verdict: right, or which way to move it.
  - A note about the nut, when it looks too high.
- **States**:
  - **String set but no fret checked**: "No frets checked yet".
- **Rules**:
  - Measuring a fret again replaces its earlier result.
  - The saddle verdict uses the checked fret nearest the 12th, from fret 7 up.
  - The nut note appears when frets 1 to 3 average more than 5 cents sharp, and more than 4 cents above the saddle fret.

## Metronome
A click with its own tempo, meter, accents, rhythm, sound, volume and pan.

- **Available**: standalone only. In a plugin the host sets the tempo, and the metronome controls are hidden.
- **Rules**:
  - All the metronome's settings are remembered.
  - The metronome's tempo is also the app's tempo, for effects that follow it.

### Metronome dialog
The dialog holds every metronome setting and shows the beat while it plays.

- **Opens from**:
  - The **Metronome** button in the footer, which also closes it.
  - The tempo button in the footer of a small window.
  - The tempo button in the looper, and the metronome button in the riff editor.
- **Shows**, from the top:
  - The tempo, with the start and stop button beside it in the middle, and **TAP**.
  - The beats.
  - The time signature, rhythm, sound, volume and pan.
  - **Running** or **Stopped**. When the host sets the tempo, **Host tempo** is in the header.
- **Actions**:
  - **Close metronome** (×), Escape, or a press outside: closes the dialog. The metronome keeps running.
- **States**:
  - **Tempo not editable**: the controls are disabled, because the host or a loop owns the tempo.
- **Rules**:
  - Escape closes an open list first, and the dialog on the next press.

### Metronome tempo
The tempo is a whole number of beats per minute that can be typed, stepped or tapped.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **BPM** | Sets the tempo | 30 to 300, default 120 |
| **▲** and **▼** | Change the tempo by 1, or by 10 with Shift | |
| **TAP** | Sets the tempo from the taps | |

- **Rules**:
  - A tempo out of range is moved to the nearest limit. Text that is not a number goes back to the last tempo.
  - The tempo is set from the third tap, as the average of up to the last 8.
  - A gap of more than 2.5 seconds starts a new set of taps.
  - The tap button in the footer (standalone only) works the same way with the dialog closed.
- **Keys**:
  - **Space**: taps, while the dialog is open and no control or field has the focus.
  - **Up** and **Down** in the field: change by 1, or by 10 with Shift.
  - **Mouse wheel** over the field: changes by 1, or by 10 with Shift, when **Mouse wheel adjusts controls** is on.
- **See also**: [settings.md](settings.md) for the mouse wheel setting

### Meter and accents
The time signature sets the beats, and each beat has its own accent.

- **Shows**: "Click a beat to cycle accent → medium → normal → off".
- **Controls**:
  - **Time Signature**: a list in two columns. Default 4/4.
  - **Beats**: one button per beat. Pressing one steps it through accent, medium, normal and off.
- **Rules**:
  - The first column has 2/4 to 13/4.
  - The second column has 3/8, 6/8, 9/8, 12/8, 5/8 (3+2), 5/8 (2+3), 7/8 (3+2+2), 7/8 (2+3+2) and 7/8 (2+2+3).
  - A meter that is in use but not on the list, such as one from a riff, is added to it.
  - Changing the time signature resets the accents: beat 1 is an accent, the first beat of each later group is medium,
    and the rest are normal.
  - 6/8, 9/8 and 12/8 are in groups of three.

### Beat display
The beats light in turn while the metronome runs.

- **Shows**:
  - One mark per beat, whose look gives its accent level. A beat that is off looks silent.
  - A gap before each group of beats, and small ticks for the rhythm's divisions.
  - The current beat, lit briefly as it plays.

### Rhythm, sound and level
These settings choose what the click sounds like and how often it plays.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Rhythm** | Adds clicks between the beats | 1/4, 1/8, 1/8T, 1/16, 1/16T, 1/32; default 1/4 |
| **Sound** | Chooses the click's sound | A list of sounds, default **Drum Kit** |
| **Volume** | Sets the click's level | -60 to +12 dB, default -12.0 dB |
| **Pan** | Places the click left or right, shown as **50 L**, **C** or **50 R** | Default **C** |

- **States**:
  - **No sounds available**: **Sound** is disabled.
- **Rules**: one list is open at a time, and the current choice has a tick.
- **Keys**: **Down** opens a list from its button.

### Starting the metronome
The metronome starts and stops from its dialog, the footer or the looper.

- **Actions**:
  - **Start metronome** / **Stop metronome**: one button that switches between the two.
  - The play button in the footer does the same with the dialog closed.
  - **Click** in the looper starts and stops it with the loop.
- **See also**: [Click and tempo](#click-and-tempo), and [shell.md](shell.md) for the footer's tempo panel

## Looper
A looper for recording a phrase and playing over it, with each overdub kept as its own layer.

- **Available**: standalone only, while the **Recording and Looper** feature switch is on.
- **Rules**:
  - A loop holds up to 16 layers.
  - Each layer keeps the tone it was played with. Changing preset does not change layers already recorded.
  - The click, backing tracks and the Practice Tool are not recorded.
  - The app's output level applies to the loop as well.
  - Turning the feature switch off stops the looper and hides it.

### Looper strip
The strip is one row to play with, and a sheet that holds the rest.

- **Opens from**: the **Looper** button in the footer, or on the side rail in a small landscape window.
- **Shows**: the main button, **Stop**, **Undo**, the display, **Layers** and **…** (**More looper controls**). Once the
  loop has a layer, its name, **Save**, **Export** and **Loops** are in the row too.
- **Actions**:
  - The **Looper** button shows and hides the strip, and stays lit while it is open. Its icon also shows
    [what the looper is doing](#looper-state-on-its-button).
  - **…**: opens the sheet, with **Redo**, **Clear**, the [record modes](#record-modes), the click and tempo, the
    [options](#looper-options), and the loop's name, **Save**, **Export** and **Loops** while they are not in the row.
- **States**: a mark on **…** means that there is a [loop to recover](#recovering-a-loop) and **Loops** is in the sheet.
- **Rules**:
  - The strip stays open when the main view changes.
  - Hiding the strip does not stop the loop.
  - The strip and its layers panel are closed when the app starts.
  - The sheet closes on a press outside, on Escape, and after a loop is saved or opened. After Escape the focus goes
    back to **…**.
- **Small windows**: the loop's name, **Save**, **Export** and **Loops** stay in the sheet.

#### Looper state on its button
The button that opens the strip says what the looper is doing, so a player with a pedal can keep the strip closed.

- **States**:

| Looper | Icon |
|---|---|
| Recording | Red |
| Count-in, or waiting for a note to start | Red, dimmed |
| Overdubbing | Amber |
| Waiting for a note to overdub | Amber, dimmed |
| Playing | Green |
| Stopped or empty | As the other tools' |

- **Rules**:
  - The colour does not pulse. It is separate from the lit look the button has while the strip is open.
  - Unless the looper is empty, the button's name is "Looper: {state}" and its tooltip "Show or hide the looper ·
    {state}", with the state in the display's words.

### Looper transport
Five buttons control the loop: one that records, plays and overdubs, then stop, undo, redo and clear.

- **Shows**: the first three in the strip, and **Redo** and **Clear** in its sheet.
- **Rules**:
  - The buttons act the same from the strip, a MIDI control or a mapped key.
  - Each has the [MIDI learn menu](#mapping-from-a-controls-menu), also while it is disabled: a pedal is set up before
    there is a loop.
- **See also**: [Remote control of the looper](#remote-control-of-the-looper)

#### Main button
One button starts the next step: record, close the loop and play, or overdub.

- **Controls**:

| State | Button | Pressing it |
|---|---|---|
| Empty | **Rec** | Starts the first layer, as the record modes say |
| Waiting for a note | **Rec now** | Starts recording at once |
| Recording, free length | **Play** | Closes the loop, then plays or overdubs |
| Playing | **Dub** | Starts a new layer |
| Waiting to overdub | **Dub now** | Starts the new layer at once |
| Overdubbing | **Play** | Ends the layer and keeps playing |
| Stopped | **Play** | Plays from the start of the loop |

- **Rules**:
  - Pressing it during a count-in does nothing. The button reads **Rec now**.
  - Pressing it while a **Bars** loop records its first layer does nothing. The loop closes on its last bar.
  - Overdubbing past the end of the loop carries on into a new layer for each time round.

#### Stop, undo, redo and clear
The other transport buttons stop the loop, step through its layers, or empty it.

- **Actions**:
  - **Stop**: stops the loop. While the first layer of a **Free** loop records, it closes the loop and stops.
  - **Undo**: discards the layer being recorded, takes back the last layer added or removed, or brings back a loop that
    was cleared.
  - **Redo**: puts back what **Undo** took away.
  - **Clear**: empties the loop.
- **States**:
  - **Stop** is disabled when the looper is empty.
  - **Undo** is disabled when there is nothing to take back and no recording in progress.
  - **Redo** is disabled when there is nothing to put back.
  - **Clear** is disabled when the looper is empty and there is nothing to redo.
- **Rules**:
  - **Stop**, **Undo** or **Clear** during a count-in, or while waiting for a note, cancels the recording.
  - **Stop** during the first layer of a **Bars** loop also cancels it.
  - Clearing a loop that is not saved asks "Clear the loop? It has not been saved.", with **Clear** to go ahead.
  - Clearing a saved loop does not ask, and ends the link to its saved copy.
  - **Undo** after **Clear** brings the whole loop back, stopped: its layers, its name, the link to its saved copy, and the
    tempo of a **Bars** loop. A recording that **Clear** cut short does not come back.
  - Recording, opening another loop or turning the looper off lets a cleared loop go for good.
  - Recording a new layer clears **Redo**.
  - When memory is short, layers kept only for **Redo** are dropped first.

### Loop display
The display shows the loop's waveform, its progress and what the looper is doing.

- **Shows**:
  - The waveform of all the layers that can be heard, with the layer being recorded on top in red.
  - Bar lines, when the loop was recorded in **Bars**.
  - A playhead and a progress bar.
  - The state, the time as position and length, the bar as "bar {n} of {total}", and the number of layers.
  - The beats left in a count-in, as one large number.
- **States**:
  - **Ready**: the looper is empty.
  - **Count-in**, then **Recording**.
  - **Play to start** or **Play to overdub**: waiting for a note. The time reads "waiting {time}".
  - **Playing**, **Overdubbing** or **Stopped**.
  - **Adding riff {n}%**: a riff is being added, when no recording is in progress.
- **Rules**:
  - While the first layer records, the time is the time recorded so far.
  - The waveform follows each layer's level, mute and solo.
  - The display cannot be pressed to move the position.

### Record modes
The modes choose how a recording starts and how long the first layer is.

- **Opens from**: **…** in the strip.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **On press** / **When I play** | **On press** starts on the button. **When I play** waits until a note is played | **On press** |
| **Free** / **Bars** | **Free** ends on the next press. **Bars** ends after a set number of bars | **Free** |
| **−** and **+** | Set the number of bars. Shown for **Bars** only | 1 to 64, default 4 |

- **Rules**:
  - The modes are remembered.
  - **Free** and **Bars** apply to the first layer. Later layers follow the loop's length.
  - With **Bars** and **On press**, the count-in plays first.
  - With **When I play**, the recording begins just before the note. When the metronome runs, it lines up with the
    nearest beat.
  - A **Free** loop that reaches the longest length allowed closes itself.
  - A number of bars that is longer than the longest loop is refused, with a notice.
  - **Bars** needs a tempo.

### Click and tempo
The metronome can run as the loop's click, and a loop made in bars holds the tempo.

- **Opens from**: **…** in the strip.
- **Controls**:
  - **Click**: starts or stops the metronome as the loop's click. It stops with the loop and starts in time with it.
    The [Drums row](#drums-row) of the layers panel does the same, and mixes it.
  - **Tempo** button: opens the metronome. It shows the tempo for a **Bars** loop, and **Tempo** otherwise.
- **States**:
  - **Tempo locked to the loop**: the tempo and meter cannot be changed while a **Bars** loop is loaded.
- **Rules**:
  - The click setting is saved with the loop.
  - The count-in is heard even when the metronome is off, when recording starts from the strip.
- **See also**: [Metronome dialog](#metronome-dialog)

### Looper options
A flyout with the settings that are changed less often.

- **Opens from**: **Options** in the strip's sheet.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Loop level** | The level of the whole loop | 0 to 200%, default 100% |
| **Count-in** | Bars counted before a **Bars** loop started with **On press** | None, 1 bar, 2 bars; default 1 bar |
| **Click while recording** | Whether the click is heard while a layer records | On |
| **After a Bars take** | What follows when the first layer closes: **Play** or **Overdub** | **Play** |
| **Arm threshold** | How loud a note must be to start a **When I play** recording | -80 to -12 dB, default -50 dB |
| **Longest loop** | The longest loop that can be recorded | 30, 60, 120 or 300 s; default 60 s |

- **Rules**:
  - The options are remembered.
  - A double press on **Loop level** or **Arm threshold** sets its default.
  - **After a Bars take** also applies when a **Free** loop is closed with the main button.
  - The memory limit and the timing offset are in the settings.
- **See also**: [settings.md](settings.md#looper-settings)

### Loop layers
A panel under the strip lists the layers, with a level, balance, mute and solo for each.

- **Opens from**: **Layers** in the strip, which shows the number of layers when there are any.
- **States**:
  - **Empty**: the drums row, then "No layers yet. Press Rec and play."
- **Rules**: the drums are first and always there. Below them, the newest layer is at the top.

#### Drums row
The metronome, shown as the loop's drum layer.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Start the drums** / **Stop the drums** | Starts or stops the metronome, as **Click** does | Stopped |
| Sound button | Names the metronome's sound. Pressing it opens the metronome, for its sound, beats and tempo | |
| **Level** | The drums' level | -60 to 12 dB, default -12 dB |
| **Pan** | Places the drums left or right | L100 to R100, default C |

- **Rules**:
  - These are the metronome's own settings: a change here shows in the metronome dialog, and one there shows here.
  - The drums stop and start with the loop, and are exported with it while they are on.
  - A double press on **Level** or **Pan** sets its default.

#### Layer row
Each row names a layer, shows its tone and holds its mix controls.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Colour | Matches the layer to the waveform | |
| **Layer name** | Renames the layer | Up to 80 characters; "Layer {n}", or the riff's title |
| Tone button | Names the preset heard on the layer. Pressing it re-amps the layer | |
| **Level** | The layer's level | 0 to 200%, default 100% |
| **Balance** | Places the layer left or right | L100 to R100, default C |
| **M** | Mutes the layer | Off |
| **S** | Solos the layer | Off |
| **Riff** | Sends the layer's dry signal to the riff library as a take | |
| **WAV** | Saves the layer's sound as a WAV file | |
| **Remove layer** (×) | Removes the layer, without asking. **Undo** brings it back | |

- **States**:
  - **Recording**: the row has a "Recording" tag. The tone button is disabled, and **Riff** and **WAV** are hidden.
  - **Tone changed**: a dot on the tone button means "The preset or scene changed during this take".
- **Rules**:
  - When any layer is soloed, only soloed layers are heard.
  - A double press on **Level** or **Balance** sets its default.

#### Re-amping a layer
Re-amping plays a layer's dry signal through the current rig and replaces the layer's sound.

- **Actions**:
  - **Tone button** on a row: re-amps that layer.
  - **Re-amp all with the current rig**: re-amps every layer.
  - **Back to the recorded tone** (↺): puts back the sound first recorded. Shown on a layer that has been re-amped.
- **States**:
  - **In progress**: the tone button reads "Re-amping {n}%".
  - **Re-amp all** is disabled while any layer is recording or being re-amped.
- **Rules**:
  - The old sound plays until the new one is ready.
  - A preset that contains a hosted plugin, or whose files are missing, cannot be used. A notice gives the reason.
  - **Back to the recorded tone** is lost when the loop is saved and opened again.

### Saved loops
Loops can be named, saved and opened again with all their layers.

- **Controls**:
  - **Loop name**: up to 120 characters. An unnamed loop reads **Untitled loop**.
  - **Save**: saves the loop. Disabled when there are no layers.
  - **Loops**: opens the menu of saved loops.
- **States**:
  - **Not saved**: a dot after the name.
- **Rules**:
  - Saving again updates the same saved loop.
  - Saving keeps the layers, their mix, the tempo, the meter and the click.
- **Keys**: **Enter** in the name saves the loop.

#### Loops menu
The menu lists the saved loops and adds riffs.

- **Opens from**: **Loops**, in the strip or in its sheet.
- **Shows**: the saved loops, then the riffs that can be added.
- **Actions**:
  - **Open**: press a loop's name. The metronome takes the loop's tempo, meter and click.
  - **Delete** (×): asks "Delete this saved loop? This cannot be undone."
- **States**:
  - **Empty**: "No saved loops yet."
- **Rules**:
  - Loops are listed with the last changed first. Each row has the name, length, layers, and bars if it has them.
  - The loop that is open is highlighted.
  - Opening over an unsaved loop [asks whether to save it](shell.md#save-question) first. If saving fails, the loop
    playing stays.
  - Opening a loop or adding a riff closes the menu.
  - **Options**, **Loops** and **Export** are never open together. Escape or a press outside closes any of them.

#### Recovering a loop
A loop that was not saved when the app last closed can be brought back.

- **Available**: when the last session ended with an unsaved loop.
- **Shows**:
  - A mark on the **Loops** button, or on **…** while **Loops** is in the sheet.
  - "The last session ended with an unsaved loop." at the top of the menu.
- **Actions**:
  - **Recover**: loads the loop.
  - **Discard**: throws it away.

#### Exporting a loop
Saves the loop that is loaded as WAV files, whether it has been saved or not.

- **Opens from**: **Export**, in the strip or in its sheet.
- **Actions**:
  - **Mix**: the loop as it is heard, once round, as one file.
  - **Mix × 4**: the same, four times round.
  - **Each layer**: every layer as a file of its own, in a new folder.
- **States**:
  - The three are disabled when there are no layers.
- **Rules**:
  - A mix follows the layers' level, balance, mute and solo.
  - The drums are in the mix while they are on, at their level and pan. **Each layer** gives them a file of their own.
  - A notice says when the files are written, or why they were not.

#### Adding a riff to a loop
A riff from the library can become a layer, or start the loop.

- **Available**: when the riff library has riffs.
- **Opens from**: **Add a riff as a layer** in the **Loops** menu.
- **Rules**:
  - Each riff is listed once, and uses its preferred take or else its latest.
  - The riff is played through the current rig and fitted to the loop's length.
  - When the looper is empty, the riff becomes the loop.
  - **Undo** takes it out again.
- **See also**: [practice.md](practice.md)

### Remote control of the looper
MIDI controls and keys can drive the looper without the strip open.

- **Actions**:
  - A right-click, or a long press on touch, on a transport button or the loop's level maps it.
  - Custom mappings can target Rec/Play/Dub, **Stop**, **Undo**, **Redo**, **Clear** and the loop's level.
- **Rules**:
  - A mapped **Clear** does not ask, even when the loop is not saved. **Undo** brings the loop back.
  - A count-in started this way is silent when the metronome is off.
- **See also**: [Custom mappings](#custom-mappings), [Mapping from a control's menu](#mapping-from-a-controls-menu)

### Looper notices
A notice explains why the looper could not do what was asked.

- **Rules**:
  - **Looper off**: "The looper is off. Turn it on in Settings → User Interface → Features."
  - **Starting**: "The looper is still getting ready. Try again in a moment."
  - **Too many bars**: "That many bars is longer than the longest loop. Choose fewer bars, or a longer loop in the
    looper's options."
  - **Next layer late**: "The next layer was not ready in time. Press again."
  - **Too many layers**: "A loop holds 16 layers at most. Remove or undo one first."
  - **No tempo**: "Set a tempo in the metronome first."
  - **Too short**: "Too short to loop."
  - **Memory full**: "The looper is out of memory. Remove or undo some layers, or raise its memory limit."
  - **Saving or opening**: "There is no loop to save yet.", "The loop could not be saved." or "That loop could not be
    opened."
  - **Layer file**: "Layer saved as a WAV file." or "The layer could not be saved as a WAV file."
  - **Re-amping or adding a riff**: "That preset cannot be rendered offline." or "That riff could not be read."
  - **Loop export**: "Loop saved as a WAV file.", "Each layer saved as a WAV file.", "The loop could not be exported."
    or "There is nothing to export yet: no layers, or none that can be heard."
  - **Loop saved**: "Saved “{title}” in the riff library".

## MIDI & Automation
MIDI controls, computer keys and the DAW can drive the app through named mappings, each with one target.

- **Rules**:
  - A mapping can have a MIDI control, one or more keys, and a place in the DAW's list of parameters.
  - MIDI devices are chosen in Settings for the standalone app. A plugin uses the MIDI its host sends.
  - Changing a mapping does not mark the preset as changed.
- **See also**: [settings.md](settings.md)

### MIDI & Automation dialog
The dialog has a tab each for mappings, keyboard keys and incoming MIDI.

- **Opens from**: the **MIDI** button in the footer, which also closes it.
- **Shows**: the tabs **Mappings**, **Keyboard** and **MIDI Log**.
- **Actions**:
  - **Close** (×), Escape, or a press outside: closes the dialog and cancels any learning. While it is learning, Escape
    only stops that.
- **States**:
  - **Loading**: "Loading automation…".
- **Rules**: the last tab used stays selected for the session.

### Automation mappings
The **Mappings** tab lists the user's own mappings. Everything else that can be mapped is behind **Add mapping**.

- **Shows**:
  - A line that says the easiest way to map a control: right-click it, or hold it on a touch screen, and choose
    **MIDI Learn**.
  - One list: the default mappings that have a MIDI control, then every custom mapping, then the preset mappings.
  - **+ Add mapping**, and [what is sent to the MIDI device](#messages-to-the-controller), folded away.
- **States**:
  - **None yet**: "No mappings yet."
- **Rules**: default mappings with no MIDI control are not listed. They are found under **Add mapping**.

#### Add mapping
A mapping can be made without finding the control first.

- **Opens from**: **+ Add mapping** on the **Mappings** and **Keyboard** tabs.
- **Controls**:
  - **What should it control?**: the [target list](#target-list).
- **Actions**:
  - Press a target: waits for the MIDI control or key at once, and shows the new mapping in the list.
  - **Cancel**: closes it.
- **Rules**:
  - A target with no mapping gets a custom mapping, named after it.
  - Cancelling the learning leaves a custom mapping in the list, where it can be learnt again or removed.
  - When all 16 custom mappings are in use, a message says so.

#### Target list
Everything that can be controlled is in one list, with a search box over it.

- **Shows**, in this order:
  - **In this preset**: each kind of effect in the loaded chain, with its on/off, bypass and parameters.
  - **App**: the global controls, scenes, pads, setlist, presets, the looper and **Keep and Continue**, then the chain's
    input and output gain.
  - **All effects**: every kind of effect, under a heading for each. Closed until it is opened.
- **Controls**: **Search controls…** narrows the list as the user types.
- **States**: **Nothing matches**: "No controls match."
- **Rules**:
  - The search looks in all three parts, **All effects** too, and lists each target once.
  - Each word must be found, in the target's name or its group.
  - An effect target controls the first active effect of that kind in the chain. It does nothing when there is none.
  - An effect's on/off target switches every effect of that kind.

#### Default mappings
A fixed set of mappings covers the actions used most on stage.

- **Shows**:
  - **Pad 1** to **Pad 8**: load that pad of the active setlist.
  - **Next Setlist** and **Previous Setlist**: move to that setlist.
  - **Choose Setlist**: chooses a setlist by its number, 0 to 127.
  - **Input Level** and **Output Level**: set the control bar's levels.
  - **Scene 1** to **Scene 4**: switch to that scene.
  - **Scene**: chooses a scene by its position, up to 16.
  - **Previous Preset** and **Next Preset**: step through the presets.
  - **Tuner**: turns the tuner on and off.
- **Rules**:
  - Default mappings cannot be removed, renamed or given another target.
  - Changing setlist does not load a preset, and stops at the first and last one.
- **See also**: [presets.md](presets.md)

#### Custom mappings
Custom mappings can target almost any control in the app.

- **Actions**:
  - **Edit**: opens the mapping's target editor. It reads **Close** while the editor is open.
- **Rules**:
  - There can be 16 custom mappings. [Add mapping](#add-mapping) and MIDI learn make them.
  - A new custom mapping reaches the DAW after the plugin is loaded again.

#### Slot target editor
The editor sets a custom mapping's name and what it controls.

- **Opens from**: **Edit** on a custom mapping.
- **Controls**:
  - **Label**: the mapping's name. When blank, the name is made from the target.
  - **Target parameter**: the [target list](#target-list), with the mapping's own target marked.
- **Actions**:
  - **Apply**: saves the name and target.
  - **Cancel**: closes the editor without saving.
- **Rules**: a target that is no longer on the list is shown under **Current**.

#### Preset mappings
A preset can hold its own MIDI mappings, which work only while it is active.

- **Available**: made from a control's menu with **MIDI Learn (this preset)…**.
- **Rules**:
  - A preset can hold 16 mappings.
  - A preset's own mapping takes its MIDI control over from any other mapping while the preset is active.
  - They take MIDI only: no keys, and nothing in the DAW.
  - One made for an effect controls that one effect, and not every effect of its kind.
  - They are not copied when the preset is duplicated, exported or shared, and go when it is deleted.

### Slot row
Each row shows one mapping, with buttons to learn, test and remove it.

- **Shows**:
  - The mapping's label. Below it, the target's name when the mapping was given another, or "Only in {preset}".
  - The MIDI control, such as "CC 7 ch1". The channel can also be "any". Without one it reads "No MIDI control yet", or
    "Move a MIDI control…" while learning.
  - The mode, for a mapping with a MIDI control.
- **Actions**:
  - **Learn**: waits for the next MIDI control moved. It reads **Listening…**, and pressing it again cancels.
  - **Test**: fires the mapping now. Shown on mappings that perform an action, custom and preset mappings, and the
    tuner.
  - **Remove mapping** (×): removes the mapping.
- **Rules**:
  - Removing does not ask.
  - A default mapping, or a custom mapping that also has a key, loses its MIDI control only. Any other mapping goes with
    it.

#### MIDI modes
The mode sets how a MIDI control's value drives the target.

- **Controls**:

| Mode | What it does | Range / default |
|---|---|---|
| **Absolute** | The control's value sets the target. For on/off, 127 is one state and 0 the other | Default |
| **Toggle** | Each press switches the target. Releases are ignored | A press is 64 or more |
| **Relative** | For an endless encoder: above 64 steps up, below 64 steps down | |
| **Pickup** | The target follows only once the control reaches its current value | |

- **Rules**:
  - Slots that perform an action fire on each press, whatever the mode.
  - In **Absolute**, a note or a program change on an on/off target switches it on each press.
  - Learning again keeps the mode already chosen.

### MIDI learn
Learning connects a mapping to the next MIDI control that moves.

- **Rules**:
  - One mapping learns at a time, in the dialog or from a control's menu.
  - It takes a control change, a program change, a note on or pitch bend, with its channel.
  - Bank select messages are ignored, except when **Choose Setlist** is learning.
  - The new control replaces the one the mapping had.
  - Several mappings can share one MIDI control, and all of them follow it. There is no warning.

#### Mapping from a control's menu
A control that can be mapped offers MIDI learn in its own menu.

- **Opens from**: a right-click, or a long press on touch, on one of these:
  - The input and output levels, and the chain's input and output gain.
  - An effect's controls, in the standard view or a custom layout, and its on/off button.
  - Pads 1 to 8, the setlist arrows and the current setlist.
  - A stomp on the Performance page, which maps the whole type and not one effect.
  - The previous and next preset buttons, and the tuner button.
  - The looper's transport buttons and its loop level.
- **Shows**: the control's name, then the items that apply.
- **Actions**:
  - **MIDI Learn…**: maps the control for every preset. It reads **MIDI Learn (all presets)…** where the control can
    also be mapped for one preset.
  - **MIDI Learn toggle…**: for on/off. "Each press switches it".
  - **MIDI Learn latch…**: for on/off. "127 on, 0 off".
  - **MIDI Learn (this preset)…**: maps an effect's control or a level in the active preset only. On/off has a toggle
    and a latch version. A stomp has both versions, for all presets and for this one.
  - **Cancel MIDI Learn**: shown while the control is learning.
  - **Clear Mapping**: removes the mapping named beside it. The preset's own mapping is listed before the global one.
- **States**:
  - **No room**: "All 16 mappings in use" or "All 16 mappings for this preset in use" replaces the learn item, disabled.
- **Rules**:
  - Learning on a control that has no mapping makes one.
  - The menu is not offered on text fields, on the controls of hosted plugins and custom effects, or on the effects
    inside a composite effect being edited.
  - The menu closes on a press outside, a scroll, a change of window size, or when the window loses focus.
- **Keys**:
  - **Up** and **Down**: move between items. The first item has the focus when the menu opens.
  - **Escape**: closes the menu.

#### Learn bar
A bar shows that the app is waiting for a MIDI control.

- **Available**: after learning starts from a control's menu.
- **Shows**: "Move a MIDI control to map {name}", or "to toggle {name}", and "for {preset}" when it is for one preset.
- **Actions**: **Cancel** or Escape stops learning.
- **Rules**:
  - When a control is heard, a notification says "Mapped {control} to {name}".
  - Clearing from the menu is confirmed with "Cleared MIDI mapping for {name}".

### Keyboard mappings
Computer keys can fire the same mappings as MIDI controls.

- **Opens from**: the **Keyboard** tab.
- **Shows**: the mappings that have a key, with their keys, and [Add mapping](#add-mapping). A key that sets a value is
  shown with it, such as "x = 0.50".
- **Actions**:
  - **Learn**: waits for a key and adds it to the mapping. It reads **Press a key…**, and pressing it again cancels.
  - **Remove mapping** (×): removes all the mapping's keys.
- **States**:
  - **None yet**: "No mappings yet."
  - **Old mapping to Space**: a line explains that it never works and should be removed.
- **Rules**:
  - A key on a mapping that performs an action, or switches something, fires it on each press.
  - A key on a mapping that sets a value moves it to the middle of its range.
  - Space and modifier keys on their own cannot be mapped.
  - Mapped keys work anywhere in the app, except while typing in a field or holding Ctrl, Alt or Cmd.
  - Upper and lower case count as the same key.
  - A mapped key takes the place of the app's own shortcut on that key.
  - When two mappings have the same key, the first in the list is used.
- **Keys**: **Escape** cancels learning.

### Program changes from a controller
A program change fires what it is mapped to, and a bank select sent before it picks the setlist.

- **Rules**:
  - A program change does nothing until a mapping has learnt it. Bank select needs no mapping.
  - When the program change is mapped to **Pad 1** to **Pad 8**, the setlist with the number sent just before
    is selected first, then the pad's preset loads.
  - Without a bank select, or with a number no setlist has, the active setlist is used.
- **See also**: [presets.md](presets.md) for setlist numbers

### Messages to the controller
The app can tell a MIDI device which preset and pad is active.

- **Opens from**: **What is sent to your MIDI device** at the end of the **Mappings** tab, shut at first.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Show the preset name on the MIDI controller's display** | Sends the preset's name whenever the preset changes | On |
| **Send a program change to the MIDI device when a setlist or pad is picked here** | Sends the setlist's number, and the pad's position from 0 | Off |
| **Channel** | The MIDI channel to send on | 1 to 16, default 1 |
| **Bank select** | How the setlist's number is sent | **CC0 + CC32** (default), **CC0 only**, **CC32 only**, **Don't send** |

- **States**: **Channel** and **Bank select** are disabled while sending is off.
- **Rules**:
  - These choices are remembered.
  - Changes made from MIDI, a mapped key or the DAW are not sent back.
  - A setlist whose number is out of range sends nothing.

### MIDI log
The log shows incoming MIDI, to help find what a controller sends.

- **Opens from**: the **MIDI Log** tab.
- **Shows**: the time, type, channel and data of each event, newest first.
- **Controls**:
  - **Enable MIDI logging**: starts and stops the log. Default off.
  - **Clear**: empties the log.
- **States**:
  - **Off**: "MIDI logging is disabled. Enable it to see incoming MIDI events."
  - **On, nothing heard**: "No MIDI events received yet."
- **Rules**:
  - The last 200 events are shown.
  - Events are recorded only while the dialog is open.
  - The log is off again when the app starts.

### Automation from a DAW
In a plugin, every default and custom mapping is a parameter the DAW can automate.

- **Available**: plugin only.
- **Rules**:
  - Preset mappings are not offered to the DAW.
  - A move made in the app can be recorded by the DAW, and the app follows what the DAW plays back.
