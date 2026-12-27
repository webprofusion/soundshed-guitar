# FTLC against MSVC, GCC and clang, 2026-12-27

**Question:** does Rysana's FTLC (a new C and C++ compiler, <https://rysana.com/ftlc>) have any advantage for this
codebase?

**Answer:** not for anything we ship. It makes no shared libraries, has no `<windows.h>` and links no prebuilt
libraries, so it cannot build a VST3, CLAP or AAX plugin or the Windows app. It compiles the engine very fast (about
5 s from nothing, against 153 s for MSVC), but most effects then run slower than from GCC or clang. NAM models run
about 6% faster.

**Recommendation:** don't adopt it. It is two days old; look again if it gains shared libraries.

## Setup

- FTLC 0.4.27, x64 Linux binary, SHA-256 checked, run in WSL Ubuntu 26.04 with no network and no access to the
  home folder. GCC 15.2, clang 21.1.8 in the same WSL. MSVC from VS 18 Insiders, natively on Windows.
- Ryzen 7 8845HS, 16 threads. The core at 5db45d99, Release, WASM effects and stem separation off.
- The Linux compilers built the same source, with three workarounds for FTLC (below). MSVC built it unchanged.
- FTLC's own Windows binary was not run: programs it builds there see POSIX, not Windows.

## Compile time

Target `AudioPerf`: the whole core, the NAM core, SQLite, miniz and a small harness, 215 source files. Ninja, `-j16`,
our precompiled header on except for FTLC. One build at a time.

| | FTLC, one command | FTLC, CMake + Ninja | MSVC | GCC | clang |
|---|---:|---:|---:|---:|---:|
| Clean, optimised | 4.4-5.3 s | 15.6 s | 153 s | 199 s | ~103 s |
| Edit one `.cpp` | 4.3 s | 9.4-10.0 s | 6.8-7.9 s | 5.7-5.9 s | 4.1-4.4 s |
| Edit `EffectProcessor.h` | 4.4-5.3 s | 13.8 s | 85 s | ~144 s | ~88 s |
| Clean, `-O0` | 2.8-3.6 s | 17.0 s | - | 151 s | - |

- **One command** means every source on one `ftlc` command line. It reads each header once and always rebuilds
  everything. `--cache` made no real difference. Our CMake does not build this way.
- Under CMake an FTLC object holds source text, and the real compile happens at each link. A tree with many test
  programs therefore compiles the engine once per program: 32 of them took 135 s.
- The clang clean figure is 221 of 224 steps: the harness and the link are missing, as test programs do not build with
  clang on Linux (see the end). The GCC and clang header figures each include an edit to one `.cpp` as well.
- MSVC ran on Windows on an exFAT drive, the rest in WSL on ext4, so that column is a guide, not a like-for-like race.

## Runtime

`AudioPerf`, 64 frames, 48 kHz, one pinned core, builds taking turns, best of 8 rounds of 1 s. µs per block.

| Case | GCC | clang | FTLC | FTLC against the faster |
|---|---:|---:|---:|---:|
| NAM, standard model | 18.26 | 18.71 | 17.22 | 0.94x |
| NAM, A2 model | 14.38 | 15.11 | 13.98 | 0.97x |
| New Preset chain | 18.53 | 18.83 | 17.54 | 0.95x |
| Amp and cab chain | 20.06 | 21.03 | 21.63 | 1.08x |
| Built-in rig chain | 15.53 | 17.24 | 18.52 | 1.19x |
| Pedalboard chain | 41.55 | 44.69 | 50.08 | 1.21x |
| `synth_saw` | 4.84 | 3.95 | 27.50 | 6.95x |
| `compressor_vca` | 1.32 | 1.41 | 4.49 | 3.41x |
| `cab_ir` | 1.47 | 1.40 | 4.20 | 2.99x |
| `reverb_ir` | 5.69 | 5.21 | 15.49 | 2.97x |
| `noise_reduction` | 2.27 | 2.65 | 6.23 | 2.74x |
| `transpose` | 10.59 | 11.54 | 23.72 | 2.24x |
| `reverb_plate` | 10.81 | 9.59 | 19.06 | 1.99x |
| Geometric mean, 52 effects | 4.03 | 4.06 | 5.86 | 1.45x |

- NAM is quick because its kernel is hand-written AVX2. Where the compiler has to vectorise, FTLC falls behind. The
  plain NAM core, which runs the models our kernel refuses, takes 78 µs against GCC's 40.
- FTLC ignores `-ffast-math`. That is less than half of the gap: GCC without it averages 1.21x slower than GCC with it.
- MSVC was not in this run, so nothing here says NAM would be 6% faster than what we ship.

## Correctness

- **Sound:** all 7 chains match GCC to rounding or inaudible differences, and so do 56 of 59 effects. Auto Arpeggiator
  differs between GCC and clang too. Transpose (Hybrid) moves by the same 0.16 dB in GCC without fast-math. Octave
  differs slightly (null -26.5 dB) and was not explained; it also moves between GCC with and without fast-math.
- **Tests:** 31 of 32 test programs pass, `FusedWaveNetTests` as well. `HostStateThreadTests` fails every time (0 of 5
  under GCC): its thread-safety checks pass, but the host thread gets 23 answers where the test wants 24 and GCC
  gives 32. The cause was not found.
- **Our code it wrongly rejects:**
  1. `std::filesystem::path` from a `std::u8string_view` (`util/PathEncoding.h`).
  2. Overloads told apart only by the type of a pointer-to-member template argument (Signalsmith Stretch).
  3. "Multiple definition" of two namespace-scope `const std::string`s in the NAM core's `get_dsp.h`. A small case
     did not reproduce it.
- **Its extra warnings** (dangling, use after move, iterator invalidation) found nothing in 275 core files.

## Found on the way

Two faults of ours with clang 21 on Linux:

- It refuses `-fno-gnu-unique`, which `guitarfx_disable_linux_gnu_unique` in `core/CMakeLists.txt` passed to clang as
  well as GCC, so the core did not build. Fixed the same day: only GCC gets the flag now.
- The test programs still do not build: they reuse the core's precompiled header, which is compiled as `-fPIC`, and
  clang refuses it in a program (`is pie differs in precompiled file`). Not fixed.
