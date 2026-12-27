---
trigger: model_decision
description: "DSP performance, MSVC/NEON SIMD vectorisation, block-size invariance, standalone header benchmarks, real-recording pitch evaluation, and stereo NAM dual-lane rules"
---

# DSP Performance, SIMD & Verification

## MSVC Vectorisation & Fast-Math Invariance
- **Inlining can de-vectorise hot loops:** MSVC lacks type-based alias analysis; inlining a vectorised helper into an outer loop that writes member arrays can silently turn it scalar while `/Qvec-report:1` still reports the out-of-line copy as vectorised. Verify with `cl /FAs` (count `mulps`/`subps` vs `mulss`/`subss` and inspect `call`s) and protect hot helpers with `__declspec(noinline)` / `__attribute__((noinline))` when needed.
- **Patterns that block MSVC auto-vectorisation (`/O2 /fp:fast /arch:AVX2`):**
  - `std::clamp`, `std::min`, `std::max` (return references) and `std::abs(x) < c` prevent vectorisation; ternary clamps and `x * x < c * c` vectorise.
  - Loops over several `std::array` members of one class: MSVC takes them to overlap (reason 1200). Take `__restrict` pointers to them first. For a denormal flush use `FlushDenormalLane`, and convert doubles to and from `std::int64_t`, not `std::size_t`.
  - Out-of-line helper calls inside loops keep loops scalar — mark small inner helpers `__forceinline`.
  - Keep only loop state in local variables and read coefficients from memory to avoid stack spills; split multi-nonlinear blends into two loops if MSVC refuses to vectorise them together.
  - Wrapping biquad recursions in `#pragma float_control(precise)` disables fast-math reassociation and can cost ~2x.
- **Block-size invariance under fast-math:** Per-sample effects must produce identical output regardless of host block splitting (tested in `RelWithDebInfo`). Avoid three fast-math pitfalls:
  1. **Scalar remainder vs vector lanes:** MSVC vector division (`vrcpps`) and clang vector `sqrt` (`vrsqrtps`) differ from scalar paths; pad scratch buffers and loop over whole 16-sample lanes (or guard clip loops with `float_control(precise)` where applicable).
  2. **Branching by chunk boundary:** Choose gliding vs settled loops by per-host-sample state, never by chunk start.
  3. **Mismatched fallback mode:** Force-inline per-sample fallbacks so they inherit the caller's FP mode.
  - Verify structural equality with `/fp:precise /arch:SSE2`, then render across varied block sizes (1, 17, 47, 64, 256) on both MSVC and `clang-cl -ffast-math`.

## ARM64 NEON Register Tiles
- **MSVC ARM64 array-accumulator spill:** Arrays of NEON vectors (e.g. `V8 acc[4][3]`) are written through to the stack every iteration under MSVC ARM64 (even with fold expressions or wrapper structs). Use **named local variables** (`a00..a32`) for tile accumulators.
- **GCC aarch64 broadcast spills:** Avoid holding multiple `vld1q_dup_f32` broadcasts alongside 24+ accumulators; load one `vld1q_f32` vector of weights and use lane-indexed `vfmaq_laneq_f32` (bit-identical rounding, zero spills).
- **Cross-checking assembly without ARM hardware:** Inspect asm via MSVC ARM64 cross `cl` (`vcvarsall x64_arm64 /FAs`), `clang-cl --target=aarch64-pc-windows-msvc`, or Docker (`g++-aarch64-linux-gnu` + `qemu-aarch64` for correctness — never timing). Count `fmla` vs `[sp` loads/stores in hot loops.

## Standalone Effect Header Harness
- Effect headers under `core/src/dsp/effects/` compile standalone against `/I core/src` alone (add `core/src/dsp/EffectRegistry.cpp` and nlohmann_json include if testing through `EffectRegistry`). Put scratch probes outside the repo.
- **Always time with shipping Release flags (`/O2 /fp:fast /arch:AVX2`), never bare `/O2`:** Without `/fp:fast`, MSVC skips float sum-reduction vectorisation (making loops like YIN ~5x slower). Test Android FP semantics in seconds with `clang-cl /O2 /clang:-ffast-math`.
- **Measurement traps:**
  - Warm up on silence before firing impulses so parameter smoothers don't dominate results.
  - Trigger impulses on `n >= warm`, not `n == warm` (44,100 is not a multiple of 64).
  - Keep frame counts a multiple of block size to prevent buffer overruns.
  - For noisy machines, run old and new code interleaved in the same binary at High priority and compare minimums.
  - When shadowing headers with `/I <shadow>`, keep the probe `.cpp` outside the shadow directory and compile with `/showIncludes` to confirm the intended header was opened.

## Pitch & Note-Tracking Evaluation
- Synthetic generators (`GuitarPhraseSynth`) hide real-guitar failure modes (pick transients, palm mutes, power chords, low-string sharpness).
- Always score pitch/note-following features (Harmonizer, Auto Arp, Synth Voice, Guitar to MIDI, tracked Ring Mod) against real recordings (`core/ui/demo/guitar-riff-01.wav`, `guitar-riff-02.wav`, `DI_Guitar_L.mp3`, and labelled solo datasets when available):
  - Report error, latency, and missed-note rates, and render audible WAVs.
  - Measure latency from note acoustic onset, not `PickAttackDetector` markers (which can fire 15–30 ms early on pick touch).

## Stereo NAM Dual-Lane Parallelism
- `rtparallel::StereoLaneGate` (`RealtimeParallel.h`) gates stereo NAM parallel dispatch by EMA lane time (**>= 15 µs**), not a fixed sample count.
- Windows can schedule the helper thread onto the audio thread's SMT sibling; `RealtimeTaskPool::Start(n, avoidDispatcherCore)` mitigates this via `SetThreadSelectedCpuSets`.
- Benchmark parallel handoffs **paced to real time** (sleeping helper) using `NAMDualLaneBenchmark --placement` (note `SteadyStateProfiler` disables multithreaded processing, so it cannot measure dual-lane gains).
