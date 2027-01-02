# Testing, Benchmarks, and Validation

Soundshed Guitar has automated tests, benchmarks, audio comparison harnesses, memory probes, and structural checks spanning the C++ DSP/engine core, JUCE plugin host, Nano Q native UI, and WebView TypeScript UI.

## Categories at a Glance

| Category | Location | Runner / Entry Point | What It Covers |
|---|---|---|---|
| **Core C++ unit & integration tests** | `core/tests/` (~205 suites) | `ctest --test-dir core/build` | DSP effects, signal graph, mixer, automation, looper, storage, workflows, `uiclient` parity |
| **Core C++ benchmarks, profiler & fuzzer** | `core/tests/` | Opt-in CTest (`-DGUITARFX_TEST_BENCHMARKS=ON`, `-DGUITARFX_TEST_STRESS=ON`) or direct exe | NAM/WaveNet, threading, resource load, transpose, steady-state stack sampling, concurrent mutation fuzzing |
| **Extended DSP diagnostics** | `core/tests/` (5 suites) | `-DGUITARFX_TEST_EXTENDED_DSP=ON` | Real-audio processing, offline rendering, sample-rate/buffer sweeps, NAM diagnostics |
| **JUCE host tests & boot benchmarks** | `juce/tests/`, `juce/benchmarks/` | JUCE CTest / Catch2 benchmark exe | Hosted VST3/AU/LV2 plugin scanning, state capture, MIDI routing, chain stress, WebView2 profiles, processor/editor boot timing |
| **Nano Q native UI tests & fuzzer** | `nanoq/tests/`, `nanoq/tools/stress-ui.ps1` | Nano Q CTest / PowerShell fuzzer | Drag gestures, dialogs, file browsing, Linux HTTP, on-screen keyboard, device latency, seeded ASan UI stress |
| **WebView UI unit tests & static checks** | `core/ui/tests/` (191 suites), `core/ui/scripts/` | `cd core/ui && npm run verify` | Vitest (`jsdom`) UI logic/DOM tests, TypeScript, ESLint, import cycles, state ownership, protocol, themes, file sizes |
| **Live app smoke & CDP UI testing** | `tools/agent-ui-debug/` | `npm run check:smoke`, `cdp-tool.mjs` | Live WebView2 boot smoke test, DOM/drag interaction, screenshots, backend debug-state verification |
| **Plugin format validators** | `tools/validate-plugins.mjs` | `node tools/validate-plugins.mjs` | `pluginval` (VST3/AU, strictness 10), `clap-validator` (CLAP), `lv2lint` (LV2) |
| **Cross-version audio A/B & DSP perf** | `tools/audio-ab/` | `node tools/audio-ab/audio-ab.mjs` | Audio regression diffing (level, tone, character, tail, latency) and µs/block DSP timing across git revisions |
| **Dedicated benchmarks & memory probes** | `tools/nam-benchmark/`, `tools/transpose-benchmark/`, `tools/plugin-memory/`, `.github/workflows/fused-benchmark.yml` | Per-tool scripts / GitHub Actions | Fused WaveNet vs NAM core (x64 & arm64), transpose engine comparison, headless CLAP per-instance memory/leak probe |
| **C++ & UI structural CI gates** | `.github/workflows/cpp-structure.yml`, `ui-checks.yml` | GitHub Actions / `node tools/check-*.mjs` | File size budgets, dependency pinning, UI/engine protocol parity, C++ formatting |

---

## 1. Core C++ Unit & Integration Tests (`core/tests/`)

### Running

```powershell
cmake -S core -B core/build -DGUITARFX_CORE_BUILD_TESTS=ON
cmake --build core/build --config Debug --parallel
ctest --test-dir core/build -C Debug --output-on-failure -j 8
```

- Every suite that creates a `PluginController` or touches the resource library isolates itself in a unique temporary directory via `test::SetSettingsEnvRoot(...)` so it never modifies the user's real profile.
- Use `ctest -LE benchmark` to skip opt-in benchmarks and stress tests if they were enabled at configure time.
- Release builds use `/fp:fast` (MSVC) or `-ffast-math` (Clang/GCC); run `FastMathNanTests` and `BuiltinAmpEffectTests` in Release/RelWithDebInfo when changing DSP math.

### Signal Graph, Executor, Stereo & Routing

| Test | Validates / Measures |
|---|---|
| `SignalGraphExecutorTests` | Topological sorting, serial/parallel execution, bypass, latency propagation, and buffer routing |
| `ChannelLayoutTests` | Mono/stereo layout propagation across nodes (`CanWiden`) based on effect types and host bus width |
| `DualMonoTests` | Independent L/R channel processing and dual-mono routing |
| `StereoProcessingTests` | True-stereo preservation and stereo widening behavior through chains |
| `ModulationStereoTests` | Stereo chorus/flanger/modulation output on mono and stereo inputs without unintended collapse |
| `IdenticalInputFoldTests` | Mono-folding optimization when L and R inputs are identical, ensuring bit-safe output |
| `SplitBranchTests` | Parallel signal splitter branch routing, mixing, and per-branch processing |
| `NestedSplitTests` | Nested parallel splits within parallel branches |
| `SplitterRoutingTests` | Splitter routing modes (Blend, Switch, Dynamics, Pitch, Stereo) and `uiclient` routing summary parity |
| `BoundaryNodeGainTests` | Input/output boundary node gain staging and unity gain checks |
| `MonoOutputLevelTests` | `audio.dsp.monoOutputUnity` (+3 dB mono-output makeup for centre-panned rigs) |
| `EffectEdgeCaseSweepTests` | Sweeps every built-in effect across extreme sample rates, block sizes, silence, impulses, and parameter bounds |
| `FastMathNanTests` | NaN/Inf injection and recovery across all built-in effects under fast-math compilation |

### DSP Effects — Amps, Drives, Cabinets, IR & Convolution

| Test | Validates / Measures |
|---|---|
| `BuiltinAmpEffectTests` | Built-in amp (Heavy American) voicing, dynamics, block-size invariance (64/47/1/17/256), and tone controls |
| `BuiltinAmpGlideTests` | Parameter smoothing and glide landing behavior in the built-in amp |
| `BuiltinAmpLegacyMigrationTests` | Legacy built-in amp parameter migration and level preservation |
| `PassiveToneStackTests` | Circuit-modeled passive tone stack (`AnalogNetwork` / `PassiveToneStack`) frequency response |
| `BlendEffectTests` | Multi-model NAM/IR blend crossfading, level trims, and phase behavior |
| `DrivePedalTests` | Overdrive, distortion, and fuzz models: gain staging, clipping character, tone controls, and output matching |
| `DriveLegacyMigrationTests` | Legacy drive pedal parameter and loudness migration |
| `SimpleCabEffectTests` | Algorithmic cabinet simulator voicing, speaker/mic response curves, and IR export/match |
| `SpeakerDriveTests` | Speaker saturation/compression stage in the IR cabinet |
| `IRConvolutionTests` | Partitioned convolution accuracy, impulse response loading, and stereo IR handling |
| `IRBuildOnPrepareTests` | Verifies IR cabinet/reverb convolvers build once during `Prepare` rather than redundantly during load |
| `IRCabAutomationRealtimeTests` | Real-time automation of IR cab Quality, Normalize, and Trim Leading Silence without audio-thread rebuilds |
| `IRCabBlendCompTests` | IR Cabinet auto-gain compensation when blending two IR slots |
| `IRCabLoneSlotTests` | IR Cabinet behavior when only IR A or only IR B is populated |
| `IRCabMonoInputTests` | IR Cabinet stereo/mono behavior with mono input |
| `IRCabReloadTests` | Reloading IR files into already-populated IR Cabinet slots cleanly |
| `IrAlignmentTests` | IR B time offset delay and automatic phase/time alignment analysis |
| `IrZeroLatencyTests` | Zero-latency operation of IR Cabinet and Convolution Reverb |
| `IRLeadingSilenceTests` | Automatic leading-silence trimming on cabinet IRs |
| `IRReverbAutomationRealtimeTests` | Real-time automation of Convolution Reverb Quality via deferred rebuilds |
| `IRReverbQualityTests` | Convolution Reverb quality modes and tail truncation/resampling |
| `ImpulseResamplerTests` | Sinc phase-table IR resampler accuracy and rate-anchored level across sample rates |
| `RealtimeConvolverTests` | Zero-latency partitioned FFT convolver (`RealFFT` / spread scheduling) accuracy and impulse response |

### DSP Effects — NAM & Neural Engine

| Test | Validates / Measures |
|---|---|
| `FusedWaveNetTests` | Output equivalence (SNR / max error) of `FusedWaveNet` against the generic NAM core across test assets and synthetic WaveNet shapes |
| `NamModelCacheTests` | Transparent model caching on the preset-switch critical path (cache hits produce identical audio) |
| `NamEngineSettingTests` | `audio.nam.fusedEngine` persistence and live preset rebuild when toggled |
| `NamQualityPolicyTests` | Live vs offline oversampling/quality policy selection for NAM nodes |
| `NamResamplerLatencyTests` | Reported and measured latency of NAM oversampling resamplers |
| `NamResamplerResetTests` | Clean state reset of NAM resamplers without residual clicks or tail bleed |
| `NamResourceMetadataTests` | Top-level `.nam` JSON metadata skimming (architecture A1/A2 detection, calibration fields) |
| `NamCalibrationProbe` | NAM input calibration scaling and dBu reference behavior |
| `DualLanePlacementTests` | Stereo NAM dual-lane parallel dispatch gate and helper-thread placement |
| `SampleRateConverterTests` | Sample-rate conversion accuracy and latency for off-rate models |

### DSP Effects — Dynamics, EQ, Noise, Modulation, Delay, Reverb & Spatial

| Test | Validates / Measures |
|---|---|
| `NoiseGateTests` | Threshold, attack, hold, release, swell mode, and peak-hold close timing |
| `NoiseGateLearnTests` | Noise-floor Learn measurement and automatic threshold setting |
| `NoiseReductionEffectTests` | Pickup Noise Reduction (LMS hum canceller, FLL tracking, band-split hiss expander) |
| `CompressorEffectTests` | Gain reduction, ratio, attack/release ballistics, and makeup gain |
| `MultibandGateEffectTests` | Six-band LR4 expander gate, crossover flatness, and per-band Learn |
| `MultibandCompressorEffectTests` | Four-band compressor crossovers, per-band dynamics, and meter telemetry |
| `MultibandDistortionEffectTests` | Four-band oversampled distortion, level-matched drive, and crossover integrity |
| `BiquadDesignTests` | Shared RBJ biquad filter cookbook shapes and `Response()` magnitude accuracy |
| `BiquadNyquistTests` | Filter stability and clamping near Nyquist across sample rates |
| `GraphicEQFlatBandTests` | Graphic EQ unity response when all bands are flat across band counts |
| `PitchTrackingEqEffectTests` | Pitch-tracking dynamic EQ filter frequency following |
| `PickupMatchEffectTests` | Pickup Match EQ curve fitting, preset tables, and sensing transfer curves |
| `DelayCharacterTests` | Analog, tape, digital, reverse, and character delay modes, modulation, and feedback |
| `PlateReverbTests` | Plate reverb decay (T60), diffusion, damping, and wet-level calibration |
| `HallReverbTests` | Hall reverb decay, modulation, and stereo width |
| `LoFiReverbTests` | Lo-Fi reverb bit/rate degradation and tail behavior |
| `ReverseReverbTests` | Reverse reverb envelope shaping and pre-delay |
| `ReverbPresetTests` | Factory reverb presets validity, stability, and levels |
| `VerbalTests` | Verbal 12-machine algorithmic reverb (modes, shimmer/freeze/bloom/cloud/etc., stability, levels) |
| `WahEffectTests` | Wah filter sweep, Q, range, and mode behavior |
| `WahEnvelopeTests` | Auto-Wah envelope follower tracking and sensitivity |
| `WahLegacyMigrationTests` | Legacy Wah / Auto-Wah parameter migration |
| `RotaryVibeEffectTests` | Rotary speaker (horn/drum speed, ramp, Doppler) and Uni-Vibe phasing |
| `RingModEffectTests` | Ring modulator carrier oscillation, tracking mode, and mix |
| `DispersalEffectTests` | Dispersal all-pass phase-dispersion chain (stages, frequency, pinch) |
| `Spatial3DEffectTests` | 3D spatialization / Haas / binaural stereo processing |
| `EffectModeTests` | Multi-mode effect switching (tremolo Harmonic/Pan/Slicer, delay Reverse, ambient Shimmer/Freeze, etc.) |
| `EffectProcessorTests` | Base `EffectProcessor` contract, parameter bounds, defaults, and registry creation |
| `EffectAliasParityTests` | Verifies C++ effect type aliases match the shared `core/protocol/effect-aliases.json` |
| `EffectParamParityTests` | Verifies every effect parameter and global chain path matches the shared `core/protocol/effect-params.json` (`--write` rewrites it); `cargo test param_names` holds the Rust UI to the same list |
| `EffectFactoryPresetTests` | Validates all registered effect factory presets (valid keys, in-range values) |
| `ParamGlideTests` | Shared parameter smoother/glide behavior and settling time |
| `WasmEffectHostTests` | WASM Custom Effect ABI v2 host loading, sandbox limits, parameter handles, and committed samples in `tools/wasm-samples/` |
| `CustomEffectsSettingTests` | `WasmEffect::SetHostingEnabled` security gate (off by default, toggled by feature flag) |

### Pitch Tracking, Transpose, Harmonizer, Guitar-to-MIDI, Synth & Tuner

| Test | Validates / Measures |
|---|---|
| `PitchTrackerTests` | YIN pitch tracker accuracy, octave-error rejection, bass range (`kBassLowestHz`), and note-stop detection |
| `PitchTrackerRealGuitarTests` | Pitch tracker accuracy and onset latency against real demo guitar DI recordings |
| `PitchShiftEngineTests` | Time-domain and Signalsmith pitch shift engines across semitone shifts |
| `SpliceTransposerTests` | Splice-based low-latency transposer pitch accuracy, de-glitching, and tail stability |
| `TransposeEffectTests` | Global/effect transpose modes, latency reporting, and crossfaded mode switches |
| `OctaveEngineTests` | Sub-octave and octave-up synthesis/tracking |
| `HarmonizerEffectTests` | Four-voice diatonic harmonizer (`OnsetPitchEstimator`, `ScaleNoteFollower`, scale intervals) |
| `AutoArpEffectTests` | Auto-arpeggiator pitch-shifted steps, tempo sync, and gate click suppression |
| `SynthSawEffectTests` | Pitch-tracked guitar synth voice (envelope, oscillator tracking, filter) |
| `GuitarToMidiEffectTests` | Monophonic Guitar-to-MIDI end-to-end note emission and executor routing |
| `HostNoteOutputTests` | Guitar to MIDI's notes sent out of the app (Send MIDI Out): off by default, released on bypass, mute and preset changes, never left hanging |
| `GuitarToMidiPolyphonicTests` | Polyphonic Guitar-to-MIDI and MPE pitch-bend mode note detection |
| `NoteTrackerTests` | Monophonic note onset, hysteresis, and note-off state machine |
| `NotePlayerTests` | MIDI note-on/off reconciliation and stuck-note prevention |
| `PolyNoteDetectorTests` | Learned multi-window reassigned-spectrum polyphonic note detector |
| `TunerEngineTests` | Chromatic tuner pitch accuracy under white noise and silence |
| `TunerIntonationTests` | Intonation check math and settling logic (held to parity with `tunerIntonation.ts`) |

### Mixer, Gapless Switching, Global Chain, Silence Sleep & Threading

| Test | Validates / Measures |
|---|---|
| `MultiPresetMixerTests` | Multi-rig mixer routing, per-slot gain/pan/mute/solo, and summing |
| `PresetVoicePoolTests` | Voice pool lifecycle, retirement, and swap rules isolated from audio |
| `GaplessSwitchingTests` | Click-free crossfade on preset swap while hiding retiring instances from queries |
| `SwapLatencyAlignmentTests` | Pre-warm and crossfade alignment when swapping between chains of differing latency |
| `GlobalChainEngineTests` | Global pre/post chain rebuild, staging, and atomic swap |
| `GlobalChainEditorTests` | Canonicalization of legacy parameter spellings in stored global chains |
| `SilenceSleepGateTests` | Idle CPU reduction when input and output are silent, with instant wake on signal |
| `RealtimeTaskPoolTests` | Lock-free CAS task claiming, semaphore wake, FTZ/DAZ on workers, and deadlock freedom |
| `MultiCoreSettingTests` | Standalone (on) vs plugin (off) default for multi-core processing and shared-store persistence |
| `MixerInstanceLockTests` | Lock contention and riff/audio-lock safety across concurrent mixer instances |
| `SignalPathNodeConfigLockTests` | Thread-safe node config updates without blocking the audio callback |
| `StartupPresetDeferralTests` | Deferring heavy preset build at startup until host state settles (`RunsPostedTasks`) |
| `PresetRetirementTests` | Safe off-audio-thread destruction of retired preset instances |
| `DSPPerformanceTests` | Real-time DSP stats accounting and output limiter ceiling assertions |

### Automation, MIDI, Control Surface & Host State

| Test | Validates / Measures |
|---|---|
| `AutomationBypassEndToEndTests` | End-to-end MIDI CC → automation slot → mixer/node bypass path |
| `AutomationNodeParamRangeTests` | `node.*` automation slot sweeps across full parameter ranges |
| `AutomationNodeRealtimeTests` | Verifies applying a `node.*` automation slot performs zero allocations on the audio thread |
| `AutomationPerNodeTests` | Targeting a specific node (`id:<nodeId>`) when a preset contains multiple nodes of the same type |
| `AutomationPresetMappingTests` | Per-preset MIDI mapping persistence and recall |
| `AutomationSlotMidiToggleTests` | Toggle vs momentary MIDI CC behavior on automation slots |
| `AutomationSlotThreadTests` | Lock-free DAW parameter reads and concurrent slot updates |
| `SceneSelectAutomationTests` | 16-step `scene.select` DAW parameter lane switching |
| `MidiBankSelectTests` | MIDI Bank Select + Program Change preset switching |
| `SetlistMidiOutTests` | Outgoing MIDI PC/CC messages sent when switching setlist pads |
| `ControlSurfaceDrainTests` | Control surface queue draining and coalescing |
| `ControllerDisplayFeedTests` | External MIDI/hardware display feedback messages |
| `HostStateThreadTests` | Relaying off-message-thread DAW `SerializeState` / `DeserializeState` / program changes safely |
| `HostRestoreThreadTests` | Host state restore concurrency and avoiding redundant double-builds |
| `PluginEditHostReportTests` | Reporting parameter gestures and dirty state back to DAW hosts |
| `AudioDeviceRequestTests` | Standalone audio/MIDI device configuration requests reaching the host layer |
| `HostedPluginCaptureLockTests` | Locking behavior when capturing hosted third-party plugin state |
| `HostedPluginStateWorkflowTests` | Opaque hosted-plugin state survival across graph edits, scene switches, undo, mixer slots, and preset reload |
| `PluginBinaryInfoTests` | Plugin binary metadata and architecture detection |
| `PluginPathUtilsTests` | Cross-platform plugin path and bundle vs file classification rules |

### Looper, Riff Recorder, Metronome, Practice Tool & Scale Guide

| Test | Validates / Measures |
|---|---|
| `LooperEngineTests` | Real-time looper state machine (record/overdub/play/undo/redo/clear) with injected clock and latencies |
| `LooperServiceTests` | Controller-level `LooperService` settings, buffer handoff, and UI state/layer feeds |
| `LooperProjectTests` | Looper session persistence, project index, dirty marker, and reload |
| `LooperRetoneTests` | Offline re-toning of recorded DI layers through the current rig matching live capture |
| `LooperClickTests` | Metronome synchronization to loop phase and silence when stopped |
| `MixerLooperTests` | Looper pre/post tap points in `MultiPresetMixer` and survival across preset swaps |
| `RiffRecorderTests` | Sample-accurate stereo riff capture from the end of count-in |
| `RiffCaptureNoticeTests` | UI notification lifecycle for completed riff captures |
| `MetronomeServiceTests` | Metronome beat patterns, accents, tempo, and kit playback |
| `DemoPreviewLoopTests` | Built-in demo audio clip decoding and looping preview |
| `PracticeToolCrossfadeTests` | Click-free loop boundary crossfading in the Practice Tool |
| `PracticeToolStemsAndBeatGridTests` | Stem tracks, beat grid sync, and `uiclient` Practice Tool state |
| `PracticeTabMessagesTests` | Practice Tool tablature file loading and sync-point messages |
| `JamPracticeToolTests` | Shared Jam tab backing-track search and Practice Tool rules |
| `ScaleGuideTests` | Music theory engine (note spelling, scales, chords, fretboard positions) |
| `ScaleGuideListenTests` | Real-time chord/note LISTEN analysis (`music/ListenAnalysis.h`) |
| `ScaleGuideUiClientTests` | Native UI Scale Guide state parity with web UI |
| `ArpeggioTests` | Scale Guide arpeggio position search and string-set rules |
| `ScalePlaybackTests` | Scale/chord audio preview synthesizer |
| `ScalePlaybackMessageTests` | UI-to-engine messages for Scale Guide playback |

### Telemetry, Metering & Analysis

| Test | Validates / Measures |
|---|---|
| `LoudnessTests` | ITU-R BS.1770 / EBU R128 momentary, short-term, and integrated LUFS calculations |
| `LoudnessTapTests` | Per-effect `LoudnessTap` integration in the DSP status flyout |
| `PresetLevelMeasureTests` | Offline preset loudness measurement for level matching |
| `MixerTelemetryTests` | Input/output peak meters covering every block between 20 Hz UI snapshots |
| `NodeTelemetryHoldTests` | Per-node meter peak hold and decay behavior |
| `TelemetryPublisherTests` | Lock-free telemetry snapshot publishing and throttling |
| `SpectrumTapTests` | Real-time FFT spectrum tap (`setSpectrumWatch`) lease and bin output |
| `InputAnalyzerChannelTests` | Signal analyzer channel count stability without flicker |
| `SignalTestServiceTests` | Built-in test signal generator (sine, sweep, noise) |

### Storage, Presets, Resources, Archives & Workflows

| Test | Validates / Measures |
|---|---|
| `JsonStoreTests` | SQLite-backed document store CRUD, transactions, and integrity |
| `JsonStoreConcurrencyTests` | Multi-instance concurrent SQLite access modeling N DAW plugin instances |
| `StorageMigrationTests` | One-time migration from legacy JSON file tree into SQLite |
| `AtomicFileWriteTests` | Crash-safe atomic file writes (`util::WriteFileAtomic`) |
| `PresetStorageTests` | Preset serialization, global settings, and scene storage |
| `PresetSummaryCacheTests` | Cached preset metadata indexing and invalidation |
| `DefaultPresetIntegrityTests` | Validates all shipped factory presets load cleanly with valid graphs and references |
| `PresetDSPLoadingTests` | End-to-end preset loading into live DSP executors |
| `PresetEditCommandsTests` | Engine-owned preset edit commands (favourites, ratings, renames, graph edits) |
| `PresetManagementWorkflowTests` | Create, duplicate, rename, save, delete, and folder workflows |
| `MultiRigEditWorkflowTests` | Editing one rig in Multi-Rig mode without clobbering other active rigs |
| `BlendDefinitionWorkflowTests` | Creating, editing, and recalling saved NAM/IR blend definitions |
| `EffectPresetWorkflowTests` | Saving and recalling single-node effect presets (including embedded resources) |
| `CustomEffectLibraryTests` | Custom effect (WASM / composite) library registration and lookup |
| `LayoutStorageWorkflowTests` | Custom effect layout persistence and archive image extraction |
| `PresetArchiveExportTests` | Exporting presets with bundled resources to `.zip` archives |
| `PresetArchiveInstallTests` | Installing shared tone archives and resolving collisions |
| `ContentHashTests` | `nam-content-v1` and `ir-content-v1` content-hash vectors (`testdata/content-hash-test-vectors.json`) |
| `IrResourceCategoryTests` | Automatic and explicit filing of IRs under `cab` vs `reverb` |
| `ResourceFilePathTests` | Long-path handling and deduplicating doubled-hash archive filenames |
| `ResourceLibraryDeleteWorkflowTests` | Deleting library resources and cleaning up references |
| `ResourcePreviewWorkflowTests` | Temporary resource preview staging without polluting the user library |
| `ResourceThumbnailTests` | Resource browser thumbnail caching and lookup |
| `Tone3000ResourceWorkflowTests` | Downloading, unpacking, and previewing Tone3000 resource zips |
| `TonePreviewTests` | Auditioning shared tones via temporary staging without installing |
| `NonAsciiPathWorkflowTests` | Unicode/non-ASCII file paths, folders, and profiles end-to-end |
| `MessageDispatchTypeErrorTests` | Graceful rejection of malformed/wrong-typed UI JSON messages |
| `MessageHandlerRegistryTests` | Modular service registration in the controller message router |
| `UiBackgroundTests` | Custom effect-panel background image storage and validation |
| `TestWavLoad` | WAV decoding edge cases (e.g. 8-bit unsigned PCM) |

### Native UI Client (`core/src/uiclient/`) Parity Tests

These suites link `SoundshedUiClient` and verify that the shared C++ client layer used by Nano Q matches the web UI's rules and fixtures:

| Test | Validates / Measures |
|---|---|
| `UiClientTests` | Core `UiClient` state synchronization against a real headless controller |
| `UiClientLayoutTests` | Custom effect layout parsing against the web UI's own fixtures (`core/ui/`) |
| `LayoutEditingClientTests` | Layout designer JSON edits (`uiclient/LayoutEditing.h`) |
| `ParamFormatTests` | Settings flyout parameter row formatting (`uiclient/ParamFormat.h`) |
| `ParamUnitsTests` | Control travel in parameter units and plot handle keyboard steps (`uiclient/ParamUnits.h`) |
| `PresetInspectTests` | Save-dialog preset validation/inspection (`uiclient/PresetInspect.h`) |
| `PerformancePadsClientTests` | Performance pads Effects mode and preset archive browsing |
| `PickupMatchClientTests` | Global Pickup Match tab state and indicators |
| `MissingModelsClientTests` | Detecting and re-fetching missing Tone3000 models in loaded presets |
| `ResourceThumbnailClientTests` | Native UI thumbnail state and fallback resolution |
| `ToneSharingLinkTests` | Tone Sharing URLs and installed-pack lookups |
| `TonesBrowseTests` | Tones page Your Presets and Tone 3000 tabs |
| `FolderToneGroupTests` | Resource browser Folder tab tone grouping |
| `Tone3000EntryLookupTests` | "Find on Tone3000" lookup and architecture filtering |
| `LibraryManagerTagTests` | Settings → Library tag chips |

---

## 2. Core C++ Benchmarks, Profiler, Stress Fuzzer & Extended Diagnostics

All binaries below are built with `GUITARFX_CORE_BUILD_TESTS=ON`, but the benchmarks and stress test are **not registered with CTest by default** so normal `ctest` runs stay fast and deterministic. Always build benchmarks in **Release** (`/Ox /fp:fast` + AVX2/NEON) for meaningful numbers.

### Opt-In Core Benchmarks (`-DGUITARFX_TEST_BENCHMARKS=ON`, label `benchmark`)

| Binary | Measures |
|---|---|
| `FusedWaveNetBenchmark` | Interleaved wall-clock timing (µs/block, speedup, SNR, max error) of `FusedWaveNet` vs generic NAM core across block sizes and models; also run across 6 real platforms by `.github/workflows/fused-benchmark.yml` |
| `NAMPerformanceBenchmark` | NAM model inference throughput across models, sample rates, and buffer sizes |
| `NAMDualLaneBenchmark` | Stereo NAM single-thread vs dual-lane parallel helper thread speedup and overhead |
| `ResourceLoadBenchmark` | Parse, resample, and build latency for NAM models and cabinet/reverb IRs |
| `SignalChainThreadingBenchmark` | Single-threaded vs multi-core `RealtimeTaskPool` throughput across parallel chains |
| `TransposeBenchmark` | Latency, CPU cost, pitch accuracy, and WAV renders of native transpose engines (`SpliceTransposer`, `TimeDomainPitchShifter`, `SignalsmithStretch`) |

### Stack-Sampling Profiler & Concurrency Fuzzer

| Binary | Purpose |
|---|---|
| `SteadyStateProfiler` | Samples steady-state DSP audio-thread call stacks to attribute CPU hotspots. Registered in CTest as a 0.5 s smoke check (`--profile baseline --seconds 0.5 --repeats 1 --diagnostics both --top 5`); invoke directly for full profiling runs. |
| `SignalChainMutationStressTest` | Randomized ~15-minute concurrency fuzzer hammering audio processing simultaneously with graph mutations, preset swaps, and parameter changes (`-DGUITARFX_TEST_STRESS=ON` or run directly; configurable via `GUITARFX_STRESS_*` env vars). |

### Extended DSP Diagnostics (`-DGUITARFX_TEST_EXTENDED_DSP=ON`)

| Binary | Purpose |
|---|---|
| `NAMModelDiagnosticTests` | Detailed NAM model load, level, and output diagnostics across test assets |
| `OfflineProcessingTest` | CLI offline WAV processor (`input.wav output.wav [model.nam] [cabinet.wav]`) |
| `PresetDSPProcessingTests` | End-to-end DSP smoke processing of presets |
| `RealAudioProcessingTests` | Real DI guitar audio rendering and sanity checks |
| `SampleRateBufferTests` | Sweep across sample rates and buffer sizes for DSP stability |

### Release Audio Snapshot & Perf Harnesses (`core/tests/AudioSnapshot.cmake`)

- `AudioSnapshot` (`core/tests/AudioSnapshot.cpp`) and `AudioPerf` (`core/tests/AudioPerf.cpp`): built on demand in Release by `tools/audio-ab/audio-ab.mjs` (not registered with CTest) to render every effect and whole preset chains and time DSP µs/block.

---

## 3. JUCE Host Tests & Boot Benchmarks (`juce/tests/`, `juce/benchmarks/`)

### JUCE Host Integration Tests (`juce/tests/`)

| Test | Validates / Measures |
|---|---|
| `HostedPluginBatchScanTests` | Batch-scans installed system VST3/AU/LV2 plugins and verifies loading, editor instantiation, and teardown |
| `HostedPluginChainStressTests` | Stresses a `PluginController` with many hosted third-party plugins under paced audio-thread processing |
| `HostedPluginFormatSharingTests` | Verifies shared `AudioPluginFormatManager` caching across hosted plugin nodes (avoiding 100–250 ms repeated init) |
| `HostedPluginGrapheneStateTests` | Hosted plugin state save/restore integration |
| `HostedPluginNoteInputTests` | MIDI note delivery into a hosted instrument using a stub `AudioPluginInstance` (runs on any machine) |
| `HostedPluginStateCaptureTests` | Capture-side state guards against a stub plugin (portable across machines) |
| `JucePathConversionTests` | `juce::File` ↔ `std::filesystem::path` round-trips, including non-ASCII/Unicode paths |
| `NamCalibrationProbeGatewayTests` | NAM calibration probe against local library assets |
| `WebView2UserDataTests` | Stable WebView2 profile folder resolution and cleanup of legacy per-launch `%TEMP%` profiles |
| `TransposeExternalRenderTool` | Helper JUCE host CLI used by `tools/transpose-benchmark` to render external plugin comparison passes |

### JUCE Boot Benchmarks (`juce/benchmarks/Benchmarks.cpp`)

Catch2 `BENCHMARK_ADVANCED` suite measuring:
- `PluginProcessor` constructor time
- `PluginProcessor` destructor time
- Editor open + close cycle time

---

## 4. Nano Q Native UI Tests & Stress Fuzzer (`nanoq/`)

### C++ Unit Tests (`nanoq/tests/`)

| Test | Validates / Measures |
|---|---|
| `DragGestureTests` | Touch/pointer tap vs drag-scroll disambiguation (`DragGesture.h`) |
| `EngineDialogLifetimeTests` | Safety when an asynchronous native file dialog outlives the engine |
| `FileBrowsingTests` | In-app file picker filtering, folder listing, and navigation (`FileBrowsing.h`) |
| `HttpCurlTests` | Linux libcurl HTTP transport against a loopback server |
| `KeyboardLayoutTests` | On-screen kiosk keyboard layout, Shift state, and viewport pan offset (`KeyboardLayout.h`) |
| `StandaloneDeviceTests` | Standalone device round-trip latency compensation (`DeviceLatency.h`) and engine message queue |

### Seeded UI Stress Fuzzer (`nanoq/tools/stress-ui.ps1`)

Drives the live Nano Q standalone via `DevDriver` with a seeded mix of clicks, knob drags, scrolls, keys, engine-side chain edits, scene/preset switches, undo/redo, and window resizes on an isolated throwaway profile:

```powershell
powershell -File nanoq/tools/stress-ui.ps1 -Build asan -Seed 1 -Steps 2000
powershell -File nanoq/tools/stress-ui.ps1 -Replay D:\t\nqstress\run-asan-1\commands.log
```

Detects crashes, AddressSanitizer reports, UI-thread hangs (with optional `cdb` stack dump and minidump), and stray native dialogs.

---

## 5. WebView UI Tests & Static Checks (`core/ui/`)

### Running

```bash
cd core/ui
npm test         # Run all 191 Vitest unit/jsdom suites
npm run verify   # Run typecheck, lint, tests, and all structural/parity checks
```

### Vitest Suites (`core/ui/tests/`, 191 files)

Organized by area (all run via `vitest run` with `jsdom`):

- **Signal Chain, Routing & Nodes**: `addedNode`, `addEffectDropdown`, `chainValidation`, `chainWrap`, `fxCatalogExperimental`, `fxSelectorReplace`, `nestedSplitRender`, `pointerDrag`, `sceneBadges`, `signalChainHistory`, `signalFlow`, `signalPathConfigUpdates`, `signalPathDropTargets`, `splitBranches`, `stateSceneRestore`
- **Effects, Parameters & Metering**: `analyzerChannelMode`, `dspStatusReadout`, `effectAliases`, `effectPresentation`, `effectPresetSort`, `effectResponse`, `engineParamChange`, `enumPicker`, `eqPanel`, `eqSpectrum`, `gateLearn`, `graphicEqControls`, `inputLevelling`, `inputModeControl`, `monoOutputUnity`, `multibandPanel`, `multibandPlot`, `namArchitecture`, `namEngine`, `nodeLoudness`, `nodeThumbnails`, `parameterControlMarkup`, `paramLabels`, `paramTaper`, `paramVisibility`, `pickupDesign`, `pickupMatchGlobal`, `pitchShiftRange`, `selectedNodePeakMeter`, `vuMeter`, `wasmNodeEffectInfo`
- **Blends & IR Cabinet**: `blendEditorNode`, `blendEditState`, `blendInfoBlock`, `blendNodeReplacement`, `blendSnapDrag`, `blendUtils`, `exposedResourceSlots`, `irAbPanel`, `irAlignment`, `irAlignmentPanel`, `irSlotList`
- **Custom Layouts & Layout Designer**: `layoutCanvasProperties`, `layoutCollapsibleGroups`, `layoutCompat`, `layoutControlImages`, `layoutControlsArea`, `layoutControlWidth`, `layoutDefaultControlsStyle`, `layoutDesignerLayers`, `layoutDesignerSafety`, `layoutDesignerTools`, `layoutDuplicate`, `layoutFitAndText`, `layoutImageControls`, `layoutImagePicker`, `layoutImageUrls`, `layoutImport`, `layoutKnobDefault`, `layoutKnobImages`, `layoutPreferences`, `layoutRenditionMaker`, `layoutRenditions`, `layoutScaling`, `layoutShadows`, `layoutStoreSave`, `layoutStrips`, `layoutSwitchImage`, `layoutTextColors`
- **Presets, Setlists, Multi-Rig & Archives**: `engineOwnedEdits`, `importSaveReplies`, `missingPresetResources`, `multiPresetMixerSupport`, `newPresetMenu`, `presetArchiveExport`, `presetDrag`, `presetFolderDrag`, `presetFolderMenu`, `presetHistoryMenu`, `presetLevel`, `presetListRefresh`, `presetReloadGuards`, `presetReloadPanelRefresh`, `presetSaveButtons`, `presetSaveCompositeGuard`, `presetsArchiveCleanup`, `presetSourceFilter`, `presetsTitle`, `presetToolbarFit`, `sharedArchiveSafety`, `stateStores`, `tonesLocalPresetsModel`, `tonesTabs`
- **Resource Browser, Tone 3000 & Tone Sharing**: `communitySearch`, `folderLookupGroups`, `folderPack`, `libraryPacks`, `libraryThumbnails`, `paramsPanelResourceRefresh`, `remoteResources`, `resourceBrowserDoubleClick`, `resourceBrowserPickOnly`, `resourceBrowserSlot`, `resourceBrowserSourcePack`, `resourceBrowserTone3000Link`, `resourceBrowserTone3000Preview`, `resourceFileDrag`, `resourcePickerLabel`, `tone3000`, `tone3000Artwork`, `tone3000BrowserCache`, `tone3000BulkImport`, `tone3000ContentHash`, `tone3000Discover`, `tone3000ModelPagination`, `tone3000ModelSort`, `tone3000Navigation`, `tone3000ResourceImport`, `tone3000TonePage`, `toneSharingAdmin`, `toneSharingBrowseRace`, `toneSharingInstall`, `toneSharingPresetsView`, `toneSharingRepublish`
- **AI Tone Builder**: `toneBuilder`, `toneBuilderAvailability`, `toneBuilderCommunityCheck`, `toneBuilderLevels`, `toneBuilderPanel`, `toneBuilderRealise`, `toneBuilderShare`, `toneBuilderText`
- **Looper, Riff Recorder, Practice Tool, Jam, Scale Guide & Tuner**: `jamSearchCache`, `jamTitles`, `looperStrip`, `metronomeMeters`, `practiceToolEq`, `practiceToolJumpBack`, `practiceToolLoopNaming`, `practiceToolProjectLinks`, `practiceToolProjectRecall`, `practiceToolProjects`, `practiceToolTab`, `practiceToolWorkspace`, `riffCaptureState`, `riffLibraryList`, `scaleGuide`, `scaleGuideArpeggio`, `scaleGuideListen`, `tunerIntonation`, `tunerMute`, `waveformRange`, `waveformRangeSelect`, `waveformRender`
- **MIDI, Automation, Audio Devices & App Chrome**: `appUiChoice`, `audioDeviceSettings`, `automationPanelKeys`, `compactMode`, `controlBarPopover`, `dialogPrompt`, `featureFlags`, `footerFit`, `hostilePresetMarkup`, `midiMapping`, `midiSetlistOut`, `modalEscape`, `modulePreloads`, `navigationState`, `notifications`, `pluginSupport`, `theme-css`, `themeFlyout`, `themes`, `themeSwitcher`, `touchLongPress`, `updateCheck`

### Static Verification Scripts (`npm run verify` / `.github/workflows/ui-checks.yml`)

| Script | Validates |
|---|---|
| `npm run typecheck` | TypeScript strict type checking (`tsc --noEmit`) |
| `npm run lint` | ESLint rules including custom XSS/escaping checks (`soundshed/no-unescaped-html-attribute`) |
| `npm run check:cycles` | Detects ES module import cycles that can cause runtime TDZ crashes |
| `npm run check:state-writes` | Enforces `uiState` write-ownership boundaries |
| `npm run check:protocol` | Verifies UI ↔ C++ engine message protocol parity (`core/protocol/`) |
| `npm run check:presentation` | Verifies shared effect presentation table matches web UI |
| `npm run check:pickup-sensing` | Verifies generated `PickupSensing.generated.h` matches physics generator |
| `npm run check:sizes` | Enforces TypeScript file size budget |
| `npm run check:stylesheets` | Verifies every CSS file is linked in the assembled HTML |
| `npm run check:theme-ratchet` | Ensures literal colors and per-theme CSS overrides only shrink |
| `npm run check:native-theme` | Verifies `ThemeTokens.generated.h` matches resolved CSS theme tokens |
| `npm run check:native-controls` | Verifies `ThemeControls.generated.h` matches captured CSS control skins |

### Tooling Unit Tests

- `tools/audio-ab/analysis.test.mjs` and `tools/audio-ab/perf.test.mjs`: unit tests for audio A/B verdict thresholds and perf summary math.
- `tools/preset-generator/test/resource-artifacts.test.ts`: unit tests for preset pack resource artifact handling.

---

## 6. Live App Smoke & CDP UI Verification (`tools/agent-ui-debug/`)

See [tools/agent-ui-debug/README.md](tools/agent-ui-debug/README.md) for full instructions.

| Tool | Purpose |
|---|---|
| `smoke-test.mjs` (`cd core/ui && npm run check:smoke`) | Launches the built Standalone app with WebView2 remote debugging and fails on any uncaught console/page errors or import-cycle TDZ crashes on boot |
| `cdp-tool.mjs` | Drives the running Standalone WebView2 window over Chrome DevTools Protocol (`--eval`, real OS-level `--drag`, `--screenshot`) and pairs with `debug-state.json` to verify engine-side truth |
| `layout-compat-baseline.mjs` | Captures/compares visual baselines for custom effect layout backward compatibility |

---

## 7. Plugin Format Validators (`tools/validate-plugins.mjs`)

Runs each plugin format's industry-standard host validator against built Release or Debug plugins in an isolated profile (`juce/builds/validation-profile/`):

```bash
node tools/validate-plugins.mjs                       # Release, all formats for this OS
node tools/validate-plugins.mjs --formats VST3,CLAP
node tools/validate-plugins.mjs --artefacts nanoq/build/Release/products --product "Soundshed Nano Q"
```

| Format | Validator | Validates |
|---|---|---|
| **VST3, AU** | `pluginval` (Tracktion, pinned `v1.0.4`, strictness 10) | Parameter fuzzing, state save/restore round-trips, editor open/close/resize, sample-rate/block-size sweeps, bus layouts (AU delegates to `auval` on macOS) |
| **CLAP** | `clap-validator` (free-audio, pinned) | CLAP descriptor, audio/MIDI processing, state, params, GUI, and threading contract |
| **LV2** | `lv2lint` (Linux, when installed) | LV2 TTL manifest, URI, port, and plugin contract compliance |

---

## 8. Comparison & Benchmarking Harnesses

### Cross-Version Audio A/B & DSP Performance (`tools/audio-ab/`)

See [tools/audio-ab/README.md](tools/audio-ab/README.md). Compares any two git revisions (or the uncommitted working tree) using the same Release `AudioSnapshot` / `AudioPerf` harness on both sides:

```powershell
node tools/audio-ab/audio-ab.mjs 1.7.1                # release tag vs working tree
node tools/audio-ab/audio-ab.mjs HEAD                 # uncommitted changes vs HEAD
node tools/audio-ab/audio-ab.mjs perf 1.5.0 1.6.0 HEAD # µs/block DSP timing across revisions
```

- **What it renders**: Every registered effect at default/factory settings, plus full preset chains through a real `PluginController`, across 6 stimuli (`di`, `di_hot`, `sweep`, `impulse`, `silence`, `noise`).
- **What it measures & grades**: Level (RMS dB), Tone (third-octave spectral diff), Character (gain-matched null dB), Tail / self-noise, Latency alignment, non-finite/silent outputs, and registry/parameter definition diffs. Outputs `report.html` (with A/B/diff audio players), `report.md`, and `compare.json`.
- **`perf` mode**: Interleaved µs/block timing for NAM, IR Cab, Built-in Amp, and full chains across versions.

### NAM Core vs Fused WaveNet Suite (`tools/nam-benchmark/` & CI)

See [tools/nam-benchmark/README.md](tools/nam-benchmark/README.md). Compiles the fetched NAM core with Release flags (`/Ox /fp:fast /arch:AVX2`, `NAM_ENABLE_A2_FAST=1`) against `FusedWaveNet.h`:

| Tool | Measures / Validates |
|---|---|
| `bench.exe` | Interleaved ns/sample, µs/block at 48 kHz, speedup, SNR, and max error vs generic NAM core |
| `invariance.exe` | Bit-exactness of the fused path across block sizes (64, 47, 1, mixed, 512) and oversampling scales |
| `loadtime.exe` | Parse/build time, model-cache hit (`get_dsp` + prewarm), and `Reset()` cost |
| `coverage.exe` | Batch checks a list of `.nam` files for fused-path eligibility and flags any model below 90 dB SNR |
| `sensitivity.exe` | Measures a model's intrinsic float-rounding amplification by nudging input by `1e-7` / `1e-6` |
| `parts.exe` | Per-step breakdown of a WaveNet layer (conv, mixin, tanh, 1x1, copies) across channel counts |

**Multi-Platform CI Benchmark ([.github/workflows/fused-benchmark.yml](.github/workflows/fused-benchmark.yml))**: Manual `workflow_dispatch` benchmark running `FusedWaveNetBenchmark` on real hardware across `macos-arm64`, `linux-arm64`, `windows-arm64` (NEON) and `macos-x64`, `linux-x64`, `windows-x64` (AVX2/SSE).

### Transpose Engine Comparison Pipeline (`tools/transpose-benchmark/`)

```powershell
.\tools\transpose-benchmark\run_benchmark.ps1 -AllDemoAudio -OpenReport
```

1. Builds and runs `TransposeBenchmark` to measure native transpose engines (`SpliceTransposer`, `TimeDomainPitchShifter`, `SignalsmithStretch`) on real guitar DI clips.
2. Optionally renders additional local comparison passes via `TransposeExternalRenderTool` (or Python fallback) from manifests under `tools/transpose-benchmark/external-renders/`.
3. Generates an interactive HTML comparison report (`generate_report.py`) with audio playback, metrics, and spectrogram overlays.

### Headless Plugin Memory Probe (`tools/plugin-memory/`)

See [tools/plugin-memory/README.md](tools/plugin-memory/README.md). Headless Windows CLAP host that loads `Soundshed Guitar.clap` with no GUI, creates N instances sequentially, processes real-time audio on per-instance threads, and reports memory and CPU at every lifecycle stage:

```bash
node tools/plugin-memory/plugin-memory.mjs
node tools/plugin-memory/plugin-memory.mjs -- --instances 4 --seconds 10 --rate 96000 --block 128
```

Measures `private` bytes (commit charge), working set, DLL image pages, mapped files, thread count, CPU share, and steady-state leak/allocation checks (including `--state` / `--save-state` for custom presets).

---

## 9. C++ Structural & Formatting CI Gates (`.github/workflows/cpp-structure.yml`)

Fast Node-based gates that run on every push/PR without a C++ compiler:

| Script | Validates |
|---|---|
| `node tools/check-cpp-file-sizes.js` | Enforces C++ file line-count budgets (with grandfathered allowlist in `tools/cpp-file-size-allowlist.json`) |
| `node tools/check-dependency-pins.mjs` | Verifies every fetched dependency is pinned to a commit hash or release tag |
| `node tools/check-protocol.mjs` | Verifies UI/engine message protocol schema consistency |
| `node tools/format-cpp.mjs` | Checks C++ formatting against pinned `clang-format` and `uncrustify` versions |
