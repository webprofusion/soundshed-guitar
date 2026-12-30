# Jam
Backing tracks to play along with, a guide to scales, chords and arpeggios, and the way in to riffs and practice.

- **Available**: when the feature switch **Jam** or **Recording and Looper** is on.
- **See also**: [practice.md](practice.md) for the Riff Library and the Practice Tool, [shell.md](shell.md) for the
  main views and the header, [settings.md](settings.md) for the feature switches.

## Jam view
The full-height view that holds all jam sections, with a rail to move between them.

- **Opens from**: **Jam** in the main navigation.
- **Rules**:
  - The signal chain is hidden while Jam is open.
  - A build can leave Jam out completely. Its navigation button is then absent.
  - Asking for Jam while it is not available opens Play instead.

### Section rail
A vertical list of buttons at the side that selects which section is shown.

- **Shows**:
  - The buttons, in order: **Backing Tracks**, **Scales**, **Riff Library**, **Practice Tool**.
  - The selected button is highlighted.
  - While **Backing Tracks** is open, a hint below them: "Find a backing track, pin favourites, and keep a floating YouTube player open while using the
    rest of the app."
- **Rules**:
  - **Backing Tracks** is the first section shown.
  - The section last used is remembered for the session.
  - Sounds keep playing when the user changes section or leaves Jam, except where a section says otherwise.
- **Small windows**: the rail is a strip of chips above the section that scrolls sideways. The hint is not shown. On a phone the
  sections are the menu of the [page bar](common-controls.md#page-bar-on-a-phone), with **Scales**, **Chords** and **Arpeggios** as entries of their own.

### Section availability
The sections follow two feature switches, both on by default.

- **Controls**:

| Section | Feature switch |
|---|---|
| **Backing Tracks** | **Jam** |
| **Scales** | **Jam** |
| **Riff Library** | **Recording and Looper** |
| **Practice Tool** | **Jam** |

- **Rules**:
  - A section whose switch is off has no button.
  - If the open section is switched off, the first available one opens, in this order: backing tracks, scales, riffs,
    practice tool.

## Backing tracks
Finds YouTube videos to play along with and keeps the ones the user marks as favourites.

- **Available**: when the feature switch **Jam** is on.

### Backing track search
A search field over one list: the results of a search, and otherwise the player's favourites.

- **Opens from**: **Backing Tracks** in the section rail.
- **Shows**: the search field, the **Search** button, and a grid of cards.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| Search field | The words to look for. Placeholder "Search by artist, song, key, or style…". A × empties it | Empty |
| **Search** | Runs the search | |

- **States**:
  - **Loading**: "Searching YouTube for backing tracks…"
  - **Before a search**, or once the field is empty again: the favourites, under the heading **Favourites**.
  - **No favourites yet**: "What do you want to play along with?", "Type an
    artist, song, key or style, or start with one of these:", and a few ready-made searches as buttons, such as
    "Slow blues in A". Pressing one puts it in the field and searches.
  - **Nothing found**: "No matching backing tracks found."
  - **No service key in this build**: "Jam search is unavailable in this build."
  - **Too many searches today**, for all players together: "Backing track search is busy. Try again tomorrow, or open a
    file in the Practice Tool."
  - **Any other failure**: "The search did not work. Check your connection and try again."
  - The favourites stay below a message that a search found nothing or failed.
- **Rules**:
  - "backing track" is added to the words unless they already contain it.
  - A search returns up to 12 videos that may be played outside YouTube, in the service's order. There is no paging.
  - Nothing is searched for until the player asks: all players share one daily allowance of searches.
  - Repeating the last successful search shows its saved results without asking the service again, also in a later
    session.
  - A failure is shown in the page only, once, without the service's own message.
  - The answer to an older search never replaces a newer one.
- **Keys**: Enter in the field searches. Escape empties it.
- **Small windows**: the field and the button stay on one line and the cards are smaller. On a phone they are on the
  page bar.

### Result card
One video, shown the same way as a search result and as a favourite.

- **Shows**: the thumbnail with a play mark over it, the title, and the channel ("Unknown channel" when not known).
- **Actions**:
  - **Play {title}** (the thumbnail): opens the video in the player. Pressing the rest of the card does nothing.
  - **Add to favourites** / **Remove from favourites** (the heart): takes effect at once, with no confirmation.

### Backing track favourites
The videos the user has marked as favourites.

- **Shows**: a grid of result cards, the newest favourite first. They are what **Backing Tracks** opens on.
- **Rules**: favourites are remembered.

## Backing track player
A floating YouTube player that stays open over every view until it is closed.

- **Opens from**: the thumbnail of a result card.
- **Shows**:
  - A header with the title, the channel and three buttons.
  - The video, with YouTube's own controls, including full screen.
- **Rules**:
  - There is one player. Choosing another video replaces the one that is playing.
  - Leaving Jam does not stop or hide it. Only **Close player** ends it.
  - The open video is not reopened in the next session.

### Player header buttons
The buttons that favourite, minimise and close the player.

- **Actions**:
  - **Heart**: adds the video to favourites or removes it, and updates its card.
  - **Minimize player**: collapses the player to its header. The video keeps playing.
  - **Restore player**: takes the place of minimise while minimised, and shows the video again.
  - **Close player**: stops the video and removes the player.

### Player position
How the open player is placed and moved.

- **Actions**:
  - **Drag the header**, by mouse or touch: moves the player. A drag that starts on a button does not move it.
- **Rules**:
  - It first opens at the right edge, near the top. After that the position is remembered.
  - It always stays inside the window with a small margin, also when the window or the interface zoom changes.
  - Its size is fixed. It only becomes narrower to fit a small window.
  - A video always opens at full size, even if the last one was minimised.

### Minimised player
The player reduced to a bar docked in the app's header.

- **Shows**: the title, the channel and the header buttons.
- **Rules**: it cannot be dragged while minimised.
- **Small windows**: where the header has no room for it, it floats in a narrow form at its last position.

## Scale Guide
A fretboard that shows scales, chords and arpeggios, plays them, and marks what the user plays.

- **Opens from**: **Scales** in the section rail.
- **Shows**:
  - At the top the mode tabs, the listening readout, **Play**, the volume and the instrument button.
  - Below that what to show: the key and the scale, chord, progression or style.
  - The position and the dot labels.
  - The fretboard, then the tablature, the chord shapes where they apply, and a summary.
- **States**:
  - **Loading**: "Loading the neck…"
- **Rules**:
  - Every choice in the guide is remembered, except the current step of a progression.
  - The first time it shows the E Minor Pentatonic scale on a guitar in standard tuning.
- **Small windows**:
  - The controls flow as one wrapping group, and some of their labels are left out.
  - The fretboard is sized so the whole neck is visible. On a portrait phone it scrolls sideways.
  - The section scrolls as one page.
  - On narrow windows **Play** shows only its icon. On a phone so does the instrument button.
  - On a phone the [page bar](common-controls.md#page-bar-on-a-phone) has the key, the scale or chord, the position, **Play** and, where
    listening is switched on by hand, **Listen**. The instrument button also opens the dot labels, the arpeggio's style and strings, the progression editor and the volume.
  - On a phone on its side the strings are closer together, so that the whole neck shows without scrolling.
  - On a phone what is heard is shown below the neck or over its corner, so that the neck does not move.

### Guide modes
Three tabs that choose between scales, chords and arpeggios.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Scales** | Shows one scale over the neck | Default |
| **Chords** | Shows one chord, or a progression step by step | |
| **Arpeggios** | Shows a chord's notes as a playable run, or a run for each chord of a progression | |

- **Rules**:
  - Each mode keeps its own choices. The key is shared, and the progression is shared by Chords and Arpeggios.
  - Changing mode returns to **All** positions (Arpeggios: the first run) and to the first chord of a progression.

### Instrument settings
A flyout with the tuning, the capo, the player's hand and how listening marks the neck.

- **Opens from**: the instrument button, which reads for example "Standard E · Capo 2 · Left-handed".
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Tuning** | The instrument and its tuning | See the tunings; default Standard E |
| **Capo** | The fret of the capo | None, 1 to 12; default None |
| **Left-handed** | Mirrors the neck and the chord boxes | Off |
| **Listen marks the whole neck** | Marks a heard note everywhere, not only in the chosen position | Off |

- **Rules**:
  - Tablature always reads left to right, also when left-handed.
  - Notes behind the capo are not used.
  - Changing the tuning returns to **All** positions. Changing the capo keeps the position.

#### Tunings
The tunings offered, grouped by instrument.

- **Shows**:
  - **Guitar**, 6 strings: Standard E, Drop D, E♭ standard, D standard, Drop C, C standard, Drop B, DADGAD, Open G,
    Open D, Open E, Open C.
  - **Guitar**, 7 and 8 strings: 7-string B, 7-string drop A, 8-string F♯, 8-string drop E.
  - **Bass**: Bass 4 (E A D G), Bass 4 drop D, Bass 5 (B E A D G), Bass 6 (B E A D G C).
  - **Ukulele**: Ukulele (G C E A, high G), Ukulele low G, Baritone ukulele (D G B E).

### Key picker
Chooses the root note that the scale, chord or progression is built on.

- **Shows**: C, C♯/D♭, D, D♯/E♭, E, F, F♯/G♭, G, G♯/A♭, A, A♯/B♭, B.
- **Rules**:
  - It is labelled **Root** for a single chord and **Key** otherwise.
  - Default E.
  - Changing it keeps the chosen position.

### Fretboard
The neck, with a dot on every note of what is chosen.

- **Shows**:
  - Frets 0 to 24, the lowest string at the bottom, with inlays, string names and a number under every fret.
  - The root notes stand out from the others.
  - Open strings beside the nut, and the capo when there is one.
  - With a position chosen, the notes outside it are dimmed, not hidden.
  - With a chord shape chosen, a × on strings that are not played.
  - With an arpeggio run chosen, the path the run takes.
- **Actions**:
  - **Press a dot**: plays that note through the current preset.
- **Small windows**: a neck wider than the window scrolls sideways.

### Position picker
Buttons that narrow the neck to one hand position, chord shape or run.

- **Shows**: **All**, then a numbered button for each position. It is labelled **Shape** for chords.
- **Rules**:
  - A chord shape's button also shows the letter of the open chord it is based on.
  - An arpeggio run's button shows the interval it starts on; its tooltip gives the run's name and starting fret.
  - Changing the mode, scale, chord, progression, tuning, style or string count returns to **All**, or in Arpeggios to
    the first run.
  - If the chosen position does not exist after another change, **All** is chosen.

### Dot labels
Chooses the text written on the dots.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Notes** | Note names | Default |
| **Intervals** | Distance from the root, such as ♭3 | |
| **Degrees** | Number in the scale | |
| **Order** | The order the run plays its notes | Arpeggios only |
| **Fingers** | Which finger plays each note | Arpeggios only |

- **Rules**: where **Order** or **Fingers** does not apply (another mode, or **All** chosen) the dots show note names.

### Scales mode
Shows one scale, its positions and the chords that belong to it.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Key** | The root of the scale | Default E |
| **Scale** | The scale, from a grouped list | Default Minor Pentatonic |

- **See also**: [Position picker](#position-picker), [Dot labels](#dot-labels).

#### Scale list
The scales offered, in groups.

- **Shows**:
  - **Essentials**: Minor Pentatonic, Blues, Major Pentatonic, Major Blues, Natural Minor (Aeolian), Major (Ionian),
    Harmonic Minor, Melodic Minor.
  - **Modes**: Dorian, Phrygian, Lydian, Mixolydian, Locrian.
  - **Melodic minor modes**: Dorian b2, Lydian Augmented, Lydian Dominant, Mixolydian b6, Locrian natural 2, Altered
    (Super Locrian).
  - **Harmonic minor modes**: Locrian natural 6, Ionian Augmented, Dorian #4, Phrygian Dominant, Lydian #2,
    Ultralocrian.
  - **Exotic**: Hungarian Minor, Double Harmonic, Neapolitan Minor, Neapolitan Major, Persian, Enigmatic, Hirajoshi,
    Kumoi, Iwato, Egyptian.
  - **Symmetric and bebop**: Whole Tone, Diminished (whole-half), Diminished (half-whole), Bebop Dominant, Bebop Major,
    Chromatic.
  - **Arpeggios**: the notes of each chord type as a scale, named "{chord type} arpeggio".

#### Scale summary
A card with the scale's name, its notes and its chords.

- **Shows**:
  - The root, the scale's name and its notes up to the octave.
  - For a seven-note scale, **Chords**: the chord on each degree. For other scales, **Steps**: the distances between
    its notes.
  - **Quick reference**: "Steps {steps}. Pick a position for one box; All shows the whole neck. Tap a chord to open
    it."
- **Actions**:
  - **Press the summary**: plays the scale one octave up and back.
  - **Press a chord**: shows that chord in Chords mode, as a single chord.
- **Keys**: Enter or Space on the summary plays it.

#### Scale tablature
The chosen scale position written as tab, up and back down.

- **Available**: when a position is chosen.
- **Shows**: the position's name and frets, pick strokes above the tab, intervals below it.
- **Actions**:
  - **Play**: plays the position, as the guide's main **Play** does.

### Chords mode
Shows one chord and its shapes, or the chords of a progression in turn.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Root** or **Key** | The chord's root, or the key of the progression | Default E |
| **Play** picker | **One chord**, a built-in progression, a saved one, or **+ Write a progression…** | Default One chord |
| **Chord** | The chord type, for one chord | Default Major |

- **See also**: [Progression player](#progression-player), [Progression editor](#progression-editor).

#### Chord types
The chord types offered wherever a chord is chosen.

- **Shows**:
  - **Triads and fifths**: Major, Minor, Power chord, Sus 2, Sus 4, Diminished, Augmented.
  - **Sixths and sevenths**: Major 6, Minor 6, Dominant 7, Major 7, Minor 7, Minor-major 7, Half-diminished,
    Diminished 7, Augmented 7, Dominant 7 sus 4.
  - **Extended**: Add 9, Dominant 9, Dominant 7♯9, Major 9, Minor 9.

#### Chord boxes
One small diagram for each way to play the chord.

- **Shows**:
  - Five frets from the nut, or from the fret the shape starts at, whose number is given.
  - Finger numbers, barres, the root marked, × for a muted string and o for an open one.
  - The shape's name, such as "E shape".
- **Actions**:
  - **Press a box**: chooses that shape and plays it strummed.
- **States**:
  - **No shape**: "No shape fits this tuning, so the neck marks all the chord's notes."

#### Chord tablature
The chosen shape written as tab, strummed and picked.

- **Shows**: a **Strum** column with the whole chord, then its **Picked notes** one by one.
- **States**:
  - **No shape chosen**: "Pick a shape to see it as tab."
  - **Chord has none**: "No shape for this chord."

#### Chord summary
A card with the chord's name, its notes and its formula.

- **Shows**:
  - The name and type, the notes, and **Formula**: the interval of each note. While listening, each interval lights when
    heard.
  - **Quick reference**, with **All**: "Pick a shape to see one way to play it; All shows every chord tone."
  - **Quick reference**, with a shape: "Numbers are fingers; × is a string you don't play."

### Progression player
Steps through the chords of a progression, by hand or by playing them.

- **Available**: in Chords mode when a progression is chosen. Arpeggios mode has its own form of it.
- **Shows**:
  - A button for each chord with its name and numeral. The current one is highlighted and the earlier ones are marked
    as done.
  - **Round {n}** while the user is playing through it.
  - One chord box for each step, or "No shape".
  - The next chord: "Next: {chord}. ◀ ▶ or the arrow keys step through; each chord takes the shape nearest the last."
- **Actions**:
  - **Press a chord**: goes to that step.
  - **Back one chord** / **Forward one chord** (◀ ▶): move one step, and wrap at the ends.
  - **Restart from the top** (↺): goes to the first chord and the first round.
  - **Press a step's chord box**: goes to it and plays it strummed.
  - **Edit**: opens the progression in the [Progression editor](#progression-editor).
  - **Strum the current chord cleanly**: moves on to the next one. See [Listening to chords](#listening-to-chords).
- **Rules**:
  - Each chord takes the shape nearest the previous one on the neck.
  - Choosing another progression starts at its first chord.
  - Progressions are kept as degrees of the key, so changing the key moves all their chords.
- **Keys**: Left and Right arrow step through the chords. They do nothing in a text field, in the progression editor or
  while a dialog is open.

#### Built-in progressions
The progressions that come with the app, each named with its numerals.

- **Shows**:
  - Axis (I V vi IV), Axis from the vi (vi IV I V), Axis in minor (i ♭VI ♭III ♭VII).
  - Doo-wop (I vi IV V), Pachelbel's Canon (I V vi iii IV I IV V), Garage rock (I IV V IV).
  - Mixolydian loop (I ♭VII IV), Modal rock (i ♭III ♭VII IV), Dorian vamp (i7 IV7).
  - Andalusian cadence (i ♭VII ♭VI V), Minor cadence (i iv V i).
  - Tritone riff (I5 ♭V5 I5 ♭III5), Phrygian climb (I5 ♭II5 ♭III5 ♭II5).
  - 12-bar blues, 12-bar blues quick change, Minor blues.
  - ii V I (ii7 V7 Imaj7 Imaj7), Minor ii V i (iiø7 V7 i7 i7), Turnaround (Imaj7 vi7 ii7 V7).

### Progression editor
A card for writing a progression or changing a saved one.

- **Opens from**: **+ Write a progression…** in the **Play** picker, or **Edit** beside it.
- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Name** | The progression's name | Up to 40 characters; "My progression" if left empty |
| Chord list | The chords so far, each with ✕ to remove it. Empty: "Add chords below." | Up to 16 chords |
| Degree | The degree of the chord to add, with its note in the current key | I ♭II II ♭III III IV ♭V V ♭VI VI ♭VII VII |
| Chord type | The type of the chord to add | As in the chord types |
| **Add** | Adds the chord at the end | Disabled at 16 chords |

- **Actions**:
  - **Save**: keeps the progression and chooses it. Disabled while there are no chords.
  - **Cancel**: discards the changes.
  - **Delete**: only for the user's own progressions. Asks `Delete "{name}"?`, then returns to **One chord**.
- **Rules**:
  - Editing a built-in progression makes a new one named "Copy of {name}".
  - The neck shows the draft while it is being written.
  - Changing the mode or choosing another progression discards the draft without asking.
  - Saved progressions are remembered and listed in their own group of the **Play** picker.

### Arpeggios mode
Shows a chord's notes as runs across the strings, with tab and fingering.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Root** or **Key** | The chord's root, or the key of the progression | Default E |
| **Play** picker | One chord or a progression, shared with Chords mode | |
| **Chord** | The chord type, for one chord | Default Major |
| **Style** | How the run crosses the strings | **Sweep**, **2 per string**, **Box**; default Sweep |
| **Strings** | How many strings the run uses, counted from the highest | Only counts that have a run |
| **Slides** | Joins the shapes of a progression with slides | Off |

- **States**:
  - **Nothing playable**: "Nothing playable for this chord in this style: try Box. The neck still marks all its
    notes."
  - **A tuning whose strings do not rise in pitch**: says that a run cannot cross them in one sweep, and to try Box.
- **Rules**: **Strings** is hidden for **Box**.

#### Arpeggio styles
The three ways a run can be laid out.

- **Shows**:
  - **Sweep**: "One pick stroke across the strings, a note or two on each".
  - **2 per string**: "Two notes on every string, climbing the neck".
  - **Box**: "Every chord tone in one hand position".

#### Arpeggio tablature
The chosen run written as tab with its strokes.

- **Shows**: the frets, pick strokes and slurs above (down, up, h, p, sl.), intervals below, and playing advice for the
  style in **Quick reference**.
- **Actions**:
  - **Play**: plays the run.

#### Arpeggio progression
The whole progression written out as runs, one bar for each chord.

- **Available**: in Arpeggios mode when a progression is chosen.
- **Shows**:
  - One bar for each chord with its name and numeral above, wrapped into lines. A chord with no run shows "no run".
  - The same step buttons as in Chords mode.
- **Actions**:
  - **Press a bar**: goes to that chord and plays it alone.
  - **Slides**: slides from each shape into the next where they meet on one string.
  - **Play**: plays the whole progression, and the neck follows it.
- **Rules**: the chosen position sets where the current chord's run is. The other chords take the nearest run.

### Guide playback
Plays what is chosen through the current preset, as a guitar would sound.

- **Controls**:

| Control | What it does | Range / default |
|---|---|---|
| **Play** / **Stop** | Plays the chosen position, shape or run once; pressing again stops it | |
| Volume | How loud the played guitar goes into the preset, like a guitar's volume knob | 0 to 100 in steps of 5; default 100 |

- **States**:
  - **Disabled** while **All** is chosen, with the tooltip "Pick a position to hear it". A progression in Arpeggios mode
    can always play.
  - **Playing**: each note lights on the neck and in the tab.
- **Rules**:
  - Notes are eighth notes at the metronome's tempo, held between 60 and 200 BPM.
  - While the metronome is clicking, playback waits for the next bar. A single note or a chord box sounds at once.
  - In the plugin it does not follow the host's transport.
  - Any change to what is shown stops it. The dot labels, the hand, the listening option and the volume do not.
  - Only one thing plays at a time.

### Listening
Marks the notes the user plays on their guitar, without any setup.

- **Rules**:
  - It is on all the time the guide is open, has no switch, and stops when the guide is left.
  - It does not turn on the tuner, and never mutes the guitar.
  - It ignores the sound of the guide's own playback.

#### Listening to notes
In Scales and Arpeggios, shows the note being played and where it is.

- **Shows**:
  - The current note marked on the neck, with the last two notes fading behind it. It is marked on every string that
    has the same note in the same octave, not in other octaves.
  - A note outside the scale as an outlined ring.
  - A readout: "{note} {interval} of the scale", or "{note} outside the scale".
- **States**:
  - **Nothing heard yet**: the readout is hidden.
- **Rules**: only places inside the chosen position are marked, unless the note is not in it or **Listen marks the
  whole neck** is on.
- **Small windows**: the readout is a small chip over the top right of the neck.

#### Listening to chords
In Chords, checks the strummed chord against the one shown.

- **Shows**:
  - A readout: "Play {chord}", "{chord} missing {notes}", or "✓ Clean".
  - For one chord, the number of clean strums in a row: "✓ Clean ×{n}".
  - The chord wheel.
- **Rules**:
  - A clean strum of the current chord moves a progression to its next step.
  - Each step needs a new strum. A chord left ringing does not move on twice.
  - The round number goes up after the last chord.
  - While the guitar is silent everything here rests: its hum and hiss are not taken for playing.

#### Chord wheel
A circle of the twelve notes that shows how much of the chord is sounding.

- **Shows**:
  - The root at the top, and a spoke for each note as long as its share of the sound.
  - The chord's own notes labelled, as notes or intervals to match the dot labels. Missing ones are red.
  - A centre that fills towards a dashed ring. When it reaches the ring the chord counts as clean.
  - The hint "Fill the ring with the chord's notes. It tightens as chords land and eases off when they don't."
- **Rules**: the ring starts at its easiest on every visit.

#### Heard chords and key
Names the chords and the key the user has been playing.

- **Available**: after something has been heard.
- **Shows**:
  - **Heard**, in Chords mode: the chord just played, lit while it rings, and up to three before it.
  - **Key**, in every mode: the likely key, the scale that fits, and one alternative.
- **Actions**:
  - **Press a chord**: shows it as a single chord in Chords mode.
  - **Press a key**: shows its scale in Scales mode.
- **Rules**: the key is forgotten after about 20 seconds of silence.
