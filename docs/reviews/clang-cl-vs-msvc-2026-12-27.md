# clang-cl against MSVC for the Windows DSP, 2026-12-27

**Question:** would the engine run faster if clang were the compiler on Windows?

**Answer:** not for amp models, which are most of a preset's cost. On the fused NAM engine clang is 4-5% slower
than MSVC on standard models and 3-4% slower on A2 full models at 64 frames and up. It is 11-18% faster on A2
lite. Most other effects run faster under clang, some by a lot, so a full pedalboard comes out 8% faster and an
amp with a cab 3% slower.

**Recommendation:** stay on MSVC. The whole-preset gain is under the 10% bar, and a switch means moving the whole
app, its installers and its plugin formats. The big gaps are worth closing in the source instead: Noise
Reduction, Reverse and Lo-Fi reverb, Tape Delay and the two compressors run 1.4-2.6x as fast under clang from
the same code. The first three have since been fixed, which also sped up five other reverbs: see
[The slow effects, fixed](#the-slow-effects-fixed). The timings above that section are from before the fix.

## Setup

- Ryzen 7 8845HS, Windows 11, 48 kHz mono. MSVC 19.52.37035 and clang-cl 22.1.3, both from VS 18.
- The core at 34ea74a2, built with Ninja in Release by each compiler, from the same CMake files. Both get
  `/O2 /Ob2 /Ox /fp:fast /arch:AVX2`. The fused engine also has `-fno-associative-math` under clang, as
  the CMake already sets. WASM effects and stem separation were off.
- The two builds ran in turn, never at the same time. Times are µs per block, best round.

## NAM engine

`FusedWaveNetBenchmark`, five processes each. Speed is the median over the pairs.

| Model | Block | MSVC | clang | clang speed |
|---|---:|---:|---:|---:|
| Standard 16/8 | 16 | 4.61 | 4.69 | 0.99x |
| Standard 16/8 | 32 | 8.78 | 8.79 | 1.00x |
| Standard 16/8 | 64 | 16.38 | 17.20 | 0.96x |
| Standard 16/8 | 128 | 32.34 | 33.91 | 0.96x |
| Standard 16/8 | 512 | 129.75 | 133.06 | 0.95x |
| A2 full, 8 ch | 16 | 4.02 | 4.01 | 1.00x |
| A2 full, 8 ch | 32 | 7.00 | 7.21 | 0.99x |
| A2 full, 8 ch | 64 | 13.20 | 13.63 | 0.97x |
| A2 full, 8 ch | 128 | 25.91 | 26.93 | 0.97x |
| A2 full, 8 ch | 512 | 103.18 | 107.46 | 0.96x |
| A2 lite, 3 ch | 16 | 1.20 | 1.06 | 1.14x |
| A2 lite, 3 ch | 32 | 1.86 | 1.61 | 1.18x |
| A2 lite, 3 ch | 64 | 2.84 | 2.41 | 1.15x |
| A2 lite, 3 ch | 128 | 5.09 | 4.40 | 1.16x |
| A2 lite, 3 ch | 512 | 19.97 | 18.03 | 1.13x |

- **Tuning flags do not help.** `-mtune=znver4`, `-mtune=generic`, `-O2`, no auto-vectorisation, and no
  fast-math all measured within the noise of the plain clang build.
- **The NAM core**, which runs only the models the fused engine refuses: at 64 frames clang is 1.12x on the
  standard model, 0.90x on A2 full and 1.37x on A2 lite.

## Chains

The chains of `tools/audio-ab/snapshot.json`, 64 frames, ten rounds of 4 s.

| Chain | MSVC µs | clang µs | clang speed |
|---|---:|---:|---:|
| pedalboard | 46.60 | 43.15 | 1.08x |
| pedalboard-global-fx | 46.25 | 42.86 | 1.08x |
| builtin-rig | 18.36 | 17.30 | 1.06x |
| wet-dry | 30.94 | 29.50 | 1.05x |
| clean-amp-cab | 15.68 | 16.03 | 0.98x |
| amp-cab | 19.09 | 19.75 | 0.97x |
| new-preset | 17.32 | 18.20 | 0.95x |

## Effects

`AudioPerf`, each effect alone at its defaults, 64 frames, ten rounds of 4 s. The transposers and Pitch Shift are
set to -3 semitones. Best and second-best rounds were within 1% for most, 3.5% at worst. The geometric mean over
all of them is 1.14x. Effects that pass audio through at their defaults are left out.

| Effect | MSVC µs | clang µs | clang speed |
|---|---:|---:|---:|
| noise_reduction | 8.04 | 3.13 | 2.57x |
| reverb_reverse | 14.54 | 8.21 | 1.77x |
| reverb_lofi | 11.13 | 7.51 | 1.48x |
| delay_tape | 4.36 | 2.99 | 1.46x |
| compressor_opto | 2.25 | 1.57 | 1.43x |
| compressor_vca | 2.02 | 1.46 | 1.38x |
| rotary | 4.08 | 3.07 | 1.33x |
| reverb_ambient | 21.91 | 17.14 | 1.28x |
| synth_saw | 6.00 | 4.76 | 1.26x |
| reverb_chamber | 10.37 | 8.23 | 1.26x |
| reverb_plate | 20.34 | 16.16 | 1.26x |
| reverb_hall | 25.08 | 19.94 | 1.26x |
| cab_simple | 2.36 | 1.88 | 1.25x |
| reverb_advanced | 10.40 | 8.33 | 1.25x |
| reverb_room | 10.38 | 8.33 | 1.25x |
| reverb_verbal | 26.57 | 21.55 | 1.23x |
| delay_doubler | 0.81 | 0.66 | 1.22x |
| wah | 1.43 | 1.20 | 1.19x |
| delay_analog | 4.00 | 3.37 | 1.19x |
| dynamics_multiband_gate | 2.65 | 2.28 | 1.17x |
| tremolo | 1.23 | 1.08 | 1.15x |
| eq_pitch_tracking | 1.90 | 1.67 | 1.14x |
| delay_digital | 1.16 | 1.03 | 1.12x |
| overdrive | 10.60 | 9.46 | 1.12x |
| dynamics_multiband_compressor | 1.73 | 1.56 | 1.11x |
| ring_mod | 1.70 | 1.54 | 1.10x |
| vibe | 1.55 | 1.41 | 1.10x |
| transpose | 13.17 | 11.98 | 1.10x |
| fuzz | 25.11 | 22.84 | 1.10x |
| spatial_3d | 2.39 | 2.19 | 1.09x |
| chorus | 2.00 | 1.85 | 1.08x |
| distortion | 16.40 | 15.17 | 1.08x |
| arp_auto | 1.82 | 1.70 | 1.08x |
| flanger | 3.56 | 3.37 | 1.06x |
| reverb_spring | 10.96 | 10.44 | 1.05x |
| reverb_ir | 6.00 | 5.80 | 1.03x |
| cab_ir | 1.79 | 1.74 | 1.03x |
| multiband_distortion | 13.34 | 13.01 | 1.03x |
| amp_builtin | 5.33 | 5.25 | 1.02x |
| pickup_match | 0.80 | 0.79 | 1.01x |
| dispersal | 11.77 | 11.78 | 1.00x |
| dynamics_gate | 0.70 | 0.71 | 0.99x |
| phaser | 1.00 | 1.03 | 0.97x |
| amp_nam_optimized | 17.01 | 17.94 | 0.95x |
| fx_nam | 16.93 | 17.92 | 0.94x |
| transpose_hybrid | 119.34 | 127.22 | 0.94x |
| harmonizer | 8.14 | 8.84 | 0.92x |
| pitch_shift | 2.84 | 3.18 | 0.89x |
| transpose_stft | 44.96 | 52.33 | 0.86x |
| octave | 7.88 | 11.76 | 0.67x |

## The slow effects, fixed

What made MSVC slow on Noise Reduction, Reverse and Lo-Fi, found from its assembly and vectoriser report:

| Cause | Where | Fix |
|---|---|---|
| MSVC takes a class's member arrays to overlap, so it runs loops over several of them one element at a time | `HarmonicBank` (up to 96 hum oscillators, twice a sample), `FdnTank`, `BandDamping` | `__restrict` pointers, and arrays per band rather than a struct per line |
| A bank of 6 oscillators has no whole vector | the 50 and 60 Hz mains probes | counts rounded up to 8, idle oscillators held at zero |
| `std::clamp` works through references, and a double to or from `size_t` needs a test and a branch on x86. `ClampDelay` was called out of line and worked out the buffer length again, once per tap | `FractionalDelayLine`, under every reverb here and the tape, analog and rotary effects | ternaries, a stored longest delay, signed conversion |
| 48 taps, or 16 lines, each worked out alone around one buffer read | `ShapeGenerator` (most of Reverse's default mode), `FdnTank` | passes over arrays, with only the reads one at a time |
| MSVC won't vectorise a loop that tests `std::fabs(x) < c` | `BandDamping` | `FlushDenormalLane`, two one-sided comparisons |

µs per 64 stereo frames, best of 18 one-second runs, the four builds taking turns. A real guitar recording, both
sides the same, defaults unless named.

| Case | MSVC before | MSVC after | Speed-up | clang before | clang after |
|---|---:|---:|---:|---:|---:|
| Noise Reduction, Single Coil | 15.19 | 5.68 | 2.67x | 5.78 | 5.51 |
| Noise Reduction, Humbucker | 6.79 | 3.50 | 1.94x | 3.51 | 3.06 |
| Noise Reduction, Active, 60 Hz | 3.61 | 2.80 | 1.29x | 2.81 | 2.65 |
| Reverse, mode 0 (default) | 14.60 | 6.94 | 2.10x | 8.07 | 5.06 |
| Reverse, mode 1 | 21.78 | 12.28 | 1.77x | 17.13 | 9.84 |
| Reverse, mode 2 | 18.69 | 10.32 | 1.81x | 15.54 | 8.53 |
| Reverse, mode 3 | 30.83 | 14.00 | 2.20x | 21.06 | 10.95 |
| Lo-Fi, four models | 11.06-11.23 | 7.88-7.97 | 1.40x | 7.35-7.66 | 6.01-6.42 |
| Hall | 26.81 | 13.48 | 1.99x | 20.38 | 11.41 |
| Verbal | 28.64 | 15.22 | 1.88x | 24.41 | 13.35 |
| Plate | 21.07 | 11.61 | 1.82x | 16.54 | 9.45 |
| Ambient | 22.35 | 12.90 | 1.73x | 19.46 | 9.72 |
| Rotary | 3.84 | 3.37 | 1.14x | 2.80 | 2.70 |
| Tape Delay | 4.23 | 3.86 | 1.09x | 2.80 | 2.63 |

Hiss only, Analog Delay, Doubler, Vibe and Harmonizer did not change beyond the noise (0.98-1.05x).

**The sound is the same.** Old against new differ by -99 dB or less in every case, from the order of rounding. Built
with `/fp:precise` and no AVX2, Noise Reduction, Lo-Fi, the delays, Rotary and Vibe are the same bit for bit; the tank
reverbs and Reverse are not, as their sums are written in a different order. How much each effect's output depends on
the block size is unchanged: none for the reverbs, and as before for Noise Reduction and Analog Delay.

**Left alone:** what remains of the gap in Lo-Fi is spread over inlining and a tape transport that is about 5% of it.
Tape Delay is still 1.5x and the compressors were not looked at.

**Checked:** the 48 test suites that touch these effects pass on MSVC (`IRConvolutionTests` built without optimisation:
MSVC needs over 7 minutes to optimise that file, from the old source too). Of the 11 run under clang-cl one
fails, and it fails the same way on the old source: `PlateReverbTests`, where Vintage Tube puts out something other than
exact silence for silent input. NaN and infinite input is recovered from in all 23 cases. GCC, clang and arm64 GCC
compile the headers; nothing was timed on arm64.

## Correctness

- `FusedWaveNetTests` (212 checks), `NamModelCacheTests` and `FastMathNanTests` pass on both builds.
- Output levels match to 0.001 dB on every case but two: `transpose_stft` differs by 0.02 dB and
  `transpose_hybrid` by 0.37 dB. Each compiler repeats its own figure exactly. The cause was not looked into.

## Not measured

- The app or plugin built with clang: only the core and its tests were built.
- The rest of the test suite under clang, WASM effects, stereo, other block sizes for the effects, and any
  other CPU.
