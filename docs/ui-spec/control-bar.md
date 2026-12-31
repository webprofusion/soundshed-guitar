# Control bar

The control bar sets what goes into and out of every preset, and holds the preset bar in its middle.

- **Shows**:
  - The input group on the left: input meter, **IN** level with the input mode under it, **GATE**, **TRANSPOSE**.
  - The preset group in the middle. See [presets.md](presets.md).
  - The output group on the right: **EQ**, **DOUBLER**, **OUT** level, output meter with mute.
- **Rules**:
  - Everything in the input and output groups is global: it applies to every preset and stays when the preset changes.
  - The controls follow the engine, so a change made by the host, MIDI or another UI shows here at once.
  - A control with an on/off switch is dimmed while it is off, and can still be adjusted.
- **See also**: [common-controls.md](common-controls.md) for how knobs, meters and value entry work.

## Bar layout

The bar can be collapsed. It becomes one line away from Play, and rearranges itself when the window is small.

### One-line bar

One line holds the preset bar and a **Controls** button, so that the other views have the height.

- **Available**: on **Tones**, **Jam** and **Settings** at any size, and on every view in the small-window layout.
- **Shows**: the preset bar, then **Controls**.
- **Actions**: **Controls** opens the [controls sheet](#controls-sheet).
- **Rules**: the bar takes its full form again on **Play**, unless the window is small.

### Collapse control bar

A small button at the bar's corner folds the bar away to leave more room for the content.

- **Available**: when the bar has its full form. The one-line bar has no collapse button.
- **Shows**: only the label **CONTROLS** and the expand button while collapsed.
- **Actions**:
  - **Collapse controls**: folds the bar away.
  - **Expand controls**: brings it back.
- **Rules**:
  - The choice is remembered.
  - Opening the preset library expands a collapsed bar.
  - A collapsed bar still shows as the one-line bar on other views and in small windows, and is collapsed again on
    returning to Play or when the window grows.

### Preset and Controls tabs

On a narrow window kept at full size, two tabs show one half of the bar at a time.

- **Available**: when the window is narrow and the layout is set to stay full size.
- **Shows**: the tabs **Preset** and **Controls**.
- **Rules**: it opens on **Preset**.
- **Keys**: Left and Right move between the tabs while one has focus.
- **See also**: [shell.md](shell.md) for the layout size choice.

### Controls sheet

With the one-line bar, the input and output groups open as a sheet over the content.

- **Available**: with the [one-line bar](#one-line-bar).
- **Opens from**: the **Controls** button beside the preset name.
- **Shows**:
  - The input group and the output group of the full bar, with the same knobs, switches, meters and small buttons.
  - The groups side by side when there is room, else one above the other. Each group stays on one line, with the output
    meter at its end.
  - A scrolling sheet when it is taller than the window.
- **Actions**: **Controls** opens the sheet and closes it again.
- **Rules**:
  - A press outside the sheet closes it.
  - A flyout, menu or dialog opened from the sheet does not close it.
  - It closes when the bar takes its full form.
  - The preset bar is always visible and is not part of the sheet.
- **Keys**: Escape closes the sheet, unless a modal is open over it.

## Input level

The input group's meter and knob show and set how strong the guitar signal is.

### Input meter

A peak meter shows what the amp hears: the signal after the input mode and any trim.

- **Shows**:
  - The live level, with a mark at the held peak.
  - The held peak as a whole number of dBFS above the meter.
  - A small options button under the meter that opens the input settings.
- **States**:
  - **Silent**: "-∞ dB" at -60 dBFS or below.
  - **Over**: a "+" in the readout when the signal goes above full scale.
  - **Profile in use**: the options button is marked and its tooltip names the active profile.
- **Rules**:
  - The peak is held for 2 seconds.
  - A guitar plugged into an input that is not selected does not move it.
  - Clipping at the interface still shows, even when a trim brings the level down again.
  - Zones are green up to -24 dBFS, yellow from -18 dBFS and red from -6 dBFS.
  - Some themes draw it as a needle gauge instead.
- **See also**: [Input settings flyout](#input-settings-flyout), [common-controls.md](common-controls.md)

### No input message

One line says why nothing is heard, since the meter and the chain look the same as when nobody is playing.

- **Available**: standalone only. A plugin's input belongs to the host.
- **Shows**: across the bottom of the control bar, the most important [device problem](settings.md#device-problems) in the
  words Settings uses, such as "No input is selected, so the amp hears nothing.", and **Audio settings**.
- **Actions**: pressing the line opens Settings on **Audio & MIDI**.
- **Rules**:
  - It is there on every view except Settings, for as long as the problem lasts.
  - The driver's own error for a refused setting is shown in Settings only.
- **Small windows**: it is under the preset bar and keeps the full width.

### Input level knob

The **IN** knob trims the signal before it reaches any effect.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **IN** | Adds or removes gain at the input | -12 to +12 dB in 0.1 steps / 0 dB |

- **Actions**: the secondary menu offers MIDI Learn. See [tools.md](tools.md).
- **Rules**: it is applied in addition to the active input level profile's trim.

### Pickup Match indicator

A small pickup picture beside **IN** shows that Pickup Match is on.

- **Available**: when the Pickup Match feature switch is on and Pickup Match itself is on.
- **Shows**: the kind of pickup the guitar is being made to sound like. The tooltip names the saved guitar and the
  conversion.
- **Actions**: opens the input settings at the **Pickup Match** tab, or closes them when that tab is already showing.

## Input mode

The button under **IN** chooses which device inputs are used and whether the chain runs in mono or stereo.

### Input mode menu

A menu lists every mode with a routing picture, a short description and a tick on the current one.

- **Opens from**: the mode button, which shows the current mode's name.
- **Shows**: the title **Input mode**, the modes, and a note at the bottom when something needs explaining.
- **Actions**: choosing a mode applies it at once and closes the menu.
- **States**:
  - **Unavailable mode**: stays listed, cannot be chosen, and shows the reason in place of its description.
  - **Running differently**: when the device cannot do the chosen mode, the button is marked and the menu says what is
    really running, for example "Running mono".
- **Rules**:
  - It opens above the button when there is more room there, and stays inside the window.
  - A press outside it closes it.
- **Keys**:
  - Up or Down on the button opens the menu at the current mode.
  - Up and Down move through the modes that can be chosen, wrapping at the ends. Home and End go to the first and last.
  - Enter or Space chooses. Escape closes and returns to the button. Tab closes.

### Input modes in the standalone app

Five modes choose between the audio device's first two inputs.

- **Available**: standalone only.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Mono In 1** | Input 1 on both sides | Default; always available |
| **Mono In 2** | Input 2 on both sides | Needs a second input |
| **Mono 1+2** | Inputs 1 and 2 summed | Needs a second input |
| **Stereo** | Input 1 left, input 2 right | Needs two inputs and two outputs |
| **Dual mono** | A separate rig for each input | Needs two inputs and two outputs |

- **Rules**: the choice is remembered.
- **See also**: [settings.md](settings.md) for choosing the audio device and its channels.

### Input modes in the plugin

In a host the track decides mono or stereo, so only two modes are offered.

- **Available**: plugin only.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Track** | Follows the track: "Stereo, as the track is" or "Mono, as the track is" | Default; always available |
| **Dual mono** | A separate rig for each side of a stereo track | Needs a stereo track and a stereo output |

- **Rules**: the choice belongs to this plugin instance and is saved in the host's project.

### Input mode notes

One note at the bottom of the menu explains a limit that applies now.

- **Shows**: the first of these that applies:
  - Hosted plugins in a dual mono chain hear both inputs, because a plugin cannot be doubled up. The count is given, and
    the mode button carries a warning dot.
  - In the plugin: the track decides mono or stereo, and dual mono runs a stereo track as two rigs.
  - The audio device has one input, so the chain runs in mono.
  - Dual mono needs two outputs, so both inputs are summed to mono.
- **Rules**: the mode button's tooltip gives the mode, what is running if it differs, and the note.

### Other input hint

When sound arrives on the input that is not selected, a hint offers to switch to it.

- **Available**: standalone, while **Mono In 1** or **Mono In 2** is selected, when the other one could be chosen, and
  while the mode menu is closed.
- **Shows**: "Signal on Input 2", "Input 1 is currently selected." (or the reverse), beside the mode button.
- **Actions**:
  - **Switch to Input 2** (or 1): selects that input and closes the hint.
  - **Dismiss**: closes the hint and stops it returning until the input mode changes.
- **Rules**:
  - It appears after steady signal on the other input while the selected input is quiet.
  - It stays until it is answered or the signal on the other input stops. Choosing any mode in the menu answers it.
  - Hiding by itself does not stop it from appearing again.
  - It attaches to the **Controls** button, or to the bar, when the mode button is hidden.
- **Keys**: Escape dismisses it.

## Input settings flyout

The flyout under the input meter holds the input level profiles and, when switched on, Pickup Match.

- **Opens from**: the options button under the input meter, or the Pickup Match indicator.
- **Shows**: the tabs **Input level** and **Pickup Match**, or the list of profiles alone when the Pickup Match feature
  switch is off (the default).
- **Rules**:
  - The last tab used is remembered for the session.
  - It closes on a press outside, but not on a press in a picker or dialog it opened.
- **Keys**: Escape closes it, unless a modal is open over it.

### Input level profiles

A profile stores a fixed trim that brings one guitar and interface setting to a known level for every preset.

- **Shows**:
  - A line saying which profile is active, "Measure each guitar once, so they all reach the amp at the same level.", or
    "Off while measuring."
  - **Off** first, then each saved profile with its name, note and trim.
  - **Measure input level…** last.
- **Actions**:
  - **Off**: uses the raw input.
  - Selecting a profile applies it and closes the flyout.
  - **Delete** on a profile: asks `Delete "{name}"? This cannot be undone.`, then removes it and tells the user.
  - **Measure input level…**: opens the measuring dialog.
- **States**:
  - **Active profile**: marked **ACTIVE**, with a note giving its trim and target level.
  - **Other profiles**: show the trim, and their description or, without one, the measured peak.
  - **Measuring**: no profile shows as active.
- **Rules**: one profile at most is active. The profiles and the choice are remembered.
- **See also**: [Measuring the input level](#measuring-the-input-level)

### Measuring the input level

A dialog measures the loudest playing and saves the trim that brings it to -12 dBFS.

- **Opens from**: **Measure input level…** in the input settings.
- **Shows**:
  - The title **Measure input level**, and advice to play as hard as the user ever will with this guitar.
  - **Live Peak**: the raw input before any trim.
  - **Measured Peak**: the highest peak so far.
  - **Recommended Trim**: the trim this peak would give.
  - A status line saying what to do next.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Reset Peak Hold** | Clears the measured peak and any clipping | |
| **Name** | Names the profile; focused when the dialog opens | Required, up to 80 characters |
| **Description** | Optional notes, such as pickup and gain position | Up to 200 characters |
| **Save Profile** | Saves the profile, makes it active and closes | |
| **Cancel** | Closes without saving | |

- **States**:
  - **Nothing measured**: the figures show "-" and the status is "No signal yet. Play your hardest chord."
  - **Measured**: "Loudest peak {peak}. Saving changes the input by {trim}, to reach {target}."
  - **Clipped**: the status asks to turn the interface gain down and measure again.
- **Rules**:
  - **Save Profile** needs a name, a measured peak of at least -50 dBFS and no clipping.
  - The active profile's trim is off while the dialog is open.
  - Closing without saving puts the previous profile back.
  - The user is told whether saving worked.
- **Keys**: Escape or a press outside closes it without saving.

## Pickup Match

Pickup Match makes the guitar's pickup sound like another one, ahead of every preset.

- **Available**: when its feature switch is on (experimental, off by default). See [settings.md](settings.md).
- **Opens from**: the **Pickup Match** tab in the input settings.
- **Shows**:
  - An on/off switch, a short hint, the saved guitars, a conversion plot and the controls.
  - A message that it is not available yet while the engine has not reported it.
- **Rules**:
  - It works before every other effect, for all presets.
  - Its controls are dimmed while it is off.
  - Turning the feature switch off also turns Pickup Match off.
- **See also**: [effect-panel.md](effect-panel.md) for the same tool as an effect inside a preset.

### Saved guitars

**My Guitars** keeps the settings for each guitar under its name.

- **Shows**: a list of saved guitars in name order, a name field and **Save**.
- **Actions**:
  - Choosing a guitar loads its settings.
  - **Save** stores the current settings under the typed name.
  - Delete removes the guitar whose settings are loaded, after asking to confirm.
- **States**:
  - **None saved**: a hint explains how to save the first one, and there is no list.
  - **Changed**: the list shows **Unsaved settings** when the settings match no saved guitar, and delete is disabled.
- **Rules**:
  - A name is required, up to 60 characters.
  - Saving under an existing name asks before replacing it.
  - Saved guitars are the same list as the saved presets of the Pickup Match effect.
- **Keys**: Enter in the name field saves.

### Pickup Match controls

The controls choose the two pickups and how completely one is turned into the other.

- **Shows**: a plot of the tone change from one pickup to the other, over a range of -24 to +24 dB.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Your Pickup** | The pickup in the guitar being played | Default Single Coil (Bridge) |
| **Sound Like** | The pickup to imitate | Default Humbucker (Bridge) |
| **Amount** | How much of the change is applied | None to full / full |
| **Level** | Whether a hotter pickup also plays louder | **Pickup Output** (default) or **Matched** |
| **Output** | Level after the change | -12 to +12 dB / 0 dB |
| **String Sensing** | How far the change allows for each string | None to full / full |
| **Your Pickup Position** | Where the guitar's pickup sits | From Pickup (default), Neck, Middle, Bridge |
| **Sound Like Position** | Where the imitated pickup sits | From Pickup (default), Neck, Middle, Bridge |
| **String Comb** | How much of the position's colour is applied | None to full / none |
| **Comb String** | The string the position's colour is worked out for | Follow Pitch (default) or one string |
| **Max Treble Boost** | Limits the treble the change may add (advanced) | 0 to 24 dB / 12 dB |

- **Rules**: the pickup lists hold general types, a **Custom Design**, and measured pickups.

### Custom pickup design

Choosing **Custom Design** for either pickup opens a block that describes the pickup by how it is made.

- **Available**: for a side set to **Custom Design**.
- **Shows**: a line that sums up the predicted pickup, and a note about what the prediction means.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Type** | The kind of pickup | List |
| **DC Resistance** | The coil's resistance | 3 to 20 kΩ / 6.5 kΩ for yours, 8.2 kΩ for the target |
| **Wire Gauge** | Thickness of the wire | 42, 43 or 44 AWG |
| **Magnet** | The magnet material | Alnico 2, 3 or 5, Ceramic / Alnico 5 |
| **Cover** | The cover material | None, Nickel Silver, Brass |
| **Coil Wiring** | How the coils are joined | Series, Parallel, Single Coil |
| **Capacitance Trim** | Fine adjustment of the coil's capacitance | -50 to +50 % / 0 % |

## Noise gate

The global gate silences hum and hiss between notes, before the preset.

### Gate switch and threshold

A switch and one knob cover everyday use of the gate.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **GATE** | Turns the gate on or off | On or off |
| Threshold | The level below which the gate closes | -80 to 0 dB / -60 dB |
| Settings button | Opens the gate settings | |

### Gate settings flyout

The flyout opens on Learn and the threshold, and keeps every other gate parameter under **More**.

- **Opens from**: the small button by the threshold knob.
- **Shows**: the title **Noise Gate** with its switch, the Learn meter and **Threshold**. **More** opens the other
  controls and **Reset to defaults**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Threshold** | Same as the knob on the bar | -80 to 0 dB / -60 dB |
| **Attack** (More) | How fast the gate opens | 0.1 to 50 ms / 1 ms |
| **Hold** (More) | How long it stays open after the signal drops | 0 to 500 ms / 50 ms |
| **Release** (More) | How fast it closes | 1 to 500 ms / 50 ms |
| **Mode** (More) | Gates the noise, or fades each note in | **Gate** (default) or **Swell** |
| **Swell** (More) | Length of the fade. Shown in **Swell** mode only | 50 to 4000 ms / 800 ms |
| **Hysteresis** (More) | How far below the threshold the signal must fall before the gate closes | 0 to 24 dB / 4 dB |
| **Range** (More) | How much the closed gate turns the signal down | -90 to 0 dB / -80 dB |
| **Stereo Link** (More) | Whether both sides open and close together | **Linked** (default) or **Independent** |

- **Actions**: **Reset to defaults** puts every parameter back without asking.
- **Rules**: **More** is closed at first, and stays as it was left while the app runs.
- **Keys**: Escape or a press outside closes it.

### Gate Learn

Learn listens to the noise with the strings muted and sets the threshold just above it.

- **Shows**: a scale from -80 to 0 dB, with:
  - The live level and the progress while listening.
  - The noise that was heard, as a shaded area.
  - The threshold, and the lower level at which the gate closes.
  - A line of text saying what to do or what happened.
- **Actions**:
  - **Learn**: turns the gate on if it is off, listens for about 2 seconds and sets the threshold.
  - **Cancel**: replaces **Learn** while it listens, and stops it.
- **States**:
  - **Ready**: "Mute the strings, then Learn."
  - **Listening**: "Listening… keep the strings quiet"
  - **Done**: gives the noise level and the new threshold.
  - **Heard playing**: asks to mute the strings and try again.
  - **No audio**: says no audio reached the gate and asks whether the audio device is running.
  - **Not in use**: says the gate is not in the running chain.
  - **Cancelled**: "Learn cancelled."
- **Rules**: a failed or cancelled Learn changes nothing and keeps the last noise shown.

## Transpose and doubler

Two global effects change pitch at the input and widen the sound at the output.

### Transpose

The **TRANSPOSE** knob shifts the guitar's pitch up or down for every preset.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **TRANSPOSE** | Shifts the pitch in whole semitones | -12 to +12 st / 0 st |
| Settings button | Opens the transpose settings | |

- **Rules**: 0 turns it off; any other value turns it on. There is no separate switch.

### Transpose settings flyout

The flyout has every parameter of the Transpose effect, for the global transpose.

- **Opens from**: the small button by the transpose knob.
- **Shows**: the title **Transpose**, the controls and **Reset to defaults**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Semitones** | Same as the knob on the bar | -12 to +12 st / 0 st |
| **Mix** | How much of the shifted sound is heard against the guitar as played | 0 to 1 / 1 |
| **Engine** | **Low Latency** keeps up with the playing. **High Quality** is a different engine with 80 ms of delay | **Low Latency** (default) or **High Quality** |
| **Smooth Chords** | Plays held chords more smoothly at shifts of 3 semitones or more, for more CPU. Low Latency only | Off |
| **Tone Correction** | Keeps the guitar's tone where it was before the shift, based on an average electric guitar | 0 to 200% / 30% |

- **Actions**: **Reset to defaults** puts every parameter back without asking, the shift included.
- **Rules**:
  - The settings are kept with the global effects, like the knob itself.
  - Smooth Chords and Tone Correction add no latency. Tone Correction changes nothing at 0 st; 100% is matched to the
    average guitar, and more is stronger. A global transpose that was shifting when it was saved, before Tone
    Correction existed, stays at 0.
- **Keys**: Escape or a press outside closes it.

### Doubler

The **DOUBLER** adds a slightly delayed copy to give a wide, double-tracked sound.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **DOUBLER** | Turns the doubler on or off | On or off |
| Delay | The delay between the two sides | 0.5 to 50 ms / 6 ms |

- **Rules**: the new delay is heard when the knob is released, not while it is dragged.

## Global EQ

A four-band equaliser shapes the output of every preset.

### EQ switch and button

The control bar has an **EQ** switch and a button that opens the equaliser.

- **Actions**:
  - The switch turns the global EQ on or off.
  - The button opens the Global EQ dialog.
- **Rules**: it works after the preset and before the doubler and the output level.

### Global EQ dialog

A modal shows the EQ curve and the bands.

- **Opens from**: the EQ button on the control bar.
- **Shows**:
  - The title **Global EQ** and a switch, the same as the one on the bar, that reads **On** or **Off**.
  - **EQ Curve**: the combined curve over -18 to +18 dB, with a handle for each band. Tapping one shows its width handles.
  - A live spectrum of the sound going into the EQ, behind the curve.
  - **PARAMETRIC EQ**: the knobs of each band, and a **Bands** dropdown: **4** (default), **6** or **8**. With more than four, a row
    of buttons picks the one band whose knobs show.
- **Actions**:
  - Dragging a handle sets that band's frequency and gain.
  - **Reset** returns every band to flat, with as many bands as were chosen.
  - **×** closes the dialog.
- **Keys**: Escape or a press outside closes it.
- **Small windows**: on a phone on its side all of it shows without scrolling.
  - **Bands** is beside the title. The headings **EQ Curve** and **PARAMETRIC EQ** are left out.
  - The curve takes the height the bands leave. Four bands are in one row under it. With more, either the
    buttons that pick one are beside its knobs, or the row scrolls sideways to the one tapped on the curve.
- **See also**: [Global EQ bands](#global-eq-bands), [common-controls.md](common-controls.md) for editing on the curve.

### Global EQ bands

Each band has gain, frequency and width.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **GAIN** (each band) | Boosts or cuts the band | -12 to +12 dB / 0 dB |
| **LOW** frequency | Where the low band works | 20 to 500 Hz / 100 Hz |
| **LOW MID** frequency | Where the low-mid band works | 100 to 2000 Hz / 400 Hz |
| **HIGH MID** frequency | Where the high-mid band works | 500 to 8000 Hz / 2000 Hz |
| **HIGH** frequency | Where the high band works | 2000 to 16000 Hz / 8000 Hz |
| **BAND 5** to **BAND 8** frequency | Where an extra band works | 20 to 20000 Hz / 200, 1000, 4000 and 12000 Hz |
| **Q** (each band) | How narrow the band is | 0.1 to 10 / 0.707 for LOW and HIGH, 1.0 for the rest |
| Shape (**LOW** and **HIGH**) | A shelf, a bell or a cut | **Shelf** (default), **Bell**, and **Low Cut** or **High Cut** |
| Type (**BAND 5** to **BAND 8**) | What the band does | **Bell** (default), **Low Shelf**, **High Shelf**, **Low Cut**, **High Cut** or **Notch** |

- **Rules**:
  - Each knob also resets on its own.
  - A shape or type is picked in a flyout that shows each one's curve beside its name.
  - A cut and a notch have no **GAIN**.

## Output

The output group sets the final level, shows it, and can mute it.

### Output level knob

The **OUT** knob sets the level after every effect.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **OUT** | Adds or removes gain at the output | -12 to +12 dB in 0.1 steps / 0 dB |

- **Actions**: the secondary menu offers MIDI Learn. See [tools.md](tools.md).

### Output meter

A peak meter shows the level that leaves the app, after **OUT**.

- **Shows**: the live level and held peak in the same way as the input meter, and an options button for the output
  status.
- **Rules**: the zones, hold time and needle gauge are the same as for the [Input meter](#input-meter).

### Output mute

The mute button silences the output without changing any level.

- **Actions**: **Mute output** silences it; **Unmute output** brings it back.
- **States**: **Muted**: the button is lit, and its tooltip says the output is muted.
- **Rules**: it is applied after **OUT**. Changing the level or the preset does not unmute it.

### Output status flyout

A flyout under the output meter shows figures the user chooses, such as load, latency and loudness.

- **Opens from**: the **Output DSP status** button under the output meter.
- **Shows**: the title **Output** and a tile for each chosen figure. "—" stands for a figure with no value yet, and
  "-∞" for a level at or under -120 dB. Headroom then shows "—".
- **Actions**:
  - **×** on a tile takes it away. It shows while the tile is pointed at or has the focus, and always on touch.
  - **Add a figure** lists the figures not shown, by group. The new tile goes last.
- **Rules**:
  - It starts with **DSP load avg**, **Load peak**, **Latency**, **Peak avg** and **RMS avg**.
  - The chosen tiles and their order are remembered.
  - **Add a figure** is hidden when every figure is shown.
  - Averaged figures update twice a second so they can be read.
  - Loudness is measured only while the flyout is open with a loudness tile in it.
- **Keys**: Escape or a press outside closes it.

### Output status figures

Ten figures for level, loudness and processing can be shown as tiles.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Peak avg** | Average peak level | dBFS / shown |
| **RMS avg** | Average RMS level | dBFS / shown |
| **Headroom avg** | Room left below full scale | dB |
| **Momentary** | Loudness over the last 400 ms | LUFS |
| **Short-term** | Loudness over the last 3 seconds | LUFS |
| **Integrated** | Loudness since the flyout opened; the tooltip gives the time covered | LUFS |
| **DSP load avg** | Average share of the available processing time in use | % / shown |
| **Load peak** | The heaviest moment in the last 10 seconds | % / shown |
| **Processing avg** | Average time taken for one block of audio | μs |
| **Latency** | Delay added by the whole chain | Samples and ms / shown |

- **Rules**: **Integrated** starts again when the flyout is closed and reopened.
