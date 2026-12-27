# Rune and Nano Q: performance regression check

2026-12-27, at c7a4f72d. Compared with the last measured state of 20 December: the app at b4042a37 with the
Rune library at b9cb10df. About 160 commits touched Rune in between, and 60 touched Nano Q.

## Result

- **One regression, in Rune: opening the preset chooser.** The list took about 570 ms to settle, up from 83 ms.
  Nano Q takes 116 ms. Fixed the same day: about 100 ms (see "The fix").
- **Nothing else measured got slower** by more than about one display refresh, in either UI.
- **Rune is still level with Nano Q or faster** on every other interaction here, and costs half its CPU while
  audio plays. Nano Q is still far cheaper at idle and at launch.
- Nano Q's preset list costs a third of the CPU it did to scroll: 26% of a core, down from 75%.

## The regression

The chooser opens on the preset that is playing. `nano-rune/src/ui/presets/lists.rs:44` got there with
`tx.scroll_to`, which glides on a spring. The chooser appears in one frame, then the list scrolls under the
pointer for another 0.6 s. Each opening costs 193 ms of UI thread time, up from 67 ms. Until the list stops, a
row could move away from a click; that follows from the glide and was not tested.

`instant_changes()` in `shell.rs`, which applies while Transition animations is off (the default), stops fades
but not scroll glides. `tx.scroll_to_instant` does the same without the glide.

## The fix

The chooser and the option lists (`enum_picker.rs:382`) now use `tx.scroll_to_instant`. Measured afterwards with
c7a4f72d and the same code plus the fix, in turn, three clean runs each, with both libraries in the `dist` profile:

| Rune | Before | After |
|---|---:|---:|
| Open the preset chooser, ms to 90% | 567 | 102 |
| UI thread time for each opening, ms | 286 | 136 |
| Last change after opening, ms | 697 | 98 |
| Separate screen changes for each opening | 31 | 2 |
| Close the preset chooser, ms | 83 | 83 |

- The list still draws its top for one frame before it jumps to the preset, because the scroll is asked for once the
  list has been laid out.
- **Option lists gained nothing.** Pickup Match's list of 258 choices already settled in two screen changes, about
  100 ms on a quiet machine, before and after. The change there only keeps the glide from appearing later.
- One run of the fixed version was dropped and repeated, because another window covered the app.

## Figures

Medians of three rounds. Times run from pressing the mouse button to 90% of the visible change. CPU is the UI
thread, as a share of one core.

| | Rune, 20 Dec | Rune now | Nano Q, 20 Dec | Nano Q now |
|---|---:|---:|---:|---:|
| Open the preset chooser, ms | 83 | **458** (cut short) | 117 | 116 |
| Close the preset chooser, ms | 80 | 80 | 90 | 90 |
| Select the noise gate, ms | 31 | 33 | 98 | 97 |
| Select the amp, ms | 31 | 33 | 100 | 115 |
| Open the tuner, ms | 81 | 81 | 97 | 97 |
| Play to Tones, ms | 79 | 85 | 100 | 98 |
| Play to Settings, ms | 67 | 82 | 83 | 101 |
| Settings to Play, ms | 67 | 84 | 100 | 116 |
| One knob move, p50 / p95, ms | 18 / 35 | 18 / 34 | 19 / 36 | 19 / 36 |
| One knob move while playing, p50 / p95, ms | 33 / 35 | 34 / 36 | 34 / 52 | 33 / 51 |
| Knob drag, updates/s | 59 | 59 | 39 | 41 |
| Preset list scroll, updates/s | 58 | 58 | 13 | 22 |
| CPU at idle | 11% | 11% | 3% | 3% |
| CPU while audio plays | 25% | 25% | 55% | 52% |
| CPU, knob drag | 39% | 39% | 20% | 22% |
| CPU, knob drag while playing | 42% | 42% | 75% | 74% |
| CPU, scrolling the preset list | 28% | 31% | 75% | 26% |
| GPU while audio plays | 8% | 9% | 33% | 31% |
| Launch to window settled, s | 3.3 | 2.5 | 2.3 | 2.4 |
| CPU used by launch, s | 8.8 | 9.4 | 1.4 | 1.5 |
| Private memory, start / end of run, MB | 290 / 327 | 334 / 389 | 325 / 405 | 336 / 394 |

The figures are from before the fix. The chooser's 458 ms is too low: these runs stopped recording 450 ms after the
press, before the glide had ended. With a longer recording it is 567 ms.

The display refreshes every 17 ms, so the 15-17 ms differences on Settings and Nano Q's amp are one refresh.
The chooser's list is a different design now (one line for each preset), so the scroll rows compare what a
player sees, not the same drawing.

## Changes that are not regressions

- **Rune's memory is up 44 MB at the start and 62 MB at the end** in the Stage theme, because its artwork now
  loads at its own size (`assets.rs`) and is drawn. In Dark it is 294 MB against 289 MB.
- **The first visit to Tones in Rune settles after about 0.5 s**, where it took 0.1 s. It now opens on Community
  Presets, as Nano Q does, and waits for the feed. The page itself appears in 0.1 s, and later visits have no
  such wait.

## Setup

- Ryzen 7 8845HS, Radeon 780M, 3840x2160 at 60 Hz, 175% scale, Windows 11. Window client 2218x1337 pixels.
- Release Standalone builds, with the Rune library in the `dist` profile that ships. Stage theme, a copy of a
  real library (654 presets, 750 models and IRs), the same preset and selected amp in every run.
- Four configurations in rotating order, three rounds, started only when nothing was compiling. Other programs
  kept the machine 11-15% busy. Mouse input was posted to the window, and changes were read from the screen.
- While playing, a built-in demo clip ran through the chain. The app's sound was muted in Windows.
- One Rune round lost 19 of its 27 quiet knob moves, when something else took the mouse. The other 521 of 540 knob
  moves, over all twelve runs, landed.

Not covered: DAWs, other GPUs, macOS, Linux, touch, the Jam page, and the WebView UI.
