# Nano Rune vs WebView UI — Full Screen & Modal Audit (2026-12-19)

Complete side-by-side live visual, interactive, and code-level audit of the Rust Rune UI (`nano-rune/`) against the WebView reference UI (`core/ui/`) at commit `2cdc533f`.

## Methodology

- **WebView reference**: Live JUCE Standalone (`Soundshed Guitar.exe`) launched against an isolated `APPDATA` sandbox and driven via WebView2 CDP (`1280×820` desktop across Dark, Light, Studio 1973, Studio 2003, and Stage themes; `920×600` compact landscape rail; `390×844` compact portrait stack).
- **Nano Rune**: Live engine-backed `soundshed-nano-rune.exe` against an isolated `SOUNDSHED_RUNE_PROFILE` sandbox, testing all 64+ built-in scenes, multi-frame verification (`--frames 5` and `--realtime`) to separate frame-1 `on_layout` latency from persistent bugs, interactive `--script` element taps across flyouts/menus/sub-tabs, and code-level verification of root causes.

## Executive Summary — Critical Regressions & Systemic Root Causes

1. **Six Collapsed-to-0-px Modals / Popovers (`max_h` + `grow(1.0).min_h(0.0).scroll` trap)**:
   In Rune, a `.grow(1.0).min_h(0.0).scroll(ScrollSpec::default())` child inside a card constrained only by `.max_h(...)` (no explicit `.h(...)`) collapses to **0 px** (or clips to ~40 px). Confirmed persistent at frame 5 across:
   - **Tuner modal** (both Tuner and Intonation modes — completely unusable) (`nano-rune/src/ui/tools_modals.rs:835, 845–851`)
   - **Metronome modal** (both 4/4 and odd meters — body sliced at ~40 px, completely unusable) (`nano-rune/src/ui/tools_modals.rs:1388–1456`)
   - **Publish Preset modal** (form body collapsed to 0 px — completely unusable) (`nano-rune/src/ui/tones.rs:3890, 3901–3906`)
   - **Effect Layout Picker modal** (layout list collapsed to 0 px — completely unusable) (`nano-rune/src/ui/effect_panel.rs:2324, 2425–2430`)
   - **Effect Presets popover** (saved presets list collapsed to 0 px — saved presets invisible/unclickable) (`nano-rune/src/ui/effect_panel.rs:1634, 1650–1652`)
   - **Layout Designer → Images picker drawer** (`max_h(150.0)` + `grow(1.0).min_h(0.0).scroll(...)`) (`nano-rune/src/ui/designers.rs:4069, 4079–4081`)

2. **100% Broken Per-Effect Icons & Equipment Artwork (`assets.rs` JSON Key Bug)**:
   `core/ui/data/effect-presentation.json` keys `"effects"` by constant name (`"kDynamicsGate"`, `"kFxNam"`, etc.) with the GUID inside `"guid"`, but `nano-rune/src/assets.rs:167–177` inserts by the JSON object key instead of `e.get("guid")`. Consequently, `effects_by_guid.get(&effect_type)` **never matches any effect**. Every effect in the Signal Chain, Compact Tiles, FX Library, and Preset Details falls back to generic category icons/artwork (e.g., Noise Gate shows a lightning bolt instead of a gate door; `Ibanez TS9` / `Neural FX (NAM)` shows an amp stack instead of a pedal; every Reverb/Modulation/Drive/Utility effect shares one generic icon).

3. **Severe Clipping & `fit_row` CTA Erasure**:
   - **Global EQ modal**: 4th band (`HIGH`) overflows past the right border of the `900 px` modal at `1280×820`, slicing off its `Q` knob and dropdown chevron (`nano-rune/src/ui/control_bar.rs:2096–2102`).
   - **Practice Tool → Stems & Beat**: `"Download Model & Split (55 MB)"` overflows past the right edge on frame 1, then `fit_row` strips its label on frame 2+, reducing the primary Stems CTA to an unlabeled 28×28 orange icon.
   - **Save Custom WASM Effect modal**: `"Save to Library"` clips past the right border on frame 1, then `fit_row` strips all labels (`Import Bundle…`, `Export Bundle…`, `Save to Library`) into unlabeled icon-only buttons on frame 2+.

4. **Major Theme, Layout & Feature Disparities**:
   - **Studio 1973 & Studio 2003 themes**: EQ button lacks hardware key skinning (`control_bar.rs:1158`), Studio 2003 meters lack dark recessed troughs and hardware knobs lack orange value-arc rings, Studio 1973 floating `+` button lacks cream key skin.
   - **First-frame desktop-width flash on narrow/mobile viewports**: `viewport` initializes to `[1280, 820]` until frame 2 `on_layout` fires.
   - **Missing/divergent views & modals**: Community `LATEST PACKS` carousel missing; Create Pack missing Pack Image picker, Published Presets checklist, and Save Draft; Custom Effect Designer lacks WebView's conversational AI generator/refinement workflow; Layout Designer lacks Undo/Redo, Size W×H, left tool rail, Layers list, and Properties inspector; Scale Guide Arpeggios lacks orange sweep-path connector lines and clips Summary/Tab off-screen; Practice Tool EQ uses an outdated narrow vertical layout instead of the shared 4-band EQ surface; Backing Track search bar half-width; Pickup Match tab hidden when feature is off instead of showing WebView's discoverability hint; Tone3000 Required and Admin Edit modals absent; several data-loss/consistency items from `docs/reviews/ui-consistency-review-2026-12-17.md` remain open.

---

## Screen-by-Screen & Modal-by-Modal Catalog

Severity legend:
- **Critical** — Broken, collapsed, unusable, or clips core controls out of reach.
- **Major** — Significant visual/layout regression, wrong artwork/icons, or missing major feature/section vs WebView.
- **Moderate** — Noticeable layout, wording, widget, or behavioural disparity.
- **Minor** — Small polish, alignment, badge color, or copy difference.

---

### 1. Main Shell, Header Bar & Global Control Bar (`Play` Wide Desktop — `1280×820`)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 1.1 | **Major** | **Idle Output meter shows `-35 dB` (`-18 dB` on split chain) with lit bars** | Shows `-∞ dB` with all LED segments off and VU needle at rest when silent. | On startup / non-realtime frames, output meter reads `-35 dB` (`-18 dB` on `chain-split`) with lit bars and deflected Studio 1973 VU needle; settles to `-∞ dB` only after several seconds. | `nano-rune/bridge/RuneBridge.cpp`, `control_bar.rs` |
| 1.2 | **Moderate** | **Header bar extra chrome (wordmark + Command Palette icon)** | Centered `PLAY / TONES / JAM` tabs + right Settings gear only (no left wordmark, no search icon). | Adds green dot + `"Soundshed Guitar"` wordmark on left and magnifying-glass Command Palette button next to Settings gear (intentional for standalone, verify embedded JUCE parity). | `nano-rune/src/ui/shell.rs` |
| 1.3 | **Moderate** | **Input Levelling flyout hides `Pickup Match` tab completely when feature off** | Always renders `Levelling \| Pickup Match` tabs; when `pickupMatch` power feature is off, the tab shows a hint pointing to Settings → Features. | Hides tabs entirely when `pickupMatch` is off, renders `"Input Calibration"` title (vs `"Levelling"`), omits `"Use raw input without a global trim"` subtitle, and uses a bright orange button. | `nano-rune/src/ui/control_bar.rs:4339–4422` |
| 1.4 | **Major** | **Gate Settings flyout completely different layout & widget** | Vertical row list (`Threshold`, `Attack`, `Hold`, `Release`, `Mode` toggle, `Swell`), `ADVANCED` divider (`Hysteresis`, `Range`, `Stereo Link`), `"Reset to defaults"` at bottom. | Wide 4-column knob grid (`THRESHOLD/ATTACK/HOLD/RELEASE`, `HYSTERESIS/RANGE/STEREO LINK`), segmented `Gate \| Swell`, `"Reset"` in header, drops `ADVANCED` section heading, slightly different Learn copy. | `nano-rune/src/ui/control_bar.rs` |
| 1.5 | **Moderate** | **Output Status flyout layout & missing sample count** | Uppercase `OUTPUT` header, 4-across row + `+` tile, `LATENCY: 0 smp (0.00 ms)`. | Title-case `Output` + extra green `OK` badge, 3-across grid, `LATENCY: 0.0 ms` (omits sample count), `+ Add ▾` button instead of `+` tile. | `nano-rune/src/ui/control_bar.rs` |
| 1.6 | **Moderate** | **Preset `⋯` More menu item list & icons mismatch** | `Back to previous preset`, `Forward to next preset`, `Save As`, `Create Composite Effect…` (when enabled), `Export preset`, `Import preset`, `Delete preset`. | `Save As…`, `Duplicate Preset`, `Preset Details…`, `+ Add to Multi-Rig Mixer`, `Export preset…` (uses share icon), `Import preset…` (uses `+` icon), `Delete Preset`. | `nano-rune/src/ui/control_bar.rs` |
| 1.7 | **Minor** | **Control bar MIDI Learn wrong parameter addresses** | Uses `global.inputTrim` / `global.outputTrim`. | Offers MIDI learn for `global.inputGain`, `global.outputGain`, `global.noiseGate.threshold` (addresses the engine does not accept). | `nano-rune/src/ui/control_bar.rs` |

---

### 2. Themes (`Light`, `Studio 1973`, `Studio 2003`, `Stage`)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 2.1 | **Major** | **Studio 1973 & Studio 2003: Global `EQ` button missing hardware key skin** | Studio 1973 renders a bright cream hardware key button; Studio 2003 renders a raised light brushed-metal key. | `eq_btn` hardcodes translucent `.fill(set_alpha(theme.text(), 0.05..0.12))`, making it look like a dark flat hole in both Studio 1973 and Studio 2003. | `nano-rune/src/ui/control_bar.rs:1151–1167` |
| 2.2 | **Major** | **Studio 2003: Input/Output LED meters missing dark recessed housing** | Meters sit in a dark charcoal recessed trough so LED segments read crisply against the silver faceplate. | Draws grey meter bars directly on the pale brushed-metal faceplate with no dark trough; very low contrast. | `nano-rune/src/ui/control_bar.rs`, `widgets.rs` |
| 2.3 | **Major** | **Studio 2003: Hardware knobs missing orange value-arc ring** | Every Studio 2003 hardware knob displays a bright orange value-arc ring around the brushed aluminum cap. | Bare brushed-metal caps with no orange value arc around them. | `nano-rune/src/ui/widgets.rs` |
| 2.4 | **Moderate** | **Studio 1973: Floating `+` Add Effect button missing cream key skin** | Bright cream circular `+` button. | Dark charcoal circular `+` button. | `nano-rune/src/ui/chain.rs` |
| 2.5 | **Minor** | **Studio 2003: Signal path bar missing darker brushed-metal band** | Distinct darker brushed-metal strip behind the signal chain. | Uses same pale backdrop tone as control bar. | `nano-rune/src/ui/chain.rs` |
| 2.6 | **Minor** | **A2 model badge & active LED dot color mismatch across all themes** | Green `A2` badge; red glowing active LED dot in effect shell header. | Amber/orange `A2` badge; flat orange/amber active LED dot. | `nano-rune/src/ui/chain.rs`, `effect_panel.rs` |

---

### 3. Compact & Phone Densities (`920×600` Rail & `390×844` Portrait Stack)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 3.1 | **Major** | **First-frame desktop layout flash on narrow/phone windows (`390×844`)** | Inline pre-paint script in `index.template.html` sets `data-density="compact"` and `data-compact-layout="stack"` before frame 1. | `AppState::viewport` defaults to `[1280, 820]`; frame 1 renders full desktop layout overflowing past `390 px` until `on_layout` updates `viewport` on frame 2. | `nano-rune/src/app_state.rs`, `shell.rs` |
| 3.2 | **Major** | **Forced `DensityMode::Compact` at portrait `390×844` breaks layout (`dark-compact` scene)** | Portrait viewports (`width <= height`) always switch to stack layout (`PLAY/TONES/JAM` top bar + `CHAIN \| EFFECT`). | When `viewport` is overridden or stuck in rail mode at `390×844`, top bar icons overlap each other, effect panel overflows 60% off-screen right, and footer clips `OPTIONS`. | `nano-rune/src/main.rs:117`, `shell.rs` |
| 3.3 | **Moderate** | **Compact rail (`920×600`) & phone (`390×844`) navigation & top bar parity** | Rail has `PLAY / TONES / JAM` (Setlists is in footer); portrait stage tabs are `CHAIN \| EFFECT`; compact top bar includes `Publish` button and dropdown chevrons on `New ▾` / `⋯ ▾`. | Rail adds `SETLIST` tab (removes Setlists from footer); portrait adds 3rd `Setlist` tab (`Chain \| Effect \| Setlist`); compact top bar omits `Publish` button and dropdown chevrons on `+` / `⋯`. | `nano-rune/src/ui/shell.rs`, `control_bar.rs` |
| 3.4 | **Moderate** | **Compact footer differences (`920×600` & `390×844`)** | Shows Setlists icon, Click play button, `120.0 BPM`, `OPTIONS` text button. | Omits Setlists & Click play button; shows `120 BPM` (drops `.0`), adds Repeat/Undo; phone uses `⋯` icon instead of `OPTIONS` label. | `nano-rune/src/ui/footer.rs` |
| 3.5 | **Moderate** | **Compact `920×600` tile `×` and `power` buttons overlap 42×42 tile artwork** | Hover-only controls keep tiny tiles clean. | Selected tile permanently draws `×` and `power` circles right on top of the 42×42 equipment artwork. | `nano-rune/src/ui/chain.rs:1192–1230` |

---

### 4. Footer Bar, Popovers & Docked Looper Strip

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 4.1 | **Major** | **Looper Strip: layout order, icon-only controls & jammed status readout** | `[REC] [Stop] [Undo] [Redo] [Clear]`, waveform with status below, `[Untitled loop] [Save] [Loops]` before `[Press\|Armed] [Free\|Bars] [Click] [Tempo] [Options] [Layers]`. | Uses unlabeled icon-only buttons (`■`, `↺`, `↻`, `🗑`), jams `READY 0:00.0 · 0 layers` into right edge of waveform box, swaps loop-save group after `[Press\|Armed] [Free\|Bars] [120 BPM]`, swaps `Layers`/`Options`, adds extra `×` button. | `nano-rune/src/ui/tools_modals.rs` |
| 4.2 | **Moderate** | **Theme Flyout: 4×2 grid & extra `LAYOUT` row** | 3×3 grid with tall preview cards (`430×580 px`); `APP UI` (`Standard \| Native (Nano) BETA`) at bottom; no Layout density row (lives in Settings). | 4×2 grid with smaller wide thumbnails; adds `LAYOUT` (`Auto \| Full \| Compact`) row at bottom. (`APP UI` row properly appears when embedded in JUCE.) | `nano-rune/src/ui/footer.rs:1150–1270` |
| 4.3 | **Moderate** | **BPM Popover: missing range slider** | Numeric `BPM` input + horizontal range slider (`30..300`). | `-10 / -1 / +1 / +10` buttons + input + `Set` + `Metronome Settings…` (no slider). | `nano-rune/src/ui/footer.rs` |
| 4.4 | **Moderate** | **Preset Chooser Popover: permanent edit/delete icons on factory folders & natural sort** | Hover-only folder actions on user folders; natural name sort. | Permanently shows rename pencil & delete trash icons on every factory folder (`Preset Pack Vol. 1`, `Cleans`, `Crunch`, etc.); `Export All` sits disabled; closes popover on pick (WebView stays open); `Export Folder` exports only search-filtered subset. | `nano-rune/src/ui/footer.rs` |

---

### 5. Signal Chain & FX Library Picker

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 5.1 | **Critical** | **ALL per-effect icons & equipment images broken (fallback to category defaults)** | `Noise Gate` shows gate-door icon; `Ibanez TS9` (`Neural FX (NAM)`) shows colorful pedal image; every effect in Chain & FX Library shows its distinct icon from `effect-presentation.json`. | `assets.rs` indexes `effects_by_guid` by JSON key (`"kDynamicsGate"`) instead of `e["guid"]`. Every effect falls back to category icon/image (`Noise Gate` → lightning bolt; `Neural FX (NAM)` → amp stack; all Reverbs/Modulation/Utility share 1 icon). | `nano-rune/src/assets.rs:167–177` |
| 5.2 | **Major** | **Selected chain node persistently displays `×` and `power` overlays** | Remove (`×`) and Bypass (`power`) icons appear only on hover. | Selected node always displays `×` top-left and green `power` top-right even when not hovered (regression against `2026-12-14` fix). | `nano-rune/src/ui/chain.rs:1192–1230, 1491–1520` |
| 5.3 | **Moderate** | **FX Library opens as centered modal instead of docked panel + generic icons** | Slide-in/docked FX Selector panel with per-effect icons. | Centered modal (`FX Library — Add Effect`) with broken category-only icons (from #5.1). | `nano-rune/src/ui/chain.rs` |
| 5.4 | **Moderate** | **Extra chain-collapse `^` button & overly loud orange wrap-toggle box** | No collapse chevron left of scenes; subtle muted wrap toggle icon at top-right. | Adds `^` chevron left of `Rhythm` scene; renders wrap toggle in bright orange box across all themes. | `nano-rune/src/ui/chain.rs` |
| 5.5 | **Moderate** | **Parallel split chain (`chain-split`) clips bottom row with no scroll cue & `Save Mix` duplicates** | Clear scroll affordance when wrapped chain exceeds stage; `Save Mix` updates loaded Multi-Rig by id. | Row 3 clips at bottom without visible scrollbar indicator; `Save Mix` creates duplicate Multi-Rig (missing id); replacing effect with same type resets its params. | `nano-rune/src/ui/chain.rs`, `chain_strip.rs` |

---

### 6. Effect Shell, Resource Picker & Specialized Effect Panels

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 6.1 | **Critical** | **Effect Presets popover (`Presets ▾`) list collapses to 0 px** | Lists saved effect presets (or `"No saved presets yet"`) above save input. | Card uses `.max_h(...)` with `.grow(1.0).min_h(0.0).scroll(...)`, collapsing the entire list region to **0 px** — saved effect presets are invisible/unclickable! Disabled `Save` button text is also nearly illegible. | `nano-rune/src/ui/effect_panel.rs:1634, 1650–1652` |
| 6.2 | **Critical** | **Effect Layout Picker modal (`Effect layout`) body collapses to 0 px** | Shows Standard Controls + available custom layouts + Open Layout Designer / Import actions. | Card uses `.max_h(...)` + `lp/scroll` with `.grow(1.0).min_h(0.0).scroll(...)` → **0 px collapsed list**; only the `APPLY TO` header renders! | `nano-rune/src/ui/effect_panel.rs:2324, 2425–2430` |
| 6.3 | **Major** | **IR Cabinet: tiny square cabinet thumbnails in wide black boxes & wrong `.nam` prompt** | Cabinet artwork fills card cleanly; prompt asks for an impulse response (`.wav` / `.ir`); cables stay unlit when silent. | Cabinet images render as tiny `~90×60` squares centered in empty `350×60` black boxes; IR A prompt erroneously says `"Choose a .nam model or a .wav impulse response."`; cables around IR Cab glow bright green + level meter lit when silent. | `nano-rune/src/ui/custom_effects.rs:194+` |
| 6.4 | **Major** | **Noise Gate panel: inverted section order & wrong `Mode` control** | `NOISE FLOOR` card on top, `MAIN \| ADVANCED` tabs below; `MODE` is a 2-position knob (`Gate`). | `MAIN \| ADVANCED` tabs on top, `Noise Floor` card below; `MODE` rendered as a toggle switch; title-case `"Noise Floor"`. | `nano-rune/src/ui/custom_effects.rs` |
| 6.5 | **Moderate** | **Effect Shell header extra controls & larger geometry** | Header right has `DSP gauge \| Presets ▾ \| ON` only; compact ~890 px card. | Adds horizontal level meter bar + `⋯` button in header; noticeably wider/taller card (~950 px) and taller amp artwork box (~320×310 vs ~295×255). | `nano-rune/src/ui/effect_panel.rs` |
| 6.6 | **Moderate** | **Effect DSP Status drawer: 8 cramped tiles, no `+` add or `×` close button** | Defaults to 4 tiles with `+` add tile and drawer close `×`. | Crams all 8 metric tiles (`PEAK`, `RMS`, `HEADROOM`, `MOMENTARY`, `SHORT-TERM`, `INTEGRATED`, `CPU`, `LATENCY`) onto one tight row. | `nano-rune/src/ui/effect_panel.rs` |
| 6.7 | **Moderate** | **Resource Picker modal (`Choose a model`) tabs** | Supports `Library`, `All Folders`, and `Tone 3000` views. | Only exposes 2 tabs (`Library` and `Tone 3000`). | `nano-rune/src/ui/resource_picker.rs` |

---

### 7. Tones Panel (`Community Presets`, `Your Presets`, `TONE3000`, `Library`)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 7.1 | **Major** | **Community Presets: `LATEST PACKS` horizontal carousel completely missing** | Shows a full horizontal `LATEST PACKS` carousel of visual pack cards above `COMMUNITY PRESETS` on the Presets view. | Entire `LATEST PACKS` section is omitted from the Community Presets tab. | `nano-rune/src/ui/tones.rs` |
| 7.2 | **Major** | **Community Presets: card description text clips mid-character horizontally & vertically** | Descriptions truncate cleanly with ellipsis (`…`) inside card bounds. | Card descriptions clip mid-character at the right edge (`"BossSE7("`) and slice off bottom half of wrapped lines (`"creators!"`). | `nano-rune/src/ui/tones.rs` |
| 7.3 | **Major** | **Library: double `+` sign (`+  + Add folder...`) & broken `. ▾` ellipsis button** | Sidebar shows `+ Add folder...`; toolbar far-right has clean `⋯` button; pack group headers have `⌄  ⋯` (expand + pack actions). | Sidebar renders `ui-plus` icon next to `"+ Add folder..."` → **`+  + Add folder...`**; toolbar puts `"⋯"` inside a 42 px dropdown → truncates to **`. ▾`**; pack headers omit the `⋯` pack actions menu. | `nano-rune/src/ui/tones_library.rs:630–635, 946–950` |
| 7.4 | **Moderate** | **Community Presets: missing `Load More` pagination footer & Share opens browser** | Bottom `Load More` + `36 loaded` footer bar; Share copies link to clipboard; installed community presets blocked from re-publishing. | Pagination footer not visible at bottom; Share opens browser URL instead of copying link; Uninstall Pack deletes without confirmation; allows re-publishing installed community presets. | `nano-rune/src/ui/tones.rs` |
| 7.5 | **Moderate** | **Your Presets: extra card clutter & toolbar divergence** | Clean compact cards (title, path, stars, Details, Load — no tag pills or description on card); toolbar has no `All tags ▾` dropdown; no `New folder…` box at bottom of sidebar. | Renders tag pills + description text on every card (fewer visible rows); adds `All tags ▾` inline and `New folder… +` box at bottom of folder rail. | `nano-rune/src/ui/tones.rs` |
| 7.6 | **Minor** | **TONE3000 Discover: hero card chrome & refresh bar differences** | Clean hero card (click opens detail page), `"Updated just now [Refresh]"` footer below Popular Captures. | Adds `#1 Trending` pill, `< >` arrows, dots, `Details`/`Import` buttons on hero, extra `Any Arch ▾` in top bar, omits bottom updated/refresh footer. | `nano-rune/src/ui/tones_t3k.rs` |

---

### 8. Jam Panel (`Backing Tracks`, `Scale Guide`, `Riff Library`, `Practice Tool`)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 8.1 | **Critical** | **Practice Tool → Stems & Beat: `Download Model & Split (55 MB)` clips right edge, then collapses to mystery icon** | Full-width readable `"Download Model & Split (55 MB)"` button alongside `Sync Metronome & FX`, `½×`, `2×`, `−1 Beat`, `+1 Beat`, `Re-detect`. | Overflows past right window edge on frame 1; on frame 2+ `fit_row` strips the entire label, turning the primary CTA into an unlabeled 28×28 orange waveform icon (and `Reanalyze` into an unlabeled arrow); misses `Sync Metronome & FX`. | `nano-rune/src/ui/jam.rs` |
| 8.2 | **Major** | **Scale Guide: Summary card & Arpeggio Tab pushed off-screen at `1280×820` + fallback red dots** | Entire Scale Guide (tabs, controls, fretboard, full Summary Card with scale notes & steps) fits cleanly inside `1280×820`. | Extra `"Play guitar to detect… [All]"` bar + `"Pick a position…"` strip push the Summary Card & Arpeggio Tab off the bottom of `1280×820`; before engine reply arrives, `G/B/D` render bright red and `POSITION 1..5` + `STEPS` are blank. | `nano-rune/src/ui/scale_guide.rs` |
| 8.3 | **Major** | **Scale Guide → Arpeggios: missing orange sweep-path connector lines & active `STRINGS` highlight** | Draws orange sweep-path lines connecting notes across strings on the fretboard; highlights active string count (`5`) and shows interval sub-labels (`1 5`, `2 R`, `3 3`, etc.). | Sweep-path connector lines are **completely missing**; `STRINGS 3 4 5 6` shows **no active highlight**; `POSITION` omits interval sub-labels; adds non-WebView `Slides` toggle. | `nano-rune/src/ui/scale_guide.rs` |
| 8.4 | **Major** | **Scale Guide → Chords: missing CAGED root letters, `Play E` badge & side-by-side Tab box** | Shows `SHAPE: All \| 1 E \| 2 A \| 3 E \| 4 A`, `PLAY: One chord`, `Play E` badge in header, and Tab preview card beside the 4 chord boxes. | Shows bare `1 \| 2 \| 3 \| 4`, `PLAY: None`, omits `Play E` badge and side-by-side Tab preview box; scale dots are solid white with black text instead of hollow dark with white rings. | `nano-rune/src/ui/scale_guide.rs` |
| 8.5 | **Major** | **Practice Tool: two-row transport bar, missing `Mix` popover, invisible `Preset` checkbox & missing confirmations** | Sleek 1-row transport bar with `Mix` popover (Vol/Bal/EQ), crisp white `Preset` checkbox, icons on sub-tabs, confirmations/Undo on delete loop / overwrite project / load file. | Spreads Vol/Bal/EQ across a taller 2-row transport bar (no `Mix` popover, shrinks vertical room for stems); `Preset` checkbox is dark-on-dark invisible; sub-tabs lack icons; Quick Mix labels/order differ; deleting loops/links or overwriting projects happens without confirmation; Practice score view remains web-only by decision. | `nano-rune/src/ui/jam.rs`, `practice_projects.rs` |
| 8.6 | **Moderate** | **Backing Tracks: half-width search bar & muted button styling** | Full-width search bar pre-filled with `"backing track"` + bright blue `SEARCH` button + styled status card. | Search bar + muted brown `Search` button span only ~55% of width; empty input; unstyled floating status text. | `nano-rune/src/ui/jam.rs` |
| 8.7 | **Moderate** | **Riff Library: wrong Refresh icon, invisible checkbox, extra toolbar Export dropdown & Edit Riff bugs** | Circular refresh icon; visible white `Use Riff Preset` checkbox; Export lives in Edit Riff modal; filter supports categories. | Uses repeat/loop icon instead of refresh; dark-on-dark invisible `Use Riff Preset` checkbox; adds `Export: Device rate ▾` to main toolbar; Edit Riff Preview/Crop act on last capture instead of edited riff; riff preset selection not saved (`updateRiff`/`saveRiffTake`). | `nano-rune/src/ui/jam.rs` |

---

### 9. Performance Pads / Setlist Panel

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 9.1 | **Minor** | **Setlist mode pad styling** | Circular amber-tinted save button (`34 px`) and larger bold pad titles (`19 px`). | Square dark icon save button and smaller pad titles (`15 px`). | `nano-rune/src/ui/setlist.rs` |

---

### 10. Settings Panel (All 6 Tabs)

| # | Severity | Issue | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 10.1 | **Major** | **Settings → User Interface: duplicate 4×2 Theme Grid & Zoom pushes `Effect Panel Background` off-screen** | Only shows `Layout Density` dropdown (`Auto layout`), `Transition Animations`, `Mouse Wheel Adjusts Controls`, `Effect Panel Background` (Theme & Zoom live in Theme Flyout). | Embeds a huge 4×2 `THEME` grid + `UI Zoom` dropdown at top of the page, clipping `Effect Panel Background` (`Choose Image…`) at the bottom edge; uses segmented buttons instead of dropdown for Layout Density; omits page heading. | `nano-rune/src/ui/settings.rs` |
| 10.2 | **Major** | **Settings → DSP Performance: missing DAW crackle & mono-output warnings, raw internal node IDs, outdated labels** | Shows `DSP Performance` heading + explanation; warns that multi-core in a DAW can cause crackles and mono output applies to new instances; human-readable node names; `"Fast NAM Engine"`, `"NAM Processing Quality"`, `"Output Limiter"`; dropdown for Carry Tails and numeric inputs for Ceiling/Calibration. | Omits heading & explanation; drops DAW multi-core crackle warning and mono new-instance warning; displays raw internal IDs (`Global Pre · __input__`, `global_gate`, `global_pickup`, `global_transpose`); uses outdated labels (`"Fast NAM Engine (Fused SIMD)"`, `"NAM Slimmable Quality"`, `"Output Protection Limiter"`); uses pill buttons & `-0.5/-0.1/+0.1/+0.5` steppers. | `nano-rune/src/ui/settings.rs` |
| 10.3 | **Moderate** | **Settings → General: empty Riff Library path field & mismatched copy/duplicates** | Pre-filled Riff Library path with `"Set Path"` button; `"Sign in with Tone3000"`; separate cards for Updates & Tone3000. | Empty path input (shows `"Current: …"` above blank box) with `"Save Path"`; `"Connect Tone3000"`; duplicates `Open Data Folder`, `Check for Updates`, and `Import Archive…` across General / Collections / Help. | `nano-rune/src/ui/settings.rs` |
| 10.4 | **Moderate** | **Settings → Collections: divergent layout, unselected pill & duplicate Import Archive** | Info banner (`Models, IRs… under Tones → Library`) + `Open Library →`; active `Blends` pill; `Search blends…` + `+ New Blend` + `Import .namz`. | Grey unselected `NAM Blends (0)` pill; omits info banner; narrow `Filter collections…` + `Check Usage` + `Import .namz Blend…` + duplicate `Import Preset Archive…`; puts `+ New NAM Blend` inside empty card. | `nano-rune/src/ui/settings.rs` |
| 10.5 | **Moderate** | **Settings → Help: duplicate action buttons & different layout** | Single-column full-width topic cards with `Help` heading. | Adds `ABOUT` card with duplicate `Open Data Folder` + `Check for Updates`, 2-column orange-headed topic grid, and `HELP & RESOURCES` card whose `"User Guide & Documentation"` link points to the source repo. | `nano-rune/src/ui/settings.rs` |
| 10.6 | **Minor** | **Settings → User Interface → Features: lists unsupported `AI Tone Builder` switch** | Has AI Tone Builder feature. | Lists `AI Tone Builder` toggle even though Rune does not implement Tone Builder. | `nano-rune/src/ui/settings.rs` |

---

### 11. All Modals & Designers

| # | Severity | Modal | WebView Reference | Nano Rune Actual | Code Location |
|---|---|---|---|---|---|
| 11.1 | **Critical** | **Tuner (Standard & Intonation modes)** | Full chromatic pitch gauge (`-50` to `+50`), note/octave/Hz readout, needle, Intonation workflow. | **ENTIRE BODY COLLAPSED TO 0 PX** in both Standard and Intonation modes — only header + bottom bar render. Completely unusable. | `nano-rune/src/ui/tools_modals.rs:835, 845–851` |
| 11.2 | **Critical** | **Metronome (4/4 & odd meters)** | Volume/Pan knobs, Time Signature/Sound/Rhythm dropdowns, large BPM + ▲▼, TAP, Play, interactive Beat Accent dots, status line. | **ENTIRE BODY COLLAPSED / SLICED AT ~40 PX** below header — all controls clipped off. Completely unusable. | `nano-rune/src/ui/tools_modals.rs:1388–1456` |
| 11.3 | **Critical** | **Publish Preset** | Full form: Title, multi-line Description, Tags, Pack selector / `+ New Pack`, CC0 consent & publish progress. | **ENTIRE FORM BODY COLLAPSED TO 0 PX** — only header (`Publish Preset`) + footer (`Cancel \| Publish Now`) appear smashed together. Completely unusable. | `nano-rune/src/ui/tones.rs:3890, 3901–3906` |
| 11.4 | **Critical** | **Global EQ** | 900 px modal; full-width EQ curve (`EQ CURVE` / `±12 DB` header); `PARAMETRIC EQ` heading; all 4 band cards fit cleanly inside modal. | **4th band (`HIGH`) overflows right edge of modal**, slicing off its `Q` knob & dropdown chevron at `1280×820` (`flex_wrap()` only triggers when `card_w < 900.0`, not `== 900.0`); plot also draws half-width on frame 1 before `on_layout`; misses `EQ CURVE` & `PARAMETRIC EQ` headers. | `nano-rune/src/ui/control_bar.rs:2096–2242` |
| 11.5 | **Critical** | **Save Custom WASM Effect / Custom Effect Designer** | Full AI/conversational Custom Effect Designer (`Describe the Custom Effect`, `Current Design`, `Refine Design`, `Generate Module`, `Download Bundle`, `Save to My Custom Effects`, `Use This Effect`). | Completely different screen — small metadata-only `"Save Custom WASM Effect"` form; `"Save to Library"` clips off right edge on frame 1, then `fit_row` erases all button labels into mystery icons on frame 2+. | `nano-rune/src/ui/designers.rs` |
| 11.6 | **Critical** | **Layout Designer (+ Images Picker)** | Full 3-pane visual editor: Name, Size W×H, Undo/Redo, Grid, Preview, Default Controls, Reset, Zoom (`1:1`), left Tool Rail, center Canvas, right `Layers` + `Properties` panels. | Stripped single-pane dialog missing Undo/Redo, Size W×H, left Tool Rail, Layers list, and Properties panel; `Shadow`/`fit-width`/`+ Mix`/`+ Use Calibration` look like bare unboxed text; **Images picker drawer collapses thumbnails to 0 px** (`max_h(150.0)` + `grow(1.0).min_h(0.0).scroll`). | `nano-rune/src/ui/designers.rs:4069–4083` |
| 11.7 | **Major** | **Create Pack (Tone Sharing)** | Pack Title, multi-line Description, **Pack Image file picker**, **My Published Presets checklist**, `Cancel \| Save Draft \| Publish Pack`. | Only Pack Title + single-line Description + `Cancel \| Save Pack` — **missing Pack Image picker, missing Preset checklist, missing Save Draft**. | `nano-rune/src/ui/tones.rs:4211–4350` |
| 11.8 | **Major** | **Practice Tool / Backing Track EQ** | Reuses exact same 900 px `EqPanelBinding` surface as Global EQ (interactive multi-handle curve, Q handles, horizontal 3-knob cards, `Shelf ▾` dropdown). | Separate outdated 560 px vertical-stacked-knob modal with a simplified flat line + 4 bare dots, no frequency grid/labels, no Q handles, and toggle-style `Shelf` button. | `nano-rune/src/ui/jam.rs` |
| 11.9 | **Major** | **Preset Details** | Deduplicated `MODELS, IRS & RESOURCES` list, correct per-effect chain icons/artwork, full folder path. | **Lists every resource twice** (once per scene without deduplication); wrong chain icons/artwork (#5.1); truncates folder path (`Preset Pack Vol. 1 > Hig…`) despite wide open space. | `nano-rune/src/ui/preset_details.rs:157–271` |
| 11.10 | **Major** | **Input Level Training (`Train Input Level`)** | Titled `"Input Level Training"`, `"Play the loudest picking or strumming…"`, 3 detailed metric cards with descriptions, status banner (`Captured … will apply …` + `Reset Peak Hold`), labelled `Profile Name` & multi-line `Description`; stays open if save refused. | Titled `"Train Input Level"`, `"Strum hard open chords…"`, missing card sub-descriptions, missing status banner, missing field labels, single-line notes, `Reset Peak Hold` in footer; closes before engine confirms save. | `nano-rune/src/ui/control_bar.rs:5003+` |
| 11.11 | **Major** | **Riff Capture / Record New Riff** | Always requests engine's 64-bar limit; single Record button that waits for note; BPM 30–300; Cancel button. | Defaults to **4 bars** (`BARS [4]` stops recording early); splits `Arm (Wait Note)` + `Record`; BPM 40–260; `Metronome` button slightly clips at top-right; no `Cancel` button. | `nano-rune/src/ui/jam.rs`, `model_ext.rs` |
| 11.12 | **Moderate** | **MIDI & Automation (Mappings / Keyboard / MIDI Log)** | `Channel ▾` / `Bank select ▾` with chevrons; visible white checkboxes; tabular slots with `Learn \| Test`; Keyboard tab buttons say `Learn`; enforces 16-slot limit. | Dropdowns lack `▾` chevrons; unchecked checkboxes nearly invisible; reversed `Test \| Learn` order; Keyboard tab instructions say `Click "Learn"` while buttons say **`Assign Key`**; allows attempting 17th slot without blocking. | `nano-rune/src/ui/tools_modals.rs` |
| 11.13 | **Moderate** | **Blend Editor** | Dedicated Blend Editor + separate `Blend Add Models` modal. | Embeds model list inline with raw hyphenated folder name (`Preset-Pack-Vol.-1`). | `nano-rune/src/ui/designers.rs` |
| 11.14 | **Moderate** | **Save Preset As** | Multi-line Description textarea, 2-row Input Peak Level readout, standard tags. | Single-line Description input, cramped 1-row Input Peak Level text, extra custom tag input. | `nano-rune/src/ui/control_bar.rs` |
| 11.15 | **Moderate** | **Sign In to Tone Sharing & Creator Profile** | High-contrast disabled/primary buttons. | Disabled `Send Sign-In Code` / `Save Profile` buttons have very low-contrast dark text on dark brown fill. | `nano-rune/src/ui/tones.rs` |
| 11.16 | **Moderate** | **Missing Modals in Rune** | Has `tone3000-required-modal.html`, `tone-sharing-consent-modal.html` (standalone), `tone-sharing-admin-edit-modal.html`, `blend-add-models-modal.html`, `riff-save-modal.html`. | No `Tone3000 Required` modal, no `Tone Sharing Admin Edit` modal, no standalone `Consent` modal (inline inside broken Publish modal), no separate `Riff Save` modal. | `nano-rune/src/ui/` |
| 11.17 | **Minor** | **Update Available modal & header badge** | Header shows download icon + `Update <ver>`. | Header shows compact orange `v9.9.9` badge without icon/label. | `nano-rune/src/ui/shell.rs`, `settings.rs` |

---

## Recommended Fix Priority

1. **P0 — Unblock Broken Modals & Popovers** (1-line fix pattern each — replace `.max_h(...)` with explicit `.h(s.fit_h(...))` or remove `.min_h(0.0)` collapse):
   - `tools_modals.rs` (Tuner, Metronome), `tones.rs` (Publish Preset), `effect_panel.rs` (Effect Layout Picker, Effect Presets popover), `designers.rs` (Layout Designer Images picker).
2. **P0 — Fix Effect Presentation GUID Lookup** (`nano-rune/src/assets.rs:167–177`):
   - Key `effects_by_guid` by `e.get("guid")` instead of the JSON entry name — immediately restores every effect icon and equipment artwork across Signal Chain, Compact Tiles, FX Library, and Preset Details.
3. **P0 — Fix Persistent Clipping & `fit_row` Label Erasure**:
   - `control_bar.rs` (Global EQ 4th band `HIGH` clipping — reduce band card padding/knob gap or widen modal slightly so 4 bands fit inside `900 px`).
   - `jam.rs` (Practice Stems Smart Metronome row — keep `"Download Model & Split (55 MB)"` readable instead of collapsing to a mystery icon).
   - `designers.rs` (Save Custom WASM Effect footer buttons — widen card or wrap cleanly instead of stripping button labels).
4. **P1 — Major Parity & Visual Regressions**:
   - Studio 1973 & Studio 2003 theme fidelity (`eq_btn` hardware key skin, Studio 2003 meter troughs & knob arcs, Studio 1973 `+` button).
   - Remove persistent `×`/`power` overlays on selected chain nodes (hover-only).
   - Deduplicate `Preset Details` resources across scenes; fix `Library` double `+` (`+  + Add folder...`) and broken `. ▾` menu button + pack `⋯` menu.
   - Restore `Community → LATEST PACKS` carousel and fix card text clipping; add Pack Image + Preset checklist + Save Draft to `Create Pack`.
   - Fix `Scale Guide` vertical compactness at `1280×820`, add Arpeggios sweep-path connector lines & active `STRINGS` highlight, fix Chords CAGED badges & fallback red dots.
   - Fix `IR Cabinet` image aspect/fill, wrong `.nam` prompt text, and `Noise Gate` section order/mode widget; align `Practice Tool EQ` with shared 4-band EQ; align `Input Levelling` flyout with `Pickup Match` tab visibility; fix invisible dark-on-dark checkboxes across Practice Tool, Riff Library, and MIDI modals.
5. **P2 — Polish, Settings Copy & Behavioural Consistency**:
   - Close remaining open items from `docs/reviews/ui-consistency-review-2026-12-17.md` (Settings warnings & duplicate controls, MIDI `Assign Key` → `Learn` & 16-slot limit, Riff 64-bar default & Edit Riff preview/preset save, Input Level Training wording & save confirmation, first-frame viewport initialization for mobile/narrow windows).

---

## Resolution Summary (2026-12-19)

All 6 remediation phases have been implemented, unit-tested (`cargo test --lib`, 77/77 passing), visually verified via headless `soundshed-nano-rune.exe --snap`, and committed:

- **Phase 1 (`5156ab68`)** — Unblocked all collapsed modals & popovers (Tuner, Metronome, Publish Preset, Effect Presets popover, Effect Layout Picker, Layout Designer Images drawer); fixed `effects_by_guid` indexing so every effect displays its distinct icon & artwork; fixed effect presets wiping/sorting/overwrite/empty-name validation; fixed Global EQ 4th band clipping; widened WASM Save modal; fixed Stems Smart Metronome wrapping.
- **Phase 2 (`68e80be7`)** — Restored Studio 1973 & Studio 2003 visual skins (orange value-arc rings, recessed LED meter troughs, hardware `EQ` key & `+` FAB); restored hover-only `×`/power chain node controls, green `A2` badges, auto-select newly added nodes, `Save Mix` preserving id, and same-type replace no-op; aligned Input Levelling (`Levelling | Pickup Match`), Gate Settings (`ADVANCED` + `Reset to defaults`), Output Status, BPM popover slider, Preset Chooser natural sorting & hover-only user folder actions, Compact top bar actions, and single-row Looper Strip.
- **Phase 3 (`4a0b8889`)** — Aligned Effect Shell (red glowing LED, flexing 4 px peak rail, category subtitle, 4-tile DSP status drawer with `+` menu & `×` close, channel selector, Input/Output boundary shells, `SAVE AS` dirty highlight); fixed Resource Picker & Library (`icon_dropdown` replacing crushed `. ▾`, removed double `+`, slot-specific titles/drop hints, `"In use first"` sort, signed-out Tone3000 Favourites prompt, `Delete…` / `In use` menu); aligned IR Cabinet (A/B cards above tabs, full-width artwork, live offset Match % interpolation, single-IR response plot), Simple Cabinet, and Noise Gate (`NOISE FLOOR` above tabs, rotary `MODE` knob).
- **Phase 4 (`bab84cbd`)** — Restored `LATEST PACKS` carousel above `COMMUNITY PRESETS` (`ts-latest-packs`), eliminated Community & Your Presets card clipping and arrow overflow, added `Load More` pagination, switched Pack Share to clipboard copy, blocked republishing installed community presets, upgraded Create Pack modal (multi-line description, Pack Image picker, My Published Presets checklist, `Save Draft` + `Publish Pack`), and deduplicated Preset Details resources across scenes.
- **Phase 5 (`60ee77a8`)** — Compacted Scale Guide vertically to fit inside `1280×820`, restored hollow dark scale dots with white rings + orange roots, added Arpeggios orange sweep-path connectors, active `STRINGS` highlight, and `POSITION`/`SHAPE` interval & CAGED sub-labels + side-by-side Chord Tab; added Practice Tool `Mix` toggle, icon sub-tabs, visible `Preset` checkbox, `Sync Metronome & FX` button, WebView Quick Mix ordering/labels, delete/overwrite confirmations, and full 920 px Backing Track EQ modal; fixed Riff Library refresh icon, visible `Use Riff Preset` checkbox, 64-bar capture default, 30–300 BPM range, Edit Riff preview & preset save; widened Backing Tracks search bar pre-filled with `"backing track"`.
- **Phase 6 (this commit)** — Aligned Settings tabs (`General` pre-filled Riff path / `Set Path` / `Sign in with Tone3000`; `DSP Performance` heading, human-readable node names, DAW crackle & mono new-instance warnings, `Fast NAM Engine` / `NAM Processing Quality` / `Output Limiter` labels, Carry Tails dropdown; `User Interface` removed duplicate Theme Grid & Zoom so Effect Panel Background is above the fold, dropdown Layout Density, hid unsupported AI Tone Builder; `Collections` info banner, active `eff_sub` pill, removed duplicate Import Archive; `Help` single-column topic cards, removed duplicate actions & repo URL link); upgraded Input Level Training modal (title, copy, 3 sub-described metric tiles, status banner with `Reset Peak Hold`, labelled fields, save-confirmed close); upgraded Save Preset As (multi-line Description, 2-row Input Peak Level); polished MIDI & Automation (`▾` chevrons on disabled dropdowns, visible checkboxes, `Learn | Test` order, `Learn` on Keyboard tab, custom 16-slot counter & limit); improved disabled primary button contrast; boxed Layout Designer controls & moved Undo/Redo to header; updated header Update badge (`Update <ver>`); initialized embedded first-frame viewport from host window size.

