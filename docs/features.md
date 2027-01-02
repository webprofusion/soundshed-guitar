# Implemented Features

This document is the authoritative reference for every implemented feature in Soundshed Guitar, grouped by functional system. It is intended for agents and developers who need to understand what exists before making changes.

---

## 1. Signal Chain Engine

**Key files:** `core/src/dsp/SignalGraphExecutor.h/.cpp`, `core/src/presets/PresetTypes.h`

The core DSP engine routes audio through a directed acyclic graph (DAG) of effect nodes rather than a fixed linear chain.

- **Graph model**: `SignalGraph` holds `GraphNode[]` (processing units) and `GraphEdge[]` (connections).
- **Node fields**: `id`, `type`, `enabled` (bypass), `params` (float map), `config` (string map), `resource` (ResourceRef).
- **Edge fields**: `from`, `to`, `fromPort`, `toPort`, `gain` (edge-level gain multiplier).
- **Special node types**: `input`, `output`, `splitter` (fan-out), `mixer` (weighted sum of N inputs).
- **Execution order**: Kahn's topological sort; acyclicity is validated at load time.
- **Bypass semantics**: Disabled nodes pass audio through without processing; the graph stays connected.
- **Buffer management**: Per-node stereo buffers allocated at `Prepare()` — zero heap allocation in audio callback.
- **Implicit I/O**: If edges reference `__input__` or `__output__` but nodes are absent, the executor inserts them.
- **Parallel paths**: Created by inserting a `splitter` node; a `mixer` node is auto-inserted to rejoin branches. Example use: dual-cab routing or wet/dry parallel delay.
- **Global processing loop**:
  1. Mono routing, input metering and input levelling
  2. Global pre-chain (shared across all presets)
  3. Per-preset signal graphs (mixed in parallel)
  4. Global post-chain (shared EQ, doubler)
  5. Master gain + final output protection

**Global pre/post chains** (`GlobalSignalChainConfig`): Independent `SignalGraph` instances that wrap around all presets. Defaults: pre = gate; post = EQ + doubler. Edited via the signal path UI.

**Global parameters** (outside the graph):

| Parameter | Range | Default | Description |
|-----------|-------|---------|-------------|
| `inputTrim` | -40..+20 dB | 0.0 | Gain before graph |
| `outputTrim` | -40..+20 dB | 0.0 | Gain after graph |

---

## 2. Effect Types (FX Library)

**Key files:** `core/src/dsp/EffectRegistry.h/.cpp`, `core/src/dsp/effects/`

All effects register via `EffectRegistry` (singleton factory). Effect type IDs, parameter definitions, and factory callbacks are declared at startup via `RegisterAllEffects()` in `BuiltinEffects.h`. The UI queries the registry for the effect catalog dynamically.

### 2.1 Amplifier & Cabinet

| Type ID | Name | Resource | Key Parameters |
|---------|------|----------|----------------|
| `amp_nam` | NAM Amp | `.nam` model file | `inputGain` (-24..+24 dB), `outputGain` (-24..+24 dB), advanced `mix` (wet/dry, 0–1) |
| `cab_ir` | IR Cabinet | `.wav` IR file | `mix` (0–1), `outputGain` (-24..+24 dB), `quality` (0–3: Economy/Standard/High/Full) |
| `cab_simple` | Simple Cabinet | none | `bass`, `presence`, `brightness`, `mix` (all 0–1) |

### 2.2 Dynamics

| Type ID | Name | Key Parameters |
|---------|------|----------------|
| `dynamics_gate` | Noise Gate | `thresholdDb` (-80..0), `attackMs` (0.1–50), `releaseMs` (1–500), `mode` (Gate / Swell: each note fades in over `swell`, 50–4000 ms) |
| `compressor_vca` | VCA Compressor | `threshold` (-60..0 dB), `ratio` (1–20:1), `attack` (0.1–500 ms), `release` (10–2000 ms), `knee` (0–24 dB), `makeup` (0–24 dB), `mix` |
| `compressor_opto` | Opto Compressor | `threshold`, `ratio` (1–20:1), `attack` (5–200 ms), `release` (50–3000 ms), `makeup`, `mix` |

### 2.3 Distortion / Saturation

Each is a family of classic circuits behind a Model switch, oversampled and antialiased, with
Level calibrated so the pedal matches bypass loudness. See the FX library's Drive Pedals section.

| Type ID | Models | Character controls |
|---------|--------|--------------------|
| `overdrive` | TS-808, Centaur, Bluesbreaker, Timmy, Fulldrive, LPB-1 boost, Rangemaster treble booster | `bass`, `clipping` |
| `distortion` | RAT, DS-1, Distortion+, Metal Zone | `tight`, `clipping`, `low` / `mid` / `midFreq` / `high` EQ |
| `fuzz` | Fuzz Face, Big Muff, Tone Bender, Fuzz-Tone, Super-Fuzz | `bias`, `bass` |

### 2.4 Equalization

| Type ID | Name | Key Parameters |
|---------|------|----------------|
| `eq_parametric` | 4-Band Parametric EQ | `lowGain/Freq/Q`, `lowMidGain/Freq/Q`, `highMidGain/Freq/Q`, `highGain/Freq/Q` (gains ±12 dB; shelf Q defaults 0.707) |
| `eq_graphic` | Graphic Equalizer | Profile-owned 5/10-band Bass, Guitar, and General Purpose configurations. Each band has `bandNEnabled`, `bandNGain`, `bandNFreq`, and `bandNQ`. |
| `eq_pitch_tracking` | Pitch Tracking EQ (experimental) | Three bands at `harmonicN` × the note played, with `gainN` and `widthN` (in harmonics); optional key-tracked `lowPass` at `cutoff` × the note |

### 2.5 Modulation

| Type ID | Name |
|---------|------|
| `chorus` | Chorus |
| `flanger` | Flanger |
| `phaser` | Phaser |
| `tremolo` | Tremolo (Classic, Harmonic, Pan or a tempo-synced rhythm Slicer) |
| `rotary` | Rotary (horn and drum cabinet with real spin-up and slow-down, two mics) |
| `vibe` | Vibe (photocell phaser in the Uni-Vibe style, Chorus or Vibrato) |
| `ring_mod` | Ring Modulator (fixed or pitch-tracking carrier) |
| `dispersal` | Dispersal (a long all-pass chain that turns pick attacks into zaps) |
| `wah` | Wah (swept by a pedal or by the playing level; the former `auto_wah` runs as its Auto Wah control) |

### 2.6 Pitch

| Type ID | Name | Key Parameters |
|---------|------|----------------|
| `pitch_shift` | Pitch Shift | `semitones` (-12..+12 st), `mix`, `smoothChords` (steadier held chords at 3 st and up, off by default), `engine` (0 High Quality: Signalsmith Stretch, 80 ms; 1 Low Latency, the default: time domain, 16 ms, follows a pedal instantly; a node saved without it loads on High Quality), `stepMode` (snap to semitone, 0/1), `minSemitones`/`maxSemitones` (-12..+12, the range automation and an expression pedal sweep) |
| `transpose` | Transpose | `semitones` (-24..+12 st), `mix`, `smoothChords` (steadier held chords at 3 st and up, off by default), `toneCorrection` (0-200%, 30 by default, 0 is off: keeps a guitar's tone where it was before the shift), `engine` (0 High Quality: Signalsmith Stretch, 80 ms; 1 Low Latency, the default: time domain, 16 ms; a node saved without it loads on High Quality) — whole semitones |
| `transpose_hybrid` | Transpose (Hybrid) | `semitones` (-15..0 st), `mix`, `transientAssist`, `transientHoldMs`, `brightness` — dual-band hybrid path with medium/deep-shift quality STFT sustain shifting, latency-aligned transient assist, and smoothed live reconfiguration |
| `transpose_stft` | Transpose (STFT) | `semitones` (-12..+12 st), `mix` — STFT phase-vocoder alternative for A/B comparison |
| `harmonizer` | Harmonizer | `mode` (Scale: intervals in scale steps that follow the notes played, in `key` and `scale`; Fixed: semitones, works on chords), `tracking` (Clean / Fast), four voices each with `On`, `Interval`, `Semitones`, `Level`, `Pan`, `Detune`, `Delay`; `dry`, `harmonyLevel`, `mix`, `smoothChords` (steadier held chords at 3 st and up, off by default), `highCut`, `glide`, `humanize` — four SpliceTransposer voices, the guitar undelayed |
| `octave` | Octave Effect | `octaveUp`, `octaveDown`, `tone`, `mix`, `smoothChords` (steadier held chords at 3 st and up, off by default), `engine` (0 High Quality: Signalsmith Stretch, 80 ms; 1 Low Latency, the default: time domain, 16 ms; a node saved without it loads on High Quality) — fixed +/-12 semitone voices |

### 2.7 Delay

| Type ID | Name | Key Parameters |
|---------|------|----------------|
| `delay_digital` | Digital Delay | `timeMs` (1–2000), `feedback` (0–0.95), `mix` (0–1), `direction` (Forward / Reverse) |
| `delay_tape` | Tape Echo | `time` (20–1500 ms), `glide`, `feedback` (0–1.10), `headMode`, `wow`, `flutter`, `age`, `saturation`, `mix` — time changes bend pitch; one to three playback heads |
| `delay_analog` | Analog Delay | `time` (20–800 ms), `feedback` (0–1.15), `stages`, `tone`, `compander`, `saturation`, `modRate`/`modDepth`, `mix` — bandwidth follows the BBD clock, so repeats darken as Time rises |
| `delay_doubler` | Stereo Doubler | `time` (0–100 ms), `mix` (0–1) |

### 2.8 Reverb (Algorithmic Family)

All types share `decay`, `mix`, and `preDelay`. Each has tuned internals for its style.

| Type ID | Name | Notable Extra Parameters |
|---------|------|--------------------------|
| `reverb_room` | Room | `size`, `damping` |
| `reverb_chamber` | Chamber | `size`, `tone` |
| `reverb_spring` | Spring | `tone`, `drive` |
| `reverb_advanced` | Advanced | Full control: `diffusion`, `lowCut`, `highCut`, `modRate`, `modDepth`, `ducking`, `drive`, `tone`, `width` |
| `reverb_ambient` | Ambient | `space`, `diffusion`, `tone`, `width`, `modRate`, `modDepth`, `shimmer` with `shimmerPitch` (an octave or a fifth up, both, or an octave down, fed back through the tank), `freeze` (holds the tail) |

### 2.9 Synthesis

| Type ID | Description |
|---------|-------------|
| `synth_saw` | Sawtooth synth layer |
| `guitar_to_midi` | Turns single notes into MIDI notes, velocity and optional pitch bend, or in Polyphonic mode chords into their notes (with Polyphonic + Bend, each on its own MPE channel with its own pitch bend), for a virtual instrument in a Plugin Host downstream in the chain and, with Send MIDI Out on, for the DAW or the standalone's MIDI output. See *Guitar to MIDI* in `docs/fx-library.md` |

### 2.10 Utility

| Type ID | Name | Description |
|---------|------|-------------|
| `gain` | Gain | Simple gain stage; `gainDb` (-24..+24 dB) |
| `splitter` | Splitter | Fan-out to N parallel branches; auto-paired with a `mixer` node at rejoin |
| `mixer` | Mixer | Sums N inputs with per-edge gain; auto-inserted, not user-addable directly |

---

## 3. NAM Amp Modeling

**Key files:** `core/src/dsp/effects/NAMAmpEffect.h`, `core/src/dsp/effects/OptimizedNAMAmpEffect.h`, `core/src/dsp/MultiPresetMixer.h`

- Loads `.nam` model files (NAM community format).
- **SIMD-optimized inference**: `simd/OptimizedNAM.h`, `simd/OptimizedLSTM.h`, `simd/OptimizedWaveNet.h`, `simd/OptimizedActivations.h` (~2× speedup over scalar).
- **NAM output normalization**: Applies product-owned `normalizationGainDb` from resource metadata when available, otherwise falls back to model loudness metadata against the shared nominal operating target.
- **Wet/dry control**: NAM amp, NAM FX, and NAM blend nodes expose an Advanced `mix` control that crossfades between the unprocessed input and the NAM output. Default is fully wet (`1.0`).
- **Input behavior**: Per-model input auto-leveling is retired in normal product flow. User-to-user matching is handled globally by input levelling profiles rather than NAM metadata interpretation.
- **Runtime target**: The shared nominal operating level defaults to `-18 dBFS` and can be changed in Settings.
- **Model hashing**: `ModelHasher` computes SHA-256 for deduplication and resource identity tracking.

---

## 4. IR Convolution (Cabinet Simulation)

**Key files:** `core/src/dsp/RealtimeConvolver.h`, `core/src/dsp/IRWavLoader.h`, `core/src/dsp/effects/IRCabEffect.h`

- Loads `.wav` impulse response files.
- **Algorithm**: Uniformly Partitioned Overlap-Save (UPOLS) — zero heap allocation in audio callback.
- **SIMD FFT**: `simd/SimdFFT.h` for accelerated frequency-domain convolution.
- **Quality presets**: 0=Economy, 1=Standard, 2=High, 3=Full — trades block size and IR length for CPU vs quality.
- **IR resampling**: An IR not at the session's rate is resampled with a 128-tap Blackman-windowed sinc that keeps its gain (`core/src/dsp/ImpulseResampler.h`, shared with the convolution reverb). For whole-number rates the filter's few distinct kernels are built once, so a 6 s true-stereo IR takes tens of milliseconds.
- Also used for **convolution reverb** (`IRReverbEffect.h`).

---

## 5. Multi-Preset Mixer

**Key files:** `core/src/dsp/MultiPresetMixer.h/.cpp`

Runs multiple presets simultaneously with independent mix controls — used for A/B comparison and blended tones.

- Each preset runs its own full `SignalGraphExecutor` instance in parallel.
- Per-preset controls: **mix level**, **pan** (equal-power), **mute**, **solo**.
- **Master gain** and **final output limiter** applied post-mix.
- **Global input stage**: mono/stereo input routing plus one fixed input levelling gain before pre-chain and preset processing.
- **Legacy mixer auto-level**: Simple peak-based input/output auto-level paths still exist in code but are forced off in current product flow.
- **Mono/stereo input mode** selection.
- **Signal diagnostics**: Streams the input before and after levelling, the output, and per-node levels plus DSP timing via `sld`/`sldRoster` and `dspPerformance` messages.
- **Tuner callback**: DSP thread notifies tuner of pitch data.
- **Metronome audio**: Mixed into output stream.

---

## 6. Composite Effects

**Key files:** `core/src/dsp/effects/CompositeEffectProcessor.h/.cpp`, `core/src/presets/PresetTypes.h` (`CompositeEffectDefinition`, `ExposedParameter`)

A composite bundles multiple effects into a single reusable node with a simplified control surface.

- **Inner graph**: A full `SignalGraph` runs inside a single `EffectProcessor` node via a nested `SignalGraphExecutor`.
- **Exposed parameters**: Each maps a user-facing control (`paramId`, `displayName`) to an inner node parameter (`nodeId`, `nodeParamKey`). Supports range override, default override, unit label, and curve (`linear`, `log`, `exp`).
- **Custom layout**: Optional `EffectLayout` defines visual control positions, background, text labels.
- **Registration**: Each definition registers with `EffectRegistry` as `composite:{definitionId}`.
- **Storage**: `data/v1/composites/user/<compositeId>.json` and `factory/` for built-ins.
- **User flow**: Build a signal path → select nodes → bundle into composite → choose exposed params → optionally design layout → saved to composite library → appears in FX browser.
- **Messages**: `compositeLibrary`, `compositeDefinitionAdded`, `compositeDefinitionRemoved` (engine→UI); `saveCompositeDefinition`, `deleteCompositeDefinition`, `addCompositeToGraph` (UI→engine).

---

## 7. Blend Editor (Multi-Model NAM)

**Key files:** `core/ui/ts/blendEditor.ts`, `core/ui/ts/blendManager.ts`, `core/ui/ts/blendUtils.ts`, `core/ui/ts/signalPathBlend.ts`, `core/src/controller/internal/BlendSupport.cpp`, `core/src/dsp/effects/MultiModelNAMAmpEffect.h`

A blend is a set of NAM models captured at different settings of one amp or pedal (gain 2, 5 and 8, say), played by an `amp_nam_blend` node. The node shows a knob for each setting the models were captured at, and plays the capture nearest the knobs, crossfading between the two nearest. See [fx-library.md](fx-library.md) for how the engine picks and mixes models.

- **BlendDefinition** fields: `id`, `name`, `category` (inferred from the models' gear), `models` (NAM IDs), `blendMode` (`snap` | `interpolate`), `modelMappings` (per model, the normalised 0..1 settings it was captured at and an optional `levelTrimDb`), `parameters` (the parameters the editor shows: gain, drive, treble, bass, middle, presence, tone, level, …), `toneGroupId`/`toneGroupTitle` (the tone group, when every model comes from one). The schema is in [data-models.md](data-models.md).
- **Knobs**: one per parameter at least one model was captured at. A blend with nothing captured shows the **Blend** sweep instead, across its models in list order. A new node's knobs start at the median of the captured values, where they are drawn.
- **Blend modes**: `snap` plays only the nearest capture; `interpolate` mixes the two nearest. A node can override its blend's mode (**Blend Mode** in the params panel; "Blend default" follows the blend).
- **Values from names**: "G5" is gain 5, "T3" Tone on a pedal and Treble on anything else. Adding models fills their values from their names, choosing the parameters the names vary on (a pack captured at "P5 B5" throughout makes no Presence or Bass knob); with none, the blend is a Sweep. Tone3000 blends are placed the same way as they are imported.
- **Blend editor UI** (`blendEditor.ts`, with `blendEditor/editState.ts`, `table.ts` and `addModels.ts`): one screen. Name, Interpolate/Snap, and **Parameters** or **Sweep** (models in list order, one Blend knob). A table with a row per model, a column per parameter (`+` adds one, `×` removes it) and a Level trim in dB. Warnings for fewer than two models, blank values, missing files, and models sharing a position, with **Split by voicing** when a pack mixes voicings. **+ Add Models** ticks any number of library models from any pack, or goes to Tone3000 (Select adds one model, **Add All to Blend** a whole tone). **Fill from Names**, and **Match Levels**, which sets the trims from the loudness each model file states. A **Try** strip shows which models play. Opened from a node, edits play on it as they are made and Cancel puts the saved blend back; a factory blend is heard only on Save.
- **Saving**: every running mixer slot that plays the blend is rebuilt at once, so the edit is heard. Edits from another instance are picked up the same way.
- **Making blends**: **New Blend** in Settings → Blends, from a tone group in the library (opens the editor, or the blend already made from those models), from a Tone3000 tone, or by dropping a tone group on the chain. **Export** and **Import .namz** (a blend with its model files) are in Settings → Blends. Dropping a group on a blend node points it at a blend of that group (reusing one already made from the same models); it never rewrites the node's current blend.
- **Safety**: a blend a preset plays cannot be deleted, nor a model a blend plays. A node whose blend is missing plays dry and says so.
- **Factory blends**: blends from a bundled factory archive cannot be deleted. Saving an edit to one keeps your copy in its place; deleting the copy brings the factory version back.
- **Storage**: the document store (`storage::ItemType::kBlend`). Factory-archive and preset-archive session blends are never stored.

---

## 8. Preset System

**Key files:** `core/src/presets/PresetStorage.h/.cpp`, `core/src/presets/PresetTypes.h`, `core/ui/ts/presets.ts`

### 8.1 Preset Data Model (PresetV2)

| Field | Type | Description |
|-------|------|-------------|
| `id` | UUID string | Unique identifier |
| `name` | string | Display name (max 100 chars) |
| `version` | int | Schema version (must be 2) |
| `author`, `category`, `description`, `tags` | string/array | Metadata |
| `global` | GlobalSettings | Input/output trim, legacy auto-level flags, transpose |
| `globalSignalChain` | GlobalSignalChainConfig | Shared pre/post chain configuration, mono routing, limiter |
| `graph` | SignalGraph | Effect signal graph |
| `embeddedResources` | EmbeddedResource[] | Portable base64-encoded resources |

**GlobalSettings**: `inputTrim`, `outputTrim`, `outputVolume`, `transpose` (semitones, -24..+12). Older presets may still carry `autoLevelInput`/`autoLevelOutput` from the retired mixer-wide auto-level; they are ignored on load.

### 8.2 CRUD Operations

| Operation | Description |
|-----------|-------------|
| Load | Resolve resources from library/file/embedded; apply to DSP |
| Save | Write JSON to `data/v1/presets/user/<id>.json` |
| Delete | Remove preset file |
| List | Enumerate factory + user presets |
| Import | Load from file; extract embedded resources to cache |
| Export | Serialize with optional embedded resources |

### 8.3 Versioning & Migration

- V1 used a linear `effects[]` array; V2 uses a `graph` (DAG). V1 presets auto-migrate on load.
- Schema version field enables forward detection of future formats.

### 8.4 Embedded Resources

For portable sharing, resources embed as base64 in the preset JSON (`EmbeddedResource`): `id`, `type`, `name`, `hash` (SHA-256), `data` (base64), `originalPath`. Extracted to `data/v1/cache/resources/<sha256>/` on load.

### 8.5 Preset Organization

- **Folders**: Hierarchical tree; `preset-folders.json` stores structure with `presetIds[]` references (no data duplication). Nested arbitrarily. Case-insensitive name matching for merge.
- **Setlists**: Ordered slot lists (`presetId` references, repeatable). Each setlist may have a `bank` number (unique integer) for future hardware mapping. Stored in `settings/ui/setlists.json`.
- **Favorites**: `settings/ui/preset-favorites.json`.
- **Ratings**: `settings/ui/preset-ratings.json`.
- **Import**: Default folder = `Imported`; full-export imports merge folder trees.

---

## 9. Resource Library

**Key files:** `core/src/resources/ResourceLibrary.h/.cpp`

Central catalog of NAM models and IR files.

- **Storage layout** (`data/v1/resources/`):
  - The catalog is the document store (`data/v1/soundshed.db`): one `resource` row per entry, keyed `<type>:<id>`, loaded at startup. Adding, deleting or cleaning up a resource writes that row. `indexes/resources-index.json` is the pre-store index; only the one-time storage migration reads it, and nothing writes it.
  - `content/<provider>/<hash-named-file>` — actual binaries (hash-addressed for deduplication).
- **ResourceRef resolution priority**: 1) library (resourceType + resourceId), 2) embedded (embeddedId), 3) file path.
- **Content deduplication**: SHA-256 hash prevents duplicate storage.
- **Dynamic loading/unloading**: Resources loaded on demand; catalog supports queries by type, category, tags.
- **Type and category**: a resource's type says what the file is (`nam`, `ir`); its category says what it is for. A NAM capture is filed under `amp`, `preamp`, `pedal` or `full-rig`, from its own metadata first. An IR is filed under exactly `cab` or `reverb` (`controller/internal/IrResourceCategory.h`), since the IR Cabinet and the IR Reverb both load type `ir` files and the category is what tells their pickers apart. `ir` is never a category.
  - An import picked from a slot's browser is filed under that slot. Anything else (Tone3000's gear `ir`, `pedal` or `outboard`, a folder name, `Local`) is mapped when it names a slot (`cabinet`, Tone3000's `space`), and otherwise settled by measuring the file: a reverb's level takes 140 ms or more to fall 30 dB, or 150 ms or more to deliver 99% of its first 400 ms of energy (`EnvelopeDecaySeconds`, `EnergyDecaySeconds` in `dsp/ImpulseResponseAnalysis.h`). A file that cannot be read is guessed from its old category and its folders.
  - At startup, an IR whose category is neither is settled once the same way. A pack or folder name it carried is kept as a tag. An edit can move an IR between `cab` and `reverb`, and is ignored when it names anything else.
- **Models & IRs page** (Tones → Models & IRs; web `core/ui/ts/tonesPanel/models/`, Nano Q `nanoq/src/ui/library/ModelsIrs*.cpp` over `core/src/uiclient/ModelsIrs.h`): the library and the user's folders on one page, with a source rail (All, Favourites, saved filters; All folders and each saved folder) that is also the search scope, one toolbar for every source and one row with the same actions for a library entry and a file. Design and wording: `docs/plans/models-irs-page.md`.
- **Local index queries** (`storage/LocalResourceIndexQuery.cpp`, `LocalResourceIndexSearch.cpp`, `controller/PluginControllerLocalIndex.cpp`): `queryLocalIndex` filters, sorts (name, modified, size) and pages in the engine and reports the full `total`, so a list over tens of thousands of files shows its first page at once and fetches the rest as it is scrolled. A `contentHash` lists every location of one file ("N copies"). A copy with its own file name shows that name (`DisplayNameForLocation`), so identical files under different names are not listed as one name over and over.
- **When the folders are scanned** (`controller/LocalFolderIndexer.cpp`, the walk itself in `LocalFolderIndexerScan.cpp`; the standalone only, a plugin never scans): at startup, when the saved folder list changes, and on Rescan (`reindexLocalFolders`). A scan reads what the index holds for a folder in one statement and takes each file's size and time from the directory listing, so an unchanged file is neither opened nor looked up. **Active indexing** (Settings → General → Library Indexing, `resources.folderBrowser.activeIndexing`, off by default) adds a timed pass every 15 seconds:
  - A pass that finds nothing changed writes nothing and sends nothing. The first change turns it into an ordinary scan as the UI sees it (`localIndexStatus` running, then done), which is what refreshes an open list.
  - A new or changed file is read only once it has looked the same on two passes (the second follows 2 seconds after the first) and, on Windows, no other program has it open for writing, so a file still being copied in is not indexed half-written.
  - The wait after a pass is at least 20 times as long as the pass took, up to 10 minutes, so a slow drive is looked at less often. Passes stop while the editor is hidden (`uiVisibility`).
- **Browser per slot**: the resource browser opens on its slot's library category and Tone3000 gear (`cab` or `space` for IRs, the node's gear for NAM), and remembers searches, filters and Tone3000 results per slot, not per type (`core/ui/ts/resourceBrowser/slot.ts`). A slot whose category the library lacks opens on all categories.
- **The IR Cabinet's two slots navigate apart**: IR B browses as a context of its own (`ir-cab#1`, `resolveResourceContextKey` in `core/ui/ts/signalPath/resourceContext.ts`), so each slot's next/previous walks the list that slot was last picked from — the library (with that slot's own filters), a folder, or a Tone3000 result set. A slot with no folder of its own yet opens its browser in IR A's.
- **IR list between the slots**: the button between IR A and IR B opens a list of either slot's next/previous list (`core/ui/ts/signalPath/paramsPanel/irSlotList.ts`, rows from `resourceBrowser/navigationListing.ts`). Drag a row onto either slot, or use its A/B buttons; a Tone3000 model is imported first, and a tone whose IRs have not been fetched shows them on a click. A row loaded into the other slot hands that slot the list too, so its arrows then step through it. The list is not drawn when a custom layout places the slots itself.
- **IR A and IR B side by side**: the IR Cabinet's standard controls show a card for each slot, with the blend between them (`core/ui/ts/signalPath/paramsPanel/irAbPanel.ts`, `css/signal-path/ir-ab.css`; Nano Q in `nanoq/src/ui/effects/EffectPage.cpp`). Each card holds the slot's picker and everything that belongs to that slot alone: Level and Pan, the mic's Radial and Proximity, and Invert as a Ø in its header. The header also says how much of the sound that IR plays: a percentage, Left/Right under L/R Split, Alone, or Empty. The middle holds Blend (a knob reading `A`, `70/30` or `B`), L/R Split and Mics (Mic Emulation). These controls show on both tabs, and the groups under the tabs keep only the cabinet's own (Mix, Output, tone). A control that does nothing as things stand is faded where it is, and its tooltip says why: Pan and Blend under L/R Split, the mic knobs while Mics is off, and Blend and L/R Split with one IR. The Alignment section drops its own Invert buttons, since the cards hold them. Narrower, the web UI puts the blend row under the two cards, and then stacks everything in one column; Nano Q puts the cards' knobs two by two, then stacks. A custom layout still places the cabinet's controls itself.

---

## 10. Tone3000 Integration

**Key files:** `core/ui/ts/tone3000.ts`, `core/ui/ts/tone3000Browser.ts`, `core/ui/ts/tone3000Discover.ts`, `core/ui/ts/tone3000TonePage.ts`

Integration with the Tone3000 cloud amp model library.

- **Discover**: Tones → Tone 3000 opens on Discover. A hero carousel steps through this week's trending top 10 (`tones/trending`), with the "Hot list" chart beside it; and "Creators", a strip of the most downloaded creators (`users?sort=downloads`) opens a creator's tones in Search. Discover is two requests, kept for an hour like the search results.
- **Tone pages**: Details on Discover or a search card opens the tone as a page: a banner with its picture, facts and import actions, the description, gear and tags (each a search), the model list to pick from, and "More from <creator>" and "Similar tones" rows whose posters open their own page (Back steps back through them).

- **Authentication**: The API key (`tone3000.apiKey`) is exchanged for OAuth-style tokens at `https://www.tone3000.com/api/v1/auth/session`. Token refresh handled automatically. The key and the connection mode (`tone3000.useSoundshedToneSearchApi`) are account settings: they are kept once, in the shared settings store, whether entered in Settings or in the prompt a Tone3000 import raises, and every instance uses them, the standalone app and plugins alike. A DAW project's saved state never carries them, so an old project cannot bring back an old key, and a plugin editor re-reads them when it opens. A key changed or cleared in one instance drops the others' sessions.
- **Browse categories**: Pedals/FX, Preamps, Amps, Full Rigs, Cab IRs, Room & Reverb IRs (Tone3000 gear `space`).
- **Search**: Query-based tone search with category filtering.
- **Import**: Download individual NAM models or IR files into the local resource library.
- **Blend creation**: Import multiple models from a single tone entry and combine into a blend definition.
- **Content shown**: Title, description, tags, image, gear info, download count.
- **Capture artwork**: The tone image is stored as `imageUrl` in the imported resource's metadata and shown in the effect visualisation panel in place of the generic category artwork. Resources imported before this was recorded are backfilled opportunistically whenever a tone listing is fetched; the stock image is used if the remote image cannot be loaded.
- **Next/previous over a result set**: Selecting a model from the Tone3000 tab hands that result set to the node's next/previous resource controls (`core/ui/ts/tone3000Navigation.ts`). They then walk the search results model by model, tone by tone, in result order and wrapping at the ends. Each tone's model list is fetched, and the model itself downloaded and imported, only when navigation reaches it; anything already in the library is reused rather than re-downloaded. Browsing the Library or Folder tab again hands navigation back to that list.
- **External API**: `https://www.tone3000.com/api/v1`.

---

## 11. Community Preset Sharing

**Key files:** `core/ui/ts/toneSharingPanel.ts`, `core/ui/ts/archiveUtils.ts`

Peer-to-peer community preset sharing via the Soundshed platform.

- **Authentication**: Session-ID based auth via `https://api-guitar.soundshed.com/v1`.
- **Browse modes**: Featured, Items (individual presets), Packs (preset collections), Installed, My Content.
- **Publish**: Users share presets and packs with title, description, tags, thumbnail.
- **Pack creation**: Bundle multiple presets into curated collections.
- **Download**: Full archive format containing presets + referenced resources (NAM models, IRs).
- **Import**: Unpacks archive, registers resources into local library, merges presets and folder structure.
- **Archive format** (`archiveUtils.ts`): Sanitizes filenames, bundles preset JSON with resource binaries, generates unique IDs.
- **External API**: `https://api-guitar.soundshed.com/v1`.

---

## 12. Signal Path Editor (UI)

**Key files:** `core/ui/ts/signalPath.ts`, `core/ui/ts/fxSelector.ts`, `core/ui/ts/controls.ts`, `core/ui/ts/eqCurve.ts`

Visual node graph editor for building and editing effect chains.

- **Graph visualization**: Nodes shown in signal-flow order with connection lines. Selection highlights node details.
- **Add effects**: Drag from the categorized FX browser (`fxSelector.ts`) or insert after a selected node.
- **Replace effects**: Double-click a node to open the FX browser on its category, then click an effect to put it in the node's place (`signalPath/replaceChooser.ts`), or drag one onto any node.
- **Remove effects**: Delete node from graph; graph re-connects adjacent nodes.
- **Reorder**: Drag-drop reordering of nodes within the chain.
- **Bypass**: Per-node enable/disable toggle.
- **Parameter editing**: Knobs and sliders update `params` via `updateSignalPathNodeParam` message (debounced 50 ms).
- **Resource assignment**: Per-node resource picker for NAM models and IRs; supports browse-file and library lookup.
- **EQ curve visualization** (`eqCurve.ts`): Interactive frequency-response curve for parametric EQ nodes with per-band drag handles, drawn over a live spectrum of the EQ's input (Global EQ, Parametric EQ and Graphic EQ; `eqSpectrum.ts`, `eqPlot.ts`).
- **Parallel paths**: Add a Splitter node to fan out; the Mixer is auto-inserted at the rejoin point.
- **Custom layouts** (`layoutRenderer.ts`, `layoutDesigner.ts`, `layoutManager.ts`): Composite nodes (and some built-in effects) can have custom visual control surfaces stored in `data/v1/layouts/`.
- **FX categories in browser**: Dynamics, Amplifiers, Cabinets, EQ, Modulation, Synth, Delay, Reverb, Utilities.

---

## 13. Preset Browser (UI)

**Key files:** `core/ui/ts/presets.ts`, `core/ui/ts/views.ts`

- List all factory + user presets; filter by folder, search text, category, tags.
- Load preset into DSP with single click.
- Save current state as new preset (name, category, description).
- Rename, delete, duplicate presets.
- Folder tree navigation; create, rename, delete folders; move presets between folders.
- Setlist panel: create/rename/delete setlists, drag-drop slot reordering, assign bank number.
- Performance page (the Perform tab): the setlist's pads (4 by default), a stomp for each effect in the chain, by name, in chain order and in its category's color (MIDI, keyboard and automation as the effect's on/off, or as `stomp.<type>` for every effect of a type), and a strip of scenes; all fitted to the stage with no scrolling (`setlistPads/`, `css/performance-rows.css`).
- Drag a preset — a library row, or the loaded preset's name in the toolbar — onto a folder to file it, onto the setlist panel to add a slot, or onto a pad of the setlist pads view to assign that pad (`presets/drag.ts`, `setlistPadDrop.ts`).
- Mark presets as favorites; star ratings (stored in settings).
- Export individual presets or full folder exports (with optional embedded resources).
- Import presets from file (auto-extracts embedded resources).

---

## 14. Multi-Preset Mixer (UI)

**Key files:** `core/ui/ts/views.ts`, `core/ui/ts/messages.ts`

UI for the multi-preset parallel mixing engine.

- Add/remove presets from the active mix.
- Per-preset mix level fader, pan control, mute button, solo button.
- Master gain fader and limiter toggle.
- DSP load and signal-level meters displayed per preset.
- Messages: `addActivePreset`, `removeActivePreset`, `setPresetMix`, `setPresetPan`, `setPresetMute`, `setPresetSolo`, `setMixGain`. The limiter follows the `audio.dsp.outputLimiterEnabled` app setting.

---

## 15. Tuner

**Key files:** `core/ui/ts/tuner.ts`

Real-time chromatic guitar tuner driven by DSP pitch detection.

- Displays detected note name, cents deviation, and raw frequency.
- Visual needle/indicator for tuning accuracy.
- Live input waveform visualization.
- Reference frequency adjustment (default A=440 Hz).
- Start/stop via UI button or `tuner` message (`{action: "start"|"stop"}`).
- Engine sends `tunerUpdate` messages with `{note, cents, frequency}` during active tuning.
- Pitch comes from the shared `dsp/PitchTracker.h`, taken down to 16 Hz for a bass (an
  extended-range bass's low C# is 17.3 Hz) where the effects stop at 45 Hz, up to 2 kHz, at any sample
  rate. It runs on the audio thread and is averaged over each reading of about 43 ms; see
  "Pitch tracking in Synth Voice, the Auto Arpeggiator and the tuner" in `docs/fx-library.md`.

---

## 16. Metronome

**Key files:** `core/ui/ts/metronome.ts`, `core/ui/ts/metronomeMeters.ts`,
`core/src/controller/MetronomeService.cpp`,
`core/src/controller/internal/MetronomeSupport.h`

Audio metronome mixed directly into the DSP output stream. Standalone only —
hosted, the DAW owns the tempo and the click.

- BPM control with freeform entry, ±1 nudge buttons (Shift for 0.1) and wheel
  over the readout.
- **Tap tempo**: Calculates BPM from successive tap intervals; also the Space
  bar while the metronome is open, and the footer's TAP button (neither
  is there in a plugin).
- **Time signature**: 2/4–13/4, 3/8, 6/8, 9/8, 12/8, and the grouped odd meters
  5/8 (3+2 · 2+3) and 7/8 (3+2+2 · 2+3+2 · 2+2+3). The grouping drives both the
  default accents and where the beat strip breaks into clusters.
- **Accent pattern**: one character per beat — `H` accent, `M` medium, `L`
  normal, `S` silent — edited by clicking beats in the strip, which cycles
  accent → medium → normal → off. Changing meter re-seeds it (beat 1 accents,
  later group heads take a medium accent).
- **Rhythm**: subdivisions of 1/4, 1/8, 1/8T, 1/16, 1/16T and 1/32, played from
  the kit's quieter sub voice between beats.
- **Click sounds**: sampled kits listed by `core/ui/metronome/kits.json`, each a
  folder of `High`/`Low`/`Sub` WAVs. Regenerate the bundled ones with
  `npm run build:kits`; drop in recorded samples to replace any of them. Custom
  sounds can also be added through the `metronome.clickConfig` app setting.
- Volume and pan controls for click track in mix.
- Host sync (locks to DAW transport BPM when available).
- Enable/disable toggle, and a live beat display driven by `metronomeBeat`.
- Engine-side state broadcast as `metronomeState` message.

**How the settings fit together.** The meter, its grouping, the accent pattern
and the subdivision only mean anything together, so the message thread resolves
all four into one immutable `MetronomeBarPlan` and publishes it through an
atomic `shared_ptr`. The audio thread reads that plan and never parses a
string, which is also what keeps a settings edit from racing the click. Riff
capture's count-in click is the same engine with its own plan (see
`ActivateGuidance`), so the two can never sound at once.

---

## 17. Demo Audio & Riff Library

**Key files:** `core/ui/ts/demoAudio.ts`, `core/ui/ts/riffLibrary.ts`

### Demo Audio

Built-in test signals for non-destructive preset auditioning without live guitar input.

- **Source types**: Built-in guitar riff clips, white noise, frequency sweeps.
- **Favorite riffs**: Mark clips as favorites for quick access.
- **Playback control**: Preview any clip; stops on `stopDemoAudio` message.
- **Region and repeat**: `StartPreview` accepts an optional `region`
  (`{startSec, endSec, looping}`) confining playback to a slice and optionally
  repeating it; `setRiffPreviewRegion` retunes it mid-playback, playing
  from a start that moved at once. Omitted, the whole
  clip plays once — which is what the demo/preset previews do.
- Engine sends `previewStarted`, `previewComplete`, `previewStopped` notifications.
  A looping preview never reports `previewComplete`: it runs until stopped.

### Looper

A phrase looper docked above the footer (standalone, behind the Recording and Looper feature switch): record a
loop, layer overdubs on it (held across the wrap, one layer per pass), and mix, mute, solo,
balance or remove each layer, with undo and redo (a cleared loop comes back too). Press or Armed starts, Free or Bars lengths, a
count-in on the metronome. The metronome is the loop's click: it stops when the loop stops and
starts again in time with it, and whether it is on is saved with the loop. An Armed take on the
click starts on the beat nearest the first note. Each layer keeps its DI and the tone it was played with; a layer can be
re-amped later through another preset, offline, and put back. Loops are saved as looper projects
in the riff library, an unsaved one is recovered after a crash, a layer exports as a riff or a WAV,
and a riff comes in as a layer. The loop itself exports as WAV files: its mix, once or four times
round, or each layer. A pedal is mapped from the buttons themselves (right-click, MIDI Learn), and the
Loop button shows the looper's state while the strip is shut. docs/plans/looper.md is the design.

### Riff Library

Record and playback of user guitar takes for offline preset editing.

- **Capture**: Record live guitar input in sync with the metronome. Takes are recorded by the
  looper's recorder (`controller/RiffRecorder.h`: a `LooperEngine` of its own, playback off), fed
  the raw input ahead of the demo clip, so a take is what the guitar played. An armed take starts
  10 ms before the first note, and waits for a note above the hum it measures while it waits.
  Takes and the library index are stored as they always were.
- **Waveform visualization**: Rendered waveform of captured audio.
- **Trim**: Select playback region by dragging markers on the waveform (shared
  gesture — see `core/ui/ts/waveform/`).
- **Playback**: Play the trimmed region through the current preset, optionally
  repeating. The repeat is done in the engine (`DemoPreviewService`), which wraps
  the clip in place with an equal-power crossfade at the seam; the markers can be
  dragged mid-playback and the loop follows without restarting the clip.
- **Import WAV**: Load external audio files as riff clips.
- **Favorites**: Mark takes for quick recall.
- **Save/load takes**: Persistent across sessions.

---

## 18. DSP Diagnostics

**Key files:** `core/src/dsp/MultiPresetMixer.h`, `core/ui/ts/views.ts`

Real-time performance and signal monitoring.

- **Signal level meters**: Raw input, processed input, output, and per-node levels streamed as `sld` frames resolved against an `sldRoster`.
- **DSP performance**: CPU load %, per-block timing (µs), node-level timing breakdown — streamed as `dspPerformance` messages.
- **Signal path test**: `runSignalPathTest` message triggers a test tone through the graph and reports frequency, duration, and elapsed time.
- **Diagnostics**: Signal level diagnostics are always enabled and persisted as `diagnostics.signalLevelsEnabled: true` for compatibility.
- **Log panel**: Console log capture displayed in the UI log tab (`core/ui/ts/logging.ts`).

---

## 19. Settings

**Key files:** `core/ui/ts/settings.ts`, `core/src/resources/ResourceLibrary.h`

Application configuration panel.

- **Audio device** (standalone): driver, devices, channels, sample rate, buffer size, input mute, test tone, driver control panel, MIDI inputs and output, drawn in the app's own UI rather than JUCE's native dialog (`audioDevice` message; see [user-interface.md](user-interface.md#audio-device)).
- **Resource folders**: Configure search paths for NAM models and IR files.
- **Input Levelling**: Named levelling profiles apply one fixed gain before the chain to match a guitar/interface setup.
- **Advanced DSP level targets**: Shared nominal operating level and output protection ceiling are configurable and apply immediately at runtime.
- **Theme selection**: the footer's Theme flyout, with the UI zoom (see §20).
- **Tone3000 API key**: Enter and persist API key for Tone3000 integration.
- **Diagnostics**: Real-time signal level and DSP performance streaming stays enabled at all times.
- **Features tab**: Exposes per-feature toggles for core workflows and power-user tools.
- **Update check**: Software version checking and notification (`core/ui/ts/updateCheck.ts`). Five seconds after the first state push, the UI posts its version to `/v1/app/updatecheck` and shows an update only when the reply's `latest_version` is newer. The reply names the newest active row in the server's `app_releases` table, so each release needs a row there. A newer release puts an Update button beside the settings gear for the rest of the session; it opens a dialog with the release notes and the download link. Settings also shows a banner. Turning the setting back on runs the check straight away.
- **Window state persistence**: Width, height stored in `settings/ui/window-state.json`.
- **App settings file**: `settings/app.json` (schemaVersion, theme, lastPresetId, feature flags). Shared by the standalone app and every plugin instance — see "Settings Ownership" in `docs/data-models.md` for which settings are shared, which belong to a single plugin instance, and which the standalone app alone writes.

---

## 20. Theme System

**Key files:** `core/ui/ts/theme-switcher.ts`, `core/ui/css/variables.css`

CSS variable-based theming with eight built-in themes (see `docs/theme-system.md`).

| Theme | Class | Description |
|-------|-------|-------------|
| Light | `.theme-light` | High brightness, clean, modern |
| Dark | `.theme-dark` | Low brightness, reduced eye strain |
| Vintage | `.theme-classic` | Warm vintage browns/ambers |
| Stage | `.theme-dark.theme-stage` | Flat charcoal with an amber accent; the effect stands on a spot-lit wooden stage |
| Eleven (id `high-gain`) | `.theme-dark.theme-high-gain` | A high-gain amp head: black diamond plate and tolex, black knobs, red for what is lit, valves glowing behind a grille |
| Studio | `.theme-light.theme-studio` | Light and skeuomorphic: current studio hardware, moulded plastic with 3D keys under soft light |
| Studio 2003 | `.theme-light.theme-studio-2003` | Light and skeuomorphic: used studio hardware, with rendered knobs, screws and panels |
| Studio 1973 | `.theme-dark.theme-studio-1973` | Dark and skeuomorphic: a 1970s control room in walnut and teak, aluminium knobs, a leather armrest, amber lamps |

- All colors use CSS variables (`--color-primary`, `--bg-primary`, `--text-primary`, etc.) — no hardcoded values in components.
- **Persistence**: Selection stored in `localStorage` and `settings/app.json`.
- **Choose**: the footer's Theme button opens a flyout with the UI zoom and a picture of each theme; a tile applies its theme at once (see `docs/theme-system.md`). `themeSwitcher.cycleTheme()` steps through them in code.
- **Own effect-panel background**: Settings → User Interface → Effect Panel Background puts the player's own picture (PNG, JPEG, GIF or WebP) behind the play page's effect panel under every theme, with a Fade to keep text readable (see `docs/theme-system.md`).
- **Variable categories**: Primary colors, backgrounds, text, borders, controls, overlays, shadows.

---

## 21. UI Architecture & Messaging

**Key files:** `core/ui/ts/main.ts`, `core/ui/ts/state.ts`, `core/ui/ts/bridge.ts`, `core/ui/ts/messages.ts`, `core/src/PluginController.h/.cpp`, `core/src/MessageDispatcher.h/.cpp`

### WebView SPA

- Single-page TypeScript application hosted in a native WebView (WebView2 on Windows, WKWebView on macOS).
- **State**: Global singleton in `state.ts` — single source of truth for presets, signal chain, mixer, metronome, riff library, composite edit mode, UI panel state.
- **Navigation**: Tab/panel switching — main panels: visualizer, library, settings, sharing, advanced, mixer; sub-tabs for preset details and logs.
- **Notifications**: Toast notification system (`notifications.ts`).
- **Dialogs**: Modal confirmation dialogs (`dialogs.ts`).

### Message Protocol

Bidirectional JSON messages over the WebView bridge:

```json
{ "type": "messageType", "payload": { ... }, "timestamp": 1704801234567 }
```

**Key engine→UI messages**: `state`, `presetLoaded`, `presetSaved`, `presetList`, `error`, `tunerUpdate`, `dspPerformance`, `sldRoster`/`sld`, `globalChain`, `effectCatalog`, `compositeLibrary`, `metronomeState`, `previewStarted`, `previewComplete`, `resourceImported`, `layoutLibraryLoaded`.

**Key UI→engine messages**: `uiReady`, `requestState`, `setGlobalChainParam`, `setParameter`, `loadPreset`, `savePreset`, `addSignalPathNode`, `deleteSignalPathNode`, `replaceSignalPathNode`, `reorderSignalPathNode`, `updateSignalPathNodeParam`, `updateSignalPathNodeBypass`, `updateNodeResource`, `addActivePreset`, `setPresetMix`, `setPresetMute`, `setPresetSolo`, `setOutputMuted`, `tuner`, `setMetronome`, `runSignalPathTest`, `previewDemoAudio`, `importRemoteResource`, `saveCompositeDefinition`, `getEffectCatalog`, `getPresetList`.

### Message Dispatching (C++)

`MessageDispatcher` routes ~60+ message types to `PluginController` handlers, split across seven files by domain: state, parameters, presets/resources, signal path, settings, mixer, library/composite.

### Startup Sequence

1. WebView loads UI SPA
2. UI sends `uiReady`
3. UI sends `requestState`
4. Engine sends full `state` snapshot
5. UI renders initial state

### Conflict Resolution

Engine is authoritative. If a `state` broadcast contains a different value than what the UI sent optimistically, the UI adopts the engine value.

---

## 22. Plugin Formats & Platform

**Key files:** `core/src/IPluginHost.h`, active framework wrapper under `juce/`

### Supported Formats

| Format | Platforms | Notes |
|--------|-----------|-------|
| VST3 | Windows, macOS | Full automation, host preset management, latency reporting |
| Audio Unit (AU v2 + v3) | macOS | CoreAudio integration |
| AAX | Windows, macOS | Disabled by default (`GUITARFX_ENABLE_AAX=1` to build); Pro Tools; requires PACE signing |
| Standalone App | Windows, macOS | WASAPI/ASIO (Windows), CoreAudio (macOS) |

### IPluginHost Interface

`IPluginHost` abstracts all framework differences: WebView messaging, file dialogs, threading dispatch (`RunOnMainThread`), state persistence hooks, parameter automation.

### Threading Model

| Thread | Priority | Role |
|--------|----------|------|
| Audio | Realtime | DSP processing — no allocations, no locks |
| UI | Normal | WebView rendering, user interaction |
| Background | Below Normal | Model loading, file I/O, network |

DSP ↔ UI uses `try_lock` on `mDSPMutex`; UI dispatches to audio thread via `RunOnMainThread()`.

### State Serialization

Plugin state: version header + normalized parameter values + compressed preset JSON blob.

### Audio Specifications

- **Buffer sizes**: 32–2048 samples (256 recommended)
- **Sample rates**: 44.1, 48, 88.2, 96 kHz (full); 176.4, 192 kHz (best-effort)
- **I/O**: Stereo (1 stereo bus)

---

## 23. Data Storage Layout

**Key file:** `docs/settings-storage-v1.md`

All persistent data lives under `<ROOT>/data/v1/` where:
- Windows: `%APPDATA%/Soundshed Guitar/data/v1/`
- macOS: `~/Library/Soundshed Guitar/data/v1/`

```
data/v1/
  settings/
    app.json                      # Global settings, theme, API keys, feature flags
    ui/
      preset-favorites.json
      preset-ratings.json
      setlists.json
      window-state.json
  presets/
    preset-folders.json           # Folder tree (references only, no preset data)
    user/<presetId>.json          # User preset files
  resources/
    content/<provider>/<hash>     # Binary NAM/.wav files, hash-addressed
    indexes/resources-index.json  # Pre-store catalog, read once by the storage migration
  blends/
    library.json                  # Blend definitions
  composites/
    user/<compositeId>.json       # User composite definitions
  layouts/
    content/<layoutId>.layout.json
    indexes/effect-layouts.json
    images/
  logs/
    session-log.txt               # Falls back to <temp>/Soundshed Guitar/ if this folder refuses writes
```

The editor's startup trace is outside `data/v1`, at `<ROOT>/logs/soundshed-startup.log`. Past
1 MB it is moved to `soundshed-startup.old.log` and a new file is started.

---

## See Also

- [architecture-overview.md](architecture-overview.md) — System layers, threading, security
- [signal-chain.md](signal-chain.md) — Graph execution model and JSON schema
- [fx-library.md](fx-library.md) — Full effect parameter tables
- [data-models.md](data-models.md) — PresetV2, SignalGraph, ResourceRef JSON schemas
- [composite-effects.md](composite-effects.md) — Composite effect data model and lifecycle
- [ui-spec/](ui-spec/README.md) — What every view, control and action in the UI does
- [user-interface.md](user-interface.md) — Full message catalog and UI architecture
- [network-api.md](network-api.md) — REST API spec and plugin format details
- [preset-library-organization.md](preset-library-organization.md) — Folder/setlist organization rules
- [settings-storage-v1.md](settings-storage-v1.md) — Storage schema and JSON contracts
- [theme-system.md](theme-system.md) — CSS variable theming and adding themes
