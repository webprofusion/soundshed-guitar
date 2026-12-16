# Duplication across the three UIs (2026-12-16)

What the WebView UI (`core/ui/`), Nano Q (`nanoq/` with `core/src/uiclient/`) and the Rust Rune UI (`nano-rune/`) each keep their own copy of, where those copies have already drifted, and the order to share them in. It covers text (with localisation in mind), icons, settings and constants, and logic.

This is a review of the source at `cd953467`, made by reading the code. Steps 1 and 2 of the recommended order have been done since; the differences section and the `ui-shared.json` table say what changed. The rest describes `cd953467`.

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
| 4 | Rune's Features settings used different names and descriptions from the other two. | Rune uses the web's, and setting descriptions wrap. There are still four tables (step 4). |
| 5 | Sample rate 0 read "Device rate" in the web and Nano Q, and "Auto" in Rune. | "Device rate" in Rune. |
| 6 | Rune showed Nominal Operating Level. The web has it commented out and Nano Q has no such control. | Removed from Rune. |
| 7 | The web's help said browsing Tone3000 favourites needs your own key. Favourites use the Tone3000 sign-in. | The web's help page is filled in from the shared file. |
| 8 | The service was written both "Tone3000" and "TONE3000". | "Tone3000" in Rune's sentences, as in the other two. The logo's text and capitals headings stay "TONE3000". |

`ui-shared.json` also gave the Practice Tool speed range as 0.5 to 1.5. It is now 0.25 to 2.0, as the engine and all three UIs use.

`core/ui/tests/uiParity.test.ts` holds the feature tables in Nano Q and Rune to the web's, and the shared speed range to the engine's. `LooperServiceTests` covers the arm threshold range.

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

There is no localisation code in the repo yet, so nothing has to be undone.

## Icons

| Source | Count |
| --- | --- |
| Inline SVGs in web markup and TypeScript | 131 fixed drawings, 100 distinct |
| `images/icons/*.svg` (all three) | 54 files |
| `images/icons/ui/*.svg` (Rune only) | 71 files |
| SVG text in Nano Q's `ShellIcons.cpp` | 70 |

- **62 of the web's 131 inline icons match a file that already exists.** The down arrow appears 11 times across the repo.
- **Nano Q and the shared folder have 43 names in common.** 36 are the same drawing. Seven differ: `ui-clock`, `ui-download`, `ui-eye`, `ui-folder`, `ui-refresh`, `ui-star` and `ui-star-filled`. For the folder, Nano Q matches the web and the shared file is the odd one out.
- **The two icon folders overlap.** `arrow-left` and `ui-prev`, `arrow-right` and `ui-next`, `chevron-down` and `ui-caret`, `output` and `ui-out-speaker`, `play` and `ui-play`, and `tuning-fork` and `ui-tuner` are the same drawings. There are also three pencils and three crosses.
- **Two sets are drawn in code.** Input mode icons exist in `inputModeIcons.ts`, `ShellIcons.cpp` and as `ui-im-*` files. Pickup pictures exist in `pickerIcons.ts` and `EnumPicker.cpp`.

Recommendation:

1. Make `images/icons/` the only source. Settle the seven differences using the web's drawing where it has one, and merge the duplicate names.
2. Delete `ShellIcons.cpp`. Nano Q already reads SVG files by name (`Icons::Find`) and already ships the `images` folder.
3. In the web, write `<ssg-icon name="ui-save">` in markup and have `assemble-html.js` paste in the file. Generate a module for icons used from TypeScript. Do not load each one by URL: the plugin serves files one at a time on the message thread, so that would slow the launch.
4. Extend Rune's existing test (`all_referenced_ui_svgs_exist_in_shared_folder`) to a check covering all three, which also fails on two files with the same drawing.

## Settings, constants and names

| What | Copies now | Recommendation |
| --- | --- | --- |
| App setting names | About 150 dotted names appear in at least two of web, Nano Q, Rune and engine; 48 appear in all four | One registry with name, type, default, minimum and maximum. Generate all three languages from it |
| Setting defaults and ranges | `settings/keys.ts`, `SettingsKeys.h`, `SettingsPage.cpp`, `settings.rs` | The same registry. Differences 1 and 3 are this kind of drift |
| Feature switches (21) | Four tables: `featureFlags.ts`, `FeatureFlags.cpp`, and two in Rune | `features.json` with key, group, default and the old-setting fallback; names and descriptions go in the text catalogue |
| Service addresses | 17 definitions in 9 files, 6 of them in the engine | One file for all the base addresses |
| Licence names and links | Three tables for Tone3000 (`remoteResources.ts`, `Tone3000Discover.cpp`, `model_ext.rs`) and more for layout images | One `licences.json` |
| Effect GUIDs in Rune | 23 literals in two files | Generate from `EffectGuids.h`, or add Rune to `check-protocol.mjs` |
| Setting names only Rune uses | `ui.controlsCollapsed`, `ui.chainCollapsed`, `ui.signalPathHeight` | The web keeps the two collapsed states in browser storage. Decide whether they should follow the user between UIs |

Extend the generator from step 2, `tools/gen-ui-shared.mjs`, which writes TypeScript, a C++ header and a Rust file, all committed and all checked in CI. Rune still parses the theme's C++ header with a hand-written parser in `build.rs` (783 lines); a generated Rust file could replace that too.

Split the data by purpose (`settings.json`, `features.json`, `links.json`, `licences.json`, `strings/en.json`). One growing file would be hard to review.

## Logic

Shared wording shows which modules are ports of each other. The largest groups:

| Area | Web | Nano Q | Rune |
| --- | --- | --- | --- |
| Reading engine messages | `messages.ts` and its handlers | `UiClient*Handlers.cpp` | `protocol.rs`, `protocol_ext.rs` (8,416 lines) |
| Custom effect layouts | `layoutDesigner/` | `EffectLayouts.cpp`, `LayoutEditing*.cpp` | `layouts.rs` |
| Output status readings | `dspStatusReadout.ts` | `DspStatus.cpp` | `control_bar.rs` |
| Input modes | `inputMode.ts` | `InputMode.cpp` | `control_bar.rs` |
| Blend mix | `blendUtils.ts` | `BlendMix.cpp` | `custom_effects.rs` |
| Tone3000 and tone sharing | `tone3000*.ts`, `toneSharingPanel/` | `Tone3000*.cpp`, `ToneService*.cpp` | `tones_t3k.rs`, `protocol_ext.rs` |
| Tuner intonation advice | `tunerIntonation.ts` | `Intonation.cpp` | `model_ext.rs` |

Two ways to reduce this:

- **Move decisions into the engine.** When a result is the same in every UI (which input modes are allowed, the intonation verdict, the blend weights), the engine should send it, as it does for the Scale Guide. This helps all three UIs. `docs/plans/native-ui.md` already sets this rule for saved documents (C3).
- **Link `SoundshedUiClient` into Rune's bridge.** The bridge already links the engine. Exposing the C++ client's state as JSON would let Rune drop much of `protocol_ext.rs` and its Tone3000 and sharing clients. This is a large change, and only worth it if Rune is going to ship.

Where logic must stay in each UI, use shared test cases: one JSON file of inputs and expected outputs, run by vitest, ctest and `cargo test`. Good first candidates are value formatting, name sorting, suggested tags and fader text.

## Leave alone

- **Message names as constants.** There are 275 messages to the engine and 169 back, all written as plain strings, but `check-protocol.mjs` already catches a wrong one. Generating constants would touch well over a thousand places for little gain.
- **Drawing and layout code.** The three toolkits are too different, and the theme generators already cover what can be shared.
- **Help text that differs for a reason.** It is an override in the shared file.

## Recommended order

Each step stands alone and can be merged separately.

1. **Done: fix the differences above, and correct `ui-shared.json`.** Add `check:ui-shared` to `ui-checks.yml`.
2. **Done: finish connecting what exists.** Make the generator write C++ and Rust, then move Nano Q and the rest of the web onto it. Delete the copies listed in the entry-by-entry table and the fallbacks in `assets.rs`.
3. **Icons.** One folder, remove `ShellIcons.cpp`, fill in web icons at build time, add the check.
4. **Settings, features, links and licences.** The registry gives the engine and the UIs the same limits, which prevents differences like 1 and 3.
5. **Text catalogue.** Add `t()` and the tests, then move one area at a time. Start with the features, looper, help and settings text, where the copies are closest. Add a check like the theme ratchet, so the number of typed-in strings can only go down.
6. **Engine messages and plurals.** Change engine errors to codes with arguments.
7. **Second language.** Add the made-up test language first, then fonts, then a language picker.
8. **Shared logic.** Move decisions to the engine as each area is touched. Decide on `SoundshedUiClient` for Rune separately.

Steps 1 to 4 are mostly mechanical and remove the drift that has caused visible differences. Step 5 is the largest, since about 1,800 strings are already used by more than one UI, but it can be done gradually.

## Decisions needed

1. **Will Rune ship?** If not, limit it to reading the generated files, and skip the `SoundshedUiClient` work and the rewording of its text.
2. **Which wording wins?** The web's is suggested, since Nano Q already follows it.
3. **Which languages are likely?** Western European languages work with today's fonts. Polish, Czech, Turkish, Greek, Cyrillic and Vietnamese need the theme fonts changed. Japanese, Korean and Chinese need new fonts and a download-size decision.

## How it was measured

A script read every tracked source file: the TypeScript compiler's own parser for the web, and a small tokeniser for C++ and Rust. Tests, generated files and debug code were left out. Text was compared exactly after tidying spaces, quotes and placeholders, then by the words two sentences share (55% or more counts as close). Icons were compared by their shapes and coordinates, ignoring size and colour, so a filled and an outlined star count as one drawing. Icons built from variables were not compared. Font coverage was read from the character tables of the files in `core/nativeui/fonts`.
