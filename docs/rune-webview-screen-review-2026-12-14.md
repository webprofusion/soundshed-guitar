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

## Open work items (Rune)

Fixed in the second pass, from the first list: 1, 3, 4, 6, 7, 8, 9, 10, 11, 14, 15, 16, 21, and the hint card from 26.

Dropdowns still to convert, using the new `dropdown()`:

2. Tones → TONE3000 sort: Trending/Popular/Newest/Best Match → "Most Popular ▾".
5. Settings → User Interface layout density → dropdown or segmented control.

Layout and aesthetics:

12. Chain: while editing an effect, or in compact layout, the WebView collapses the chain to icon tiles; Rune keeps the full chain (wrapped onto two rows in compact).
13. FX Library: the WebView docks it in the effect panel area; Rune opens a centred modal. The Composite Effects category is missing.
17. Scale Guide: no progression editor (the WebView's Edit / New progression card). No "Listen marks the whole neck" setup option. Chord boxes sit in the summary rather than in a strip under the neck. The WebView's fretboard is taller.
28. Practice Tool: the Loops / Tablature / Stems & Beat / Links tabs sit in a card in the WebView.
29. MIDI modal: the WebView is a large modal with underlined tabs, checkboxes and a slot table; Rune's is compact. Same settings.

Feature gaps:

18. Settings → Audio & MIDI in the Standalone: driver, device, channels, rate, buffer, mute input, control panel and MIDI devices. Rune has the device UI, but the headless scene shows the plugin's "host chooses the device" text, so check it in the real Standalone.
19. Gate: Mode and Swell parameters.
20. TONE3000 Discover: hero and ranked list with images, the "By Audio" mode, and "Powered by TONE3000" attribution (check against the API terms).
22. IR Cab: the "chain already includes a cabinet" warning, Radial/Proximity, the Mics toggle, and the "Choose an IR / Browse" drop zone.
23. Output status: customisable tiles.
24. MIDI: program-change channel and bank-select options.
25. Jam → Backing Tracks: results are a list; the WebView shows a 4-column grid of thumbnail cards (title, channel, star) and opens with "backing track" searched. Rune has no loader for remote images, which the grid needs first. Both need a YouTube key in `jam.youtubeApiKey`. The "Clear YT Key" button is still unexplained.
26. Community: no "+ Create Pack" (the pack flow is not in Rune).
27. Settings → Help: the WebView has topic cards; Rune has links. Settings → General: Data & Storage sits in a different place.
30. Practice Tool: the WebView reopens the last project on start (`practiceTool.lastProjectId`); Rune stores it but does not reopen it.

At parity (no action needed): the MIDI modal layout, Looper, riff record, the BPM popover, and the New and Edit preset menus.
