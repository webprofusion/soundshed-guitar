# Duplication across the three UIs (2026-12-16)

What the WebView UI (`core/ui/`), Nano Q (`nanoq/` with `core/src/uiclient/`) and the Rust Rune UI (`nano-rune/`) each keep their own copy of, where those copies have already drifted, and the order to share them in. It covers text (with localisation in mind), icons, settings and constants, and logic.

This is a review of the source at `cd953467`, made by reading the code. All eight steps of the recommended order have been done since; the sections below say what changed. The rest describes `cd953467`.

## Summary

- **The repo already has the right pattern.** Theme colours, control skins, effect icons and colours, and effect aliases each have one source, a generator and a check. Most of the work is to extend that pattern.
- **The newest shared file was only partly connected.** `core/ui/data/ui-shared.json` was described as the one source for all three UIs, but Nano Q never read it, the web read about half of it, and two of its values disagreed with the engine. All three now use it.
- **Text is the largest duplicate.** 465 of Nano Q's roughly 855 sentences are exact copies of web sentences. Up to 144 more are near copies with different wording.
- **The shared icon folder has one reader.** `core/ui/images/icons/ui/` holds 71 icons that only Rune loads. Nano Q redraws 43 of them in C++, and 7 of those no longer match.
- **Rune reimplements a library it could link.** The protocol client and view logic exist in `SoundshedUiClient` (C++, JUCE-free, about 44,000 lines) and again in Rust.

## Differences users can already see

These came from copies drifting apart. All eight are fixed.

| # | Difference found | What changed |
| --- | --- | --- |
| 1 | All three UIs let the looper's arm threshold go up to -12 dB, but the engine clamped it to -20. | The engine takes -80 to -12. Rune's starting value is the engine's -50, not -42. |
| 2 | Nano Q ignored the old "advanced options" setting. The web and Rune fall back to `ui.advancedOptionsEnabled` for 8 power features that have no setting of their own; Nano Q used "off". | `IsFeatureEnabled` has the same fallback (`FeatureFollowsLegacyAdvanced`). |
| 3 | Practice Tool volume went up to 200% in Rune and 150% in the other two. | 150% in Rune. The engine still has no upper limit. |
| 4 | Rune's Features settings used different names and descriptions from the other two. | Rune uses the web's, and setting descriptions wrap. One table since step 4. |
| 5 | Sample rate 0 read "Device rate" in the web and Nano Q, and "Auto" in Rune. | "Device rate" in Rune. |
| 6 | Rune showed Nominal Operating Level. The web has it commented out and Nano Q has no such control. | Removed from Rune. |
| 7 | The web's help said browsing Tone3000 favourites needs your own key. Favourites use the Tone3000 sign-in. | The web's help page is filled in from the shared file. |
| 8 | The service was written both "Tone3000" and "TONE3000". | "Tone3000" in Rune's sentences, as in the other two. The logo's text and capitals headings stay "TONE3000". |

`ui-shared.json` also gave the Practice Tool speed range as 0.5 to 1.5. It is now 0.25 to 2.0, as the engine and all three UIs use.

`core/ui/tests/uiParity.test.ts` holds the shared speed range to the engine's. `LooperServiceTests` covers the arm threshold range.

## What is already shared

| What | Source | Web | Nano Q | Rune |
| --- | --- | --- | --- | --- |
| Theme colours | CSS, through `gen-native-theme.mjs` | CSS | `ThemeTokens.generated.h` | `build.rs` parses that header |
| Control skins | CSS, through `capture-native-controls.mjs` | CSS | `ThemeControls.generated.h` | `build.rs` parses that header |
| Effect icons, colours, categories | `effect-presentation.json` | Generated module | Read at run time | Read at run time |
| Legacy effect ids | `effect-aliases.json` | Tested against it | Uses the engine's | Not checked |
| Message names | `ui-messages.json` | `check-protocol.mjs` | `check-protocol.mjs` | `check-protocol.mjs` |
| Effect GUIDs | `EffectGuids.h` | Checked copy | Uses the header | 23 unchecked literals (all correct today) |
| Artwork and category icons | `core/ui/images` | Files | Files | Files |
| Scale Guide theory | Computed by the engine | Draws the view | Draws the view | Draws the view |

The Scale Guide row is the best model for logic: the engine works out the answer and each UI only draws it.

### `ui-shared.json`, entry by entry

Since step 2, `tools/gen-ui-shared.mjs` writes this file out as code for each UI, and none of them keeps its own copy: `core/ui/ts/generated/uiShared.ts`, `core/src/uiclient/UiShared.generated.h` and `nano-rune/src/ui_shared.rs`.

| Entry | Copies removed |
| --- | --- |
| `standardPresetTags` | Nano Q's |
| `blendParamSpecs` | Nano Q's, and Rune's second list |
| `zoomLevels`, `zoomRange` (new) | Nano Q's; the typed range in all three |
| `renderSampleRates` (was `riffSampleRates`, now with labels) | Two in Nano Q, one in the web's riff editor, and Rune's label table |
| `looperLimits` | Nano Q's, and the threshold, offset and bar limits typed in the web |
| `looperNotices` | The web's and Nano Q's |
| `practiceFaderSpecs` | The web's, Nano Q's and Rune's |
| `loopNameTemplates` (was inside `practiceFaderSpecs`) | The web's and Nano Q's. Rune has no loop name suggestions yet |
| `helpTopics` | The web page's, filled in by `assemble-html.js`, and Nano Q's |

A help topic can have a `nanoqBody` where Nano Q's controls differ, or `only` to show it in one UI. `LooperServiceTests` holds the engine to the looper limits. The engine's own limits are still typed separately (step 4).

`npm run check:ui-shared` checks all three generated files, in `npm run verify` and in the CI workflow (`ui-checks.yml`).

## Text

### How much is duplicated

I extracted every string literal and markup text from the three UIs, then sorted them by rule into sentences (four or more words) and labels (short, starting with a capital). The sorting is approximate, so read the figures as sizes rather than exact counts.

| | Web | Nano Q | Rune | Exactly the same in two or more |
| --- | --- | --- | --- | --- |
| Distinct sentences | 1,384 | 855 | 480 | 485 of 2,154 |
| Distinct labels | 2,290 | 1,802 | 1,383 | 1,336 of 3,710 |

- **Nano Q copies the web's wording.** 465 sentences match exactly, and up to 144 more are close. Some of the close ones are different messages that happen to look alike.
- **Rune mostly has its own wording.** Only 98 of its 480 sentences match the web exactly and up to 73 are close. Moving Rune to shared text will visibly change it.
- **The engine writes text too.** About 200 error reports in `core/src/controller` and `core/src/dispatcher` carry English sentences that reach the user, and effect and parameter names are English in `core/src/dsp`.

### Recommended design

One catalogue per language, `core/ui/data/strings/en.json`, holding key and text:

```json
{
  "looper.notice.tooShort": "Too short to loop.",
  "tones.pack.exists": "You already have a pack called \"{title}\".",
  "library.missing.models": { "one": "{count} model is missing", "other": "{count} models are missing" },
  "help.signalPath.body": "Click a node to edit its parameters...",
  "help.signalPath.body@nano": "Click a card to edit its effect..."
}
```

- **Use key names, not the English text, as the key.** The English has already drifted in many places, and fixing a typo should not break a translation.
- **Use named placeholders** (`{title}`), because word order changes between languages.
- **Allow a per-UI override** (`@nano`, `@rune`). Nano Q's help is different because its chain works differently, so some text should not be forced to match.
- **Give each UI a small `t(key, args)`** and test all three against one shared file of cases, as `EffectAliasParityTests` and `effectAliases.test.ts` already do for aliases.
- **Generate the key names** as a TypeScript type, C++ constants and Rust constants, so a misspelt key fails to compile. Build the English in, so a missing file can never leave blank labels.
- **Replace web markup text at build time.** `assemble-html.js` can fill in English from the catalogue. Add `data-i18n` attributes only when a second language arrives.
- **Have the engine send a code and arguments,** with the English kept as a fallback. The looper's notices already work this way.

### What blocks localisation today

Sharing the text removes most of the work. These need attention as each area moves:

| Blocker | Size | What to do |
| --- | --- | --- |
| Sentences joined from pieces, such as `"You already have a pack called \"" + title + ...` | At least 44 lines in Nano Q and `uiclient`; `format!` in Rune | Use one entry with named placeholders. Rust's `format!` cannot load its text from a file, so Rune needs `t()` |
| Plurals made in code (`n == 1 ? "" : "s"`) | About 140 places | Plural entries, as above |
| Theme fonts | Oswald, Archivo and Fraunces are cut down to Western European letters. They lack most Polish, Czech and Turkish letters, and all Greek, Cyrillic and Vietnamese | Regenerate with more letters, or fall back to Inter, which has them all. No bundled font covers Japanese, Korean or Chinese |
| Stored words that are also shown (preset tags, categories, loop names) | Small lists | Keep the stored value in English and translate only what is displayed |
| Fixed widths | Not measured; mostly Nano Q and Rune toolbars | Test with a made-up language whose text is 30 to 40% longer |

This is how it stood at the review. Steps 5 to 7 have dealt with the first two rows, the stored words and the test language; what is left is under "Adding a language" below.

### Adding a language

1. Run `node tools/gen-ui-strings.mjs --export fr > core/ui/data/strings/fr.json` and translate the values. Run it again later to get a file with the missing entries filled in with English. Placeholders (`{name}`) stay as they are and may move. Counted texts need `one` and `other`.
2. Add the language to `core/ui/data/strings/languages.json` with its code and its own name ("Français").
3. Run `node tools/gen-ui-strings.mjs`, then `npm run check:strings`. The check reports unknown keys, missing or invented placeholders and missing plural forms. A text with no translation shows in English.
4. Build. Settings > User Interface now has a Language picker in all three UIs. With English alone there is no picker.

**The test language** (`qps`) puts every text in brackets, adds accents and makes it a third longer. Text left in plain English was never moved to the catalogue, and text cut short has no room for German or French. Debug builds offer it; for a Release build set `SOUNDSHED_TEST_LANGUAGE=1`.

**How it works.** `ui.language` is an app setting. The engine reads it once, when it starts, and tells the UI which language it is in and which are offered, so a change takes effect the next time the app or DAW starts. All translations are built in.

What a translator or developer still needs to know:

| Subject | Where it stands |
| --- | --- |
| Effect, parameter and parameter group names, theme names | English in every language. They come from the effect catalogue and the theme files, not the text catalogue |
| Names the app saves ("Blend", "Untitled", "Factory", folders, tags, categories) | Saved in English. The built-in ones are translated where they are shown, not where they are stored |
| Plurals | `one` and `other` only. Enough for Western European languages; Polish, Czech, Russian and Arabic need more forms |
| Places with a fixed width | Nano Q's left rail labels, the ON/OFF switches and short tab labels cut long words short. Check them in the test language before shipping one |
| Fonts | Accented letters draw in all three UIs, from Inter where a theme's font lacks them. No bundled font covers Japanese, Korean or Chinese |
| Parts of sentences | About 100 entries are still pieces (" (up to {bytes} MB)") that cannot be reordered |

## Icons

Since step 3, `core/ui/images/icons` is the only source. It holds the effects' artwork, and its `ui` folder holds the interface's own icons, named `ui-*`.

- **The web** writes `<ssg-icon name="ui-save"></ssg-icon>` in markup, which `assemble-html.js` fills in, and `uiIcon("ui-save")` in TypeScript, which reads `ts/generated/uiIcons.ts`. Icons stay inline, so they cost no extra requests.
- **Nano Q** reads the files by name. `ShellIcons.cpp` and the pickup pictures drawn in `EnumPicker.cpp` are gone.
- **Rune** already read the files.
- **`tools/gen-ui-icons.mjs --check`** runs in `npm run verify` and CI. It fails on a missing or unused icon, on two files with the same drawing, and on an SVG typed into web markup or TypeScript.

Before this, the web had 131 inline icons (62 of them copies of a file that existed), Nano Q had 70 in C++, and the two icon folders overlapped. Where the drawings differed, the web's was kept, so some icons changed slightly:

- The web's trash, close, share, download and similar icons now each have one drawing instead of two or three. Its undo and redo match the native UIs, redrawn because the shared pair was cut off at the bottom.
- Nano Q's and Rune's stop square is larger, matching the web's. Nano Q's folder-up button is a full arrow.
- Rune's clock, download, eye, folder, heart, pencil, refresh, star and tick match the web's.

Drawings worked out from data (the fretboard, chord boxes, control shadows) are still code.

## Settings, constants and names

Since step 4, four data files in `core/ui/data` hold what the engine and the three UIs must agree on. `tools/gen-app-config.mjs` writes them out as TypeScript, C++ (`core/src/config/AppConfig.generated.h`, which the engine uses too) and Rust.

| File | Holds | Replaced |
| --- | --- | --- |
| `app-settings.json` | 102 settings: name, type, and the default and range where there is one answer; and the 14 retired names the engine erases | About 540 places that typed a name, and the ranges in `settings/keys.ts`, `SettingsKeys.h`, `SettingsPage.cpp` and `settings.rs` |
| `features.json` | The 21 feature switches in their two groups, with their text | Four tables |
| `links.json` | Service and web addresses, built from one base each | 17 definitions in 9 files |
| `licences.json` | Creative Commons licences, what they allow, and the layout image licences | Seven lists |

The same generator gives Rune the effect ids from `EffectGuids.h`, and the engine now takes the looper's limits from `ui-shared.json`.

`--check` runs in `npm run verify` and CI. It fails when a generated file is out of date, when a setting's name or a shared address is typed into code, and when code names a setting the registry does not have. That last rule found a fault: the engine looked for layout rules under `ui.layoutPreferences`, while every UI saves them under `ui.effectLayoutPreferences`, so the layout manager never counted a layout chosen by a rule as in use. Both now use the same name.

Three names were Rune's own: `ui.controlsCollapsed`, `ui.chainCollapsed` and `ui.signalPathHeight`. Since 2026-12-23 every UI keeps these in the engine's `uiSettings` instead (`controlBarCollapsed`, `signalPathCollapsed`, `signalPathHeight`). Names without a dot (`theme`, `uiZoom`, `looper`) are not in the registry, because the check could not tell them from ordinary words.

## Logic

Shared wording shows which modules are ports of each other. The largest groups:

| Area | Web | Nano Q | Rune |
| --- | --- | --- | --- |
| Reading engine messages | `messages.ts` and its handlers | `UiClient*Handlers.cpp` | `protocol.rs`, `protocol_ext.rs` (8,416 lines) |
| Custom effect layouts | `layoutDesigner/` | `EffectLayouts.cpp`, `LayoutEditing*.cpp` | `layouts.rs` |
| Output status readings | `dspStatusReadout.ts` | `DspStatus.cpp` | `control_bar.rs` |
| Input modes (now the engine's) | `inputMode.ts` | `InputModePresentation.cpp` | `control_bar.rs` |
| Blend mix | `blendUtils.ts` | `BlendMix.cpp` | `blend_mix.rs` |
| Tone3000 and tone sharing | `tone3000*.ts`, `toneSharingPanel/` | `Tone3000*.cpp`, `ToneService*.cpp` | `tones_t3k.rs`, `protocol_ext.rs` |
| Tuner intonation advice | `tunerIntonation.ts` | `Intonation.cpp` | `model_ext.rs` |

Two ways to reduce this, as the review put it (what was done is below):

- **Move decisions into the engine.** When a result is the same in every UI (which input modes are allowed, the intonation verdict, the blend weights), the engine should send it, as it does for the Scale Guide. This helps all three UIs. `docs/plans/native-ui.md` already sets this rule for saved documents (C3).
- **Link `SoundshedUiClient` into Rune's bridge.** The bridge already links the engine. Exposing the C++ client's state as JSON would let Rune drop much of `protocol_ext.rs` and its Tone3000 and sharing clients. This is a large change, and only worth it if Rune is going to ship.

Where logic must stay in each UI, use shared test cases: one JSON file of inputs and expected outputs, run by vitest, ctest and `cargo test`. Good first candidates are value formatting, name sorting, suggested tags and fader text.

### Shared test cases

`core/ui/data/logic-cases.json` holds questions and the answers every UI must give. `core/ui/tests/logicCases.test.ts`, `core/tests/LogicCasesTests.cpp` and `nano-rune/src/logic_cases.rs` each run it. To change a rule, change the case first, then every UI whose test fails.

| Cases | Web | Engine and Nano Q | Rune |
| --- | --- | --- | --- |
| Input modes | Draws the engine's answer | Engine decides | Draws the engine's answer |
| Name order | Yes | Yes | Yes |
| Parameter values | Yes | Yes | Yes |
| Values in settings flyouts | Yes | Yes | Has no such text |
| Licence ids and names | Yes | Yes | Ids only |
| Short counts (1.2K) | Yes | Yes | Yes |
| Practice Tool faders | Yes | Yes | Has no such text |
| Intonation | Yes | Yes | Yes |
| Which models a blend plays | Yes | Nano Q only; the engine's own rule is in `MultiModelNAMAmpEffect.h` | Yes |
| Suggested tags | Yes | Yes | Feature missing |

**Moved into the engine: input modes.** Which modes to list, what each is called, why one is unavailable, the fallback and the note all come with `inputModeChanged` (`core/src/controller/InputModePresentation.h`).

**Kept in each UI: intonation and blends.** The review suggested the engine send these too. Both follow a control or a note as it moves, from values the UI already holds, so a round trip would add delay and state for no gain. The shared cases stop the copies drifting.

**What the cases found:**

| Difference | Fixed in |
| --- | --- |
| Names sorted "Amp 10" before "Amp 2" | Rune |
| Values had other units and decimals ("250ms" for "250.00ms") | Rune |
| The line under a blend could name the wrong model: an unset knob counted as 0.5 rather than the middle of the captures, and the Blend sweep was not scaled to the captured range | Rune |
| The badge for a mode that could not run showed only for a one-input device | Rune |
| A small negative value showed as "-0.00" | Web |
| The Practice Tool's balance took "center" but not "centre" | Web |
| The UI Zoom list had its own levels | Rune |

### Linking `SoundshedUiClient` into Rune

Not done, and it needs its own decision. Rune would drop much of `protocol_ext.rs` and its Tone3000 and sharing clients. But the C++ client's state is a set of C++ structures with no form that can cross to Rust, so every structure Rune reads would need one, and every screen would change. Now that Rune is likely to ship, the cost of not doing it is that each new engine message has to be read twice. A good first test would be one self-contained area, such as tone sharing, behind the bridge's existing C interface.

## Leave alone

- **Message names as constants.** There are 275 messages to the engine and 169 back, all written as plain strings, but `check-protocol.mjs` already catches a wrong one. Generating constants would touch well over a thousand places for little gain.
- **Drawing and layout code.** The three toolkits are too different, and the theme generators already cover what can be shared.
- **Help text that differs for a reason.** It is an override in the shared file.

## Recommended order

Each step stands alone and can be merged separately.

1. **Done: fix the differences above, and correct `ui-shared.json`.** Add `check:ui-shared` to `ui-checks.yml`.
2. **Done: finish connecting what exists.** Make the generator write C++ and Rust, then move Nano Q and the rest of the web onto it. Delete the copies listed in the entry-by-entry table and the fallbacks in `assets.rs`.
3. **Done: icons.** One folder, remove `ShellIcons.cpp`, fill in web icons at build time, add the check.
4. **Done: settings, features, links and licences.** The registry gives the engine and the UIs the same limits, which prevents differences like 1 and 3.
5. **Done: text catalogue.** Add `t()` and the tests, then move one area at a time. Start with the features, looper, help and settings text, where the copies are closest. Add a check like the theme ratchet, so the number of typed-in strings can only go down.
6. **Done: engine messages and plurals.** The engine takes its text from the same catalogue, rather than sending codes for each UI to word.
7. **Done: second language.** The made-up test language, the font check, translations and a language picker. No real language has been translated yet.
8. **Done: shared logic.** The input modes are decided in the engine, and the rest of the small rules are held together by shared test cases. `SoundshedUiClient` in Rune is still to decide.

**Progress.** All eight steps are done. Step 5 moved all the text in one go with a script rather than area by area: about 5,700 texts, one key per distinct wording, and the web's wording where a native UI's was only slightly different. `tools/gen-ui-strings.mjs --check` stops new text being typed in. About 100 entries are still parts of a sentence (" (up to {bytes} MB)"), which a translator can work with but not reorder.

Step 6 first meant to replace the engine's error texts with codes. The engine, Nano Q and Rune are in one program with one catalogue, and the web UI always runs inside it, so the engine can word a message itself: the catalogue's C++ moved to `core/src/i18n/` and about 50 engine files use it. Codes would have added a second list to keep in step for no gain. What did need more than words was a file dialog the player closes, which used to look like a failure: those replies now carry `canceled`, and no UI shows them. The same step moved plurals chosen in code ("1 model", "3 models") and small words around a value ("by", "waiting") to the catalogue, now 6,266 entries, and closed a gap in the check that had let 240 of Rune's texts through.

Step 7 found what the check could not see: about 115 single words typed into the web UI ("Setlist", "Favourites", "Excellent"), which look like ordinary names in code and only stand out on screen in the test language. Sentences built around a name were also put back together.

Text that is saved, compared or logged stays in English: parameter names, folder names, tags and the session log.

Steps 1 to 4 are mostly mechanical and remove the drift that has caused visible differences. Step 5 is the largest, since about 1,800 strings are already used by more than one UI, but it can be done gradually.

## Decisions needed

1. **Will Rune ship?** Answered: most likely, as an option.
2. **Which wording wins?** The web's is suggested, since Nano Q already follows it.
3. **Which languages are likely?** Western European languages work with today's fonts. Polish, Czech, Turkish, Greek, Cyrillic and Vietnamese need the theme fonts changed. Japanese, Korean and Chinese need new fonts and a download-size decision.

## How it was measured

A script read every tracked source file: the TypeScript compiler's own parser for the web, and a small tokeniser for C++ and Rust. Tests, generated files and debug code were left out. Text was compared exactly after tidying spaces, quotes and placeholders, then by the words two sentences share (55% or more counts as close). Icons were compared by their shapes and coordinates, ignoring size and colour, so a filled and an outlined star count as one drawing. Icons built from variables were not compared. Font coverage was read from the character tables of the files in `core/nativeui/fonts`.
