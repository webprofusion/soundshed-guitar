# Rune performance on the Play screen and in dialogs

Windows desktop, 20 December 2026. The results below cover the Windows
knob latency fix. The [evening comparison](#evening-desktop-repeat) and
[morning baseline](#morning-desktop-baseline) used earlier builds.

## Windows knob latency fix

**Rune now matches WebView and Nano Q for knob response after preset
changes on this machine.** The median move took 35 ms in Rune and about
37 ms in both other editors. With the same instrumented host and two
launches per Rune build, the change reduced median latency by 23%.
The main improvement was avoiding an occasional extra display refresh.
The earlier 62 ms observation was real, but preset loading did not
consistently trigger it.

Rune is ready for wider desktop testing of these flows. Before making it
the default, I would still check DAW hosts, larger libraries, dense chains
and sustained playback on other GPUs. The screen measurements do not test
audible latency, knob accuracy or the audio thread.

### Is the delay specific to presets?

The earlier 62 ms post-switch result warranted investigation. It did not
reproduce consistently as a preset-specific cost. I added temporary timing
probes to the Windows host around mouse dispatch and the call to
`rune_ui_frame`. With the original DLL in one session, the median visible
delay over 18 moves each was 35 ms on the initial rig, 37 ms after opening
and closing the chooser, and 37 ms after four switches back to the same rig.
The test discarded its own unsaved knob edit in the isolated profile.

The slower presentation also occurred on a fresh rig. In that run, median
input to frame return was 16 ms and the median interval from frame return
to visible change was 35 ms. In a faster run after switching, the corresponding
medians were 19 ms and 17 ms. The pointer handler itself took under 0.1 ms
at the median. These exploratory runs overlapped a build and are used only
to locate the delay. The last interval includes the compositor, scan timing
and desktop capture. The probes did not measure GPU completion.

[JUCE](../../juce/source/RuneUiEditor.cpp) already paces Rune to one draw per
display refresh. With the animated signal chain playing, the editor can
still keep a frame queued ahead of new input. The embedded Windows surface
supports a maximum of one or two frames in flight. Removing one queued
refresh could save about 17 ms at 60 Hz.

### Original and modified Rune under the same workload

The [Windows embed](../../nano-rune/src/embed_ffi.rs) now requests one frame
in flight instead of Rune's default two. Other platforms, parameter messages
and audio processing are unchanged. The Rust change passed formatting and
the optimized DLL build. I tested the DLL from scratch storage, leaving the
installed application and the repository's build outputs alone.

Each row is a new process with the same profile seed and instrumented host.
I switched four times before moving the amp input knob. Each run used 36
moves of 72 physical pixels, alternating directions, with a 250 ms capture
window and a 0–16 ms offset before each move. The clock starts at the move.
The middle columns are medians in ms. The last column counts visible updates
during a separate three-second drag.

| Run | Input to frame return | Frame return to screen | Input to screen | Drag updates/s |
|---|---:|---:|---:|---:|
| Original 1 | 15.4 | 36.7 | 51.4 | 59 |
| Modified 1 | 15.8 | 19.9 | 35.1 | 59 |
| Modified 2 | 15.5 | 20.4 | 35.1 | 58 |
| Original 2 | 18.1 | 19.5 | 37.8 | 59 |

The stage medians need not sum to the end-to-end median. Across 72 moves
per build, median latency fell from 45.5 to 35.1 ms (23%) and nearest-rank
p95 fell from 59.2 to 43.3 ms (27%). There were only two launches per build,
so the p95 describes this sample. The slower original run spent an extra
refresh between the frame returning and the pixels appearing. The other
original run was already close to the modified builds.

I also checked for extra waits on the message thread. The p95 time inside
the frame call across frames during the stepped drag was 9.3 ms in both
original runs and 9.2–9.4 ms with the change. During continuous dragging
the thread used 44–51% of one core originally and 42–49% with the change.
With signal present and no input for three seconds after dragging, it used
22–42% originally and 44% in both modified runs.

In a follow-up I ran the modified, original, original and modified builds,
each with four preset switches and 18 moves followed by nine seconds of
playback without input. Mean message-thread use over those intervals was
50.0% of one core originally and 50.6% with the change. I could not establish
a CPU regression. System load varied substantially. During the moves the
host drew 26–59 frames/s and the screen medians were 37, 63, 83 and 71 ms
in run order. I kept these separate from the 36-move comparison. The queue
limit cannot guarantee low latency when frames themselves miss refreshes.

### Three-editor check without tracing

Each editor ran two sessions, first the post-switch sequence and then a
fresh copy of the same full rig. Both used 36 varied-timing moves per
editor. The order was WebView, Rune, Nano Q for the first session and the
reverse for the second. A three-second continuous drag followed each series.

| Amp input control | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| Fresh, median / p95 ms | 35 / 46 | 34 / 43 | 39 / 58 |
| After four switches, median / p95 ms | 37 / 45 | 35 / 45 | 37 / 53 |
| Fresh drag, visible updates/s | 57 | 59 | 45 |
| Post-switch drag, visible updates/s | 56 | 58 | 46 |

Rune stayed within one refresh of both references. The earlier gap between
the fresh and post-switch results disappeared in this run. Sub-frame
differences on this display cannot establish a winner.

All three choosers remained open for the four changes. From releasing the
row to seeing the new title, the sequence in ms was 538, 107, 90, 88 for
WebView, 92, 73, 73, 90 for Rune and 91, 69, 87, 58 for Nano Q. One first
load per editor says little about cold starts. These are visual timings.

All three editors selected the expected title in 10/10 additional trials
and kept the chooser open. Five presses per editor landed 100–102 ms after
releasing the chooser button and five landed 350–353 ms afterwards.

### Signal chain and dialogs

Median milliseconds to 90% visible change from button down, with a 45 ms
hold, four cycles and two bypass toggles per editor. The motion rows show
the ranges over two runs, in visible changes per second.

| Action | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| Select gate | 80 | 53 | 108 |
| Return to amp | 69 | 54 | 100 |
| Open preset chooser | 141 | 105 | 100 |
| Close preset chooser | 103 | 104 | 112 |
| Open tuner | 95 | 102 | 110 |
| Close tuner | 107 | 105 | 118 |
| Bypass switch appearance | 317 | 158 | 270 |
| Tuner indicator, changes/s | 23–24 | 59–60 | 19–40 |
| Scrolling, changes/s at 12 notches/s | 47–48 | 59 | 12 |

Treat these as functional and timing spot checks. Background load varied
during the sequential Nano Q, WebView and Rune runs. For example, an extra
drag check during the dialog pass ranged from 14 to 33 visible updates/s
in Nano Q, 38 to 58 in WebView and 59 in Rune. Some WebView capture intervals
exceeded two refreshes. The separate knob runs above had steadier capture.
The current results support fast effect changes and smooth tuner motion in
Rune. They do not establish a new cross-editor ranking for dialog latency.

### Build and limits

The [test setup](#test-setup-and-limits) used the same Windows machine,
60 Hz display, Release standalone objects, factory presets, changing test
tone and isolated profiles. The Rune source reference was `b4042a37`.
The original optimized DLL had SHA-256 prefix `c69c05db0e80f05d`, the
modified `dist` DLL `9f7d3a74cc0f2d81`. Host objects and UI assets were
existing local builds. The final measurements ran after the test DLL build
finished. Unrelated background work continued. Earlier timing runs during
compilation were excluded from the comparison. The rapid-click checks
test outcomes, so I retained the reference results collected during the build.

## Evening desktop repeat

This comparison preceded the Windows knob latency fix above.

**Rune is ready for wider desktop testing on the Play screen.** It meets the
morning target for effect selection and dialogs on this machine. The gate and
amp controls now appear in about 50 ms, alongside WebView. The preset chooser
and tuner open in about 90 ms in all three editors. Rune also keeps the chooser
open while auditioning presets.

I would keep the current default until testing longer chains, large preset
libraries and a plugin hosted in a DAW. The main remaining performance gap
is knob feedback after switching presets. Rune took 62 ms to show a move
compared with 45 ms for WebView and 34 ms for Nano Q in the larger repeat.

### Effect changes and dialogs

Median milliseconds from button down to **10% / 90%** of the visible
change in the same regions as the morning baseline. The 45 ms button hold
is included. Each editor ran four cycles plus two bypass toggles.

| Action | WebView | Rune | Nano Q | Earlier Rune, 90% |
|---|---:|---:|---:|---:|
| Gate controls | 50 / 50 | 48 / 48 | 89 / 89 | 291 |
| Amp controls | 49 / 49 | 51 / 51 | 98 / 98 | 301 |
| Open preset chooser | 91 / 91 | 82 / 82 | 97 / 97 | 300 |
| Close preset chooser | 84 / 84 | 90 / 90 | 83 / 83 | 266 |
| Open tuner | 84 / 84 | 92 / 92 | 91 / 91 | 299 |
| Close tuner | 84 / 84 | 82 / 82 | 92 / 92 | 257 |
| Amp bypass switch | 158 / 308 | 83 / 158 | 124 / 249 | 280 |

For effect changes and dialogs, the first sample to reach 10% also reached
90%. Rune used to spend about 150 ms between these thresholds when opening
a view. Its gate and amp now appear about 250 ms sooner and match WebView
within a few milliseconds. The differences among the three editors for
opening and closing dialogs are smaller than one refresh at 60 Hz.
Rune's two bypass switch animations took 117 and 199 ms to reach 90%.
The switch timing says nothing about when processing changed.

### Preset auditioning

All three choosers stayed open through four changes. That saves three
reopens in Rune compared with the morning test. Times below are milliseconds
from row release to 90% of the title change, starting on Black Album (Full Rig).

| Selection, first / second pass | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| Acoustic Sim | 236 / 306 | 70 / 87 | 91 / 84 |
| Full rig | 53 / 74 | 54 / 59 | 55 / 54 |
| Acoustic Sim | 53 / 72 | 55 / 73 | 54 / 71 |
| Full rig | 54 / 74 | 55 / 54 | 70 / 72 |

Rune's first change was close to Nano Q and faster than WebView on both
passes. Subsequent changes took 54–73 ms in Rune. Two first loads per editor
are too few to characterize cold loads. These times measure when a player
sees the new title. They cannot establish when the new sound becomes audible.

In a separate pass I reopened the chooser for every trial and compared the
resulting title against two reference captures after dismissal. **All three
editors selected the requested preset 10/10 times**, including 5/5 when
pressing a row 100–101 ms after releasing the chooser button and 5/5 at
350–351 ms. In all 30 cases the chooser stayed open until dismissed. The
earlier Rune miss did not recur. This small sample used synthetic mouse input
and allowed the previous load to finish.

### Continuous motion

Visible changes per second in each sampled region, rounded across three drag
runs and two runs each for pitch and scrolling. A minimized Nano Q window
prevented the last pass from starting, so I repeated that pass with a fresh
profile and a visible window.

| Motion | WebView | Rune | Nano Q | Earlier Rune |
|---|---:|---:|---:|---:|
| Amp input knob during a drag | 59 | 59 | 41–48 | 58–59 |
| Tuner indicator | 24 | 52–59 | 40–44 | 21 |
| Preset list at 12 wheel notches/s | 59 | 58 | 12 | 59 |

Rune and WebView tracked continuous drags at nearly every refresh. Rune's
[tuner](../../nano-rune/src/ui/tools_modals/) now smooths the position between
the engine's roughly 23 readings/s. The extra motion does not establish
faster pitch detection or greater accuracy. Nano Q showed one scroll step
per notch. Rune and WebView displayed intermediate positions and kept moving
for about 150 ms and 86 ms respectively after the wheel sequence.

### Individual knob movements

Median milliseconds from a 72-physical-pixel mouse move to 90% of the change
in the amp input control, alternating directions during one held drag.

| Test | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| After four preset switches, 12 moves per editor | 50 | 67 | 33 |
| Fresh full rig, 36 moves per editor with varied timing | 43 | 43 | 29 |
| After four preset switches, 36 moves per editor with varied timing | 45 | 62 | 34 |

In the first test, 11 of Rune's 12 moves took 66–69 ms. In the larger tests,
I added 0–16 ms after capturing the baseline and before sending each move,
cycling through nine delays in 2 ms increments four times each. The fresh
test used 200 ms capture windows in Rune, Nano Q, WebView order. Both
post-switch tests used 250 ms windows in WebView, Nano Q, Rune order and
ended on the same full rig after dismissing the chooser.

Rune matched WebView on the fresh rig. After auditioning it trailed WebView
by about one refresh in both runs. In the larger post-switch test Rune took
47–73 ms, WebView 36–56 ms and Nano Q 19–55 ms. Nano Q had the lowest
median in all three tests. Smooth continuous dragging can coexist with a
delay between the pointer moving and the control catching up.

Profile Rune's input dispatch, frame scheduling and presentation before and
after auditioning in one session. Compare opening and closing the chooser
alone with actually loading presets. The current runs differ in order,
session age and capture cadence, so they cannot identify the cause.

### How the repeat was run

I used the morning [test setup](#test-setup-and-limits) with the same physical
display, 60 Hz refresh rate, 175% scaling, 1280 × 820 logical client, isolated
factory database, synthetic input and silent output. The Release JUCE host used
the afternoon build artifacts. The local source reference was `ee2ff0d7` with
work in progress. The optimized Rune DLL matched the 16:37 dist build
(SHA-256 prefix `c69c05db0e80f05d`). The editor window classes confirmed
WebView2, the Rune child and Elements respectively. The earlier locked-session
captures were discarded.

The button-down pass ran Nano Q, WebView and Rune. A second pass ran Rune,
Nano Q and WebView with five cycles timed from **release**. Rune's medians in
that pass were 20 ms for the gate, 21 ms for the amp, 36 ms for the chooser
and 38 ms for the tuner. Measuring from press is fairer for the chain, since
both Rune and WebView can already change the panel while the button is down.
The [chain cards](../../nano-rune/src/ui/chain/) now select on press in split
view and the [root view](../../nano-rune/src/ui/shell.rs) suppresses transitions by
default. The screen results agree with the [headless test](#follow-up-after-the-rune-changes-20-december-afternoon).

## Morning desktop baseline

The following observations and recommendations describe the earlier build.
The morning source review used `d53a1f66`.

**Rune is ready for an opt-in desktop trial. I would keep the current default editor.**
Its knob tracked a continuous drag smoothly. Selecting a different effect and
opening the preset chooser or tuner took roughly 0.30 s to look complete in
Rune, compared with 0.05–0.10 s in the other two editors. A player auditioning
presets also has to reopen Rune's chooser after each selection.

### From pressing the mouse to seeing the new view

Times in ms, shown as **10% / 90%** of the measured visual change. Lower is
faster. The first number captures early feedback in the relevant content. The
second captures how long that content takes to look substantially complete.
Both include a simulated 45 ms button hold where activation waits for release.

| Action and region measured | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| Select noise gate, controls | 51 / 51 | 148 / 291 | 82 / 82 |
| Return to amp, controls | 51 / 58 | 151 / 301 | 83 / 83 |
| Open preset chooser, rows | 82 / 82 | 146 / 300 | 83 / 83 |
| Close preset chooser, editor beneath | 101 / 101 | 140 / 266 | 100 / 100 |
| Open tuner, header | 101 / 101 | 149 / 299 | 85 / 85 |
| Close tuner, chain beneath | 101 / 101 | 132 / 257 | 84 / 84 |
| Toggle amp bypass, switch appearance | 134 / 316 | 82 / 280 | 125 / 250 |

Medians of four cycles in each UI, including the first visit, and two bypass
toggles. The bypass row includes switch animation. It cannot tell when the
effect left the audio path. First visits varied. For example, the first
WebView gate selection took 165 ms and the next three took 49–52 ms.
One Rune chooser close took 341 ms. These small samples cannot establish tail
latency or distinguish differences well below a 17 ms refresh.

**Why Rune feels slower here.** Much of its delay is visible motion. The
roughly 150 ms from 10% to 90% is time spent changing pixels after feedback
has already begun. Rune's [shell](../../nano-rune/src/ui/shell.rs) applies
`instant_changes()` when [the page or tracked tab changes](../../nano-rune/src/app_state/)
and transition animations are off. Changing the selected node in the split
Play view and opening an overlay leave that page key alone. The default fade
is a strong candidate for the gap. A build with the fade disabled for those
actions would be needed to quantify its share. WebView can also
[select a node on focus](../../core/ui/ts/signalPath.ts) before button release.

A second run started the clock at release. Across five more cycles Rune
reached 90% in 241 ms for the gate, 255 ms for the amp, 259 ms for the
chooser and 255 ms for the tuner (medians). All five cycles completed.
Early calibration with down and up posted together sometimes left Rune
unchanged. Those events are excluded from the click timings. The 45 ms
presses above avoid treating that as a real mouse failure.

### What a player sees while editing

| Visible change | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| Amp input knob, median move to updated control | 34 ms | 50 ms | 34 ms |
| Continuous knob drag, updates/s | 49–59 | 58–59 | 44–46 |
| Moving tuner indicator, updates/s | 25–26 | 21 | 43–44 |
| Preset list, updates/s at 12 wheel notches/s | 54–57 | 59 | 12 |

The rates span three runs of the drag and two each of the tuner and scroll.
The discrete knob test alternated 12 moves of 72 physical pixels during one held
drag. The reported delay includes display and capture. It can vary by one refresh
just from sampling phase. Do not treat the one-frame gap as a universal latency
penalty. The continuous drag and individual movements answer different questions.
A knob can move every frame and still follow the pointer a frame late.

**Tuner.** All three displayed A and responded to changing pitch. The shared
[engine](../../core/src/dsp/TunerEngine.h) uses a 2048/48000 s reading interval
(about 23 readings/s). [Nano Q](../../nanoq/src/ui/performance/Instruments.cpp)
interpolates the displayed position with a 50 ms time constant. Its extra frames
are intermediate positions. [Rune](../../nano-rune/src/app_state/) allows a
telemetry-only view update every 24 ms with the tuner open, versus 42 ms
normally. [WebView](../../core/ui/ts/tuner.ts) updates the position in the DOM.
The visible rate measures motion, not accuracy or note acquisition time.

**Scrolling.** Nano Q produced roughly one visible step per wheel notch. It
kept up with this input rate. The other two rendered extra positions between
notches. Rune kept moving for about 160 ms after the wheel sequence, WebView
for about 70 ms. At this scale the numbers describe the feel of scrolling.
They do not establish the maximum rate Nano Q can handle. The earlier
[long-description test](nano-q-vs-rune-benchmark-2026-12-15.md) is a different
workload. [Nano Q still shortens text one character at a time](../../nanoq/src/ui/widgets/TextDraw.cpp).
[Rune](../../nano-rune/src/ui/footer/) builds at most 40 preset cards per page.
[WebView](../../core/ui/ts/views.ts) builds all filtered rows when its
[deferred chooser](../../core/ui/ts/presets/library.ts) is shown. This run fits
on one Rune page.

### Trying presets

I selected Acoustic Sim, returned to the original full rig, then repeated both
selections. The values below are milliseconds from button release to 90% of
the preset title change. Each column follows the same sequence.

| Selection | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| First change | 288 | 156 | 104 |
| Return | 69 | 168 | 54 |
| Second change | 75 | 158 | 57 |
| Return | 54 | 152 | 104 |

One first load each is too little to rank cold starts. The first WebView switch
was the slowest individual result. Rune's title reached halfway in 70–89 ms.
The remaining transition matters because Rune also closes the chooser on each
selection. I had to reopen it three times, taking 241–272 ms each from release
to 90% of the list change. WebView and Nano Q kept the list open. This adds
three clicks to four auditions even if the player clicks before the fade ends.
The title timing includes any dimming or fade. It does not establish when the
engine switched audio.

#### Can a player click before the fade ends?

Yes. In a separate check I opened the chooser before every selection, alternated
between the same two presets and compared the resulting title with reference
images. I dismissed the chooser if it stayed open. Each press lasted about 45 ms.

| Time from releasing the chooser button to pressing the row | WebView | Rune | Nano Q |
|---|---:|---:|---:|
| 100–160 ms | 5/5 | 5/5 | 5/5 |
| 350–415 ms | 5/5 | 4/5 | 4/4 verified |

One press at 358 ms in Rune left the chooser open and the preset unchanged.
Another exploratory run had a similar miss at 103 ms. The final Nano Q trial
stopped at a driver assertion before the title could be verified. These are
small, synthetic-input checks. They show that Rune accepts input during the
fade, and warrant a physical mouse retest before attributing a miss to the UI.

### Morning recommendations

1. Test Rune with instantaneous changes for the selected effect and primary
   overlays when transitions are off. Repeat the same screen measurements.
   Check both the time to the first useful controls and the time to 90%.
   A practical target for this machine is within one refresh of the slower
   reference UI. This is a proposed target, not an existing release requirement.
2. Keep the chooser open during auditioning, as the other editors do. Verify
   quick changes with a physical mouse and check the requested preset against
   the engine, including when a previous load is still in progress.
3. Preserve continuous knob tracking. Recheck the one-frame step difference
   with input timing varied across refresh phases. Test a dense chain, a long
   preset folder, and the plugin in a DAW before generalizing beyond this host.

## Test setup and limits

- One Ryzen 7 8845HS with Radeon 780M, Windows, 3840 × 2160 at 60 Hz and
  175% scaling. Client area 2240 × 1435 physical pixels (1280 × 820 logical).
  One visible editor at a time. Native window classes confirmed which
  renderer was active, including the Rune child rather than a fallback.
- Same Soundshed Guitar 2.0.0 x64 Release JUCE standalone objects for all three, relinked in
  scratch space. The test host redirected JUCE profile paths, skipped URL
  registration, replaced audio input with an amplitude-modulated sine sweeping
  110 ± 1.4 Hz at 0.8 Hz and cleared output after DSP. Each launch used an
  independent copy of a fresh database with 21 factory presets and 25 resources,
  starting on the full rig with its neural amp selected. No changes to the renderers.
- Existing Release WebView assets and Nano Q library, and the local optimized
  `nano-rune/target/dist/soundshed_nano_rune_ui.dll` (SHA-256 prefix
  `172e4b58a8e55e54`). The artifacts were built separately. The reference commit
  identifies the source reviewed, not verified provenance for all binaries.
- Windows mouse messages were posted directly to each editor's child window.
  For the main table the order was Nano Q, WebView, Rune. Move over the
  target, wait 140 ms, sample the baseline, post button down, release after
  approximately 45 ms on a separate thread and sample the desktop region for
  480 ms from press. The release-timed repeat used Rune, Nano Q, WebView.
  The preset title test used WebView, Nano Q, Rune and sampled for one second.
- For each sample, take every fourth physical pixel on both axes in the region.
  Retain points whose largest RGB channel difference between the baseline and
  last frame exceeds 55 on a 0–255 scale. At each point divide the distance
  remaining to the last frame by its baseline distance, using maximum absolute
  channel difference, and cap at one. Average one minus this ratio across points.
  Report the first sample passing each threshold. The score measures appearance
  in a specific region, not readiness for input, first paint of the whole window
  or time spent on the GPU.
- For continuous motion count distinct visible changes in the knob and value,
  scrolling text or tuner puck region. Sample every third pixel and count an
  update when more than six points change by over 12 green levels between reads.
  Use three seconds of triangular vertical drag at a target 60 moves/s, two
  seconds of wheel input reversing every half second, and 2.5 seconds of pitch.
  Desktop readback itself can add overhead. Rates are bounded by display refresh.
- The results cover desktop Play with the factory library and signal present.
  They do not cover DAW hosts, large personal libraries, touch, complex routing
  edits, other GPUs, mobile, audio dropouts or an idle CPU and memory comparison.
  The [earlier WebView profiling](ui-performance-review-2026-10-19.md) and
  [native benchmark](nano-q-vs-rune-benchmark-2026-12-15.md) used different
  workloads and clocks. Their processing times should not be ranked against
  these visible changes.

## Follow-up after the Rune changes, 20 December afternoon

**The fade and repeated chooser clicks are fixed in the Rune runtime.** The
Windows session was locked during this follow-up. The visibility check rejected
the desktop captures, so the three-way screen timings above remain the earlier
baseline. This test measures internal work and animation state. It cannot
establish a new ranking for the three editors.

### Rune with transitions off and on

I used a Release build of Rune with the local C++ bridge, 21 factory presets,
the same six-node rig, a 1280 × 820 viewport and the audio device disabled.
The source reference was `ee2ff0d7`, including the Play changes in `bcce74c9`.
The local build also had work in progress. The test advanced Rune's headless
runtime in 1/60 s steps. It checked the selected effect shell, chooser card
and tuner puck for 24 frames after each action.

| Action | First visit, ms | Warm median, ms | Warm p95, ms | Frames to 90% with transitions off / on |
|---|---:|---:|---:|---:|
| Select noise gate | 8.8 | 4.4 | 5.2 | 1 / 12 |
| Return to amp | 4.6 | 4.2 | 4.9 | 1 / 12 |
| Open chooser | 20.2 | 8.1 | 9.5 | 1 / 12 |
| Close chooser | 3.2 | 4.1 | 5.4 | 1 / 9 |
| Open tuner | 5.6 | 3.5 | 4.9 | 1 / 12 |
| Close tuner | 3.6 | 3.2 | 3.8 | 1 / 9 |

The millisecond columns time input dispatch through the first runtime frame
with transitions off. They exclude host scheduling, GPU presentation and
screen capture. Each warm result covers 20 repeats. For node changes the
first frame follows pointer down. For dialogs the driver sent down and up
together. The first chooser visit exceeded one 60 Hz frame budget.

The frame columns count steps to 90% opacity when opening or at most 10%
remaining when closing, counting removal as zero opacity. With the default
setting, every tested view was fully present or gone by the first frame.
With animations enabled for two control cycles, the entering elements started
at 4.8% opacity and reached 90% on frame 12. This isolates the fade using the
same build. It does not predict the exact time saved on screen.

### Editing and auditioning

- Twelve alternating 41-logical-pixel moves during an amp input knob drag
  changed the parameter each time. Dispatch through the next runtime frame
  took 2.0 ms median and 3.0 ms p95.
- All ten alternating selections between the full rig and Acoustic Sim
  kept the chooser open. From row release to seeing both the requested
  active ID and matching preset in the client, the median was 20.9 ms
  (17.2–26.1 ms). The driver polled the bridge at roughly 1 ms intervals.
  This excludes display and audible switch latency.
- The existing `play_actions_land_without_fade_and_chooser_stays_open`
  regression test also passed. The [evening repeat](#evening-desktop-repeat)
  covers input to screen latency, fast clicks, scrolling, bypass and moving
  tuner feedback.
