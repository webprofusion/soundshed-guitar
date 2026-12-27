# Data flow in the fused NAM engine's layers, 2026-12-26

**Question:** how much faster does the fused WaveNet pass (`core/src/dsp/nam/FusedWaveNet.cpp`) run if its
layers move less data, and does a hand-written assembly kernel add anything to that?

**Answer:** under MSVC with AVX2, the new data flow gives 1.05-1.06x on standard and A2 full models at
64 frames and 1.16-1.18x at 16, with the same output bits. An assembly kernel with the same data flow was
only about 1-6% faster again, so it was dropped. Speed on arm64 has not been measured, for either.

## What changed

- **One pass per tile.** Four outputs by 24 frames stay in registers through the dilated conv, mixin,
  activation and head sum. Before, the conv output was stored and read back for the activation.
- **No residual copy.** Each layer's residual is written straight into the next layer's ring. Before, it
  went to a buffer, and from there into the ring.
- **No unused work.** The last layer's 1x1 feeds only a next array, so the last array skips it.
- **Head sum in place.** A model with a head of more than one tap adds its head sum up in the head's ring,
  which saves a copy.

Every value still takes the same operations in the same order.

## Measurements

Ryzen 7 8845HS, Windows 11, MSVC 19.52, 48 kHz mono, model alone. Old and new were timed in one process
with their rounds interleaved: five processes, best round in each, CPU cycles per frame. The last column is
the dropped assembly kernel.

| Model | Block | Old | New | New over old, median (range) | Assembly over old, median |
|---|---:|---:|---:|---:|---:|
| Standard 16/8 | 16 | 1253 | 1076 | 1.16x (1.13-1.20) | 1.18x |
| Standard 16/8 | 32 | 1122 | 1037 | 1.09x (1.08-1.11) | 1.14x |
| Standard 16/8 | 64 | 1012 | 946 | 1.06x (1.05-1.07) | 1.11x |
| Standard 16/8 | 128 | 997 | 954 | 1.05x (1.03-1.05) | 1.09x |
| Standard 16/8 | 512 | 984 | 944 | 1.05x (1.03-1.06) | 1.10x |
| A2 full, 8 ch | 16 | 1108 | 920 | 1.18x (1.16-1.21) | 1.20x |
| A2 full, 8 ch | 32 | 947 | 834 | 1.12x (1.10-1.14) | 1.15x |
| A2 full, 8 ch | 64 | 813 | 775 | 1.05x (1.04-1.07) | 1.11x |
| A2 full, 8 ch | 128 | 788 | 759 | 1.04x (1.03-1.05) | 1.09x |
| A2 full, 8 ch | 512 | 789 | 759 | 1.04x (1.03-1.05) | 1.09x |

A2 lite gained 1.11x at 16, 1.04x at 64 and 1.02x at 128.

One run on Linux in WSL2, synthetic weights, new over old:

| Compiler | Model | Block 16 | Block 64 | Block 128 |
|---|---|---:|---:|---:|
| GCC 15, AVX2 | 16/8 tanh | 1.11x | 1.07x | 1.05x |
| GCC 15, AVX2 | 8 ch LeakyReLU | 1.21x | 1.07x | 1.09x |
| clang 21, AVX2 | 16/8 tanh | 1.27x | 1.17x | 1.09x |
| clang 21, AVX2 | 8 ch LeakyReLU | 1.35x | 1.12x | 1.14x |
| GCC 15, SSE2 | 16/8 tanh | 1.04x | 1.01x | 0.99x |
| clang 21, SSE2 | 16/8 tanh | 1.03x | 1.03x | 1.03x |

These are times for the model alone. A preset's saving is smaller, by whatever else is in its chain.

## Output

The same bits as the old engine on 416 synthetic models (1-32 channels, both activations, kernels 1-6, heads
of 1, 4 and 16 taps, time scales 1 and 2), on MSVC, on GCC and clang with AVX2 and with SSE2, and on arm64
under QEMU with GCC and clang. On each, the bits do not depend on the block size, and the one-pass prewarm
matches a real one. `FusedWaveNetTests` and `NamModelCacheTests` pass.

## Two things MSVC did

- `/fp:fast` fused the activation's `d + x * x` in some tile shapes and not in others. The activation is
  now compiled into every tile shape, so this changed bits, and could have made the output depend on the
  block size. `#pragma fp_contract(off)` in `FusedWaveNet.cpp` stops it.
- It does not drop a null test, a one-pass loop or a reload that it cannot prove away. Those cost 2-4% until
  the tile's start and finish became types (`FromBias`, `FromRows`, `StoreRows`, `ActivateRows`) and its rows
  were passed by value.

## The assembly kernel, dropped

A generator wrote one layer function for AVX2 with FMA and for NEON, for four assemblers. Against the old
engine it measured 1.06-1.26x, but most of that was the data flow above, which the intrinsics now have.

- **No headroom left.** Its 4 x 24 tile measured 393 cycles where the multiply-adds alone need 384.
- **Tried, gained nothing:** a 6 output x 16 frame tile, and software prefetch at 96, 128 and 192 bytes.
- **arm64** gave the right output under QEMU, and was never timed. If the fused pass is ever short of speed
  there, time the intrinsics first with the Fused Benchmark workflow.

It was never committed.

## Not measured

- Speed on any arm64 CPU.
- A whole preset, or the plugin in a host.
