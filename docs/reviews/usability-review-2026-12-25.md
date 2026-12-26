# Usability review, 2026-12-25

What to refine, merge or remove so the app is simpler and nicer to use. No new features are proposed: every
item changes, joins up or takes away something that is already there.

**How it was done.** The standalone web UI (build of 2026-12-24, `5bce6dcf`) was run on Windows with an empty
profile and used as a new player would: start, find a tone, change it, save it, add an effect, swap a model, play
from pads, record, jam, change settings. It was also looked at in four other window sizes. Findings were then
checked in the code.

- **Seen**: happened in the running app. **Code**: read, not run.
- **Size**: **S** up to half a day, **M** a few days, **L** more.
- Items already in the [consistency review](ui-consistency-review-2026-12-17.md) or
  [open questions](../ui-spec/open-questions.md) are named by their number or left out.
- Rune and Nano Q were not run. Most items are design choices that apply to all three UIs.

## Status: implemented

Every item below was implemented on 2026-12-25 in all three UIs, one commit per item and UI. The text of the review
is left as it was written, so it describes the app *before* these commits.

| # | Web, engine and shared text | Rune | Nano Q |
|---|---|---|---|
| **F1** | `a40a770e` | `5ed5c0ef` | `cb32ab4f` |
| **F2** | `9227aa00`, `40541b59` | `4ea02e37` | `67686530` |
| **F3** | `ad0993ee` | – | – |
| **F4** | `3a779648` | `d41caa71` | `c990d210` |
| **F5** | `444b6b67`, `7362acdc` | `524972ae` | `2d4b9651` |
| **F6** | `c3945c93`, `29eee1dc`, `751ec555` | `f04a8159` | `fb1c4a74` |
| **P1** | `5b3804ea` | `1efae637` | `1a9e9e2e` |
| **P2** | `d4a4e7f9` | `9a05244a` | `eccc7598`, `073d0f1d` |
| **P3** | `48541a5c` | `f58bd01f` | `308412df` |
| **P4** | `750a9677` | `51f2e6ff` | `ff2982d8` |
| **P5** | `031ef718`, `07775757`, `47cdf715` | `c3948aa7` | `99192c63` |
| **S1** | `7baa63df` | `2a6572ce` | `f21c7e27` |
| **S2** | `b9db9775` | `26f9c2e4` | `6bf5efbb` |
| **S3** | `900c8d6e` | `06d5e33b` | `7e71e637`, `cac47ecd` |
| **S4** | `e46dfd4a` | `80e1aad4`, `f742d403` | `fda6ac52` |
| **T1** | `61e09ae3`, `54782c3a`, `c95a65b2` | `4819b22b` | `983a3108`, `26c9896d`, `a56eeeb1`, `f25a3eaf` |
| **T2** | `832d9191` | `5140030a`, `51395d6a` | `3adc677d`, `6b993d9b` |
| **T3** | `29cde6b2` | `ff5fb650` | `812abb00` |
| **T4** | `613e6178`, `22eb15c1` | `b78c2e87`, `6369510f` | `6ef8e5cb`, `4ed011e8` |
| **J1** | `952ba492` | `55792d1a`, `22fa83ca` | `5eab4689` |
| **J2** | `06eb437a`, `54782c3a` | `5ed74d15` | `4aabf15e` |
| **J3** | `63d948e6` | `bebe06b1` | `fa41cc17` |
| **J4** | `f3521ceb` | `1ad5abcb` | `f1266623` |
| **W1** | `e7fe9312`, `54782c3a` | `e4257b20` | `8bbf03b3` |
| **W2** | `92352af9`, `d9b1cdef` | `98dc6266` | `6f91af1f` |
| **W3** | `cc6a1c7a` | `31899f39` | `76c76edd` |
| **W4** | `88d7e65b`, `54782c3a` | `679653ad` | `fb4acd38` |
| **W5** | `ddf5d16e`, `1084ea20`, `e9f3e933`, `46093f7b` | – | – |
| **W6** | `8c89dc9a` | – | – |

A dash means nothing was needed there: F3 was a fault of the web page only, and W5 and W6 are in the text all UIs share.

**The four open decisions** went the way the review suggests. The switches are now **Online Tones**, **Jam**, **Recording and
Looper** and **Multi-Rig**, and a player's old choices carry over (W2). Stars are only in a preset's details (T2). The save
dialog has no Category (S3). Publish is in **⋯** (P1).

**Different from the text above**

- F1: the later step, caching searches on our own service, is not done. It needs a server deploy.
- T1 also changed Previous and Next: they step through the list as shown, but through the whole library when **Recents** is open.
- F6 also fixed the engine moving a player's own presets when a factory pack was updated.
- W5: setlists and banks were one thing, so both are now **setlist** and its places are **pads**. A setlist already stored as
  "Bank 1" keeps that name. DAW parameters keep their old names ("Bank Up"), because projects and hosts show them.

**Fixed while checking the result**

- `364e762d`: with a filter on, the preset list could open on an empty folder, and Next then did nothing (all three UIs).
- `9830e734` and `d1f87341`: tags cut mid-word in the web preset rows, and a hint wider than its card in Rune.

**Found on the way, not fixed**

- The factory presets Gravity Storm and Omnicron use an IR Reverb whose IR is not in the pack.
- The engine never sends `missingNodeResources`, although the UIs read it.
- Nano Q: the page behind the preset details keeps its old size when the window shrinks.
- After a model is renamed, preset search finds the new name only once the list is next sent.

**Not checked:** a real guitar signal, a MIDI device, a touch screen, a DAW, macOS and Linux. The three UIs were run on Windows with
the new engine, in a private muted profile with no input.

## The short version

The features are there and mostly work well. Three things hold the app back:

1. **It is easy to get no sound, or a broken page, and not be told why** (section 1). Fix these before 2.0.
2. **The Play screen shows everything at once, very small.** At the default size it has 75 controls, 40 of them icons
   without a word. 44 of its 78 pieces of text are 10 px or smaller, while a third of a 1080p window is empty (section 2).
3. **The same job is offered in two or three places that behave differently**: two preset libraries, two sets of
   undo-shaped arrows, two ways of rating, several words for one thing (sections 3 to 6).

If only five things are done: **F1, F2, F3, S1 and P1**.

## 1. Faults that spoil a first session

| # | What happens | Fix | Size |
|---|---|---|---|
| **F1** Seen | **Jam opens on an error.** The first visit runs a YouTube search by itself. It answered "Quota exceeded for quota metric 'Search Queries'… project_number:…", in the page and again in a notification. All users share one daily quota, and each new player's first visit spends some of it (`jam.ts:57`, `jam/search.ts:71`). | Do not search until asked. Open on favourites, or on a fixed starter list. Say "Backing track search is busy. Try again tomorrow, or open a file in the Practice Tool." Later, cache searches on our own service. | S, then M |
| **F2** Seen | **The input meter moves although the amp hears nothing.** It is measured before the input mode is applied (`MultiPresetMixer.cpp:1373`). With **Mono In 1** selected and a signal that appeared to be on input 2, the meter read -33 dB, the chain's input -83 dB, and **Rec** waited for a signal that never came. A guitar in the second socket is common. The "Signal on Input 2" hint hides after 8 seconds and was in none of the captures. | Meter the input the amp hears. Keep the hint up until it is answered or the signal stops. | S |
| **F3** Seen | **Auto Record is missing after a normal start** (three starts out of three). **Rec** begins a take at once instead of opening its menu. The page asks for the state before it can receive the answer (`riffLibrary.ts:896` runs from `main.ts:275`; the receiver is set at `main.ts:337`). `automationPanel.ts:298` describes the same trap. | Ask with the other start-up requests (`main.ts:350`) | S |
| **F4** Seen | **No input selected, and Play says nothing.** The meter shows -∞ and the chain looks normal. The right messages exist, but only in Settings (`settings/audioDevice.ts:218-230`). | Show the same line by the input meter on Play. Pressing it opens Audio settings. | S |
| **F5** Seen | **A working community preview looks broken.** All three models had a red warning, "Missing resource file", though the files were there and the engine reported none missing. The panel also shows the full temporary path, with the player's Windows user name. The check only looks in the library (`signalPath/nodeLabels.ts:289`). | Trust the engine's list for previews. Never show a path as a subtitle; use the model's title. | S |
| **F6** Seen | **The preset tag filters are nearly all dead ends.** 2 of the 21 factory presets have a tag and none has a description, so 10 of the 12 tags show an empty list. | Tag and describe the factory pack (data only). Show only tags that match something. | S |

## 2. Play: fewer things, larger

**P1. Cut the preset bar from 13 controls to 6.** Seen. Keep **previous**, **heart**, **name**, **next**, **Save** and **⋯**. New, Edit details, Save As,
Random, Back, Forward and Publish go in **⋯**, which already takes them in small windows, so this uses existing code. Size M.

- **Back** and **Forward** use the same curved arrows as **Undo** and **Redo** in the footer, and sit near **← →** for the
  previous and next preset. That is three pairs of arrows with three meanings.
- **Publish** is the most prominent button in the bar and one of the least used.

**P2. Use the space the window has.** Seen. At 1920 × 1080 the effect panel stops at about 660 px and roughly 380 px below it are
empty, while labels stay at 8 to 10 px. Let the chain and panel grow with the window (the zoom code can do it), and set
a floor of 11 px for any label needed to operate something, as the touch rules already require. Size M.

**P3. Name the footer tools.** Seen. At the default 1200 px width, Setlists, Tuner, MIDI, Rec and Loop are icons only. Words appear in wider
windows, though there is free space either side of them. Taking the repeat and **⋯** demo buttons into one menu makes room. Size S.

**P4. Give the other views the room.** Seen. On Tones, Jam and Settings the 134 px control bar stays above everything, 16% of the height. Show
the one-line strip that compact density uses there. Size M.

**P5. Remove what repeats or does nothing.** Size S.

- The round **+** at the right of the chain offers **Add FX** and **Add Scene**. Both already have their own **+** in view. Keep it for touch.
- **Input** has an On/Off switch and an effect presets button for its one knob (open question).
- The tuner's **Live Tuner** switch repeats its mute button (D1).

## 3. Saving and changing presets

**S1. Make Save always work.** Seen. After a change to a factory preset, **Save** turns red but is disabled, and the player must work out that
**Save As** is meant. Let **Save** open the save dialog for a factory preset. One button then covers every case, and Save As moves to **⋯**. Size S.

**S2. Offer to save when leaving a changed preset.** Seen. The question is "Discard unsaved changes?" with **Cancel** and **OK**, both orange.
To keep the work the player must cancel, save, and start again. Use **Save**, **Don't save**, **Cancel** (C1; Rune has a Discard button already). Size S to M.

**S3. Ask only for a name.** Seen. Saving a copy of a factory preset shows folder, name, category, description, 12 tags, an input level block and
an **Advanced** tab. The defaults are wrong too: the copy goes in the *factory* folder with the category "Factory". Show **Name**,
**Folder** (default: none, or the player's last) and **Tags**. Put the rest under **More**. Drop **Category**, which folders and tags already cover. Size M.

**S4. Name the action on every question.** Seen and code. Many of the roughly 60 confirmations end in **OK**, including deletes, and **Cancel** looks as
strong as the action. Make the action's name a required argument of `showConfirm`, and give **Cancel** the plain style everywhere, including
the model picker, where **OK** should read **Use this model**. Size M (C9).

## 4. Finding a tone

**T1. One preset list, not two.** Seen. The library under the preset name and **Tones > Your Presets** show the same presets with different rules:

| | Library flyout | Your Presets |
|---|---|---|
| Load | Press the card | **Load** button |
| Favourite | Not on the card | Heart |
| Tags | A row of 12 | A drop-down list |
| Sort | None | Yes |
| Add to mix | **+ Mixer** on every card | None |

Use one card and one set of filters in both. Size L, or M if only the card and filters are shared first.

**T2. Show more presets at once.** Seen. The library shows 4 of 21, because each card gives a line to "Not Rated" and five empty stars, another to
badges, and a folder name field sits above the list for good. Use one-line rows (name, folder, tags, heart, **⋯**) for about ten in the same
space. Keep stars in the details, show folder tools from the folder's menu, and move **+ Mixer** to **⋯**. Size M.

**T3. Search what players type.** Seen and code. "marshall" finds nothing, though the pack uses Marshall captures. Search reads only the name, category and
description (`presets/filter.ts:118`). Add tags, folder, and the names of the models and effects inside. Players then find sounds by the gear they know. Size M.

**T4. Rename the Tones tabs.** Seen. "Community Presets", "Your Presets", "TONE3000", "Library" do not say that the last holds models and IRs. Call it
**Models & IRs**. Settings > **Collections** (blends, layouts, composites) could move there as well. Size S for the name.

## 5. Playing live, recording and jamming

**J1. Let an empty pad take the current preset with one press.** Seen. A pad says "Empty Path, Assign in setlist". Pressing it says to assign a preset
first. Pressing its disk button does nothing and says nothing: it must be *held*. Make a press on an empty pad assign what is playing, with
**Undo** in the message, and keep the hold for replacing a full pad. Label it "Empty. Press to add {preset}". Size S.

**J2. Sort out Jam's side list.** Seen. **Search** and **Favourites** mean backing tracks, but sit level with **Scales** and **Riff Library**. Merge them into
**Backing Tracks**. The tip about YouTube also shows under Scales, Riff Library and Practice Tool: show it on its own page only. Size S.

**J3. Make the recorder say what it hears.** Seen. "Armed · 120 BPM · count-in active · waiting for signal…" does not name the input. Say "Play to start.
Listening to Input 1." Until there is a take, hide the trim row, the crop button and the large grey waveform. Size S.

**J4. Start the MIDI window with the player's mappings.** Seen. It opens on two output options and ten empty rows, each with an internal name such as
`setlist.preset1 (0..1)` and two dashes without headings. Show existing mappings and **Add mapping**, put the rest behind it, and drop the internal
names. Right-click > MIDI Learn is the easier route, so say so there. Size M.

## 6. Settings and words

**W1. Put Audio first in the standalone app.** Seen. Settings opens on a version number in a box that looks editable, then an **API Health** check. Audio is
what people come for. Move the version and health check to **Help**. Size S.

**W2. Cut the feature switches.** Seen. There are 21 switches in two groups. Most core ones hide a single button or tab, and every combination has to
work. Suggested core set: **Online tones**, **Jam**, **Recording and looper**, **Multi-Rig**. Size M; needs a decision.

**W3. Give one latency figure.** Seen. DSP Performance says "I/O Latency: 0 samples (0.00 ms)" while Audio says 20.0 ms for the same device. The first is only the
chain's own delay. Call it **Chain latency**, or show the total. Size S.

**W4. Remove leftovers.** Seen. "Signal Diagnostics **Enabled**" is a heading for a switch that is gone. **Transition animations** says "For now only the Rune UI has
these animations" (B1). Jam's **Search** button and the Practice Tool sliders are blue in an orange theme. Size S.

**W5. One word for each thing.** The counts are English texts that use the word.

| Use | Instead of | Texts |
|---|---|---|
| **Effect** | node, FX | node 63, FX 10 |
| **Signal chain** | signal path | 7 |
| **Pad** (on screen), **setlist** (the list) | path, slot, bank | bank 33 |
| **Model** or **IR** | resource | 126 |
| **Multi-Rig** | mixer, mix, blend multiple presets | mixer 26 |
| **Record** | capture, for riffs; keep "capture" for amp models | 43 for both senses |

Size M, all in `strings/en.json`. "Node" and "resource" matter most: neither means anything to a guitarist.

**W6. Rewrite Help around tasks.** Seen. It explains terms ("measure-aligned DI WAV takes"). Five short answers would help more: no sound, find a tone, save my own,
play live, record an idea. Size S.

## Leave as they are

These worked well and should survive any clean-up: undo that names the edit; the theme flyout with pictures; demo audio
through the current chain; hearing a model before choosing it; Tone3000's Discover page; the scale view; removing a scene, whose question names both the scene and
the action; and the compact layout, which is calmer than the full one. P1, P3 and P4 mostly bring its ideas to the full size.

## Suggested order

1. **Before 2.0:** F1 to F6, then S1, J1 and J2. All small, and all met in a first session.
2. **Next:** S2 to S4, P1, P3, P5, T2, T3, J3, W1, W3, W4 and W6.
3. **Then the larger ones:** P2, P4, T1, J4 and W5.

**Needs a decision first:** W2 (which switches stay), T2 (stars only in details), S3 (dropping Category), and P1 (Publish leaving the bar).

## Not covered

- Rune and Nano Q (looked at later, once the items were done), the plugin in a DAW, macOS, Linux and real touch screens.
- Anything signed in: publishing, packs, favourites on Tone3000.
- The blend, layout and composite designers, and the looper beyond opening it.
- Real players. The findings come from one careful walk. Watching three guitarists get from install to first saved preset would test the order above.
- For F2, which input the signal was on was inferred from the two readings, not checked at the interface.
