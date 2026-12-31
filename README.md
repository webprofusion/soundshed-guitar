# Soundshed Guitar

Soundshed Guitar is a fast, modern guitar and bass effects app and plugin powered by [Neural Amp Modeler (NAM)](https://www.neuralampmodeler.com/). Built around a custom SIMD-accelerated NAM engine that runs **2–4x faster** than standard NAM plugins, it runs as a standalone desktop app or in your DAW as a **VST3**, **AU**, or **CLAP** plugin.

**[Download Soundshed Guitar](https://guitar.soundshed.com)** · **[Changelog](CHANGELOG.md)** · **[Build from Source](BUILD.md)**

![Soundshed Guitar main interface](https://guitar.soundshed.com/img/site/amp.png)

## Features

### Amp Modeling, Cabinets & Effects
- **Fast NAM Engine (Fused WaveNet):** Load `.nam` amp and pedal captures (A1 and A2) through our custom SIMD-accelerated Fused WaveNet engine (AVX2, SSE, and ARM NEON). It runs **2–4x faster** than the standard reference NAM engine used by typical NAM apps. This leaves plenty of CPU headroom to stack multiple captures, blend models, or run optional global 2x–32x oversampling at low latency.
- **Cabinets & IRs:** Dual-IR cabinet loader with zero-latency convolution, A/B side-by-side blending, phase alignment, and built-in cabinet simulation.
- **Full Effects Library:** Classic drives (overdrive, distortion, fuzz), parametric and graphic EQs, modulation (chorus, flanger, phaser, tremolo, rotary, vibe, wah, ring mod, dispersal), delays (digital, tape, analog, doubler), studio reverbs (including **Verbal**'s 12 reverb machines, plate, hall, vintage digital, and reverse/gated), pitch/transpose/harmonizer, and zero-latency multi-band dynamics (compressor, distortion, gate).
- **Guitar to MIDI:** Track single notes or full chords with mono, polyphonic, and polyphonic MPE (per-note pitch bend) modes.

### Signal Chain & Live Control
- **Flexible Signal Graph:** Arrange effects in any order with parallel splits (copy, blend, A/B switch, dynamics, pitch, or stereo routing), nested branches, and global pre/post chains.
- **Multi-Rig & Scenes:** Run multiple rigs in parallel through a built-in mixer and switch tones mid-song with scenes.
- **MIDI & DAW Automation:** Map MIDI controllers with MIDI Learn, footswitches, expression pedals, and DAW automation lanes to effect parameters, bypasses, and scenes.
- **Setlists:** Organize your favorite presets into performance banks for quick switching.

### Tone Discovery & Presets
- **Tone 3000 Integration:** Browse trending captures, top creators, and full tone pages directly inside the app.
- **Community Preset Sharing:** Search, preview, and install community presets and tone packs, or share your own.

### Practice & Utility Tools
- **Guitar Looper:** Record and overdub multi-layer loops synced to the metronome, save them as projects, and re-amp layers through different presets.
- **Tuner & Intonation Check:** High-accuracy chromatic tuner with bass range support and a fret-by-fret intonation check with setup guidance.
- **Practice Tool & Trainer:** Play along with backing tracks, load Guitar Pro / MusicXML / alphaTex tablature synced to audio, and practice with the built-in Scale, Chord, and Arpeggio trainer.

### Interface & Customization
- **Themes & Custom Layouts:** Switch between multiple built-in themes, set custom panel backgrounds, or design custom effect layouts.
- **Choice of UI:** The app opens in the fast Native UI. On Windows and macOS you can switch to the Standard WebView UI. On Linux the app always uses the Native UI.

## Platforms & System Requirements

- **Formats:** Standalone app, VST3, AU (macOS), and CLAP.
- **Windows:** 64-bit Windows with an AVX2-capable CPU (Intel Haswell 2013+ / AMD Excavator 2015+). Older x64 CPUs (AVX or SSE2) and Windows ARM64 are supported when building from source—see [BUILD.md](BUILD.md).
- **macOS:** Apple Silicon (M1 or later).
- **Linux:** 64-bit Linux with an AVX2-capable CPU and glibc 2.31 or later (Ubuntu 20.04, Debian 11 or newer), with ALSA, X11, Cairo, FreeType, Fontconfig, HarfBuzz and libcurl installed, as most desktops have.

## Building from Source & Developer Docs

Want to compile Soundshed Guitar yourself or explore the internals?

- **[BUILD.md](BUILD.md)** — Prerequisites, platform build guides (Windows, macOS, Linux, iOS, Android), SIMD options, and optional formats (such as AAX).
- **[TESTING.md](TESTING.md)** — Test suites, benchmarks, audio A/B checks, and plugin validators.
- **[docs/](docs/)** — Architecture overview, signal chain internals, effect library reference, UI protocol, and theme documentation. [docs/ui-spec/](docs/ui-spec/README.md) specifies what the UI shows and does.

## Third-Party Libraries and Components

Soundshed Guitar is built with open-source and third-party components including JUCE (and CLAP JUCE extensions), NeuralAmpModelerCore, AudioDSPTools, Eigen, Signalsmith Audio, Wasmtime, Microsoft WebView2, nlohmann/json, and others.

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and the licence texts in [third-party-licenses/](third-party-licenses/), which the installers ship too. After changing a dependency, run `node tools/gen-third-party-licenses.mjs`.

## License

AGPL-3.0. Third-party components retain their upstream licenses.

## Copyright

- Soundshed and Soundshed Guitar are copyright Webprofusion Pty Ltd via soundshed.com, and permission to reuse the Soundshed or Soundshed Guitar brand is not granted.
- All services and APIs used by the app are exclusively for use by our own software unless permission to use them has been granted in writing to your project.
- All content resources (NAM models, IRs, etc.) are copyright their respective creators.
- For DMCA or licensing inquiries, contact guitar at soundshed.com.
