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

**The footswitch** (`riffs.keepAutoRecord`) saves the last performance straight to the Riff Library,
since a player on stage is not looking at a dialog. A take waiting in New Riff is left alone.

## Design

| Part | Where |
|---|---|
| The ring, the segments, and reading them while they are written | `controller/AutoRecordBuffer` |
| Settings, messages and state | `controller/AutoRecordService` |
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
- Lining a kept take up with the metronome, even when the click was running.
- 24-bit files. Riff takes are 16-bit WAV, and this does not change that.
- Surviving a crash: writing the buffer to disk would break the memory-only promise.
