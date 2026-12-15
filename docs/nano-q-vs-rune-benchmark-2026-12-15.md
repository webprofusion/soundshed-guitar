# Nano Q and Rune: performance benchmark

2026-12-15, at fdb28cf6. The Rune host was fixed later that day in 306ec350: see
[After the host fix](#after-the-host-fix). The rest of this page describes both UIs before it.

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
tints the cables, so some of its advantage is that it draws less.

## After the host fix

`RuneUiEditor` now draws a frame only after input, an engine message, a resize or a repaint, while
something is animating, or when a Rune timer is due. Measured the same way, through the real host and
without the emulation:

| Rune | Before | After |
|---|---|---|
| Idle: CPU / GPU | 99.7% / 4.3% | 9.5% / 1.3% |
| Audio playing: CPU / GPU | 99.5% / 6% | 12% / 2.4% |
| Scrolling a 36-preset folder: CPU / frame rate | 99.5% / 60 fps | 61-65% / 57 fps |
| Knob drag to screen, p50 / p95 | 68 / 85 ms | 18 / 35 ms |
| Live resize, layouts per second | 7 | 21 |
| Message thread delay at idle, p50 / p95 | 10.8 / 27.8 ms | 0.1 / 1-2 ms |

These are from two rounds. A third was lost because the app was closed early in it. The log shows a normal
close and no crash, but what closed it was not recorded. Seven repeats of the same steps stayed open.

Dragging a knob still shows 99% of a core, because drawing at 60 fps waits in the driver as before.
At idle Rune draws about 20 frames a second, one for each batch of engine messages.

Checked in the running app: notifications time out, hover and page changes draw, a minimised window draws
nothing, and it is correct again when restored. Not checked: a silent engine, since it sends about 22
messages a second even with no audio device.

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
