# Shell

The frame around every view: navigation, header, footer, layouts, themes, messages and app-wide keys.

## Start-up

Opening the app or the plugin window brings back the view, look and size the player left.

### First state

The window opens on Play and then takes on the saved state.

- **Shows**:
  - The active preset's chain first. The preset library, looper and MIDI mappings follow a moment later.
  - The saved view, theme, zoom and layout density, applied together with the first state from the engine.
- **States**:
  - **First run**: Play, with the Dark theme, 100% zoom and automatic layout density.
  - **No clips yet**: the demo audio controls are absent until the clip list arrives.
- **Rules**:
  - The window appears already painted in the theme's colours, never as a blank white frame.

### Start-up failure

If the UI cannot start, an error panel says so.

- **Shows**: the title **Startup failed** and the error's own text, over whatever has been drawn.
- **Rules**: the failure is also written to the app's log.

### Saved view

Where the player was is remembered and restored, so reopening returns to the same place.

- **Rules**:
  - Remembered: the main view, whether Play shows the effect panel or the setlist pads, the tab open in Tones, and the
    tabs open in Settings.
  - Remembered at compact density: whether Play shows the chain or the effect. See [Stage turns](#stage-turns).
  - Remembered: whether the control bar and the signal chain are folded away.
  - A saved view whose feature is switched off opens Play instead.
  - The defaults are Play with the effect panel, the community tab in Tones and the general tab in Settings.
- **See also**: [Folding the bars](#folding-the-bars)

## Main views

Four views share the window, one at a time: Play, Tones, Jam and Settings. Play has two parts, each with a tab.

### Navigation tabs

The header's tabs switch between Play, Tones, Jam and Perform.

- **Shows**: **PLAY**, **TONES**, **JAM** and **PERFORM**, with the current view marked.
- **Actions**:
  - **PLAY**: shows the signal chain with the effect panel under it. See [signal-chain.md](signal-chain.md) and
    [effect-panel.md](effect-panel.md).
  - **TONES**: shows Tones on the tab last used. See [tones.md](tones.md).
  - **JAM**: shows Jam. See [jam.md](jam.md).
  - **PERFORM**: shows the signal chain with the setlist pads under it. See [presets.md](presets.md#performance-pads).
    In a small window it is on the [navigation rail](#navigation-rail) or in the compact footer.
- **States**: **JAM** is hidden when the feature switches **Jam** and **Recording and Looper** are both off, or when
  the build does not include it. If Jam is showing at that moment, Play takes its place.
- **Rules**:
  - Changing view does not change the sound or stop playback.
  - The control bar stays above every view. The signal chain shows on Play only, so other views use the full height.
- **Small windows**: the tabs move to a rail on wide, short windows. See [Navigation rail](#navigation-rail).

### Settings view

Settings is a full view opened from the gear at the right of the header.

- **Opens from**:
  - The gear, tooltip **Settings**.
  - **Settings…** in the standalone app's menu on macOS (Cmd+comma).
- **Actions**:
  - **Gear** while Settings shows: closes Settings.
  - **Close**: closes Settings.
- **Rules**: closing returns to the view Settings was opened from, or to Play if Settings was the first view shown.
- **Keys**: Escape closes Settings when no dialog is open and the focus is not in a field.
- **See also**: [settings.md](settings.md)

### Effect panel or pads

The lower half of Play shows either the selected effect or the setlist pads.

- **Opens from**: **PLAY** and **PERFORM** in the header, **Play** and **Perform** on the
  [navigation rail](#navigation-rail), or **Perform** in the footer of a small window without a rail.
- **Actions**: **PLAY** shows the effect panel and **PERFORM** the pads, from any view. In the footer, **Perform**
  switches between the two.
- **States**: the one that shows is lit.
- **Rules**: the choice is remembered. Opening a composite effect for editing always brings the effect panel back.
- **See also**: [presets.md](presets.md)

### Folding the bars

On Play, the control bar and the signal chain can each be folded to a thin labelled strip to give the effect panel more room.

- **Controls**:
  - **Expand controls** / **Collapse controls**: a chevron at the control bar's left.
  - **Expand signal chain** / **Collapse signal chain**: a chevron at the chain's top left.
- **Rules**: each choice is remembered.
- **Small windows**: neither chevron shows when the chain and effect take turns, and the control bar has no chevron at
  compact density.

## Header

The bar at the top names the app and holds navigation, the docked player, the update button and Settings.

### Header contents

Items run in a fixed order across the header.

- **Shows**:
  - The title **Soundshed Guitar**, at the left.
  - The navigation tabs, in the middle.
  - The backing-track player while it is docked. See [jam.md](jam.md).
  - The update button, when there is a newer version.
  - The Settings gear, at the right.
- **States**: the title is hidden when the window's own title bar already shows it. See
  [Window title bar](#window-title-bar).
- **Small windows**: the title is hidden at compact density.

### Update button

A filled button that appears when a newer version has been found.

- **Available**: after an update check finds a newer version. It then stays for the session.
- **Shows**: **Update** and the version number, tooltip **Soundshed Guitar {version} is available**.
- **Actions**: opens the [Update dialog](#update-dialog).
- **Small windows**: the version number is left out, and on the rail only the icon shows.

### Window title bar

In the standalone app the window's title bar takes the theme's header colours.

- **Available**: standalone, where the system allows a title bar to be coloured (Windows 11).
- **Rules**:
  - The title bar takes the header's background, its text colour and the window's border colour.
  - If the text would be hard to read on that background, plain light or dark text is used instead.
  - It changes with the theme and starts in the last session's colours.
  - In a plugin, and on systems that do not allow it, the title bar is left alone and the header keeps its own title.

## Footer

The bar at the bottom holds chain history, demo audio, tools, tempo and view options, and stays under every view.

### Footer order

The footer's groups run left to right in a fixed order.

- **Shows**:
  - Chain history: undo, redo, A and B, copy.
  - Demo audio: clip, play, more.
  - Tools: **Tuner**, **MIDI**, **Rec**, **Loop**.
  - Tempo: BPM, tap, **Metronome**, **Click**.
  - View: **Theme**.
- **Rules**:
  - The looper strip, when open, sits directly above the footer over every view. See [tools.md](tools.md).
  - Tool buttons show an icon and a name in windows about 1190 wide and up, the default size included. Narrower windows
    show the icon alone.
  - Every item has a tooltip, whether or not it shows its name.
- **Small windows**: see [Compact footer](#compact-footer).

### Chain history buttons

Undo, redo and a second copy of the chain for comparison.

- **Controls**:
  - **Undo**: tooltip names the edit, such as **Undo Remove Noise Gate (Ctrl+Z)**, or **Nothing to undo (Ctrl+Z)**.
  - **Redo**: tooltip names the edit, or **Nothing to redo (Ctrl+Shift+Z)**.
  - **A** and **B**: play one of two versions of the chain. The tooltip says what each holds.
  - **Copy**: copies the version playing to the other one, such as **Copy chain A to B**, and shows
    **Chain A copied to B**.
- **States**:
  - Undo and redo are disabled when there is nothing to step to.
  - Copy is disabled while both versions are the same.
  - The whole group is dimmed when no chain is loaded.
- **See also**: [signal-chain.md](signal-chain.md)

### Footer tools

Shortcuts to the tools used while playing.

- **Controls**:

| Control | What it does | Shown |
|---|---|---|
| **Tuner** (tooltip **Open the tuner**) | Opens the tuner | Always |
| **MIDI** (tooltip **MIDI & automation**) | Opens MIDI and automation | Always |
| **Rec** (tooltip **Record riff**) | Opens the [Auto Record menu](#auto-record-menu) | Standalone, with **Recording and Looper** on |
| **Loop** (tooltip **Show or hide the looper**) | Opens or closes the looper strip. Its icon shows [the looper's state](tools.md#looper-state-on-its-button) | Standalone, with **Recording and Looper** on |

- **See also**: [tools.md](tools.md), [practice.md](practice.md)

### Auto Record menu
Auto Record keeps the last stretch of dry guitar in memory, so something can be saved after it was played.

- **Available**: standalone, with **Recording and Looper** on. A DAW has its own way of doing this, so in a plugin the
  menu is not offered, nothing is recorded or held, and the **Keep and Continue** MIDI target does nothing. The settings
  made in the standalone app are kept for it.
- **Opens from**: **Rec** in the footer. Pressing it again closes the menu.
- **Shows**, in this order:
  - **Record riff**.
  - **Auto Record**, on or off. Under it, what is held: "{m:ss} of playing held in memory", "Nothing played yet" or
    "Off: nothing is kept".
  - **Keep Last Recording**, with the length of the last performance.
  - **Keep and Continue**, with the whole bars it would save, such as "8 bars".
  - **Keep up to**: **30 seconds**, **1 minute**, **2 minutes** (default), **5 minutes** or **10 minutes**.
- **Actions**:
  - **Record riff**: opens the New Riff dialog and starts at once.
  - **Keep Last Recording**: opens the New Riff dialog on what is held. Disabled until something is held.
  - **Keep and Continue**: saves the last performance as a riff at once, [cut to whole bars](practice.md#keep-and-continue).
    Disabled when there is less than half a bar.
- **Rules**:
  - It is on by default on a computer, and off on phones and tablets.
  - While it is on, **Rec** has a ring round its dot, and its tooltip says how much is held.
  - Silence is not kept: it pauses 8 seconds after the last sound and goes on at the next note.
  - Nothing is written to disk until it is kept and saved. Turning it off, or closing the app, forgets what is held.
  - Once the last recording is saved as a riff or discarded, it is forgotten, and the next one starts empty. Anything
    played since it was kept stays.
  - A new length takes effect at once. The switch and the lengths leave the menu open; the others close it.
- **See also**: [Auto Record takes](practice.md#auto-record-takes), [Keep and Continue](practice.md#keep-and-continue)

### Footer tempo

The tempo and the metronome's most used controls.

- **Controls**:
  - **BPM**: shows the tempo, such as **120 BPM**, tooltip **Set BPM**. It opens a flyout with a number field and a
    slider, 30 to 300 in steps of 1.
  - **TAP** (**Tap tempo** when there is room): press three times or more in time to set the tempo. Standalone only.
    Tooltip **Tap in time to set the tempo**.
  - **Metronome**: opens or closes the metronome.
  - **Click**: starts or stops the metronome's click; lit while it runs.
- **States**: in a plugin the host sets the tempo, so **TAP** is not shown, and BPM and **Click** are
  disabled.
- **Small windows**: at compact density BPM opens the metronome instead of the flyout.
- **See also**: [tools.md](tools.md)

### Demo audio

A small player that feeds recorded guitar through the current chain, to hear a tone without playing.

- **Available**: when there is at least one demo clip or favourite riff.

#### Clip choice

A list of the recordings that can be played through the chain.

- **Shows**:
  - The built-in clips, by name.
  - Then every favourite riff that has a take, as a heart and its title. Its preferred take is used, or its first.
- **Rules**:
  - The choice is remembered. If the chosen recording is gone, the first in the list is used.
  - Changing the clip while one plays starts the new one at once.
  - A clip or riff started elsewhere, such as from the Riff Library, becomes the choice here.
  - Preset details has the same player and shares the choice. See [presets.md](presets.md).

#### Playback

Plays the chosen recording through the chain until it ends or is stopped.

- **Controls**:
  - **Play** / **Stop**: one button that changes with the state.
  - **Repeat**: plays the clip over and over. It is in the more menu, with a tick while it is on. Off by default.
- **States**:
  - Starting shows **Starting demo preview** or **Starting riff preview** with the title.
  - With nothing to play, **No demo audio available** is shown.
- **Rules**:
  - Repeat is taken into account when playback starts.
  - A riff always repeats until stopped.
  - Repeat is not remembered between sessions.

#### Render to WAV

Saves the chosen recording, played through the current chain, as an audio file.

- **Opens from**: the more button (tooltip **Demo audio actions**).
- **Controls**:
  - **Rate**: **Device rate** (default), **44.1 kHz**, **48 kHz**, **88.2 kHz**, **96 kHz**, **176.4 kHz** or
    **192 kHz**. Remembered.
  - **Render WAV**: asks where to save, then renders.
- **States**:
  - **Choose export location** is shown with the title while the save dialog opens.
  - **Demo audio rendered** is shown with the sample rate and file when done.
  - **Demo audio render failed** is shown with the reason. Cancelling shows nothing.
- **Rules**: the suggested file name is made from the preset's name and the clip's name.
- **Keys**: Escape closes the menu and returns to its button.
- **Small windows**: the options sheet shows **Repeat**, **Rate** and **Render WAV** as a line of their own, without the
  more button.

#### Debug state button

Writes the app's current state to a file for investigating a problem.

- **Available**: with the **Save Debug State** feature on.
- **Actions**: **Save debug state** shows **Saving debug state: Snapshot will be written to the app logs
  folder.**

## Window layouts

The shell rearranges itself for the window it has, from a phone held sideways to a large desktop display.

### Layout density

Two arrangements: full for desktop windows and compact for small windows and touch screens.

- **Controls**:
  - **Layout density**: **Auto layout** (default), **Compact** or **Full**. In Settings, and in the compact footer's
    options.
- **Rules**:
  - With a mouse, **Auto layout** chooses compact at 980 wide or less, or 620 tall or less.
  - With touch as the main pointer, it chooses compact at 1200 wide or less, or 850 tall or less.
  - Sizes are measured after the zoom, so a higher zoom reaches compact sooner.
  - It is decided again whenever the window size, the zoom or the main pointer changes.
  - The choice is remembered.

### Arrangement within compact

Compact density has two arrangements and two refinements, chosen by the window's shape.

- **Controls**:

| Arrangement | When | What it does |
|---|---|---|
| Rail | Wider than tall | Navigation runs down the left edge |
| Stack | As tall as wide, or taller | The bars stay on top |
| Split | Rail at least 520 tall, or stack at least 600 wide and 800 tall | The chain and the effect show together |
| Turns | Any smaller compact window | An effect opens over the chain, with a way back |
| Short | 500 tall or less | Dialogs and lists use sideways space |

### Changes at compact density

What compact density does to the shell, whichever arrangement applies.

- **Rules**:
  - The control bar is one line on every view, where a larger window has it so on all views but Play. Its other controls
    open in the [Controls sheet](#controls-sheet).
  - The preset's back and forward buttons move into its more menu.
  - Preset actions that do not fit move into the same menu.
  - Button names give way to icons, with tooltips.
  - The large dialogs become [pages](#dialogs-as-pages). The others fit the window: their header and footer stay put
    and the body scrolls.
  - Nothing is removed: every control still has a route.
- **Small windows**: at 540 wide or less the strip has two lines, the preset's name on the first.

### Controls sheet

Where the control bar is one line, the input, output and global effect controls open over the content.

- **Opens from**: **Controls** in the preset strip.
- **Shows**: the control bar's groups. See [control-bar.md](control-bar.md).
- **Actions**: **Controls** again, or a press outside, closes it. A press in a flyout the sheet opened counts as inside.
- **Keys**: Escape closes it when no dialog is open.

### Narrow full layout

At full density, 980 wide or less, the control bar shows either the preset or the controls.

- **Shows**: two tabs, one for the preset and one for the controls. The preset tab is chosen first.
- **Keys**: Left and Right move between the tabs.

### Stage turns

On small screens an effect opens over the chain it was picked in, with a way back.

- **Available**: compact density without split.
- **Actions**:
  - Selecting an effect in the chain: its panel takes the chain's place.
  - **Chain** (‹, tooltip **Back to the signal chain**), first in the effect's header: shows the chain again. Where the
    window is narrow it is the ‹ alone.
  - Escape, and **Play** on the rail or in the header, do the same.
  - **Perform** on the rail or in the compact footer: the pads take the same place.
- **Rules**:
  - The effect has no button of its own in the navigation: **Play** stays lit over it.
  - Selecting an effect puts the pads away.
  - Changes that did not come from the player, such as MIDI or automation, never switch the view.
  - It starts on the chain, and what was up is remembered.
  - A folded signal chain is shown open here.

### Navigation rail

A column of labelled icons down the left edge that replaces the header on wide, short windows.

- **Available**: compact density in the rail arrangement.
- **Shows**:
  - At the top: **Play**, **Tones**, **Jam** and **Perform**.
  - At the bottom: **Tuner** and **Looper**, labelled as the views are, then the update button and the Settings gear
    as icons alone.
- **Actions**: **Play** opens the signal chain and **Perform** the pads, from any view. In split, **Perform** puts the
  pads under the chain and **Play** puts the effect panel back.
- **States**: **Tuner** is lit while it is open. **Looper** is lit while its strip is open and hidden while the feature
  is off. Its icon shows [the looper's state](tools.md#looper-state-on-its-button).
- **Rules**:
  - The footer leaves out Perform, Tuner and Loop while the rail has them.
  - The backing-track player floats instead of docking.
  - In a short window every labelled button gets smaller by the same amount, so Settings stays in view and no label
    goes. The rail scrolls when that is not enough.

### Compact footer

The compact footer keeps the most used items on one line and puts the rest in an options sheet.

- **Shows**:
  - At the left: the demo clip and its play button, **Perform**, **Tuner**, then **Rec** and **Loop** (standalone only) if
    they fit. The [navigation rail](#navigation-rail) has Perform, Tuner and Loop instead where there is one.
  - At the right: BPM, **Metronome** and **Click** if they fit, then **OPTIONS**.
- **Rules**:
  - When room runs out, the clip list narrows first. Then items leave in this order: Click, Metronome, BPM, Loop, Rec.
  - Chain history is always in the options sheet.
  - Items do not move while the sheet is open.

### Options sheet

The footer controls that do not fit, as labelled rows above the footer.

- **Available**: compact density, and full density at 680 wide or less.
- **Opens from**: **OPTIONS** at the right of the footer (tooltip **More footer controls**).
- **Shows**:
  - **Chain**: undo, redo, A and B, copy.
  - **Demo audio**: **Repeat**, **Rate** and **Render WAV**.
  - **MIDI**, and **Rec** and **Loop** (standalone only) when neither the bar nor the navigation has them.
  - **Tap tempo** (standalone only) and **Metronome**, when BPM is not on the bar or cannot be pressed: BPM opens them.
  - **Theme**.
  - **Layout**: the [Layout density](#layout-density) choice, at compact density only.
- **Rules**:
  - It never repeats what the bar or the navigation already shows, so it has no **Tuner** or **Perform**.
  - It stays open while its controls are used, including the theme flyout.
  - A press outside or **OPTIONS** again closes it.
  - At full density the chain history stays on the bar.
- **Keys**: Escape closes it and returns to **OPTIONS**, unless a dialog is open.

### Touch sizing

Controls are easier to hit when touch is the main pointer, at either density.

- **Rules**:
  - Every control's touch area is 44 by 44 where there is room and never under 40. Areas do not overlap.
  - Buttons that appear on hover with a mouse show on the selected item instead.
  - The layout keeps clear of screen cut-outs, rounded corners and system bars.
  - The app cannot be pinched or double-tapped to zoom. Zoom is set in the theme flyout.

### Growing with the window

In a large window the signal chain and the effect panel are drawn larger, to fill the space and be read from further
away. In one a little smaller than the default, the chain is slightly smaller.

- **Available**: full density. Both have their own size in a window of 1200 by 850.
- **Rules**:
  - The size follows whichever of the width and the height has less room.
  - Both grow by the same amount, up to one limit the player sets in [settings.md](settings.md): 1.3 times unless
    changed, and never more than twice. Without the limit it would be about 1.35 times at 1920 by 1080 and 1.9 times at
    2560 by 1440.
  - In a smaller window the signal chain goes down to 0.85 times, until compact density takes over. The text on its
    tiles then keeps its size. The effect panel is never drawn under its own size.
  - The bars, the footer and the other views keep their size.
  - An effect panel that would then need scrolling is drawn at the largest size that fits, and never smaller than its own.
  - It comes on top of the zoom chosen in the theme flyout.

### Smallest text

Text needed to operate something is never drawn too small to read.

- **Rules**:
  - The name and value of a control are at least 11 in size, badges and units at least 10. This holds for every theme and
    density, with a mouse or touch.
  - In a dialog, a flyout or a popover no text is smaller than 11.
  - In a custom layout drawn small, text is held to the same size, but to no more than 1.6 times the size the layout
    gives it. The saved layout does not change.

### Window size

The window can be resized freely within limits, and its size is remembered.

- **Rules**:
  - The smallest size is 640 by 400.
  - **Standalone**: opens at 1200 by 900 the first time, then at the last size, centred on the screen. A maximised
    window reopens maximised.
  - **Plugin**: the size is saved with the project, per plugin instance. A new instance opens at up to 1600 by 1100, but
    no more than four fifths of the screen.
  - On phones and tablets the app always fills the screen, and turns with the device unless its rotation is locked.

## Appearance

Themes, zoom, the choice of UI and a background picture change how the app looks, never how it sounds.

### Theme flyout

One flyout holds the zoom, every theme as a picture, and the choice of UI.

- **Opens from**: **Theme** in the footer (tooltip **Theme and zoom**).
- **Shows**:
  - The title **Theme** with the **Zoom** list beside it.
  - A tile per theme, with a picture of the app and the theme's name. The current one is marked.
  - **App UI**, where there is a choice.
- **Actions**: a tile applies its theme at once. The flyout stays open so themes can be tried one after another.
- **Rules**:
  - It opens on the side of the button with more room and scrolls if it does not fit.
  - **Theme** again or a press outside closes it.
- **Keys**:
  - Left and Right move by a tile, Up and Down by a row, Home and End to the first and last.
  - Escape closes the flyout and returns to its button. The options sheet behind it stays open.
  - Opened from the keyboard, it starts on the current theme.

### Themes

Eight themes, each a complete set of colours, surfaces and control faces.

- **Controls**:

| Theme | Kind | Look |
|---|---|---|
| **Light** | Light | Clean and plain |
| **Dark** (default) | Dark | Plain, low brightness |
| **Vintage** | Dark | Warm browns and amber |
| **Stage** | Dark | Charcoal with amber, the effect on a lit stage |
| **Eleven** | Dark | High-gain amp head with a grille and red-ringed knobs |
| **Studio** | Light | Current studio hardware, moulded and soft-lit |
| **Studio 2003** | Light | Worn steel and brushed metal hardware |
| **Studio 1973** | Dark | Wood-panelled control room with amber lamps and needle meters |

- **Rules**:
  - The theme is remembered. An unknown saved theme becomes **Dark**.
  - Themes change looks only. Controls, layout and behaviour are the same in all of them.

### Zoom

Scales the whole UI, text and controls alike.

- **Controls**: **Zoom**: 75%, 90%, 100% (default), 110%, 125%, 135%, 150%, 175% or 200%.
- **Rules**:
  - It applies at once and is remembered.
  - A zoom saved elsewhere between 50% and 200% is honoured. The list shows the nearest entry.
  - A higher zoom leaves less room, so it can bring in the compact layout.

### App UI choice

Chooses between the native UI, the default, and the standard UI.

- **Available**: where the app was built with both.
- **Shows**: a line of help under the choice that says what the native UI gains.
- **Controls**: **App UI**: **Standard**, or **Native (Nano)** (default).
- **Rules**:
  - Remembered. Every setting, preset and view is shared by both.
  - The standalone app changes over at once.
  - A plugin changes when its window is next opened, for every instance.
  - Until the player chooses, a computer that cannot run the native UI opens the standard one.
- **Keys**: Left and Right move between the two.

### Effect panel background

The player's own picture can stand behind the effect panel under any theme.

- **Rules**:
  - It replaces the theme's own backdrop on Play. Nothing else changes.
  - A fade from 0% to 90% (30% by default) veils it toward black in dark themes and white in light ones, so text stays
    readable.
  - Every instance shows the same picture, and it is remembered.
- **See also**: [settings.md](settings.md), where it is chosen

### Motion

Lights and meters move with the sound; changes of view are immediate.

- **Rules**:
  - The chain's cables light up as signal passes. See [signal-chain.md](signal-chain.md).
  - Transitions between views are off unless **Transition animations** is offered and on in [settings.md](settings.md).
  - The system's request for reduced motion is honoured for decorative movement.
  - Meters and moving displays stop while the window is hidden.

## Messages and dialogs

The app tells the player what happened with a brief notification and asks before doing anything that loses work.

### Notifications

A short line of text above the footer that reports an outcome.

- **Shows**: one message, with a detail after a colon where there is one, such as **Drop handling failed: {reason}**.
- **Rules**:
  - It shows for 4 seconds. A new message replaces the one showing.
  - There is no colour or icon for success or failure, so the wording must say which it is.
  - An empty message is never shown.
  - It takes no focus, needs no answer and is announced politely to a screen reader.

### Message box

A dialog that states something and waits for **OK**.

- **Shows**: the title **Notice** unless the message has its own, the text and **OK**.
- **Rules**: a message that arrives while a question is open waits for the answer.
- **Keys**: Enter or Escape closes it.

### Confirmation

A dialog that asks before an action that cannot be undone.

- **Shows**: a title, the question, **Cancel** and a button that names the action, such as **Delete**, **Replace** or
  **Import**. Never **OK**.
- **Rules**:
  - What is deleted for good asks `Delete "{name}"? This cannot be undone.`
  - A button that takes away or writes over something is in the danger colour; any other is in the main colour.
  - **Cancel** is plain, here and in every other dialog.
  - **Cancel** has the focus, so a stray Enter never deletes anything.
  - The close button and a press outside the dialog count as **Cancel**.
  - A second question replaces the first, which counts as cancelled.
- **Keys**: Escape cancels.

### Save question

Asked wherever going on would lose work that has not been saved: a preset, a composite, a blend, a layout, a take or a
loop.

- **Shows**: **Unsaved changes**, what would be lost, **Cancel**, **Don't save** and **Save**.
- **Actions**:
  - **Save** saves the work, then goes on. When it cannot be saved, nothing is lost and the work stays open.
  - **Don't save** goes on without it.
  - **Cancel** stays.
- **Rules**:
  - **Save** has the focus, as the answer that loses nothing.
  - The close button and a press outside the dialog count as **Cancel**.
- **Keys**: Escape cancels.

### Text prompt

A dialog that asks for a name or other text.

- **Shows**: the title **Enter a value** unless it has its own, the question, a field with the current text selected,
  **Cancel** and **OK**, or a button that names the action, such as **Rename** or **Save**.
- **States**: **Nothing typed**: the main button is disabled, where a name is required.
- **Rules**: longer texts use a field with several lines.
- **Keys**: Enter accepts, except in a field with several lines, where it starts a new line. Escape cancels.

### Dialog behaviour

Rules every dialog follows, from a simple question to a full editor.

- **Rules**:
  - The page behind cannot be used until the dialog closes.
  - Every dialog has a close button at its top right.
  - An editor that asks about unsaved changes does so whichever way it is closed.
  - A dialog that is in the middle of work it cannot abandon stays open.
  - A dialog that opens takes the keyboard focus: its first field where it has one to fill in, or else the dialog
    itself.
  - When it closes, the focus goes back to what opened it.
  - On a phone every dialog and menu stays clear of the status bar, the navigation buttons and a camera in the screen.
    Only the shade behind a dialog reaches the edges.
  - What doesn't fit scrolls, wherever in the dialog a finger lands. A part that scrolls sideways, such as the signal
    chain in a preset's details, takes only sideways swipes.
- **Keys**:
  - Tab moves among the dialog's controls and does not leave it.
  - Escape does what the close button does.

### Dialogs as pages

At compact density a large dialog would cover nearly all of the view under it, so it is a page in the main area instead.
At full density each is a dialog as usual.

- **Shows**:
  - Between the preset strip and the footer: preset details (the user's own and Community's), a Community pack, Global EQ,
    MIDI & Automation, choosing a model or an IR, the blend editor, **Add models** to a blend, **Publish Preset** and the
    pack editor.
  - In the preset strip's and the footer's place too, for its height: the layout designer, the composite editor and the
    custom effect designer. Only the navigation stays.
  - Everything else stays a dialog: questions, messages, short forms such as **Save Preset**, the metronome and riff
    recording.
- **Actions**:
  - **×** and Escape go back to what was there before, one page at a time.
  - Any button of the navigation closes them all and goes there, the current view's own button included. The Looper button
    only shows or hides its strip.
- **Rules**:
  - It fills the area to its edges, with no shade, border or rounded corners, under one line with its title, its own
    controls and ×. There is no second **Close** button at its foot.
  - The view it was opened from stays lit in the navigation, and comes back as it was left, scrolled to the same place.
  - An editor with unsaved changes asks whichever way it is left. An answer that lets it go carries on to the view that was
    chosen; **Cancel** stays.
  - The preset strip and the footer work as ever. What they open lies over the page, and closing that shows the page again.
  - Nothing under the page can be pressed or reached by Tab.
  - Resizing between compact and full turns it into the dialog and back, with all that was typed.
  - The preset strip can load another preset while a page is open. Choosing a model or an IR then closes and puts nothing
    back, and **Publish Preset** still publishes the preset it was opened for.
- **Small windows**: on a phone on its side, a page's tabs or its buttons move up beside its title, so what it lists keeps
  the height. A form has two columns, and the layout designer has its panel beside the canvas.

### Errors

Where a problem is reported depends on what failed.

- **Rules**:
  - A failed action shows a notification with the reason, or **An error occurred** when there is none.
  - A field that is not filled in properly is reported beside it or in a notification, and the dialog stays open.
  - A list that cannot load shows the reason in its own place. See [common-controls.md](common-controls.md).
  - A missing or broken model, IR or plugin is marked on the effect that needs it. See
    [effect-panel.md](effect-panel.md).
  - If a preset fails to load, the previous one stays and the loading sign goes away.
  - Being offline affects only the views that need the network. Each says so itself.

## App-wide keys

Keys that work in every view, and the order in which they are given out.

### Shortcut list

The shortcuts the shell itself handles.

- **Rules**: undo and redo do nothing while a dialog is open or a field has the focus. The layout designer has its own
  undo on the same keys.
- **Keys**:

| Key | What it does |
|---|---|
| Ctrl/Cmd+Z | Undo the last chain edit |
| Ctrl/Cmd+Shift+Z or Ctrl/Cmd+Y | Redo |
| Escape | Close the front-most thing |
| Cmd+comma | Open Settings (standalone, macOS) |
| Any mapped key | Trigger its mapping |

- **See also**: [signal-chain.md](signal-chain.md) and [presets.md](presets.md) for keys that need a view or a selection

### Escape order

One press of Escape closes one thing, the nearest first.

- **Rules**:
  - First an open question or message, which nothing else can overtake.
  - Then an open menu, list or flyout. One that is open over a dialog closes alone, and the dialog stays.
  - Then an edit in progress in a field, which goes back to its old value.
  - Then the front-most dialog, exactly as its close button would, so unsaved work is still asked about. A
    dialog that is learning a MIDI control or a key stops that first, and stays open.
  - Then the options sheet or the controls sheet. Over a [page](#dialogs-as-pages) these close first.
  - Then Settings.
  - A riff recording is never ended by Escape without a question.

### Mapped keys

Computer keys mapped to actions work wherever the app has the focus.

- **Rules**:
  - Keys typed into a field are never taken.
  - Space, and any key held with Ctrl, Cmd or Alt, is never taken.
  - A key with no mapping keeps its ordinary use.
  - While the app is learning a key, that key goes to the mapping alone.
- **See also**: [tools.md](tools.md)

### Space bar

Space does what the focused item suggests and otherwise belongs to the host.

- **Rules**:
  - On the chain it bypasses the selected effect. See [signal-chain.md](signal-chain.md).
  - With the metronome open it taps the tempo. See [tools.md](tools.md).
  - On a button it presses the button.
  - Anywhere else it is left alone, so a plugin's host can use it to play and stop.

## Files dropped on the window

Files from outside can be dropped anywhere on the window to import them.

### Whole-window drop

The window accepts preset packs, models, IRs and audio.

- **Shows**: while files are over the window, places that take them, such as model slots and the Riff Library, are
  outlined.
- **Actions**:
  - The files are offered first as preset packs, then as models and IRs, then as riff audio. The first that fits takes
    them.
- **States**: a failure shows **Drop handling failed** and the reason. Files nothing accepts are ignored.
- **Rules**: an area that takes files itself, such as a model slot, gets them before the window does.
- **See also**: [presets.md](presets.md), [resources.md](resources.md), [practice.md](practice.md)

## Updates

The app can tell the player when a newer version is out; it never installs one by itself.

### Update check

A quiet check shortly after start-up.

- **Available**: when it is switched on in [settings.md](settings.md), as it is by default.
- **States**:
  - **Newer version**: a notification says **Update Available: Version {version} is available.** The header gains its
    update button and Settings a banner.
  - **Up to date** or **failed**: nothing is shown.
- **Rules**: it runs once per session, a few seconds after start-up.

### Update dialog

Says what is new and leads to the download.

- **Opens from**: the header's update button.
- **Shows**:
  - The title **Update available**.
  - Both versions: **Soundshed Guitar {new} is available. You are running {current}.** An unknown current version reads
    **an older version**.
  - The release notes, with headings, lists, links and pictures, or **No release notes provided.**
- **Controls**:
  - **Later**: closes the dialog. The header button stays.
  - **Download**: opens the download page in the system's browser and closes the dialog. Hidden when there is no page.
- **Keys**: Escape closes it, as does a press outside.

## Standalone and plugin

The same UI runs on its own and inside a host, with a few differences.

### Differences by host

What changes in the shell between the standalone app and the plugin.

- **Controls**:

| Item | Standalone | Plugin |
|---|---|---|
| Tempo and click | Set in the app | Follow the host |
| Looper | Available with its feature on | Not available |
| Audio and MIDI devices | Chosen in Settings | Chosen in the host |
| Window title bar | Takes the theme's colours where possible | Belongs to the host |
| Window size | Remembered for the app | Remembered in the project |
| App UI choice | Applies at once | Applies when the window next opens |

- **Rules**:
  - Several plugin instances and the app can run together. Shared choices, such as theme, favourites and settings, are
    the same in all of them.
  - Closing the plugin window does not stop its sound.
- **See also**: [control-bar.md](control-bar.md) for input choices, [settings.md](settings.md)

## Language and links

Text can be shown in another language, and web links leave the app.

### Language

All text comes from one language at a time.

- **Available**: the choice shows in [settings.md](settings.md) when there is more than one language.
- **Rules**:
  - English is the default. Text with no translation yet shows in English.
  - A new language applies the next time the app starts.
  - Names that players or makers gave, such as presets, models and tags, are never translated.

### External links

Links to web pages open in the system's browser.

- **Rules**:
  - The app itself never navigates away to a web page.
  - Only ordinary web links are opened. Anything else in shared text is shown as text.

## Accessibility

Rules that hold in every view, so the whole app can be used by keyboard and read aloud.

### Keyboard access

Everything that can be pressed can be reached and pressed from the keyboard.

- **Rules**:
  - Tab moves through controls in reading order. The focused control has a clear outline.
  - Arrow keys move among theme tiles and the App UI choices.
  - Enter and Space press the focused control.
  - A flyout opened from the keyboard takes the focus and gives it back when it closes.

### Names and states

Every control says what it is and what state it is in.

- **Rules**:
  - A button that shows only an icon has a name and a tooltip.
  - Switches, tabs and lit buttons report whether they are on.
  - Sliders and knobs report their value as the player sees it, with its unit.
