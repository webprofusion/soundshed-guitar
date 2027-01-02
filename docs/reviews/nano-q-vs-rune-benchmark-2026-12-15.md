# Nano Q and Rune: performance benchmark

2026-12-15, at fdb28cf6. The Rune host was fixed later that day in 306ec350: see
[After the host fix](#after-the-host-fix). [iOS Simulator](#ios-simulator) and [iPad mini 2](#ipad-mini-2)
have later measurements on iOS.
The rest of this page describes both UIs on Windows before the fix.

## Result

Neither UI wins outright, and each has one serious fault that a small change should fix.

- **Nano Q is the better UI today.** It is nearly free at rest, starts about 0.9 s sooner, switches
  pages and selects effects faster, and uses 55-75 MB less memory.
- **Rune cannot ship with its current host.** It uses a whole CPU core on the message thread all the
  time, even at rest. The host asks for a frame 60 times a second whether or not anything changed, and
  each one waits for the display. The Rune host is commented out of the JUCE build at the moment.
- **With an on-demand host, Rune is competitive.** It costs a quarter of Nano Q's CPU and a tenth of its
  GPU while audio plays, and it scrolls the preset list at 56-60 fps.
- **Nano Q's preset list scrolls at 7-10 fps.** It re-measures truncated descriptions on every paint.

## Setup

- Ryzen 7 8845HS, Radeon 780M (driver 32.0.31021.5001), 3840x2160 at 60 Hz, 175% scale, Windows 11.
- Both UIs ran inside the same Release build of the JUCE standalone app, so the engine, message thread
  and audio were the same. Only `ui.runeNativeEditor` differed.
- Window 2240x1400 physical pixels, Dark theme, the same preset and selected effect, and a copy of a real
  library (653 presets, 745 models and IRs). Every launch started from the same profile.
- Three rounds in rotating order, with no user input during any measured window. Tables show the
  median. Except where noted, rounds agreed closely.

| Name | What it is |
|---|---|
| Nano Q | As it ships |
| Rune, as hosted | Rune with `RuneUiEditor` as written |
| Rune, on demand | The same DLL, but a frame runs only after input, a resize, a wake or an engine message, while animating, or every 500 ms |

The on-demand case was emulated by a forwarding DLL between the host and Rune. It is not in the product.
The Rune host was enabled in a private build only.

## Cost

CPU is the UI thread as a share of **one core**. GPU is the process's share of the GPU.

| | Nano Q | Rune, on demand | Rune, as hosted |
|---|---|---|---|
| Idle: CPU / GPU | 1.7% / 0% | 9.6% / 2.0% | **99.7%** / 4.3% |
| Audio playing: CPU / GPU | 48% / 28% | **12% / 3%** | 99.5% / 6% |
| Dragging a knob: CPU / GPU | 32% / 14% | 99% (about 44% is work) / 5% | 99.7% / 4% |
| Playing and dragging: CPU / GPU | 79% / 55% | 98% (includes waiting) / 8% | 99% / 7% |
| Scrolling a 36-preset folder: CPU / GPU | 94% / 5% | 61% (about 27% is work) / 12% | 99.5% / 12% |
| Private memory, start / end of run | 289 / 316 MB | 364 / 371 MB | 361 / 372 MB |
| GPU memory, dedicated + shared, start | 132 MB | 147 MB | 147 MB |

Memory is for the whole app, engine included. The engine adds about 15% of a core while playing, not
included above.

**Waiting and work.** When Rune draws continuously, the AMD Direct3D 12 driver spins on the UI thread until
the display is ready. That burns CPU and blocks the message thread, but it is not Rune's drawing. Stack
sampling put Rune's own work at 7.3 ms per frame for a knob drag, 4.6 ms for the folder scroll and 4.3 ms
at idle. Other drivers may sleep here instead, which was not tested.

## Responsiveness

| | Nano Q | Rune, on demand | Rune, as hosted |
|---|---|---|---|
| Launch to window settled | **2.5 s** | 3.4 s | not measured |
| CPU used in the first 7 s | **2.4 s** | 10.1 s | not measured |
| Knob drag to screen, p50 / p95 | 18 / 35 ms | 18 / 35 ms | 68 / 85 ms |
| Select an effect, first / final change | **33 / 33 ms** | 168 / 240 ms | 174 / 243 ms |
| Switch page, first / final change | **29 / 29 ms** | 60 / 474 ms | 91 / 491 ms |
| Open the preset chooser, first / final change | 244 / 244 ms | 125 / 259 ms | 157 / 290 ms |
| Scroll a 36-preset folder | **7 fps** | 56 fps | 60 fps |
| Scroll all presets | **10 fps** | 60 fps | 60 fps |
| Live resize, layouts per second | 32 | 21 | 7 |
| Message thread delay at idle, p50 / p95 | 0.1 / 0.1 ms | 0.1 / 1.6 ms | 10.8 / 27.8 ms |
| Message thread delay while playing, p50 / p95 | 0.1 / 12.6 ms | 0.1 / 3.6 ms | 11.0 / 29.0 ms |

- Launch is the median of six warm starts. Rune's very first run on the machine took 3.8 s just to create
  its window, against 1.3 s when warm, probably because shader and driver caches were cold.
- Page switching and the chooser are animated in Rune, so part of the final time is deliberate. The time to
  the first change is the fairer comparison.
- "All presets" is not like for like: Rune shows 38 a page, Nano Q lays out all 568. The folder scroll is.
- Nano Q's selection time varied more than the rest, at 30, 33 and 56 ms.

**Stage theme.** One round of Nano Q and on-demand Rune gave the same picture. The exception was Nano Q's
list, at 24 fps for all presets and 9 fps for the folder.

## Causes

**Rune's idle core.** `RuneUiEditor::idleTick` calls `rune_ui_frame` on every 60 Hz tick and ignores its
result. On Windows, Rune presents a frame on every call. About 85% of the time is the driver's wait. The fix
is to run frames only when needed. The ABI returns "drew" and "animating", but it does not expose when Rune
next wants to wake, and the 500 ms poll used here stands in for that.

**Nano Q's list.** About 80% of the UI thread's time is in `Ellipsize`, called by `PresetCard::DrawContent`
(`nanoq/src/ui/presets/PresetChooser.cpp`). `Ellipsize` (`nanoq/src/ui/widgets/TextDraw.cpp`) removes one
character at a time from the end and shapes the text again each time. A long description takes dozens of passes
per card on every paint. A binary search, or keeping the result until the text or width changes, would remove
most of it. Many other widgets use the same function.

**Rune's knob drag.** About 22% of the sampled time is copying and freeing the library's resource list. The
effect panel clones the full list each time it is built (`nano-rune/src/ui/effect_panel.rs:722`). Borrowing it
would avoid that.

**Nano Q while playing.** It paints 46 times a second and covers 11.6 windows' worth of area each second.
The moving light on the signal cables is part of that. Rune redraws about 21 times a second and only
tints the cables, so some of its advantage is that it draws less. (Since 2026-12-17 Rune runs the same
light along its cables, so every "audio playing" figure for Rune here is from before that.)

## After the host fix

`RuneUiEditor` now draws a frame only after input, an engine message, a resize or a repaint, while
something is animating, or when a Rune timer is due. Measured the same way, through the real host and
without the emulation:

| Rune | Before | After |
|---|---|---|
| Idle: CPU / GPU | 99.7% / 4.3% | 9.6% / 1.4% |
| Audio playing: CPU / GPU | 99.5% / 6% | 12% / 2.4% |
| Scrolling a 36-preset folder: CPU / frame rate | 99.5% / 60 fps | 61% / 57 fps |
| Knob drag to screen, p50 / p95 | 68 / 85 ms | 18 / 35 ms |
| Live resize, layouts per second | 7 | 19 |
| Message thread delay at idle, p50 / p95 | 10.8 / 27.8 ms | 0.1 / 1.4 ms |

Medians of three rounds. Two other runs ended early because the app was closed. The log shows a normal close
and no crash each time, but what closed it was not recorded. Six repeats of the same steps stayed open for
their full 25 seconds, and so did a complete benchmark round.

Dragging a knob still shows 99% of a core, because drawing at 60 fps waits in the driver as before.
At idle Rune draws about 20 frames a second, one for each batch of engine messages.

Checked in the running app: notifications time out, hover and page changes draw, a minimised window draws
nothing, and it is correct again when restored. Not checked: a silent engine, since it sends about 22
messages a second even with no audio device.

### One frame for each refresh (2026-12-17)

Once Rune moved a light along the signal cables, playing made it draw all the time, and the waiting came back. A
60 Hz timer asked for frames slightly faster than the display took them, and every click, key and wheel notch
asked for another, so the queue was always full and each frame waited in the driver. `RuneUiEditor` now draws at
most one frame for each refresh, timed by `juce::VBlankAttachment`. Same PC, window and library as above, in the
Stage theme, with one run of each build:

| Rune | Before | After |
|---|---|---|
| Audio playing: message thread CPU | 99% | 20% |
| Audio playing: message thread delay, p50 / p95 | 10 / 28 ms | 0.1 / 2.6 ms |
| Audio playing: select an effect, first change p50 | 132 ms | 51 ms |
| Audio playing: knob to screen, p50 / p95 | 60 / 85 ms | 18 / 22 ms |
| Knob drag, quiet: message thread CPU | 99% | 50% |
| Preset list after 2 s of wheel at 120 notches a second: keeps moving for | 2.1 s | 0 s |
| Live resize, layouts per second | 11 | 19 |

Input was posted to the window, not made with a real mouse. Not measured in a DAW, or on macOS or Linux.

**Page changes are instant since the same day.** They started within about 30 ms but took 0.2-0.5 s to settle,
because Rune fades new elements in over 0.3 s by default. The shell now turns that off in the build that shows
another page, or another tab of Tones, Jam or Settings (`AppState::page_changed`). Overlays still fade.
Settings > User Interface > Transition animations (off by default) brings the page fade back. Time to
settle, p50 of 8 changes: Play and Settings 459 to 31 ms, Play and Tones 499 to 49 ms, Play and Jam 217 to 25 ms.

## iOS Simulator

Measured later the same day on an iPad Air 13-inch (M3) Simulator, iOS 26.3, on an Intel Mac, with Release
builds of both apps. Read these as **Rune against Rune** first: in the Simulator Nano Q draws on the CPU
(Quartz), where a device uses Metal, so its drawing costs here are much higher than on an iPad. These
figures leave out the GPU altogether, and they misled us: the Rune build that looks faster here took over
a quarter of a second to draw a window on an iPad mini 2.

Three changes to Rune came out of it:

- **Meters repaint without building the view.** `live_levels.rs` binds meters, signal lights, cables and
  level labels to values that repaint by themselves. Before, every level message rebuilt the whole view.
- **No GPU frame when nothing changed.** Rune's iOS host drew a frame for every wake. A patch to Rune
  (`nano-rune/ios/patches/rune-embed-host.patch`) compares with what is on screen first, as Rune's
  Android host already does.
- **The effect panel borrows the resource list** instead of copying it on every build.

Main thread as a share of one core, and the time one burst of its work takes:

| | Nano Q | Rune before (306ec350) | Rune after |
|---|---|---|---|
| Idle | 1.1% | 4.4% | 0.8% |
| Audio playing | 80%, p95 42 ms | 4.5% | 3.1%, p95 3.8 ms |
| Dragging a knob | 17.6%, p95 31 ms | 7.0% | 3.2%, p95 6.0 ms |
| Selecting four effects | 8.6%, p95 94 ms | 5.7% | 3.2%, p95 10.6 ms |
| Switching page four times | 23%, p95 57 ms | 7.3% | 10.9%, p95 8.9 ms |
| Dragging the community list: frame spacing p50 / p95 | 8.2 / 33.5 ms | not measured | 11.4 / 21.0 ms |
| Dragging the community list: longest burst | 104 ms | not measured | 7.6 ms |
| Cold launch to the full UI, median of 10 | 2.1 s | not measured the same way | 1.3 s |
| Memory footprint | 217 MB | not measured | 60-62 MB |

- The two page-switch runs for Rune are not comparable: the second was spaced out by screenshots, so more
  animation frames fell inside it.
- Launches alternated between the apps and were timed from screen recordings. Rune took 0.79-1.59 s and
  Nano Q 1.95-2.32 s, leaving out one Nano Q run that the timer misread as 0.15 s (it is in the median).
- The memory figures are single readings. Nano Q's was taken with the community list loaded, Rune's was not.
- Nano Q animates a light along the signal cables and Rune only tints them, which is part of the playback
  difference.

Main thread figures say nothing about the GPU's time. The next section has that for an old iPad.

Seen in Nano Q along the way, not investigated: a scroll that starts on a community card opens that card when
it ends, and with the microphone denied its input meter stays at about 21 dB after playback stops, so the app
keeps drawing.

## iPad mini 2

Rune, measured on the device the same day (A7, 2048x1536, iOS 12.5.8, legacy Release build). A temporary
benchmark inside the app redrew the whole window for 2 s at a time and read the GPU's own start and end times.
Nano Q's figures are older ones from the same iPad model, in `docs/plans/nano-q-ios.md`. They were timed
another way and on other screens, so compare them roughly.

Rune's Metal backend needs iOS 16, so on this iPad it draws through wgpu. There it drew every shape with one
general shader, and the A7 is slow at that. `nano-rune/ios/patches/rune-old-gpu.patch` adds a small shader for
each kind of shape (see `nano-rune/README.md`).

| Whole window, Play page | Nano Q | Rune, one general shader | Rune, with the patch |
|---|---|---|---|
| GPU | 50-80 ms | 322 ms | 39 ms |
| Main thread | about 48 ms (31 recording, 17 submitting) | 4 ms | 5-6 ms |
| Frames per second, redrawing continuously | not measured | 5.7 | 35 |

Rune's main thread time is for drawing an unchanged view again, so it leaves out building one.

The same build in normal use, scrolling and switching pages for about half a minute. Each figure is an average
over about a second:

| | Nano Q | Rune, with the patch |
|---|---|---|
| Small redraws (under 10% of the window), GPU | not split out; 52 ms in all | 6-16 ms |
| Small redraws, main thread | 13 ms recording | 4-16 ms |
| Larger redraws (27-75% of the window), GPU | not measured | 18-49 ms |
| Larger redraws, main thread | not measured | 6-44 ms |
| Larger redraws, frames per second | not measured | 12-56, mostly 29 or more |

- The slowest larger redraws (12 and 25 frames a second) were over two seconds in a row, and took about 40 ms on
  the main thread, half of it or more building the view.
- Opening a page with new pictures stalled in that build: two page changes ran at 10 frames a second for about
  a second, with longest main thread bursts of 174 and 294 ms. The main thread was freeing large upload buffers
  and textures. The patches now write pictures straight into shared memory and free large ones on another
  thread. The next section is measured with that.
- The audio engine was not driving a real device, as it does in Nano Q.

### The same script in both apps

Both apps then ran one script on the same iPad: the Stage theme, zoom 1.25 and the same factory presets, opening
each page and loading four presets, all of it twice. Temporary code inside each app timed it the same way. One
run of each build, on screen, with nobody touching the iPad.

| Average | Nano Q | Rune, first build | Rune now |
|---|---|---|---|
| Redrawing the whole window, unchanged view | 25 fps | 40 fps | 41 fps |
| Redrawing the whole window, view rebuilt | 25 fps | 44 fps | 44 fps |
| Opening a page, first visit (five pages) | 76 ms | 57 ms | 35 ms |
| Opening a page, second visit | 65 ms | 33 ms | 24 ms |
| Loading a preset, first time (four presets) | 289 ms | 66 ms | 67 ms |
| Loading a preset, second time | 90 ms | 61 ms | 64 ms |
| GPU time for opening a page, first visit | 22 ms | 92 ms | 30 ms |
| GPU time for opening a page, second visit | 23 ms | 29 ms | 29 ms |

Opening times run from the command until the app has handed its first new frame to the GPU, so they leave out
the GPU's own time, which has rows of its own. Nano Q's first presets include one of 872 ms; the other three took
72 to 109 ms. Nano Q records the whole window again either way, so its first two rows are the same work.

| Opening | Nano Q, first / second visit | Rune now, first / second visit |
|---|---|---|
| Tones | 51 / 40 ms | 53 / 20 ms |
| Jam | 37 / 51 ms | 37 / 19 ms |
| Setlist | 80 / 52 ms | 23 / 22 ms |
| Settings | 114 / 88 ms | 26 / 24 ms |
| Play | 97 / 92 ms | 35 / 34 ms |

- **Tones and Jam were the last pages slower than Nano Q**, at 107 and 66 ms in the first build. On
  the first visit Jam now matches it and Tones is 2 ms behind; both are faster on the second. Nano Q's first
  frame of Tones is not the finished page: it drew ten, over 2.5 s with the main thread 19% busy. Rune draws the
  page in one.
- **The GPU times are a rough guide only.** They add up command buffers that overlap, and may include waiting, so
  they don't say when a frame reaches the screen. By this count Rune takes longer on every page but Play, most of
  all on the first visits to Tones (41 ms against 17) and Jam (18 against 8). When frames appear wasn't measured.
- **The iPad slows itself down.** The same visit to Tones takes 16 ms of layout and drawing after a rest and about
  45 ms after sustained load. The first visits come straight after six seconds of redrawing the whole window.

What made opening a page faster, after the shaders:

- Pages not yet opened are laid out and uploaded while the app is still (`src/rehearsal.rs`), with room for
  2 MB of text layouts so that the last page does not push out the first. The scale guide's data is asked for then too.
- New glyphs are filled by a shader that has only the glyph code.
- "Your Presets" builds the rows in view first and the next ones a moment later, and fits its columns to the
  width by Nano Q's rule. Before, it built every card, in three columns however narrow.
- Buttons, tabs, stars and scale dots are one element each, not a box around a text. Layout and drawing cost
  about the same for every element, whatever it shows.

Two later changes have not been timed on the iPad, so the tables leave them out:

- The main thread keeps small freed blocks for its next allocations (`src/small_alloc.rs`, iOS only). With the
  cache switched on and off in one build, in an iPad mini Simulator, layout and drawing took 1.65 ms against
  1.98 for Settings, about 5% less for Jam and Setlist, and about the same for Tones and Play.
- A folder in "Your Presets" builds its rename and delete buttons only when pointed at or selected. With the six
  factory folders that is about 24 fewer elements, out of some 330. Its effect on speed was not measured alone.

Link-time optimisation made no clear difference in the Simulator and took 24 minutes to build, so it is not used.

Rune's longest pause in the script was 54 ms, and Nano Q's was 806 ms. Rune's shaders were ready 2.1 s after the
first launch following an install, and 0.8 s after each of the next two, because iOS keeps the compiled ones.

The faster shaders draw the same picture. In the Simulator the Play page in the Stage theme, 2048x2732 pixels, came
out the same with the patch as with Rune's own shaders, apart from the clock in the status bar and 5 other pixels.

### After the move to Rune `09d65b0d` (2 January 2027)

That Rune no longer has wgpu, so on this iPad it now draws through its own Metal backend, brought back to iOS 12 by
`nano-rune/ios/patches/rune-legacy.patch`. One run of a test build that logged each frame, opening every page twice
with a rest of three seconds between pages.

| Play page, redrawing as the app runs | First build on the new Rune | Now |
|---|---|---|
| Window redrawn for each change | all of it | under 10% in 301 of 355 frames, all of it in 12 |
| GPU, per frame | about 70 ms | 5-9 ms |
| Main thread, per frame | 2 or 16 ms | 16 ms |
| Frames per second | 14.5 | up to 55 |

| Opening a page, GPU | First visit | Second visit |
|---|---|---|
| Tones | 30 ms | 22 ms |
| Jam | 10 ms | 10 ms |
| Setlist | 27 ms | 30 ms |
| Settings | 7 ms | 7 ms |
| Play | 44 ms | 48 ms |

- **Don't compare these with the tables above line by line.** The app was in its wide layout, at another zoom, and
  the pages were opened by another script. The two columns of the first table also differ in layout.
- Opening Jam, Setlist, Settings and Play took the main thread 27-65 ms, against 19-37 ms in December. The layout, the
  zoom and the rests between pages all differ, so this does not show whether the new Rune is slower. Tones has no
  figure: the log itself slowed it down.
- **One thing changed after that run and has not been timed on the iPad.** Since 23 December a tooltip on the Play
  page's effect panel had read the live levels, so each level from the engine rebuilt the page. That probably accounts
  for most of the 16 ms above, and it also meant the app never counted as still while that page was open, so the
  other pages were not prepared in advance. The iOS 12 build no longer reads them there. In the Simulator, Tones,
  Jam, Setlist and Settings are now all prepared within seconds of the app being left alone.
- Making the small shaders took 0.7 s in the background. When they were ready, counted from launch, was not measured.

## Limits

- One machine, one GPU vendor, one window size. Not tested in a DAW or with several instances open.
- Nano Q frame rates count paints. For list scrolling they were checked against actual screen changes
  (8.0 a second against 8.5 paints).
- `DrawProbe` wraps the main frame and not popovers, so its draw times leave out the preset chooser.
- The stack sampler pauses the thread, so the "work" shares are estimates.

## Differences noticed along the way

Seen with the same profile, and not investigated:

- Nano Q shows the gate on and Rune shows it off.
- Favourites shows 12 presets in Nano Q and 13 in Rune.
- After a knob drag Rune marks the preset unsaved and Nano Q does not.
- In Stage, Nano Q draws some preset descriptions on two lines, over the rating.
