# Common controls

Controls, displays and patterns used in several places. Other documents link here instead of repeating them.

## Knob

The main control for an effect setting or level: a round control turned by dragging up and down.

### Knob display

A knob shows a name, a pointer or lit arc, and its value.

- **Shows**:
  - The setting's name.
  - The position, across three quarters of a turn.
  - The value with its unit, in the setting's [Value formats](#value-formats).
- **States**:
  - It follows MIDI, automation and other windows as they move it.
  - A disabled knob is dimmed and does not move.
- **Rules**:
  - Themes and custom layouts may give the knob another face. Its behaviour stays the same.
  - A setting with a few named choices can also be a knob. It then stops at each choice and shows its name.
- **See also**: [effect-panel.md](effect-panel.md) for how settings are grouped

### Turning a knob

A knob is turned by drag, wheel or keys, and heard as it moves.

- **Actions**:
  - **Drag up or down**: raises or lowers the value. Moving sideways does nothing.
  - **Double-press the knob**: returns to the setting's default.
  - **Double-press the value**: types an exact value. See [Typed values](#typed-values).
  - **Wheel over the knob**: one step for each notch.
  - **Right-click or long press**: opens the MIDI Learn menu, where the setting can be mapped. See
    [tools.md](tools.md).
- **Rules**:
  - The change is heard during the drag. The whole drag is one undo step.
  - The drag continues when the pointer leaves the knob, and the value stops at each end of the range.
  - There is no fine-drag key. Exact values are typed or reached by steps.
  - Dragging a knob on a touch screen never scrolls the page.
- **Keys**:

| Key | What it does |
|---|---|
| Up or Right | One step up |
| Down or Left | One step down |
| Page Up, Page Down | Ten steps up or down |
| Home, End | Lowest or highest value |
| Enter | Types a value |

### Step sizes

How far one wheel notch or key press moves a knob or slider.

- **Rules**:
  - A setting may declare its own step.
  - Otherwise a step is 0.01 for a range up to 2, 0.1 for a range up to 24, and one hundredth of the range, or 1 if that
    is more, above that.
  - A setting that moves by ratio takes one hundredth of its travel for each step. See [Travel](#travel).

### Travel

How the turn of a knob is spread over its range.

- **Rules**:
  - Most settings are even: equal turns give equal changes.
  - Settings that the ear hears by ratio, such as frequency and time, move by ratio: equal turns multiply the value
    equally, so low values get as much of the turn as high ones.
  - A knob, a slider in a custom layout, a MIDI controller and host automation all agree on where the middle is.
  - A range that includes zero or negative values is always even.

### Wheel adjustment

The mouse wheel over a control changes its value unless the player turns this off.

- **Rules**:
  - On by default. The choice is **Mouse wheel adjusts controls** in [settings.md](settings.md).
  - Off, the wheel scrolls the page as usual, whatever is under it.
  - The wheel does nothing to a control while it is being dragged.
  - A control moved by the wheel takes the focus.

## Slider

A straight control for a value along a line, used for levels, tempo and mix settings.

### Slider behaviour

A slider is dragged along its track, or stepped by wheel and keys.

- **Actions**:
  - **Drag** or **press the track**: moves to that place.
  - **Wheel over the slider**: one step for each notch, up for more. See [Step sizes](#step-sizes).
- **States**: a disabled slider is dimmed and ignores the wheel, so the page scrolls.
- **Rules**: it shows its value beside it where the number matters.
- **Keys**: arrow keys move a step. Home and End go to the ends.

### Resize handle

A bar between two areas that changes how they share the window.

- **Shows**: a grip that brightens when pointed at or focused.
- **Actions**:
  - **Drag**: resizes, or for the signal chain switches between its small and full views.
  - **Double-press**: returns to the usual size.
- **Rules**:
  - The size chosen is remembered.
  - A drag the system interrupts goes back to the size it started from.
  - The handle is taller on touch.
- **Keys**: Up and Left make the area smaller, Down and Right larger.
- **See also**: [signal-chain.md](signal-chain.md)

## Toggle

A control with two states, on or off.

### Toggle switch

A switch that says which state it is in.

- **Shows**: **On** or **Off**, or two names where that is clearer, such as Independent and Linked.
- **Actions**: a press changes it at once.
- **Rules**: when a toggle switches off other controls, they are dimmed or hidden while it is off.
- **Keys**: Space or Enter changes it.

### Lit button

A button that stays lit while the thing it controls is on or showing.

- **Rules**:
  - Used for tools, such as the looper, and for features, such as repeat.
  - Pressing a lit button turns the thing off or closes it.
  - Its state is read aloud with its name.

### Choice row

A row of buttons of which exactly one is on.

- **Rules**:
  - Used for a handful of choices that should all be visible.
  - A press chooses at once.

## Picker

A list that opens to choose one of many.

### Simple list

A closed box that shows the current choice and opens a plain list.

- **Actions**: a press opens the list. Choosing an entry applies it and closes the list.
- **Rules**: long lists scroll and open on the current choice.
- **Keys**: Up and Down move, Enter chooses, Escape closes and changes nothing.

### Rich picker

A searchable flyout with pictures and groups, for settings with a great many choices.

- **Opens from**: a trigger that shows the current choice's picture, name and group. Its tooltip gives the detail.
- **Shows**:
  - The setting's name.
  - A search field: **Search {count} choices**.
  - Group tiles with pictures and counts, **All** first, when there is more than one group.
  - The choices, under headings, with a picture, name and line of detail. The current one is ticked.
- **Actions**: choosing closes the flyout, applies the choice and returns the focus to the trigger.
- **States**: **Nothing matches** when the search finds nothing.
- **Rules**:
  - It opens on the current choice's group with that choice in view, and the search field ready to type in.
  - The search needs every word to match the name, heading or group. Group counts follow it.
  - It opens above the trigger when there is more room there.
  - A press outside or on the trigger closes it and changes nothing.
- **Keys**:
  - Down from the search goes to the first choice. Up from the first choice goes back.
  - Enter in the search takes the first match.
  - Home and End go to the first and last choice. Escape closes.

## Typed values

Any knob's exact value can be typed, and every value is shown in a form that suits it.

### Value entry

A number field that replaces the value for as long as it is edited.

- **Opens from**: a double-press on the value, or Enter on a focused knob.
- **Shows**: the current value, selected and ready to replace.
- **Actions**: typing is heard as it goes.
- **States**: text that is not a number changes nothing.
- **Rules**:
  - A value outside the range becomes the nearest one inside it.
  - Leaving the field keeps the value.
- **Keys**: Enter keeps the value. Escape puts the old one back.

### Value formats

How each kind of value is written.

- **Controls**:

| Kind | Written as |
|---|---|
| On or off | **On**, **Off** |
| Named choice | The choice's name |
| Whole number | The number and its unit |
| Value set by ratio | About three figures, such as 1.25, 40.0 or 640 |
| Frequency of 1000 Hz or more, set by ratio | In kHz: 1.00kHz, 12.5kHz |
| Pan | **C** in the centre, otherwise **L40** or **R40** |
| Mix of A and B | The two shares, such as **70/30**, or **A** or **B** alone |
| Gain in an EQ | Signed, one decimal: **+1.5 dB** |
| Anything else | Two decimals and the unit |

- **Rules**:
  - A value with no natural unit shows the number alone.
  - A value that rounds to zero never shows a minus sign.
  - Settings in flyouts use fewer decimals the wider their range: two up to 2, one up to 60, none above.

### Follow-on ranges

Some settings limit others, and the limited control follows.

- **Rules**: when a range changes, the control redraws to the new ends. A value now outside moves to the nearest end.

## Menus

Short lists of actions or choices that open from a button or at the pointer.

### Popup menu

A menu hung from its button.

- **Shows**: entries, which may have a tick, a quiet note at the right such as a count, or a separating line. Actions
  that delete are marked as dangerous. Entries that cannot be used now are dimmed.
- **Rules**:
  - It opens under its button, or above when there is no room, and stays inside the window.
  - Choosing closes it. A menu for ticking several entries stays open.
  - It closes on a press outside, a scroll of the page behind, a change of window size, when the window loses the focus,
    or when its button is pressed again.
  - Only one menu is open at a time.
  - Entries are in groups, with a line between them. There is never a line above the first entry or below the last.
- **Keys**:
  - The focus starts on the ticked entry, or the first.
  - Up and Down move and wrap round. Home and End go to the ends.
  - Enter chooses. Escape or Tab closes, and the focus returns to the button.

### Context menu

The actions for one item, opened at the item.

- **Opens from**:
  - **Mouse**: right-click.
  - **Touch**: hold still for half a second. Moving first scrolls or drags instead.
- **Rules**:
  - Lifting the finger after the menu opens does not press the item or an entry.

### Tooltips

A name or explanation shown when the pointer rests on a control.

- **Rules**:
  - Every control has one, except a button, tab or list row whose own text already says it all.
  - Every item in the footer has one. Where the item shows its name, the tooltip says what it does.
  - A button that shows only an icon has one with its name.
  - A switch, slider, list or field has one with its name, also when its caption is beside it.
  - A knob's gives its name and how to turn and reset it. The value under a knob says it can be typed.
  - A shortcut is given in brackets after the name.
  - Text cut short by lack of room is given in full.

## Drag and drop

Moving an item by dragging it, inside the app or from the system.

### Dragging items

Picks up an item, such as an effect or a preset, and drops it on a target.

- **Actions**: press the item, move, and release over a target.
- **States**: a preview follows the pointer. The target under it is marked, along with where the item will land.
- **Rules**:
  - The drag starts after a small movement, so an ordinary press still selects.
  - A drag that ends never also counts as a press.
  - Released elsewhere, nothing changes.
  - A list scrolls by itself when the pointer nears its top or bottom edge.
  - A drag the system interrupts changes nothing.
- **Small windows**: on touch, in lists that scroll, rest a finger on the item for a quarter of a second first. The item
  lifts, with a short buzz where the device can. Moving sooner scrolls.

### File targets

Places that take files dragged from the system.

- **States**: each target is marked while files are over the window or over the target.
- **Rules**:
  - A target takes only the file types it can use.
  - A target under the pointer takes the files before the window does. See [shell.md](shell.md).

## Meters

Displays of signal level beside an effect, an input or an output.

### Level meter

A ladder of lights with a number.

- **Shows**:
  - Eight lights, at -3, -6, -9, -12, -18, -24, -36 and -48 dBFS.
  - A mark at the highest recent light.
  - The highest recent level as a whole number, such as **-12 dB**.
- **States**: silence, or anything at -60 dBFS or below, reads **-∞ dB**.
- **Rules**: the mark and the number hold for 2 seconds before they fall.

### Needle meter

The Studio 1973 theme shows the same levels on a needle meter.

- **Available**: in the Studio 1973 theme.
- **Shows**: a needle over a VU scale and a red dot at the recent peak.
- **Rules**:
  - 0 VU is -18 dBFS. The needle stops at +3 VU.
  - The needle shows the average level and moves at the pace of a real VU meter, about 0.3 seconds.
  - The dot falls slowly after a peak.

## Status readouts

A set of small tiles with measured figures, chosen by the player.

### Figure tiles

Each tile is one figure with its name and value.

- **Actions**:
  - **×** on a tile removes it. It shows while the tile is pointed at or has the focus, and always on touch.
  - **+** (**Add a figure**) lists the figures not shown, under **Levels**, **Loudness** and **DSP**. The chosen one
    goes to the end.
- **States**:
  - A dash shows when there is no value, such as for a bypassed effect.
  - A level or loudness at or under -120 dB reads **-∞**, and headroom then shows a dash.
  - **+** is hidden when every figure shows.
- **Rules**:
  - There are two readouts: one for the selected effect and one for the output. Each remembers its own figures.
  - Averages change at most twice a second, so they can be read.
  - Each tile's tooltip says what the figure means.
- **Keys**: Escape closes the list and returns to **+**.
- **See also**: [effect-panel.md](effect-panel.md), [control-bar.md](control-bar.md)

### Available figures

The figures each readout can show.

- **Controls**:

| Figure | What it is | Written as | Effect | Output |
|---|---|---|---|---|
| **Peak avg** | Average peak level | x.x dBFS | Default | Default |
| **RMS avg** | Average RMS level | x.x dBFS | Default | Default |
| **Headroom avg** | Room left below 0 dBFS | x.x dB | Yes | Yes |
| **Momentary** | Loudness of the last 0.4 seconds | x.x LUFS | Yes | Yes |
| **Short-term** | Loudness of the last 3 seconds | x.x LUFS | Yes | Yes |
| **Integrated** | Loudness since the readout opened | x.x LUFS | Yes | Yes |
| **DSP load avg** | Processing time as a share of what is available | x.x% | No | Default |
| **Load peak** | The heaviest moment of the last 10 seconds | x.x% | No | Default |
| **Processing avg** | Processing time | x.x μs (y.y%) | Default | Yes |
| **Latency** | Delay added, in samples and milliseconds | N smp (ms) | Default | Default |

- **Rules**:
  - The output readout starts in this order: DSP load, load peak, latency, peak, RMS.
  - An effect with no delay shows a dash for latency. The output shows zero.
  - Loudness is measured only while a loudness figure shows. The tooltip of **Integrated** says how long it has run.

## EQ panel

An equaliser of four, six or eight bands with knobs and a curve that can be dragged, the same wherever an EQ
appears.

### EQ bands

Four bands, each with gain, frequency and width, and up to four more.

- **Controls**:

| Band | Gain | Frequency | Q | Shape |
|---|---|---|---|---|
| **Low** | -12 to +12 dB, 0 | 20 to 500 Hz, 100 | 0.1 to 10, 0.707 | **Shelf** (default), **Bell** or **Low Cut** |
| **Low Mid** | -12 to +12 dB, 0 | 100 to 2000 Hz, 400 | 0.1 to 10, 1 | Bell |
| **High Mid** | -12 to +12 dB, 0 | 500 to 8000 Hz, 2000 | 0.1 to 10, 1 | Bell |
| **High** | -12 to +12 dB, 0 | 2000 to 16000 Hz, 8000 | 0.1 to 10, 0.707 | **Shelf** (default), **Bell** or **High Cut** |
| **Band 5** to **Band 8** | -12 to +12 dB, 0 | 20 to 20000 Hz; 200, 1000, 4000 and 12000 | 0.1 to 10, 1 | **Bell** (default), **Low Shelf**, **High Shelf**, **Low Cut**, **High Cut** or **Notch** |

  - **Shape**: a button with the shape's curve and name, which opens a flyout of the shapes the band can have.
  - **Bands**: a dropdown with **4** (default), **6** or **8**. The backing-track EQ always has four.

- **Rules**:
  - Frequency and Q move by ratio. See [Travel](#travel).
  - With four bands every band's knobs show. With six or eight, one band's show, and a row of buttons, one for each
    band and marked in its colour, picks which. Pressing a band's handle on the curve picks it too.
  - A cut and a notch have no gain, so that knob is not there.
  - A band that is taken away stops sounding and keeps its settings for when it comes back.
  - Some places add a switch that reads **On** or **Off**, which dims the bands while off, and a **Reset** that returns
    every band to its defaults and keeps the number of bands.
- **See also**: [control-bar.md](control-bar.md) for the global EQ, [practice.md](practice.md) for the backing-track EQ

### EQ curve

A plot of the combined effect of the bands, with a handle for each.

- **Shows**:
  - Frequency from 20 Hz to 20 kHz across, and gain from -18 to +18 dB up.
  - The combined curve, with each band's share shaded in its own colour.
  - A round handle for each band.
  - Once a band is tapped, a ring round its handle and a square handle on either side for its width. Only one band has
    these at a time, and none has the square handles before one is tapped.
- **Actions**:
  - **Tap a round handle**: picks that band, and shows its square handles in place of any other band's.
    A tap changes nothing in the sound or the preset.
  - **Drag a round handle**: sideways for frequency, up and down for gain. A cut or a notch stays on 0 dB.
  - **Drag a square handle**: sideways for Q.
  - **Double-press a round handle**: returns the band to its defaults.
- **States**: pointing at or dragging a handle shows its values, such as **Low: 100 Hz +1.5 dB** or **Q: 0.7**.
- **Rules**:
  - Gain moves in steps of 0.1 dB and catches on 0. Frequency moves in whole hertz, Q in steps of 0.1.
  - The knobs and the curve always agree.
  - An EQ dialog and an EQ effect show the same curve.
- **Keys**: the curve has none; the knobs do the same job.
- **Small windows**: handles are easier to grab on touch. On short screens the curve shrinks so the bands fit in a row.

### Spectrum backdrop

The live sound behind the curve, to show where to cut or boost.

- **Available**: on effects and the global EQ, not on the backing-track EQ.
- **Rules**:
  - It shows the sound going into the EQ, before its own changes.
  - It has its own height scale and does not match the gain lines.
  - Only the EQ opened last shows it. It fades when the sound stops.

### Response plot

The same plot without handles, for effects whose sound is a fixed curve.

- **Rules**:
  - Used by the cabinet effects, and by the graphic EQ, whose ten bands line up with their sliders.
  - A dashed second curve can show what to compare with.
- **See also**: [effect-panel.md](effect-panel.md)

### Multi-band plot

A plot for effects that split the sound into bands, shared by the multi-band compressor and distortion.

- **Shows**:
  - The sound going in, shaded, and the sound coming out, as a line.
  - Four bands divided by three crossover lines, each with its frequency.
  - How much each band is turned up or down, as a bar from the top with its figure.
  - Each band's level, with a mark at its threshold where it has one.
- **Actions**: **Drag a crossover line** sideways to move it.
- **States**: a band that is off reads **(Off)** and is dimmed. When one band is soloed, the rest are shaded.
- **Rules**:
  - Crossover lines start at 200, 800 and 3000 Hz. Their ranges are 40 to 1000, 150 to 5000 and 600 to 12000 Hz.
  - Two lines stay at least a third of an octave apart. One never pushes another.
- **See also**: [effect-panel.md](effect-panel.md)

## Waveform range

A waveform on which part of a recording is chosen with two handles.

### Waveform display

The recording drawn from left to right.

- **Shows**:
  - The waveform, in two lanes for a stereo recording where the place needs it.
  - The start and end handles with the part between them.
  - The place now playing, and a cue mark where there is one.
- **States**:
  - A line of text stands in when there is no recording.
  - While recording, the wave grows in another colour.
  - Dashed handles mean the range has been changed but not applied yet.
- **Rules**: for a loop the chosen part is tinted. For a trim the parts to be cut are shaded.
- **See also**: [practice.md](practice.md), [tools.md](tools.md)

### Choosing a range

The handles are dragged, swept anew or nudged from the keyboard.

- **Actions**:
  - **Drag a handle**: moves that end.
  - **Press elsewhere and drag**: sweeps a new range, where the place allows it.
  - **Press without moving**: plays from there, where the place allows it.
- **Rules**:
  - Handles can cross. The one being dragged then becomes the other end.
  - A range has a shortest length. Reaching it moves only the handle being dragged.
  - The change applies on release, or a moment after the last key.
  - A drag the system interrupts applies nothing.
- **Keys**:

| Key | What it does |
|---|---|
| Left, Right | Nudges the selected handle a small step |
| Shift+Left, Shift+Right | Nudges it a large step |
| Up, Down | Selects the other handle |
| Home, End | Moves the selected handle to the start or end |

## Tags

Short words on presets, models, IRs and riffs, used to describe and to filter.

### Tag chips

Each tag is a small button.

- **Actions**:
  - When editing an item, a press adds or removes the tag.
  - On an item in a list, where tags can be pressed, a press filters the list by the tag.
- **States**: a tag that is on is filled.
- **Rules**:
  - Tags that differ only in capitals or spacing are one tag.
  - Presets offer a standard set: ambient, atmospheric, bass, clean, crunch, dual-amp, high-gain, lead, live, rhythm,
    stereo, studio.
- **See also**: [presets.md](presets.md), [resources.md](resources.md)

### Tag filter

A **Tags** button that opens a list of tags, for narrowing a list. Every list that can be narrowed by tag has the same
one: models and IRs, their picker, presets, community presets and riffs.

- **Shows**:
  - On the button, how many tags are on. The button is outlined while any is.
  - In the flyout, a **Find a tag…** box and the tags in alphabetical order, each with how many of the list have it.
    Those that are on are ticked.
  - **Manage tags…** at the foot, where tags can be managed.
  - Near the button, a chip with **×** for each tag that is on, and **Clear all**.
- **Actions**:
  - **Press a tag**: turns it on or off. The flyout stays open so that several can be chosen.
  - **Press × on a chip**: turns that tag off.
- **States**: "No tag matches." or "No tags yet."
- **Rules**:
  - An item must have every tag that is on.
  - A tag that is on stays in the list when nothing has it any more, so that it can be turned off.
- **Keys**: Down goes from the search to the list. Up from the first tag goes back. Escape closes the flyout.
- **See also**: [resources.md](resources.md) for managing tags

## Ratings and favourites

Two ways to mark what is liked, kept for the player alone.

### Star rating

Five stars for grading an item.

- **Actions**:
  - A press on a star gives that many.
  - A press on the current rating clears it.
- **Rules**: it is remembered.
- **Small windows**: stars are wider on touch.
- **See also**: [presets.md](presets.md)

### Favourite button

One button that marks an item to find it quickly again.

- **Shows**: the same heart everywhere: presets, TONE3000 tones, models, IRs, effects, plugins, riffs and backing
  tracks. It is filled when on and an outline when off. Stars are for [ratings](#star-rating).
- **Actions**: a press adds or removes the favourite at once, with no question.
- **Rules**:
  - Favourites are remembered. TONE3000 favourites belong to the player's TONE3000 account instead.
  - Lists with favourites have a way to show only those.
- **See also**: [tone3000.md](tone3000.md)

## Search fields

A text field at the top of a list that narrows it while typing.

### Search behaviour

The list follows the text, with no button to press.

- **Actions**: typing narrows the list a moment later. Emptying the field shows everything.
- **States**: a line in the list's place says when nothing matches.
- **Rules**:
  - Capitals do not matter.
  - Search works together with the other filters: an item must pass all of them.
  - A grey hint in the field says what it searches, such as **Search presets…**.
  - Searches over the network wait for a pause in typing, or for Enter or a button, so that few requests are made.

## States

How lists, panels and buttons look when there is nothing to show, when they are busy and when something failed.

### Empty state

A line of text where content would be.

- **Rules**:
  - It says why it is empty, and what to do about it where there is something to do.
  - Nothing there yet and nothing matching the search are worded differently.
  - An empty slot for a file is a button that opens the picker and also takes a dropped file.

### Loading state

A sign that content is on its way.

- **Rules**:
  - The area says **Loading…**, or what it is loading, or shows a moving placeholder.
  - Other parts of the window can still be used.
  - A button that started the work is disabled until it ends, so the work is not started twice.

### Failure state

Content that could not be loaded.

- **Rules**:
  - The reason takes the content's place, or a notification gives it when an action failed.
  - Where trying again could help, there is a button such as **Retry**.
  - What was already showing stays.
- **See also**: [shell.md](shell.md) for notifications

### Unavailable controls

A control that cannot be used now is dimmed, or hidden when it could never be used here.

- **Rules**:
  - Dimmed: the reason can change, such as **Save** on a factory preset.
  - Hidden: the feature is switched off, or does not exist in this version of the app.

### Long lists

Lists with many entries show a part at a time.

- **Actions**:
  - **Load More** or **Show more** adds the next part to the end of the list.
  - **Previous** and **Next** turn pages where a list has pages.
- **States**: the button reads **Loading…** while the next part comes and is hidden or disabled when there is no more.
- **Rules**:
  - A change of search or filter starts from the first part again.
  - The place in a list is kept when an item in it changes.
- **See also**: [tones.md](tones.md), [resources.md](resources.md), [tone3000.md](tone3000.md)

### Scroll bar

Shows where a list or page is, and moves it.

- **Shows**: a bar at the right edge, as long as the part of the content that is in view.
- **Actions**: **Drag the bar** moves the content with it.
- **States**: it is there only while the content is longer than its space.
- **Rules**: it covers nothing that can be pressed.

### Selecting several

Some lists let several items be chosen for one action.

- **Actions**:
  - The checkbox adds or removes one item.
  - Shift with a press chooses everything from the last item to this one.
- **States**: a bar with the count and the actions shows while anything is chosen.
- **See also**: [resources.md](resources.md)

### Page bar on a phone

One line over each Tones and Jam page, in place of its tabs, tool rows, footer and side panes.

- **Shows**: from the left, the page's name with a menu of the pages beside it, what the list is searched and filtered
  with, and "..." for the rest.
- **Actions**: a button with an arrow opens its choices in a panel over the page. A press outside closes the panel.
- **Rules**:
  - A phone here is a compact window under 520 high, or one at most 600 wide.
  - Headings that repeat the page's name, and tips, are left out.
  - Nothing is kept in view under the list.
- **Small windows**: held upright, the search and the filters go on a second line.
- **See also**: [tones.md](tones.md), [jam.md](jam.md), [tone3000.md](tone3000.md)
