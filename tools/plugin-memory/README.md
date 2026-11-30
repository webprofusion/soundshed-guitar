# Plugin memory

How much memory the plugin uses in a DAW with its editor closed. `plugin-memory.exe` is a headless CLAP
host. It loads the plugin, creates instances one after another and activates each one. It then runs real-time
audio through every instance on its own thread, and prints the process's memory at each stage. It never asks
for the GUI extension, so no WebView2 or Nano UI is created.

Windows only.

## Run

Build the CLAP first:

```bash
cmake --build juce/builds --config Release --target SoundshedGuitar_CLAP
node tools/plugin-memory/plugin-memory.mjs                                    # 2 instances, 20 s each, 48 kHz / 64
node tools/plugin-memory/plugin-memory.mjs -- --instances 4 --seconds 10 --rate 96000 --block 128
node tools/plugin-memory/plugin-memory.mjs --clap "C:/Program Files/Common Files/CLAP/Soundshed Guitar.clap"
```

The script builds `build/plugin-memory.exe` with MSVC when the source is newer than the exe. It finds Visual
Studio through vswhere, or `SSG_VS_ROOT` if that is set.

### Script options

| Option | Effect |
|---|---|
| `--clap PATH` | The CLAP to load. Default: `juce/builds/SoundshedGuitar_artefacts/Release/CLAP/Soundshed Guitar.clap` |
| `--real-profile` | Use your own data root. The plugin then loads your last preset, and it may write settings |

### Probe options (after `--`)

| Option | Effect |
|---|---|
| `--instances N` | Instances to create, one after another (2) |
| `--seconds S` | Seconds of audio for each instance before the next one is created (20) |
| `--rate HZ`, `--block N` | Sample rate and block size for activate and process (48000, 64) |
| `--state FILE` | Load this CLAP state into every instance after init, as a host restoring a project does |
| `--save-state FILE` | Save instance 1's state at the end. Feed it back with `--state` to measure a particular preset |

By default each run gets a fresh, empty data root in `build/profile/`. The core reads its data root from
APPDATA, so a fresh run measures the factory default preset and leaves your profile alone. JUCE's own special
locations, such as the startup log and the resource root, still come from the OS.

To measure one of your presets: pick it in the app, then save its state:

```bash
node tools/plugin-memory/plugin-memory.mjs --real-profile -- --instances 1 --seconds 2 --save-state D:/t/mine.state
```

Then measure the saved state with `--real-profile -- --state D:/t/mine.state`. A fresh profile may not have
the preset's models.

## Reading the output

Each stage prints one line:

| Column | Meaning |
|---|---|
| `private` | Private bytes (commit charge): the number to compare |
| `ws` | Working set. It includes the shared DLL pages |
| `commit priv` | Private memory, from a VirtualQuery walk |
| `image` | DLL images, mostly shared and backed by the file. The plugin's ~40 MB DLL appears here, not under `private` |
| `mapped` | File mappings |
| `threads` | Threads in the process |
| `cpu` | CPU time since the previous line, as a share of one core |

`cpu` shows the chain is really running. A near-zero figure while processing means the chain is empty or the
preset never built. The last lines give each instance's input and output RMS.

The input is a 110 Hz sawtooth at about -17 dBFS RMS. It never falls silent, so the mixer's silence sleep
never starts.

Stages:

- `1 DLL loaded`: static initialisers and JUCE's module state. This is paid once per process.
- `3.N created + init`: the controller, settings, the preset list and the preset's graph. Two seconds of
  message pumping come first, so posted work has run before the line prints.
- `4.N activated`: prepare. The DSP buffers, NAM models, convolvers and the realtime pool threads are set up
  here.
- `5.N` and `6.N`: should match `4.N`. Growth there is a leak, or allocation on the audio path.
- `7 all destroyed`: what stays after the last instance goes. These are process-wide singletons and caches.

Measured on 2026-11-30 with Release 1.8.0 at 48 kHz / 64:

| Preset | First instance | Each extra instance |
|---|---|---|
| Factory default (fresh profile) | ~20 MB private | ~10 MB |
| A full-rig preset: two NAM models plus native effects | ~32 MB private | ~21 MB |

For comparison, an open web editor costs about 150 MB in the plugin's process plus 420-440 MB in the
WebView2 processes. The Nano editor costs about 280 MB private.
