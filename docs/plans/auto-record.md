# Auto Record

Status: **built** (2026-12-24) in the engine and all three UIs. What the user sees is specified in
[ui-spec/shell.md](../ui-spec/shell.md#auto-record-menu) and
[ui-spec/practice.md](../ui-spec/practice.md#auto-record-takes); the messages are in
[user-interface.md](../user-interface.md). This file records how it works and why.

## What it is

You play something good and nobody pressed Record. While the standalone app runs, Auto Record keeps
the last stretch of dry guitar in memory, so it can be kept after it was played.

- It lives in a flyout on the footer's **Rec** button: on or off, how much to hold, and **Keep Last
  Recording**.
- On by default on desktop, off on Android and iOS, where the memory and the battery matter more.
- Nothing reaches the disk until a take is kept and saved.
- Standalone only: in a DAW the host does this job. There the footer has no **Rec**, the engine holds
  no buffer whatever the saved setting says, `setAutoRecord` changes nothing, and the footswitch is
  ignored.

## Behaviour

**It counts playing, not clock time.** With a plain rolling window, the silence while you put the
guitar down and reach for the mouse pushes out the start of the performance. So it pauses 8 s after
the last sound and starts a new segment, with a quarter second of lead-in, at the next. Rests under
8 s are recorded as they were, so timing inside a performance never changes. "Sound" is a peak over
twice the learned noise floor, held between -60 and -40 dBFS. An input that never falls below that
never pauses, and then this is a plain rolling window.

**Keep** offers the whole buffer as a riff take, with the marks round the last performance: the newest
segment with at least 3 s of sound (or the newest of all), and up to 1 s of ring-out. Saving writes the
marked part and up to 2 s either side.

**Saving or discarding the take clears it**, so that the next recording is not added to one already
dealt with. It clears up to where the take ended: what was played while New Riff was open is a
recording of its own. Until the take is saved or discarded the buffer goes on as it was, so a failed
save loses nothing.

**Keep and Continue**, in the flyout and on a footswitch (`riffs.keepAutoRecord`), saves the last
performance straight to the Riff Library in whole bars; see [below](#keep-and-continue). A take waiting
in New Riff is left alone.

## Design

| Part | Where |
|---|---|
| The ring, the segments, and reading them while they are written | `controller/AutoRecordBuffer` |
| Settings, messages and state | `controller/AutoRecordService` |
| Which bars Keep and Continue saves | `controller/BarCut.h` |
| Turning what is held into a riff take, or a saved riff | `controller/PluginControllerAutoRecord.cpp` |
| The settings: `riffLibrary.autoRecord.enabled` and `.seconds` | `app-settings.json`; kept per machine |
| The lengths offered | `autoRecordSecondsOptions` in `ui-shared.json` |
| The flyout | Web `ts/autoRecord.ts`, Rune `ui/footer/record_menu.rs`, Nano Q `ui/performance/RecordMenu.cpp` |

- **The tap comes before the DSP lock.** `ProcessAudio` drops a block when it finds the lock held, as
  during a preset load. Tapping inside it would leave holes in the recording.
- The audio thread does one copy and one peak scan a block: no allocation and no lock. The ring is
  allocated on the message thread, and readers copy the window and check that the writer did not
  reach it meanwhile.
- Clearing moves a mark on the message thread; the samples stay until overwritten. The audio thread is
  told, so that the next note starts a new segment.
- The longest lengths are shortened at high sample rates, to bound the memory. `effectiveSeconds` in
  `autoRecordState` is the length really in use.

At 48 kHz, 2 minutes takes 23 MB in mono and 46 MB in stereo; 10 minutes takes 115 and 230 MB. Keeping a
take briefly needs the same again.

## Not included

- The processed sound. A riff plays back through any preset, so the dry signal is enough.
- Lining a **Keep Last Recording** take up with the metronome, even when the click was running.
- 24-bit files. Riff takes are 16-bit WAV, and this does not change that.
- Surviving a crash: writing the buffer to disk would break the memory-only promise.

## Keep and Continue

Status: **built** (2026-12-30) in the engine and all three UIs. Checked live in each UI with a
test signal, two keeps in a row. The save writes the file on the message thread: a full 10 minutes in
stereo held it for 0.7 s (Release), so it has no worker thread.

A second way to keep, for a player who does not want to stop: one press saves the last performance as a
new riff, cut to whole bars, with no dialog. Recording goes on, and the next riff starts where this one
ended.

### What the user sees

- **Keep and Continue** in the **Rec** flyout, under **Keep Last Recording**, with the length it would
  save ("8 bars"). Disabled while that is no bars. It closes the flyout and reports "Riff saved".
- The footswitch (`riffs.keepAutoRecord`) does the same thing, labelled **Keep and
  Continue**. The address is the old one. No release had the uncut behaviour.
- The riff is named with the date and time, to the second, since two can be kept in a minute.

### Where the bars are

The tempo and time signature are the metronome's at the press. Bar lines are `origin + n * bar`:

| Case | Origin |
|---|---|
| The click ran without a break through the performance, at the tempo and meter set now. One turned off in the last bar still counts | The click's bar line, moved later by the looper's round-trip alignment |
| No click, or its tempo or phase changed on the way | The first note of the performance |
| No click, going on from an earlier Keep and Continue | That riff's end. When only a leftover under half a bar and then a second of silence follow it: the next note |

- **Start**: with a click, the first bar line no earlier than half a beat before the first note, so a
  pickup falls outside the marks. Otherwise the origin. When the ring has overwritten the beginning, the
  first bar line still held.
- **End**: the bar line nearest to now while playing, or nearest to the last sound once it is a second
  old. At least one bar; under half a bar there is nothing to keep, and it stays in the buffer.
- **A line still ahead** (at most half a bar) is waited for: the save is made when the recording gets
  there. Rounding down instead would turn a press just before the end of bar 8 into 7 bars. If
  recording pauses first, silence fills the rest.
- **The file** keeps up to 2 s either side, outside the marks, as Auto Record's takes do. Playback, the
  looper and export all use the marks, and a cut in the wrong place can be moved in **Edit riff**.

### What is cleared

- Still playing: up to the end bar line only. What was played since starts the next recording.
- Finished: everything, so no fragment is left behind.
- The save failed: nothing.

### How it works

- `AutoRecordBuffer` keeps for each segment its first note, and a bar line of the click with the stretch
  it held for. `AutoRecordService::Process` runs ahead of the metronome, so `TransportClock` still says
  where the block starts. A click that drifts over 20 ms from its line, changes tempo or restarts
  counts as another one. No lock and no allocation, as before.
- `CutToBars` in `BarCut.h` is pure arithmetic: a segment, the bar and the time now in; start, end and
  bars out. `performanceBars` in `autoRecordState` is the same sum, so the flyout shows what a press saves.
- `ChooseBars` settles the bars at the press and `TakeBars` hands them over once they are played; each idle
  tick asks. A press while one waits changes nothing, and a new length or device drops it with the buffer.

### Limits

- Without a click the bars are only as good as the tempo set and the player's timing. Nothing detects
  the tempo played.
