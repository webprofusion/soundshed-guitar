# UI specification

What the Soundshed Guitar user interface shows and does, independent of how any one UI is built. Use it as the
reference when building a new UI or checking an existing one.

It covers views, components, functions, actions, states and rules the user can see. It does not cover message names,
code structure, storage, processing or sound; those belong to the backend documents, which are still to be written.

## Areas

| Document | Covers |
|---|---|
| [shell.md](shell.md) | Start-up, main views and navigation, header, footer, window sizes, themes and zoom, notifications, dialogs, app-wide keys, updates |
| [common-controls.md](common-controls.md) | Controls used in several places: knobs, sliders, pickers, meters, plots, waveform selection, menus, drag and drop |
| [control-bar.md](control-bar.md) | Input and output level, input mode, input level profiles, noise gate, transpose, global effects, pickup match, output status |
| [presets.md](presets.md) | Preset bar, preset library, folders, saving, details, import and export, setlists and pads |
| [signal-chain.md](signal-chain.md) | Chain display and editing, scenes, effect library, splits, undo and A/B, Multi-Rig |
| [effect-panel.md](effect-panel.md) | Selected-effect view, parameter controls, effect presets, layout choice, effects with their own displays |
| [resources.md](resources.md) | Model and IR picker, Models & IRs page, tags, filters, folders, details, import |
| [designers.md](designers.md) | Blend editor, composite effects, custom effects, layout designer |
| [tones.md](tones.md) | Community presets and packs, publishing, accounts, Your Presets, Tone Builder |
| [tone3000.md](tone3000.md) | TONE3000 discovery, search, tone pages, favourites, import |
| [jam.md](jam.md) | Backing tracks and player, Scale Guide |
| [practice.md](practice.md) | Riff Library, riff recording and editing, Practice Tool |
| [tools.md](tools.md) | Tuner, metronome, looper, MIDI and automation |
| [settings.md](settings.md) | Every settings section, feature switches |

[open-questions.md](open-questions.md) lists behaviour that is inconsistent, or that may not be intended, and needs a
decision. It also names the entries that describe an agreed design no UI follows in full yet. So far that is only the
[layout designer](designers.md#layout-designer).

## How to read an entry

The documents are one outline: **area** (the document) > **subsection** > **feature** > **part**, as heading levels 1
to 4. Every heading is followed by one sentence saying what the thing is or does. Below it come only the fields that
apply, always in this order and with these names:

- **Available**: the conditions for it to be shown or enabled. Left out when it is always there.
- **Opens from**: the controls that lead to it.
- **Shows**: what the user sees.
- **Controls**: a table or list of controls, each with what it does and its range or default.
- **Actions**: what the user can do and what happens.
- **States**: empty, loading, error, disabled and other states.
- **Rules**: limits, order, defaults, what is remembered.
- **Keys**: keyboard shortcuts and gestures.
- **Small windows**: what differs at compact density, on phones or on touch.
- **See also**: links to related entries.

Text in **bold** elsewhere in an entry is a label as the user sees it. Labels are the English text; every label must be
translatable.

## Conventions

- "Select", "activate" and "press" mean the platform's ordinary way of doing it: click, tap, or keyboard focus with
  Enter or Space. A pointer action is named only where the kind of pointer matters.
- "Remembered" means kept between sessions. Unless stated otherwise it is shared by every UI and every running copy of
  the app. "Remembered for the session" ends when the app closes.
- "Modal" is a dialog that blocks the rest of the UI. "Flyout" is a small panel attached to the control that opened
  it; it closes on Escape or a press outside it.
- Sizes and layouts are given only where they are part of the behaviour.
- The processing engine owns the state. A UI may show a change at once, but what the engine reports always wins.

## Terms

| Term | Meaning |
|---|---|
| Preset | A saved sound: one or more scenes with name, category, tags and description |
| Scene | One version of a preset's chain. A preset has at least one |
| Chain | The effects between input and output, in order, possibly with parallel branches |
| Effect | One item in the chain. Splitters and mixers count as effects |
| Global effects | Effects applied to every preset, set in the control bar and not in the chain |
| Model | A neural capture of an amp or pedal |
| IR | An impulse response of a speaker cabinet or a room |
| Blend | Several captures of one amp or pedal, played as one effect |
| Composite effect | Several effects saved as one, with chosen controls |
| Custom layout | A designed face for an effect, used in place of its standard controls |
| Multi-Rig | Two or more presets playing at once |
| Setlist | An ordered list of presets |
| Pad | A large button that recalls one preset of a setlist |
| Pack | A published collection of presets. The UI also uses the word for a tone group |
| Tone group | Models or IRs that came from one TONE3000 tone, listed together |
| Riff | A saved recording of dry guitar |
| Standalone | The app running on its own, with its own audio device |
| Plugin | The app running inside a host such as a DAW |
| Feature switch | A setting that shows or hides a feature. See [settings.md](settings.md) |

## Browsing as an outline

`node tools/ui-spec.mjs` checks the documents' structure and links and writes `docs/ui-spec/index.html`, a
self-contained page that shows the whole specification as an expanding outline with search. Open it in any browser.
`node tools/ui-spec.mjs --check` only checks.

## Keeping it current

Change the area document in the same change as the behaviour. Describe what the user sees and can do; leave out file
names, message names, element names and dates.
