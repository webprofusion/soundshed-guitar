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

## Different on purpose

- **Header wordmark and search icon** (Rune only): Rune has no browser chrome, and the search opens the command palette (Ctrl+K), which the WebView reaches by keyboard only.
- **Jam sidebar headings and icons** ("BACKING TRACKS", "PRACTICE & TOOLS"): the WebView's flat list with a hint card scans less well. Same five entries.
- **Fretboard colours follow the theme** rather than the WebView's fixed dark wood, so they stay readable in Light and Studio themes.
- **Listen in the Scale Guide header**, and the chord wheel in the summary while listening: Rune's listen toggle has no WebView equivalent to copy. The WebView marks heard notes on its own.
- **Global EQ "Reset Flat"** (Rune only): a convenience the WebView lacks, and harmless.
- **Theme flyout Layout row** (Auto/Full/Compact): Rune's own density switch. The WebView picks density from window size.
- **Preset Details disabled for factory presets**: same in both.
- **⋯ → Delete Preset**: disabled for factory presets in both. The first read of the screenshot was wrong.
- **Practice Tool score view, cursor and bar sync**: web-only by decision (see `nano-rune/README.md`).
- **A2 badges appearing late**: timing only. They show once model metadata arrives.

## Open work items (Rune)

Dropdowns still to convert, using the new `dropdown()`:
1. Tones → Library filters: All/NAM/IR, Any Arch/A2/A1 and Sort are button rows. The WebView has All kinds ▾, ★, Tags ▾, Name ▾, Filters ▾ and ⋯.
2. Tones → TONE3000 sort: Trending/Popular/Newest/Best Match → "Most Popular ▾".
3. Tones → Community tag chips → "All tags ▾".
4. Tones → Your Presets "Name A–Z" sort → dropdown.
5. Settings → User Interface layout density → dropdown or segmented control.
6. Setlist/pads count 4/6/8 → dropdown.

Layout and aesthetics:
7. Settings: top button tabs → the WebView's left vertical rail.
8. Tones tabs: the WebView uses pills and the TONE3000 logo. Rune's "Library (Models & IRs)" label is longer than the WebView's.
9. Footer: Rune shows labelled tool buttons on the left; the WebView uses centred icons, a "Theme" label rather than the theme name, and an A/B pair with a B slot. Rune also lacks the demo ⋯.
10. Toolbar: Publish is a large orange labelled button (the WebView uses a share icon), and New lacks its ▾.
11. Control bar: "CONTROLS" heading, "PITCH" (WebView: "TRANSPOSE"), and value formatting ("0.0dB" vs "+0.0 dB", "-60dB" vs "-60 dB", "+0st" vs "+0 st", "100Hz" vs "100 Hz"). The Doubler reads 15.0 ms against the WebView's 6.00 ms; check whether that is a different parameter or default.
12. Chain: Rune's chain area is taller. The selected node shows its hover buttons all the time. While editing an effect, or in compact layout, the WebView collapses the chain to icon tiles while Rune keeps the full chain, wrapped onto two rows.
13. FX Library: the WebView docks it in the effect panel area; Rune opens a centred modal. The Composite Effects category is missing.
14. Setlist pads: the WebView keeps the chain visible and replaces only the effect panel; Rune replaces the whole page.
15. Tuner: no scrim behind the modal.
16. Tones → Library: grouped by source pack in the WebView (Rune is flat; counts 50 vs 25). The folder tree shows edit and delete icons on every row rather than on hover.
17. Scale Guide: no progression editor (the WebView's Edit / New progression card). No "Listen marks the whole neck" setup option. Chord boxes sit in the summary rather than in a strip under the neck.

Feature gaps:
18. Settings → Audio & MIDI in the Standalone: driver, device, channels, rate, buffer, mute input, control panel and MIDI devices. Rune has the device UI, but the headless scene shows the plugin's "host chooses the device" text, so check it in the real Standalone.
19. Gate: Mode and Swell parameters.
20. TONE3000 Discover: hero and ranked list with images, the "By Audio" mode, and "Powered by TONE3000" attribution (check against the API terms).
21. Practice Tool: projects bar (saved projects, name, include preset, save) and the drop hint.
22. IR Cab: the "chain already includes a cabinet" warning, Radial/Proximity, the Mics toggle, and the "Choose an IR / Browse" drop zone.
23. Output status: customisable tiles.
24. MIDI: program-change channel and bank-select options.
25. Jam → Backing Tracks: no default results (the WebView searches "backing track"), and an unexplained "Clear YT Key" button.
26. Community: no Create Pack button or hint card.
27. Settings → Help: the WebView has topic cards; Rune has links. Settings → General: Data & Storage sits in a different place.

At parity (no action needed): the MIDI modal layout, Looper, riff record, the BPM popover, and the New and Edit preset menus.
