# Rune UI: actions that crash or hang it

2026-12-22, at 1806cac7. Scope: `nano-rune/`, the JUCE host (`juce/source/RuneUiEditor.cpp`,
`juce/source/rune/`), the bridge, and the engine services the Rune UI calls.

Findings 1 to 4 and 8 were fixed the same day, as each section says; 8 was found while testing the
fix for 2. Findings 5 to 7 are open. The findings describe the code as it was before the fixes, so line
numbers refer to 1806cac7.

## Findings

| # | Action | Result | Evidence |
|---|---|---|---|
| 1 | Open a Community item's details, in the build made from `juce/Builds` | Process dies (access violation) | Three crash dumps and the object code |
| 2 | Open the UI with an unreachable network library folder | UI thread blocked about 19-21 s | Measured in the UI code |
| 3 | Any text web request answered with text that is not UTF-8 | Process dies | Reproduced through the bridge |
| 4 | Save the Community profile when the service refuses it, for example after the session expired | Process dies | Reproduced through the bridge |
| 5 | GPU reset, driver update or adapter loss while the editor is open | Editor stops drawing until reopened | Reading only |
| 6 | A panic while drawing a view | Error card whose Reload can fail again | Reading only |
| 7 | Drop a large archive or tab file | Short UI stall | Measured, minor |
| 8 | Close the app, or remove the plugin, while a library folder on an unreachable server is being looked at | Main thread blocked about 20 s | Measured in the engine |

### 1. Stale object files in the local build tree

`PluginControllerUiBackend.obj` was compiled on 12-21 at 09:24. `IPluginHost.h` changed at 09:57, when
`SupportsEditorComparison()` was added, which moved every later virtual function down one slot. The
object was never rebuilt. It still calls `[vtable+0D0h]`, now `GetAudioChannelCounts()`, where
`MakeHttpTransport()` is at `0D8h`. The two returned channel counts (2, 2) are then used as a pointer,
which is the `0x0000000200000002` in all three dumps.

- The crash is on the first request through the Community or Discovery service. In both dumps from
  12-22 it was a GET of a 78-character URL. `/items/<36-character id>` is the only request the Rune UI
  sends there with that length: `open_community_item_detail` (`popovers_and_presets.rs`). The URL text
  itself was not in the dumps.
- Publishing, saving a pack and saving a profile use the same services, so they should crash too.
- 53 of the 185 core sources have an MSBuild dependency record listing only the precompiled header, so
  no header change rebuilds them. Why the records are incomplete was not found.
- `PluginControllerSettings.obj` (10 calls) and `PluginControllerMixer.obj` (3 calls) call
  `IsHostPlaying()` where the source says `IsStandalone()`. In that build the standalone app treats
  itself as a plugin for input mode, multi-core and NAM quality settings, and a plugin treats itself as
  standalone while the DAW plays.
- The installed standalone app is identical to this build. The VST3, CLAP and AAX in the same tree link
  the same objects.
- The source is correct: the bridge build runs the same requests without a fault. The hosted Windows CI
  job caches only `_deps`, so it compiles every object afresh.

**Done:** `juce/Builds/core/SoundshedGuitarCore.dir` was deleted and the Standalone, VST3 and CLAP
rebuilt. `PluginControllerUiBackend.obj` now calls `0D8h`, the Settings and Mixer objects call
`IsStandalone()`, and all 185 dependency records list project headers.

**Not done:** opening an item's details in the rebuilt app. The AAX plugin is still the one signed at
15:55 with the stale objects, because rebuilding it here would have replaced it with an unsigned one.
The copies installed in Program Files are the old build. Nothing stops the records going bad again:
`build_windows.bat` could clean when a source's record lists no project header.

### 2. Library folder checks on the UI thread

`nano-rune/src/protocol_ext/mod.rs:254,283` and `msg_system.rs:246` call `Path::exists()` for each
library folder whenever app settings arrive. For an unreachable server Windows takes about 21 s.

| Start with this saved folder | Time to open the UI |
|---|---|
| Local folder | 212 ms |
| Unreachable share | 18,904 ms |

The engine alone started in 298 ms with an unreachable share and delivered the setting 5 ms later, so
the wait is the UI's. In a DAW this is the host's main thread. Every full state broadcast repeats the
check, though Windows answers at once for a while after a failure. Each extra unreachable server should
add its own wait; that was not measured.

**Done:** each folder is looked for on a thread of its own (`model_ext/folder_checks.rs`), and
`poll_engine` picks the answer up. Until then a folder counts as reachable, so an unreachable one turns
to the warning colour late instead of holding up the window. The engine does not report whether each
folder can be reached, so the check stays in the UI.

Each run used an address Windows had not tried before, since it answers at once for a while after a
failure.

| Rune UI, first picture on screen | Before | After |
|---|---|---|
| Unreachable share | 21,694 ms | 806 ms |

This was measured in the standalone Rune program with the real engine, not in a DAW.
### 3 and 4. Exceptions on network worker threads

`HttpWorkers::Impl::Loop()` runs `job()` with no handler (`core/src/net/Http.cpp:78`), so any exception
in a job ends the process, and in a plugin that is the DAW.

- **3.** `msg.dump()` throws on text that is not UTF-8: `RuneBridge.cpp:250` and
  `RuneUiCallbacks.cpp:272`. A Latin-1 body and a body cut mid-character both ended the process with
  `0xC0000409`. A proxy or hotel sign-in page is the likely source. The JUCE copy was checked by
  reading only.
- **4.** `data.value("error", ...)` throws when the reply is an array, or `error` is not a string:
  `ToneSharingBackendService.cpp:355,386,415`. Replies of `[]` and `{"error":{...}}` ended the process.
  HTML error pages and `{"error":"text"}` are handled correctly.
- `{"ok":false,"error":{"code","message"}}` is the service's normal refusal, going by
  `core/tests/UiClientTests.cpp` and `toneSharingPanel/api.ts`, which reads `error.message`. So finding
  4 should not need a broken server: any refused profile save would do it. The live service was not
  asked.

**Done:** `Loop()` catches, both `dump()` calls replace bad bytes, and the service reads the error text
by type, so the user now sees the service's own message. The two jobs also hold the worker pool itself,
because destroying the pool clears the member they read it from. `RemoteBackendServicesTests` covers six
refusals and a job that throws. Through the bridge, `[]` and the service's own error shape still ended
the process with the old core, and seven of seven replies arrived with the new one. The JUCE copy in
`RuneUiCallbacks.cpp` got the same change and compiles, but was not run.

### 5. Graphics device loss

Rune's embedded host does not rebuild a lost device; it returns "recreate LayerHost". `rune_ui_frame`
(`embed_ffi.rs:357`) does not report the loss and `RuneUiEditor` does not look for it. Not tested,
because forcing a reset affects the whole computer.

### 6. Panics

Panics are caught at the FFI boundary and by Rune, so they do not end the process. Reload keeps the same
`AppState`, so a panic caused by that state would come back. One reachable panic is known: `resource_rows.rs:128`
slices a name by the byte length of a lower-cased match, which can land inside a character. It needs a
pack title such as `İ` and a member name using the two-character form, so it is very unlikely.

### 7. Large drops

Archives and tab files are read on the UI thread. A 12 MB `.namz` that unpacks to 1.2 GB took 653 ms and
a 167 KB one took 8 ms. There is no limit on the total unpacked size (`archive.rs:110`).

### 8. Closing with an unreachable library folder

This is in the engine, so it does not depend on which UI is used. `~PluginController()` waits for two
folder workers, and neither could be interrupted in a file call:

- `LocalFolderIndexer` looks at every saved folder when the app starts (`LocalFolderIndexerScan.cpp:120`).
  Only the Standalone runs it.
- `ResourceFolderScanner` lists a folder when the user opens it in the Folder tab, and hashes a file on
  request. Plugins run it too, so there the wait is on the host's thread.

**Done:** closing breaks off the call the worker is waiting in (`util/InterruptibleIo.h`, which uses
`CancelSynchronousIo`). Only file and folder calls are broken off, never the index's own database writes,
and a look-up that was broken off no longer marks the folder offline.

| Close the engine 0.8 s after it starts | Before | After |
|---|---|---|
| Local folder | 32 ms | 31 ms |
| Library folder on an unreachable server | 20,212 ms | 26 ms |
| Folder tab open on an unreachable server | 20,260 ms | 20 ms |

Measured through the bridge without any UI, not in a DAW. After closing, the files indexed earlier were
still marked present and the database passed its integrity check. `InterruptibleIoTests` holds a file
with an oplock, so it needs no network; its checks fail with the fix switched off.

Windows only: macOS and Linux have no such call, so closing there still waits for as long as the system
takes to answer. A file cut short while closing is not indexed or hashed, and is picked up next time.

## Checked and found sound

- **Random use:** 16 runs, about 54,000 clicks, drags, keys, scrolls and resizes from the app's own
  test scenes, with demo data, the real engine and corrupted engine messages, in windows from 200x150
  to 1920x1080, two of them on a 1 MB stack. No panic, no stall over 20 s. A deliberate panic was
  detected. These ran without a window or GPU, and with network replies, dialogs and browser opens
  replaced.
- **Closing with requests in flight:** 39-73 ms with an unreachable host, a silent server and a failed
  name lookup.
- **Engine message handling, WASM parameter ranges, Scale Guide progressions, sorting:** guarded.

Not covered: macOS and Linux hosts, native file dialogs, the YouTube and tablature web views, and hosted
plugin windows.
