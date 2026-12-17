# Rune vs WebView: screen-by-screen review (2026-12-14)

Every WebView view and modal was captured at 1280×820 next to its Rune (`nano-rune/`) counterpart, and each pair was compared side by side. This page lists what was fixed in Rune, which differences stay on purpose and why, and the work that is still open.

How the captures were made:
- WebView: the JUCE Standalone with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=N`, driven over CDP (`Runtime.evaluate`, `Page.captureScreenshot`, `Emulation.setDeviceMetricsOverride`). It ran with `APPDATA` pointed at a sandbox folder so it got a fresh profile. On the real profile it stores `ui.nativeEditor`, and about 10 s after launch it reopened as the native editor.
- Rune: `soundshed-nano-rune.exe --scene … --script taps.json --snap`, using the real engine through the bridge DLL (see `nano-rune/README.md`).

Screens covered: Play (wide and compact), Tones (Community, Your Presets, TONE3000, Library), Jam (Backing Tracks search and favourites, Scale Guide, Riff Library, Practice Tool), all six Settings tabs, the preset chooser, FX Library, theme flyout, tuner, metronome, MIDI, looper, setlists and pads, BPM popover, riff record, demo clip menu, input levelling, input mode, gate settings, output status, Global EQ, the New, Edit, Save As and ⋯ preset menus, effect presets, the IR cab panel and the EQ view.

## Fixed in Rune

| Screen | Problem | Fix |
| --- | --- | --- |
| Global EQ, EQ plots, IR alignment, multiband, analyzer, gate learn, fretboard, practice waveform | `on_layout` reports `[x, y, width, height]`, but Rune read it as `[left, top, right, bottom]`. Widths came out as width − x, so plots were squeezed (the Global EQ curve drew in about a third of its box, with overlapping frequency labels) and the fretboard's dots stopped short of the neck's end. | Read `r[2]`/`r[3]` as the size in every `on_layout` handler (`plots.rs`, `custom_effects.rs`, `jam.rs`, `shell.rs`). |
| Input mode popover, other-input hint | The same misreading: they opened over the header instead of under their trigger. | Anchored at `y + height`. |
| Save Preset As, Preset Details, community pack | With only `max_h` on the card, its growing scroll body collapsed to zero, so the Details tab was empty. | The cards get a fixed height capped by the window. |
| Settings → Help → Quick Guide | Card text didn't wrap and ran past the card edges. | Two equal columns; the text uses `.wrap()`. In Rune, text wraps only when asked. |
| Jam → Scale Guide | Rows of buttons (12 keys, about 20 scales, about 20 tunings, progressions) clipped the third row, and the page looked unlike the WebView. | Rebuilt to the WebView layout: large underlined SCALES/CHORDS/ARPEGGIOS tabs; Key (Root for one chord), Scale, Play (progression) and Chord dropdowns shown per mode as the WebView shows them; segmented Position (Shape in Chords), Dots and arpeggio Style/Strings; Play, volume and Listen in the header; tuning and capo in a "Standard E ▾" setup popover with Left-handed; summary card with the root badge, name and tones, then Steps, Chords or Formula, then Quick Reference, all taken from the engine view (`scale.steps`, `chord.name`/`quality`, `tones[].interval`, `progression.next`, `arpeggio.advice`). Scale tones are white dots, as in the WebView. |
| Metronome | 22 time-signature, 9 sound and 6 subdivision buttons; ±5/±1/±0.1 steppers. | WebView layout: Volume, Time Signature ▾, Sound ▾, Pan; a large BPM readout (click to type) with ▲▼; round TAP; Rhythm ▾; round play; beat dots sized by accent (a press cycles them); status line and hint. |
| Theme flyout | 8 zoom buttons; App UI as two labelled buttons. | Zoom ▾ in the header, as in the WebView; segmented Layout and App UI (Standard / Native (Nano)) with BETA and the WebView's explanation. |
| Demo clip menu | 7 render-rate buttons. | Render sample rate ▾. |
| Global EQ | Shelf button; knobs stacked; 600 px card titled "Global 4-Band EQ". | Shelf/Bell ▾ in the band header, knobs side by side, 900 px card titled "Global EQ". |
| Effect presets | Popover centred in the window. | Opens right-aligned under the Presets button. |
| Preset chooser | List in library order (Lead 1, Black Album, Space…). | Sorted A–Z, as in the WebView. |
| Tones → Community | Showed a "Load Community Feed" button until pressed. | The feed loads once when the tab first opens; Refresh still reloads it. |

New shared widgets (`nano-rune/src/ui/widgets.rs`):
- `dropdown()` with `build_dropdown_overlay()`: the WebView's `<select>`. The list draws above everything (modals included), opens under its trigger or above it when there is more room, scrolls past 380 px, and closes on Escape before the modal under it does.
- `segmented()`: the WebView's `.sg-segmented`.

Trigger rectangles are kept in `AppState::anchor_rects` via `on_layout_tx(… tx.live_only())`, so a moving trigger never re-runs the view.

## Second pass: one Rust UI (2026-12-14)

The declarative-template variant (`nano-ssui/`: `.ssui.xml` templates compiled to Rune and C++20 Nano Q) was a fork of `nano-rune/` with the same backend. Only its view layer differed, and that had drifted further from the WebView (a Master knob, a wordmark, no amp art). It was removed, leaving `nano-rune/` as the only Rust UI; its last state is commit `22325904`. After that, every screen was captured again and compared with the WebView.

| Screen | Problem | Fix |
| --- | --- | --- |
| Footer | Labelled tools on the left; theme name; A/B without a B slot; no demo ⋯. | The WebView layout: history and A\|B, demo clip ▾ with play, repeat and ⋯ (render rate and Render WAV only), centred tool icons (pads, tuner, MIDI, record, loop, debug), tempo group, "Theme". 42 px high. |
| Control bar | "CONTROLS" heading, "PITCH", unformatted values, no peak readouts or chevrons. | Caret-only fold button, "TRANSPOSE", "+0.0 dB" / "-60 dB" / "+0 st" / "6.00 ms", peak readout above each meter, round chevrons for input levelling, gate settings and output status, input mode as text ("Mono In 1 ▾"). |
| Doubler | Showed 15.00 ms against the WebView's 6.00 ms. | Rune parsed a `delay` parameter; the engine stores `time`. Default 6 ms. |
| Preset toolbar | Large Publish button; New without ▾. | Boxed 30 px buttons: New ⊞▾, Edit, SAVE, SAVE AS, random, back/forward, share icon, ⋯▾. |
| Chain | Taller area; the selected node showed its delete button all the time; scene badges larger. | 150 px default (more when the chain wraps onto extra rows); delete on hover only; WebView badge sizes. |
| Tones tabs | Square tabs; "Library (Models & IRs)"; TONE3000 as text. | `pill_tab()` (the WebView `.tab-btn`), "Library", the TONE3000 logo. |
| Your Presets | Folder header, tag chips, small cards, sort buttons. | Rail of Recents / Favourites / All Presets and folders (rename and delete on hover); search, All/User/Factory, "Name A-Z ▾", count; cards with folder path, stars, Details and Load. |
| Library | Flat list; count 50 against 25; button-row filters. | Grouped by source pack (`toneId`/`groupId`, else the factory archive) with collapsible pack headers; LIBRARY and FOLDERS sidebar headings; All kinds ▾, ★, Tags ▾, Name ▾, Filters ▾ (architecture), ⋯ (import, rescan, remove unused). The count no longer adds the index to the library. |
| Settings | Top tab buttons. | A left rail (220 px); DSP and UI sub-tabs use `pill_tab()`. |
| Setlist | Pads replaced the whole page; flat "Empty Pad" tiles; "PERFORMANCE PADS" header. | The chain stays above the pads (with the split handle). Header "Add bank" \| Setlist/Effects \| PADS ▾. Bank strip as `setlistPads/view.ts`: the bank before (▼, or "First"), this bank (BANK n, name, "N of M paths visible", Edit; Save/Cancel/Delete while editing), the bank after (▲, or "Last"). Dashed tiles for empty pads: number, "Empty Path", "ASSIGN IN SETLIST" / "TAP TO LOAD" / "CURRENT", save button. The builder variant says "DROP A PRESET" / "DRAG TO MOVE". |
| Modals | 40 % backdrop; tuner titled "Chromatic Tuner"; metronome showed "APP". | 70 % backdrop on every modal, as `css/modals/*.css`; "Tuner", "Live Tuner"; "STANDALONE" / "HOST TEMPO" as `metronome.ts`. |
| Preset chooser | Dense list rows at the top of the window; no tag filter. | Opens under the preset bar; Presets / Multi-Rig pills; the standard tag chips as a filter; new-folder field above the list; Recents, Favourites, All Presets order; card rows with source badge and folder path, Details, "+ Mixer" / "In Mixer", rating. |
| Community | "TONE SHARING" card, Search and Refresh buttons, tag chips. | Sign In chip, section list, Cards \| List switch, share hint; "SEARCH COMMUNITY PRESETS" row with All tags ▾ and Clear. |
| Jam | Sidebar headings and icons. | The WebView's flat rail and its one hint card. |
| Riff Library | Buttons in a different order, tag chips, plain empty text. | New Riff (red dot), Import, refresh; search, Tags ▾, All/Favourites/Unused, Use Riff Preset checkbox; tip line; empty card. |
| Practice Tool | No projects; bare waveform. | Projects bar as `practiceTool/projectsPanel.ts`: saved projects ▾, Delete (confirms), name, Preset, Save, and the hint line. Projects live in the shared `practiceTool.projects` setting in the WebView's shape, so either UI recalls the other's. A recall opens the track and applies loops, active loop, volume, balance, speed, pitch and EQ once the file loads (`practice_projects.rs`, with a round-trip test). The player sits in a card with the file name, Browse File… and the drop hint. |

## Different on purpose

- **Header wordmark and search icon** (Rune only): Rune has no browser chrome, and the search opens the command palette (Ctrl+K), which the WebView reaches by keyboard only.
- **Fretboard colours follow the theme** rather than the WebView's fixed dark wood, so they stay readable in Light and Studio themes.
- **Listen in the Scale Guide header**, and the chord wheel in the summary while listening: Rune's listen toggle has no WebView equivalent to copy. The WebView marks heard notes on its own.
- **Global EQ "Reset Flat"** (Rune only): a convenience the WebView lacks, and harmless.
- **Theme flyout Layout row** (Auto/Full/Compact): Rune's own density switch. The WebView picks density from window size.
- **Preset Details disabled for factory presets**: same in both.
- **⋯ → Delete Preset**: disabled for factory presets in both. The first read of the screenshot was wrong.
- **Practice Tool score view, cursor and bar sync**: web-only by decision (see `nano-rune/README.md`).
- **A2 badges appearing late**: timing only. They show once model metadata arrives.

## Third pass: full end-to-end feature parity (2026-12-14)

Following the second pass, a full four-phase parity sweep closed almost every remaining visual and functional difference against the WebView:

| Phase | Area | Changes |
| --- | --- | --- |
| 1 | Control bar, effects, resource chooser | Fixed-width control-bar meter/peak readouts to prevent horizontal jitter during playback; Global Noise Gate flyout with Mode (`Gate`/`Swell`), Swell knob and WebView noise-floor meter; Graphic EQ translucent spectrum behind vertical sliders; Noise Gate / Multiband Gate learn meter; Mixer input cards; IR Cab full-rig warning, Radial/Proximity and Mics controls; removed non-WebView dynamics transfer plot; added TONE3000 tab to Effect Resource Chooser (`Library \| All Folders \| TONE3000`). |
| 2 | Remote images & Tones | Fixed embedded `RuneUiEditor.cpp` startup message buffering so Your Presets populates reliably on launch; added remote artwork loader (`Assets::remote_image`); rebuilt Community Presets with deterministic top accent stripes, pack thumbnails, creator avatars, compact icon actions and single-line List view; rebuilt Your Presets toolbar (`All tags ▾`, `Setlist` toggle), sorted folder tree and source-filtered counts; built full 4-mode TONE3000 browser (`Discover`, `Search`, `By Audio` Tone2Vec, `Favourites`) with Popular Captures hero/chart, Creators strip and stackable Tone Detail page (`More from creator`, `Similar tones`, pre-selected models). |
| 3 | Jam (Practice, Riffs, Backing Tracks, Scales) | Rebuilt Practice Tool stems from 6 columns into 6 stacked horizontal rows with per-stem interactive waveforms, loop region, playhead, card-wrapped tabs and active Quick Mix highlight; auto-reopens `practiceTool.lastProjectId` on startup; collapsed Riff Library row buttons into `Play` + `Star`/`Used`/`Edit`/`More ▾` dropdown and `Export: Auto ▾`; added auto-loaded 4-column YouTube Backing Tracks thumbnail grid (removed Clear YT Key) and global floating WebView2-backed YouTube player (`RuneBridge.cpp` + `RuneUiEditor.cpp`); taller 256 px Scale Guide fretboard and `"Listen marks the whole neck"` option. |
| 4 | Compact chain, FX Library, Output Status, MIDI, Settings | Compact icon-tile signal chain in short compact windows (`920×600`) so the effect panel stays visible; added `Composite Effects` category and user composites to FX Library; customisable Output Status flyout tiles persisted to `ui.outputStatus.items` with per-tile remove and `+ Add` dropdown; roomy `820×620` MIDI & Automation modal with underlined tabs, checkboxes, always-visible Channel and Bank Select dropdowns and slot table headers; segmented `Layout Density` control in Settings → User Interface and WebView's 6 Help Topic cards in Settings → Help. |

## Signal chain review (2026-12-17)

| Fault | Cause | Now |
| --- | --- | --- |
| The cable between wrapped lines came apart | It was three pieces, each placed on its own, that only met by chance | One path from the end of a line to the start of the next, drawn from the same measurements as the cards (`chain_strip.rs`) |
| Lines started at different places, and broke at the wrong card | Each line was centred alone, and breaks used estimated card widths and a guessed window width | Every line starts at the same left edge and the block is centred; breaks use the built cards' sizes and the measured stage |
| Extra lines were cut off | The stage grew by a fixed amount per line, whatever was on it | The stage fits its lines up to half the window (45% in a compact window), then scrolls |
| A short branch's cable stopped before the mixer | Branch cables had one fixed length | The last cable runs to the end of the branch, with routes in and out of the splitter and mixer |
| Cables only changed tint with the level | No signal-flow model | Cables and return cables light green, branch cables in their own colour, with pulses running along them. They light above -54 dB and go out 400 ms after the signal stops (`signal_flow.rs`, the WebView's rules) |

The pulses stop when the signal does, so a quiet chain still draws no frames. While audio plays, Rune now
draws at the display's rate instead of about 21 times a second: 1.0 ms of CPU a frame (median) for a 13-effect
chain at 1280x820 in the headless run.

A compact window shows tiles when cards would take more than their share of the height, until the user picks a
size with the handle. This replaces the rule added in the third pass for windows under 660 px high.

Checked with the `chain-split` and `chain-split-playing` scenes from 400x800 to 1920x1080, not inside the JUCE
window.

## Control bar and footer in narrow full windows (2026-12-17)

Between 980 and about 1150 px wide, the preset keys ran under TRANSPOSE and EQ, and the footer's demo buttons ran
into the tools. The keys now fit the measured room between the two knob groups: SAVE and SAVE AS lose their labels
first, then the keys close up, then the dividers go. The knobs' spacing follows the window's width, as on the
WebView, and no footer group is narrower than its buttons. Checked from 985 to 1600 px, and with Studio 1973's
wider meters.

## Phone widths (2026-12-17)

- **Top bar**: up to 540 px wide the preset has its own line, with CONTROLS and the actions under it, as on the WebView.
  The Factory and Unsaved badges show only where the name has room beside them.
  CONTROLS becomes an icon when its label would squeeze the preset's name on a one-line bar.
- **Footer**: it shows what fits, as `footerFit.ts` does. OPTIONS becomes an icon before anything leaves the bar. After
  that undo goes first, then repeat, the metronome, the tempo and the recorder. All of them are in the OPTIONS sheet, which gained Repeat demo audio and Record riff.
- **CONTROLS sheet**: its knobs and buttons wrap. They ran off the side, so Doubler, Out, EQ and Mute were out of reach.
- **Phone held sideways**: the rail closes up under 440 px high, so Settings stays on it without scrolling.

Checked from 320x640 to 920x600.

## Rows that ran off the side (2026-12-17)

`.wrap()` on a Rune row wraps text only and leaves its children on one line; `.flex_wrap()` wraps the children. About 75
rows had the wrong one, and others had neither.

- **Rows of buttons** use `fit_row` (`ui/fit_row.rs`). The row is measured with its labels. Where they don't fit, every
  button that has an icon shows the icon alone, with its name as the tooltip and accessible name. Only what still doesn't
  fit goes to another line. `narrow_icon` gives a text-only button an icon for this.
- **Rows of chips, tags, values and dropdowns** wrap. So do the layout designer's Add buttons, which share one plus icon.
- **Search boxes** in a wrapping row have a least width, so they no longer shrink to nothing.
- Tool buttons take the ink of a theme that draws their key. In Studio 1973 their icons were cream on cream.

Checked at 700 and 1000 px wide in the full layout and at 760x420 in the compact one.

## Dialogs and side menus on phones (2026-12-17)

- **Dialogs and flyouts**: every one takes its width and height from `fit_w` and `fit_h` (`app_state.rs`), so it never goes
  past the window. Wide tables, the Scale Guide neck and the layout designer's stage scroll sideways inside theirs. On a
  window under 700 px high, or on a phone with its picker open, the MIDI Mappings tab scrolls as a whole, since its list
  had no room under what is over it.
- **Side menus**: in the compact layout the menus of Tones, Jam, Settings and the FX Library become a strip of tabs over
  the page (`ui/side_menu.rs`). The strip scrolls sideways and brings the open tab into view. The Library's places are
  behind a button in its toolbar. The WebView keeps its side menus at these widths.
- **Preset lists** (Your Presets and the preset chooser): up to 600 px wide the folders are over the list.
- **Text fields**: one-line fields are now one line. They wrapped, so a long hint or name pushed the field taller.
- **Page changes**: in the upright layout the old page slid down and the footer rode up for about 0.2 s, so a quick tap
  could land on the footer. The parts of the stack now have keys and stay where they are.
- **Command palette**: centred. It was at the left edge, and its list could close up to nothing.
- **Selected tabs in Studio 1973**: cream text on a cream tab, at every size. `tab_bg` gives the raised surface where a
  theme's key colour would hide the text.

Checked at 320x640, 390x844, 740x360 and 760x420. At 1280x800 only the Jam search box changed, which is wider. Not
checked on a real phone.

## Open work items (Rune)

Resolved in the third pass from the list below: 2, 5, 12, 13 (Composite Effects), 17 (taller fretboard + Listen all positions), 19, 20, 22, 23, 24, 25, 27, 28, 29, 30.

Remaining optional/low-priority items:

- 13 (docking): FX Library opens as a centred modal rather than docked inside the effect panel.
- 17 (progression editor): Scale Guide custom progression editor card and chord-box strip under the neck.
- 18: Settings → Audio & MIDI Standalone device UI (exists in Rune; verify on live ASIO/WASAPI hardware).
- 26: Community `+ Create Pack` publishing modal.
