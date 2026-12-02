# Soundshed Guitar

Soundshed Guitar is a guitar/bass effects app and plugin combining Neural Amp Modeler (NAM) with a modern UI. It targets VST3, AU and CLAP formats (AAX is disabled by default; see [BUILD.md](BUILD.md)) with an extensible signal graph architecture.

Downloads: https://guitar.soundshed.com

Requirements: x64 CPU with AVX2 support (Intel Haswell 2013+, AMD Excavator 2015+), or M1 onwards for macOS. Windows builds can drop to a lower SIMD baseline with `build_windows.bat --simd avx` (Intel Sandy Bridge 2011+, AMD Bulldozer 2011+, still fully vectorised) or `--simd sse2` (no AVX at all).

![Screenshot](https://guitar.soundshed.com/img/site/amp.png)

## Features

- Neural Amp Modeler DSP for amp/pedal captures, with optional global 2x–32x time-scaled oversampling
- Flexible signal graph with arbitrary effect ordering and parallel paths
- Preset management with category support and content-addressed resource deduplication
- Remote preset search/download for community sharing
- WebView UI (HTML/CSS/TypeScript)

## Documentation

See [docs/](docs/) for architecture and reference documentation:

| Document | Description |
|----------|-------------|
| [Build Guide](BUILD.md) | Building from source on Windows, macOS, Linux, iOS, and Android |
| [Testing & Benchmarks](TESTING.md) | Test suites, benchmarks, audio A/B, memory probes, and validators |
| [Agent Quickstart](docs/agent-quickstart.md) | Minimal, high-signal guide for AI agents |
| [Architecture Overview](docs/architecture-overview.md) | System layers, design principles, performance targets |
| [Signal Chain](docs/signal-chain.md) | Graph model, execution, buffer management |
| [FX Library](docs/fx-library.md) | Effect types, registry, resource configuration |
| [Data Models](docs/data-models.md) | Preset schema, storage layout |
| [User Interface](docs/user-interface.md) | WebView architecture, message protocol |
| [Network API](docs/network-api.md) | REST API, client, plugin formats |
| [Theme System](docs/theme-system.md) | CSS theming |

## Agent Context Bundle

For minimal context with high coverage, load these files:

- docs/agent-quickstart.md
- docs/architecture-overview.md
- docs/signal-chain.md
- docs/fx-library.md
- docs/data-models.md
- docs/user-interface.md
- .github/copilot-instructions.md

## Building

See [BUILD.md](BUILD.md) for prerequisites and platform build guides (Windows, macOS, Linux, iOS, and Android), as well as [comprehensive tests](TESTING.md), optional formats (AAX), branding, and debug tools.

## Third-party Libraries and Components

This repository depends on or vendors the following third-party libraries and SDK components:

- JUCE and the CLAP JUCE extensions in `juce/`
- Microsoft WebView2 for the Windows WebView host path
- NeuralAmpModelerCore, NAM-Oversampler AudioDSPTools, and Eigen used by the NAM DSP stack in `core/`
- nlohmann/json, Signalsmith Audio linear/stretch, stftPitchShift, miniz, and the Wasmtime C API in the core CMake dependency setup
- jszip, TypeScript, and Vitest in `core/ui/`

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), the upstream LICENSE files,
and package manifests for the exact license terms of each dependency.

## License

AGPL-3.0. Third-party components retain their upstream licenses.

## Copyright

- Soundshed and Soundshed Guitar are copyright Webprofusion Pty Ltd via soundshed.com and permission to re-use the Soundshed/Soundshed Guitar brand is not granted.
- All services/APIs used by the app are excusively for use by our own software unless permission to use has been granted in writing to your project.
- All content resources (NAM, IR etc) are copyright their respective creators. 
- For DMCA requests etc contact guitar at soundshed.com.
