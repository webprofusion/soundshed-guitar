# Settings
Settings holds the app's own choices, in tabs: updates, accounts, devices, processing, the interface, and help.

- **Rules**:
  - A change takes effect at once, unless its entry says otherwise, and is remembered. There is no save button.
  - A number that is typed out of range moves to the nearest limit. Text that is not a number goes back to the last value.
  - Unless an entry says otherwise, a setting is shared by the app and every plugin instance.
- **See also**: [control-bar.md](control-bar.md) for input levelling profiles, [shell.md](shell.md) for theme, zoom and
  the choice of UI.

## Settings panel
The panel has a title, a close button, an update banner when one applies, and a tab for each section.

### Opening and closing Settings
Settings takes the place of the main view, and closing it goes back to the view it was opened from.

- **Opens from**:
  - The gear in the header, or on the side rail in a small landscape window.
  - **Settings…** in the standalone app's menu on macOS.
- **Actions**:
  - **Close**: closes Settings. The gear does the same while Settings shows.
- **Rules**: closing goes to Play when Settings was the first view shown.
- **Keys**: **Escape** closes Settings, unless a dialog is open or a field has the focus.

### Settings tabs
Six tabs split the settings by subject.

- **Shows**: **Audio & MIDI**, **General**, **DSP Performance**, **User Interface**, **Collections** and **Help**.
- **Rules**:
  - In a plugin **General** comes first, since the host has the devices.
  - Settings opens on the first tab until the player has used another.
  - The last tab used is remembered, and so is the last list used in **Collections**.
  - **Collections** is hidden while **Composite Effects**, **Blend Tools** and **Effect Layout Editor** are all off.
  - When the tab in use becomes hidden, the first available tab is shown.
  - The tabs inside **DSP Performance** and **User Interface** open on their first tab each session.
- **Small windows**: the tabs become one row that scrolls sideways, and each label moves above its control.

### Update banner
A banner above the tabs says that a newer version is available.

- **Available**: when an update check has found a newer version.
- **Shows**: "Software Update Version {version} is available", and the first line of the release notes.
- **Actions**: **Download** opens the download page in the browser.
- **See also**: [shell.md](shell.md) for the update notice and its dialog

## General settings
The **General** tab has the check for updates, the Tone3000 account, and where the libraries are kept.

### Software updates
This section controls the check for a new version.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Check for updates on startup** | Looks for a new version once per session, shortly after the app starts | On |

- **Rules**:
  - Turning the setting on also starts a check, when none has run this session.
  - A check that finds nothing, or fails, shows nothing.

### Tone3000 account
The player signs in to Tone3000 to see their favourites there.

- **Available**: while the **Tone3000 Integration** feature switch is on.
- **Shows**: a status line under the buttons.
- **Actions**:
  - **Sign in with Tone3000**: opens the sign-in page in the browser.
  - **Cancel**: gives up waiting for the browser.
  - **Sign out**: signs out at once, without asking, and shows "Signed out of Tone3000".
- **States**:
  - **Signed out**: "Not signed in. Sign in with Tone3000 to view your Favourites."
  - **Waiting**: "Complete sign-in in your browser to connect your Tone3000 account." The button is disabled and reads
    **Waiting for browser…**, and **Cancel** is shown.
  - **Signed in**: "Signed in as @{username}. Favourites enabled.", or the same without a name when it is not known.
    **Sign out** takes the place of the sign-in button.
  - **Failed**: the reason, or "Tone3000 sign-in failed."
  - **Expired**: "Tone3000 session expired. Sign in again to access Favourites."
- **Rules**:
  - A notification confirms the sign-in.
  - The account is checked again each time Settings opens.
- **See also**: [tone3000.md](tone3000.md)

### Library export
The whole library can be saved as one archive, as a backup or to move to another computer.

- **Available**: while the **Resource Library** feature switch is on.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Resources** | Chooses which model and IR files go in | **Only resources used by presets** (default), **All resources in library** |
| **Export Library** | Asks where to save, then writes the archive | A file ending in .soundshed-library.zip |

- **States**:
  - **Done**: "Library exported", with the file's location.
  - **Something left out**: one "Export warning" for each file that could not be read.
  - **Failed**: "Library export failed", with the reason. Cancelling the save dialog shows nothing.
- **Rules**:
  - The archive has the player's own presets, every blend, and the chosen models and IRs.
  - There is no matching import for the whole archive.

### Library indexing
Active indexing keeps the library in step with the model and IR folders.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Active indexing** | Checks the folders for added, changed and removed files every few seconds | Off |

- **Rules**:
  - It works while the standalone app is open.
  - When it is off, folders are checked at start-up and when **Rescan** is chosen.
- **See also**: [resources.md](resources.md)

### Riff library storage
The player chooses the folder where riff takes and their details are stored.

- **Available**: while the **Riff Library** feature switch is on.
- **Controls**:
  - **Library Path**: the folder, as text.
  - **Set Path**: uses the folder typed.
  - **Refresh**: reads the folder again.
- **States**: an empty path is refused with "Riff Library path is required".
- **See also**: [practice.md](practice.md)

## Audio and MIDI settings
The **Audio & MIDI** tab has the standalone app's devices, and one choice about effect channels.

- **Rules**: in a plugin the host owns the audio and MIDI devices, so a line says so in place of the device controls.

### Audio device
The standalone app chooses its audio driver, devices, channels, sample rate and buffer here.

- **Available**: standalone only.
- **Rules**:
  - Each change is applied at once. The controls then show what the device accepted.
  - The list of devices is read again when the tab is shown.
  - A device that is chosen but missing stays in the list as "{name} (disconnected)".

#### Device controls
The controls shown depend on the driver and the device.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Audio Driver** | Chooses the driver type. Shown when there is more than one | |
| **Input Device** | Chooses the input, or **No input**. Hidden for a driver that opens input and output together | |
| **Output Device** | Chooses the output, or **No output**. Reads **Device** and **No device** for a driver that opens both | |
| **Test** | Plays a short tone through the output. Disabled with no output open and while it plays | |
| **Input Channels** | Chooses the input channels, or **None**, with a level meter beside it | |
| **Output Channels** | Chooses the output channels, or **None**. Shown when there is a choice | |
| **Sample Rate** | Chooses the rate in Hz. Shown while a device is open | |
| **Buffer Size** | Chooses the size in samples, with its time in ms. Shown while a device is open | |
| **Mute Input** | Silences the input. Shown where the app offers it | |
| **Control Panel** | Opens the driver's own window. Shown when the driver has one | |
| **Reset Device** | Closes and opens the device again | |

- **Rules**:
  - The input meter runs from -60 to 0 dB. It changes colour above -6 dB, and again close to 0 dB.
  - **Sample Rate** and **Buffer Size** are disabled when there is only one choice, and a line below says why:
    - "Windows fixes the rate in shared mode. Choose Windows Audio (Exclusive Mode) as the driver for other rates."
    - "The audio driver sets the sample rate."
    - "This driver sets its own buffer size. Change it in the driver's Control Panel below."
    - "The audio driver sets the buffer size."

#### Latency and dropouts
A line under the buffer size reports the latency and any dropouts.

- **Available**: while a device is open.
- **Shows**:
  - "Latency reported by the driver: {total} ms ({in} ms in, {out} ms out)."
  - "Dropouts since the device opened: {n}.", when there have been any.

#### Input mute
Muting the input stops feedback when a microphone can hear the speakers.

- **States**:
  - **Muted by the app**: "Muted because the built-in microphone can hear the speakers. Plug in headphones or an
    interface, then turn this off."
  - **Muted**: "The amp hears nothing while the input is muted."
  - **Built-in microphone in use**: "The built-in microphone can hear the speakers, which can howl. Use headphones, or
    mute the input."
  - **Otherwise**: "Silences the input, to stop feedback when a microphone can hear the speakers."

#### Device problems
One message at the top of the section names the most important problem, with a button where one can help.

- **States**:
  - "Looking for audio devices…", until the devices are known.
  - "Microphone access is off, so the amp can't hear your instrument.", with **Allow Access**.
  - The driver's own error, with **Reset Device**.
  - "No audio device is selected."
  - "The audio device couldn't be opened. Plug it back in and retry, or choose another device.", with **Retry**.
  - "No output is selected, so nothing will be heard."
  - "No input is selected, so the amp hears nothing."
- **Rules**: the states are listed with the most important first, and only the first that applies is shown.

### Signal path test
A test sends a tone through the current chain and reports whether it came out.

- **Actions**: **Run Signal Path Test** starts it.
- **States**: a notification says "Signal path test passed" or "Signal path test failed", with the time it took.

### MIDI devices
The standalone app chooses which MIDI devices it listens to and sends to.

- **Available**: standalone only.
- **Controls**:
  - **MIDI Inputs**: every input, each with its own switch. "None" when there are none.
  - **MIDI Output**: one output, or **None**. Shown where sending is supported.
- **Rules**:
  - The inputs that are on drive MIDI learn, automation and changes of setlist.
  - The output carries the preset's name and the program changes.
  - A chosen output that is missing stays in the list as "{name} (disconnected)".
- **See also**: [tools.md](tools.md)

### Effect channels choice
A switch adds a stereo or mono choice to every effect's header.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Show Effect Channels Choice** | Shows a **Channels** choice, **Follow** or **Mono**, on each effect | Off |

- **Rules**: hiding the choice does not change what an effect is already set to.
- **See also**: [effect-panel.md](effect-panel.md)

## DSP performance settings
The **DSP Performance** tab shows the processing load and has the settings that trade quality for load.

- **Shows**: three figures above its own tabs, whichever tab is open.
  - **DSP Load**: the share of the time available that processing takes, as a percentage.
  - **Peak Load**: the highest load over the length of the load plot.
  - **Chain latency**: the delay the effects add, in samples and in ms. The audio device's own delay is under
    **Audio & MIDI**.

### Signal diagnostics
Live figures show the level going in and coming out of the chain.

- **Opens from**: the **Diagnostics** tab in **DSP Performance**.
- **Shows**: **Peak**, **RMS**, **Headroom** and **Clipping**, for the input and for the output.
- **States**:
  - **No signal data**: dashes, and "Waiting for signal data."
- **Rules**: peaks are held for 10 seconds.

### Load plot
A plot shows the processing load over the last 20 seconds.

- **Shows**: the load as a line, with guides at 25, 50 and 75%.
- **Rules**: the scale goes to 100%, and further when the load does.

### Per-node diagnostics
A table shows the load, latency and level of every effect that is running.

- **Shows**:
  - **Preset Designed Peak Input**: the input level the preset was made for, or a dash.
  - **Current Raw Input Peak (10s hold)**: the guitar's own peak, for comparison.
  - The table, with the columns below.
- **Controls**:

| Column | What it shows | Range / default |
|---|---|---|
| **Node** | The effect's name, with its splitter branch when it is on one | |
| **Ch** | The number of channels it runs | |
| **µs** | The time it takes for each block of audio | |
| **%** | Its share of the load | |
| **Latency** | Its latency in ms. The tooltip has it in samples | |
| **Peak** | Its output peak in dBFS, held for 10 seconds | |
| **Clip** | How many times it has clipped | |

- **States**: a dash means that the effect did not run, because it is bypassed or had no signal.
- **Rules**:
  - The first row is the chain's input. The effects follow in signal order.
  - The groups are the global effects before the presets, each playing preset with the active one first, and the global
    effects after them.
  - Figures are measured only while the tab is shown.

### Processor use
Two switches choose how the processing is done.

- **Opens from**: the **Processing** tab in **DSP Performance**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Use Multiple CPU Cores** | Spreads heavy chains over more than one core | On in standalone, off in a plugin |
| **Fast NAM Engine** | Runs models on the faster of two engines. The sound is the same | On |

- **Rules**:
  - The standalone app and the plugin keep separate choices for the number of cores. The plugin's applies to every
    instance.
  - Changing the engine loads the playing presets again, in every instance.

### NAM processing quality
These settings trade the quality of amp and pedal models against load.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Adjust Quality** | Lowers the load of models that can run at a reduced size | **Min** to **Max**, default **Max** |
| **Oversampling** | Runs models at a multiple of their rate, for less aliasing and more load | **Off** (default), 2x, 4x, 8x, 16x, 32x |
| **AA Filter** | Chooses the filter used when the rate changes | **Minimum Phase** (default), **Linear Short**, **Linear Long** |

- **Rules**:
  - They apply to every model in every preset.
  - The two linear filters add latency.
  - The filter is also used with oversampling off, when the device's rate is not the model's own.

### Preset switching tails
Delays and reverbs can ring on after a change of preset.

- **Opens from**: the **Levels & Switching** tab in **DSP Performance**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Carry Delay & Reverb Tails** | Sets how long the last preset rings over the new one | **Off**, 1 to 4 bars; default 2 bars |

- **Rules**: bars are counted at the current tempo. Changing preset again may cut an older tail short.

### Output and calibration levels
These settings protect the output and match models to the audio interface.

- **Opens from**: the **Levels & Switching** tab in **DSP Performance**.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Output Protection Ceiling** | The level the output limiter holds the mix under | -6 to 0 dBFS in steps of 0.1, default -1 |
| **Output Limiter** | Catches peaks at the very end of the chain | Off |
| **Full Level on Mono Outputs** | Removes the 3 dB drop of a centred rig on a mono output | Off |
| **NAM Auto Input Calibration** | Sets each model's input level from its own details and the level below | On |
| **Interface Calibration Level** | The reference level of the audio interface | 0 to 24 dBu in steps of 0.5, default 12 |

- **States**:
  - **In a plugin**: a line gives this instance's value for **Full Level on Mono Outputs**: "This instance: on." or, when
    it differs, "This instance keeps its own value (on); the setting applies to instances added from now on."
- **Rules**:
  - **Full Level on Mono Outputs** leaves stereo outputs unchanged.
  - In a plugin it applies to instances added after it is changed. An instance keeps the value it was saved with.
- **See also**: [control-bar.md](control-bar.md)

## User interface settings
The **User Interface** tab has the look and feel in **Interface** and the feature switches in **Features**.

- **See also**: [shell.md](shell.md) for the theme and zoom, which are chosen from the footer

### Language choice
The language of the interface.

- **Available**: when there is more than one language.
- **Controls**: **Language**, default English.
- **Rules**: it takes effect the next time the app, or the DAW, starts.

### Layout and motion
These settings choose how dense the layout is and whether changes are animated.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Layout Density** | Fits the interface to the window, or forces one layout | **Auto layout** (default), **Compact**, **Full** |
| **Transition animations** | Fades views, effect panels and dialogs in and out | Off |

- **Rules**: with **Transition animations** off, changes appear at once. It is offered only where changes of view can fade.
- **See also**: [shell.md](shell.md) for what compact density changes

### Mouse wheel
The mouse wheel can turn controls under the pointer or only scroll the page.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Mouse wheel adjusts controls** | Lets the wheel change knobs, sliders and tempo fields | On |

- **See also**: [common-controls.md](common-controls.md)

### Effect panel picture
The player can put their own picture behind the effect panel.

- **Shows**: a small preview, when a picture is set.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Choose Image…** | Opens a file dialog. Reads **Change Image…** once a picture is set | PNG, JPEG, GIF or WebP, up to 32 MB |
| **Remove** | Takes the picture away, without asking. Disabled with no picture | |
| **Fade** | Veils the picture towards the theme's background. Disabled with no picture | 0 to 90% in steps of 5, default 30% |

- **States**: an error gives the reason: the wrong kind of file, too large, or a file that cannot be read or saved.
- **Rules**:
  - The picture takes the place of the theme's own backdrop, in every theme.
  - The app keeps its own copy, so moving the original file does no harm.
  - The fade is seen while the slider moves.

### Interface comparison
A debug switch opens every interface the app has in tabs of one window, on the same engine.

- **Available**: desktop only, while **Capture Debug State** is on or the comparison is already on.
- **Controls**: **Show all UIs in tabs**, default off.

## Feature switches
The **Features** tab turns whole features on and off, to keep the app as simple as the player wants.

- **Opens from**: the **Features** tab in **User Interface**.

### How feature switches work
Each switch has a name and a description, and takes effect at once.

- **Shows**: two groups, **Core Features** and **Power Features**, each with a line that describes it.
- **Rules**:
  - Core features are on by default and power features are off.
  - Turning a feature off hides it. It deletes nothing, and the feature's data is there when it is turned on again.
  - When the view in use belongs to a feature that is turned off, the app goes to Play.
  - The **Resource Library** switch is hidden while **Blend Tools** is off.

### Core features
These features are part of the normal app and can be switched off.

- **Controls**:

| Switch | What it shows or hides | Default and dependencies |
|---|---|---|
| **Factory Preset Packs** | Factory presets in the preset library. Hiding them does not delete packs or change the preset playing | On |
| **Tone3000 Integration** | The Tone3000 tab, Tone3000 in the model picker, matching of library files, and the account settings | On |
| **Resource Library** | The tools for managing local models and IRs, and the library export | On |
| **Blend Tools** | Making and editing blends, and the **Blends** list in **Collections** | On |
| **Riff Library** | The Riff Library, the record button in the footer, and riff storage in Settings | On |
| **Tone Sharing** | The community presets tab and publishing | On |
| **Jam Panel** | Backing tracks and their floating player | On |
| **Practice Tool** | The player for local backing tracks, with tempo, pitch and loops | On |
| **Practice Stems & Smart Metronome** | Splitting a track into six stems, and following its tempo | On. Needs **Practice Tool**, and a download of about 55 MB the first time |
| **Multi-Rig Mixer** | Playing several presets at once, the **Mix** tab and the **Multi-Rig** tab in the preset library | On |
| **Looper** | The looper and its footer button | On. Standalone only |

- **Rules**: the Jam view is shown while any of **Jam Panel**, **Riff Library** and **Practice Tool** is on.

### Power features
These features are for advanced use, or are still being developed.

- **Controls**:

| Switch | What it shows or hides | Default and dependencies |
|---|---|---|
| **AI Tone Builder** | The Tone Builder button in the community presets | Off. Needs **Tone Sharing**, and an account that may use it |
| **Experimental Effects** | Effects still in development, in the effect library | Off |
| **Pickup Match** | The Pickup Match tab in the input meter's flyout | Off. Turning it off also turns Pickup Match itself off |
| **Custom Effects** | The custom effect generator, saved custom effects, and the designer on an effect | Off |
| **Composite Effects** | Making and editing composite effects, and their list in **Collections** | Off |
| **Effect Layout Editor** | Designing effect layouts, and the **Effect Layouts** list in **Collections** | Off |
| **Resource Cleanup Tools** | Removing unused imported models and IRs in bulk | Off. Needs **Resource Library** |
| **Factory Preset Archive Tools** | Editing factory presets, archive sessions, and the archive settings below | Off |
| **Capture Debug State** | The debug button in the footer, and the switch that compares interfaces | Off |
| **Effects Performance Pads** | Pads that switch single effects on and off | Off |

- **See also**: [designers.md](designers.md), [tones.md](tones.md), [presets.md](presets.md)

### Factory preset archives
Two settings help with making the preset packs that come with the app.

- **Available**: while **Factory Preset Archive Tools** is on.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Load Factory Preset Archives on Startup** | Imports the packs that come with the app when it starts | On |
| **Include My Effect Presets in Preset Exports** | Adds the player's own effect presets, and the files they use, to folder and all-preset exports | Off |

- **See also**: [presets.md](presets.md)

### Debug capture
A footer button saves a picture of the app's state, for finding faults.

- **Available**: while **Capture Debug State** is on.
- **Actions**: the button writes the state to the app's logs folder.
- **States**: a notification says "Capturing debug state" and "Snapshot will be written to the app logs folder."
- **Rules**: passwords, keys and sign-in details are left out.

## Collections
The **Collections** tab lists the player's composite effects, blends and effect layouts.

- **Available**: while at least one of **Composite Effects**, **Blend Tools** and **Effect Layout Editor** is on.
- **Shows**:
  - "Models, IRs, their tags and what the app stores are under **Tones → Library**.", with **Open Library →**.
  - A tab for each list whose feature switch is on: **Composite Effects**, **Blends** and **Effect Layouts**.
- **Rules**: each list is sorted by name. The search narrows it as the player types.
- **See also**: [resources.md](resources.md), [designers.md](designers.md)

### Composite effects list
The list of composite effects, with buttons to make, edit, copy and delete them.

- **Available**: while **Composite Effects** is on.
- **Shows**: each row has the name, **In use** when it is, the category, the number of effects, controls and resources, and
  the description.
- **Actions**:
  - **Search composites…**: searches the name, category, description and tags.
  - **+ New Composite**: starts an empty composite effect on the chain.
  - **Edit**: opens the composite effect on the chain in place of the active preset.
  - **Clone**: opens a copy as a new composite effect.
  - **Delete**: asks "Delete composite "{name}"? This cannot be undone."
- **States**:
  - **Empty**: "No composite effects defined yet. Click **+ New Composite** or save any preset as a composite."
  - **No match**: "No composites match your search."
  - **In use**: **Delete** is disabled, with "In use — remove from presets or chains before deleting".
- **Rules**: **+ New Composite**, **Edit** and **Clone** first ask about changes to the active preset that are not saved.

### Blends list
The list of blends, with buttons to make, edit, import, export and delete them.

- **Available**: while **Blend Tools** is on.
- **Shows**: each row has the name, **Factory** or **In use** where it applies, the category, the number of models and
  controls, how it blends, and the tone group it came from.
- **Actions**:
  - **Search blends…**: searches the name, category, tone group and controls.
  - **+ New Blend**: opens the blend editor. The blend is added when it is saved.
  - **Import .namz**: adds a blend with its models from a file, and says "Blend imported" or "Import failed".
  - **Edit**: opens the blend editor.
  - **Export**: saves the blend with its models as a .namz file.
  - **Delete**: asks "Delete blend "{name}"? This cannot be undone."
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
  - **Edit**: opens the layout designer.
  - **Duplicate**: opens a copy in the layout designer.
  - **Delete**: asks "Delete layout "{name}"?", then says that it is deleted.
- **States**:
  - **Empty**: "No effect layouts defined yet. Use the layout designer on an effect to create one."
  - **No match**: "No layouts match your search."
  - **Not loaded**: "Layout library not loaded."
  - **In use**: **Delete** is disabled, with the reason.
- **Rules**: a factory layout has no **Delete**. A new layout is made from an effect, and not from this list.

## Help
The **Help** tab answers the first things a new player asks, and links to the full guides.

### Help topics
Each topic is a task, with a short paragraph on how to do it.

- **Shows**:
  - **I hear nothing**: choosing the devices, the input meter, the mute button, and what to do about crackles.
  - **Find a tone**: the preset library and its search, and the three places in Tones with more.
  - **Save my own**: Save and Save As, what happens to a factory preset, and scenes.
  - **Play live**: filling and playing pads, and mapping a pedal.
  - **Record an idea**: recording a riff, Auto Record, where riffs are kept, and the looper.
  - **More Guides**: a link to guitar.soundshed.com, which opens in the browser.

### About this version
The end of the tab has what support asks for: the version, and a test of the online service.

- **Shows**: **Current Version**, or **Unknown**.
- **Actions**: **Check API Health** tests the online service that Tone3000 searches go through. It is disabled while the
  test runs.
- **States**: the line under the button is one of "API health: not checked.", "API health: checking...", "API health: OK"
  or "API health: failed ({reason})".
- **Rules**: the test is hidden while the **Tone3000 Integration** feature switch is off.
