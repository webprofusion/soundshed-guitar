# User Interface

This is the message protocol and how the web UI is built. What the UI shows and does, for any UI, is in
[ui-spec/](ui-spec/README.md).

## Key Files
- `core/ui/ts/messages.ts` — Message handlers and state application
- `core/ui/ts/state.ts` — UI state management
- `core/ui/ts/main.ts` — Application entry point
- `core/src/PluginController.cpp` — Engine-side state and message handling
- `core/src/UiBridge.h` — Native bridge interface

## Overview

The UI is a web-based single-page application (SPA) hosted in a native WebView. Communication with the plugin uses a bidirectional JSON message protocol. The UI maintains local state synchronized with the engine via events.

Opening a NAM/IR resource picker for a library resource with Tone3000 source metadata
(`provider: "tone3000"` and `toneId`, or legacy `groupId`) opens the Tone3000 tab
on that source pack with its models expanded. Pack identity and attribution come
from saved library metadata; the models are fetched by tone ID through the existing
API/proxy model-list endpoint, without needing a pack-detail request. The saved model architecture is used
when available; otherwise the pack is opened without an architecture filter.
Other resources retain the picker's remembered browsing state. This does not
change the loaded model or start a preview. If the pack is unavailable, the picker
shows an error and normal Search remains available. Disabling the Tone3000 feature
keeps the existing Library/Folder behavior.

## Architecture

```
┌──────────────────────────────────────┐
│          Web UI (TypeScript)         │
│  ┌────────────────────────────────┐  │
│  │     View Components            │  │
│  ├────────────────────────────────┤  │
│  │     State Management           │  │
│  ├────────────────────────────────┤  │
│  │     Message Handler            │  │
│  └────────────────────────────────┘  │
└───────────────┬──────────────────────┘
                │ JSON Messages
┌───────────────▼──────────────────────┐
│          WebUI Bridge (C++)          │
│  Serialize/deserialize, dispatch     │
└───────────────┬──────────────────────┘
                │
┌───────────────▼──────────────────────┐
│       Plugin Controller (C++)        │
└──────────────────────────────────────┘
```

### WebView Host
- **Windows**: WebView2 (Chromium-based)
- **macOS**: WKWebView (WebKit-based)
- Sandboxed execution, communication only through message bridge

## Message Protocol

### Message Format
```json
{
  "type": "messageType",
  "payload": { ... },
  "timestamp": 1704801234567
}
```

### Engine → UI Messages

| Type | Payload | Description |
|------|---------|-------------|
| `state` | Full or preset-scoped state object | Complete sync on startup/major changes; preset/scene switches and chain edits send a preset-scoped subset (see below) |
| `resourceLibrary` | `{revision, resourceLibrary: {totalCount, storage: {appDataTotalBytes, appDataNamBytes, appDataIrBytes, appDataUnusedBytes, appDataUnusedNamBytes, appDataUnusedIrBytes, appDataUnusedCount}, nam: [...], ir: [...], ...}}` | The resource library, which is not part of `state`. Each entry is `{id, name, category, description, tags, filePath, hash, metadata?, fileMissing, fileSizeBytes?, inAppData?, inUse?, usedBy?, usedByCount?}`, `fileMissing` and `fileSizeBytes` checked against the disk as it is sent, `inUse`/`usedBy` resolved across all scenes and blends from the usage index, and `storage` reporting total and unused bytes stored under Soundshed's app data folder (`resources/content`). Sent when the library changed since this page last received it (always right before the `state` or `sharedSyncState` that follows the change, whatever its scope), so a page gets it once at load and then only after an import, edit or delete; and on `requestResourceLibrary`. `revision` counts the engine's changes to its library; it restarts with the engine and is not comparable between instances |
| `localIndexResults` | `{requestId?, scope, folderPath, status, duplicatesOnly, files: [...], tagCounts: [[tag, count], ...], total, offset, hasMore}` | One page of the results of `queryLocalIndex` from the SQLite `LocalResourceIndex`, cross-referenced with `ResourceLibrary` by path and content hash (`alreadyInLibrary`, `libraryId`, `libraryCrossRef` on each file), with frequency-sorted `tagCounts` for the queried scope. `files` is the page that starts at `offset`; `total` counts every match before the page was cut, and `hasMore` says whether a later page exists. `tagCounts` covers the folder and resource type asked for, not the other filters |
| `localIndexStatus` | `{maintenanceAvailable, running, scanned, hashed, skipped, stats: {totalEntries, presentLocations, offlineLocations, missingLocations, duplicateEntries}, facets?: {categories: [{resourceType, category, count}], tagCounts, namTagCounts, irTagCounts}, removedMissing?}` | State of `LocalResourceIndex` (`local-index.db`) and its folder indexer. Answers `getLocalIndexStatus`, `removeLocalIndexEntry` and `removeMissingLocalIndexEntries`, and is sent as a `reindexLocalFolders` pass starts and ends; those indexer frames carry no `facets`. `maintenanceAvailable` is false in the plugin, where folders are not indexed |
| `presetLoaded` | `{preset, sceneId, activePresetIds, activePresetDirty?, created?, parameters?}` | The active preset as the engine now holds it: after a load, a scene switch or a scene edit (`selectScene`, `addScene`, `renameScene`, `moveScene`, `removeScene` all answer with it), a new preset, a setlist step or a program change. `activePresetDirty` is the engine's unsaved-changes flag (see `presetDirtyChanged`); a footswitch scene switch and a setlist step leave it out, and neither changes it. `created: true` marks the answer to `newPreset`: the UI files the unsaved preset in its library |
| `presetDirtyChanged` | `{dirty}` | The active preset's unsaved-changes flag changed. The engine compares its working copy (the scenes; not the live state of a hosted plugin) with the preset as it was when it became the active one (a load of another preset, any load by id, `newPreset`) or was last saved, re-checking at most every 0.4 s while a UI is ready, so an edit put back clears it. A scene switch is not an edit, and neither is a value MIDI, DAW automation or the automation panel moves: the baseline follows it, except for a parameter the user has already changed by hand, which stays an edit until it is saved or put back. The engine owns this flag: the web UI may flag an edit at once, but only this message, or a different preset arriving, clears it |
| `presetFavorites` | `{favorites: [presetId]}` | The favourite presets; the reply to `getPresetFavorites` and `setPresetFavorite` |
| `presetRatings` | `{ratings: {presetId: 1-5}}` | Preset star ratings; the reply to `getPresetRatings` and `setPresetRating` |
| `presetRecents` | `{presetIds}` | The recently played presets, newest first, four at most. The engine records a preset when it becomes the active one (a new id goes first; one already listed keeps its place) and keeps the list in the UI settings as `presetRecents`, where the web UI used to keep it; sent on every change and in reply to `getPresetRecents` |
| `outputMutedChanged` | `{muted}` | The output mute changed (`setOutputMuted`) |
| `otherInputSignalDetected` | `{activeChannel, selectedChannel, suggestedMode}` | Standalone, single-channel Mono (`mono1` or `mono2`) on a multi-input device: sustained raw hardware audio arrived on the unselected channel while the selected channel was quiet. `activeChannel` and `selectedChannel` are `0` (Input 1) or `1` (Input 2), and `suggestedMode` is `"mono1"` or `"mono2"`. Sent once per signal, and again when a page loads while it lasts. The UIs offer to switch in a popover near the control bar's input mode trigger, and keep it up until it is answered or `otherInputSignalEnded` arrives |
| `otherInputSignalEnded` | `{}` | The signal reported by `otherInputSignalDetected` is over: ten quiet seconds, the selected channel was played, or the input mode changed. The UIs take the offer down |
| `inputLevelling` | `{profiles: [{id, name, description, capturedPeakDbfs, targetPeakDbfs, gainDb, createdAt?, updatedAt?}], activeId, trainingActive, targetPeakDbfs, maxTrimDb}` | The input levelling profiles as the engine reads them from `audio.userInputCalibration.profiles` (entries with no id or name dropped, `gainDb` = target − captured when a profile has none, held to ±`maxTrimDb`, `capturedPeakDbfs` `null` when unknown), and the active one (`null` when none, or when the stored id names no profile). Answers `getInputLevelling` and is sent again after every change, from any UI, a `setSetting` of either key, or another instance's sync |
| `inputLevellingTraining` | `{active, livePeakDbfs, capturedPeakDbfs, clipped, recommendedTrimDb, targetPeakDbfs}` | Input levelling training, about every 66 ms while it runs and once when it stops. `livePeakDbfs` is the raw input's loudest sample since the previous report, `capturedPeakDbfs` the loudest since training started or was reset, `clipped` whether any sample passed full scale since then, `recommendedTrimDb` what saving would apply. `livePeakDbfs` is `null` before any signal, and `capturedPeakDbfs` and `recommendedTrimDb` until a peak reaches -50 dBFS, so background noise cannot be saved as a profile |
| `inputLevellingSaved` | `{ok, profile?, error?, message?}` | A `saveInputLevellingProfile`'s outcome: the saved profile, or `error` `nameRequired`, `noPeak` or `clipped` with a `message` to show |
| `appSettingChanged` | `{key, value}` | The engine changed one app setting itself, answering an edit command (`setResourceFavorite` changes `resources.favorites`). `value` is the setting's whole new value; the UI records it without sending it back |
| `setlists` | `{setlists: [{id, name, bank, slots: [{presetId}]}], activeSetlistId, cursorIndex}` | Every setlist, the active one and the slot (pad) its cursor was left on, as stored; the reply to `getSetlists` and to each setlist edit |
| `setlistCursorChanged` | `{activeSetlistId, cursorIndex, presetId?}` | The active setlist or its cursor moved: a slot step, a bank change, or `selectSetlist` (cursor 0, no `presetId`) |
| `presetSaved` | `{preset, sceneId}` | A `savePreset` of the working copy (any `saveMode` but `import`) is on disk, and `preset` is now the active preset, playing `sceneId` |
| `presetDetailsUpdated` | `{presetId, name, description, tags}` | An `updatePresetDetails` is on disk. The UI records the details in its library and, when that preset is playing, in its working copy, whose unsaved changes stay unsaved. A `presetList` follows |
| `presetImported` | `{preset}` | A `savePreset` with `saveMode` `import` is on disk: `preset` is in the library under its id, as the engine normalised it. Nothing about the preset playing changed, so the UI only records it in the library; an import that wants the preset shown loads it by id afterwards (`loadPreset`, answered by `presetLoaded`) |
| `presetList` | `{presets: [{id, name, category, source}]}` | Factory/user presets from disk: the reply to `getPresetList`, and to `deletePreset`. These are the presets `loadPreset {presetId}` can load. The UI keeps its folder, tag and search filter, and a new preset it has not saved yet, when the list arrives |
| `error` | `{message, detail}` | Error notification |
| `signalPathTestResult` | `{frequency, duration, elapsed, ...}` | Signal test completed |
| `previewStarted` | `{id, title}` | Demo audio playback started |
| `previewComplete` | `{id, title}` | Demo audio playback finished |
| `previewStopped` | `{id?, title?}` | Demo audio playback stopped by user |
| `demoAudioRenderSaved` | `{path, sampleRate}` | Rendered demo audio written to disk |
| `demoAudioRenderFailed` | `{message}` | Demo audio render/save failed |
| `tunerUpdate` | `{noteName, octave, frequency, centOffset, confidence, detected, levelDb, chroma?, heard?}` | Tuner pitch detection update, about every 43 ms while the tuner is on or the Scale Guide listens. `levelDb` is the input level over the reading. `chroma` (twelve numbers summing to 1, C first: the input's energy per pitch class over the last ~170 ms) comes only while the guide listens with `chroma`. `heard` comes whenever the guide listens: what it hears whatever it shows (music/ListenAnalysis.h), `{key, chord?, recent?}`. `key` is `{name, tonic, minor, confidence, scale?, scaleName?, alternative?}` or null: the most likely key of the last few notes (or, with `chroma`, chords) and the simplest scale on it holding them all. With `chroma`, `chord` is `{name, root, id, ringing}` or null, the chord the strum most likely is (it stays until another replaces it; `ringing` false once it is no longer heard), and `recent` the names of the three before it, newest first. The guide's own playing is held out of both |
| `windowChromeState` | `{customCaption}` | Standalone: the answer to every `setWindowChrome`. `customCaption` is true when the native title bar took the header's colour (Windows 11); the page then sets `html[data-window-chrome="custom"]`, which hides the header's own "Soundshed Guitar" title, since the title bar above already shows it. Never sent in plugin formats, so the title stays there |
| `confirmAppClose` | `{}` | Standalone: its window was closed over unsaved preset changes. The UI answers with `appClose` `asking` at once (without it the app closes after two seconds), asks Save, Don't save or Cancel, and sends `appClose` `close` when the app may go |
| `openSettings` | `{}` | Standalone on macOS: the app menu's "Settings…" (⌘,) was chosen. The page switches to the Settings panel |
| `updateCheckResult` | `{checked, force, available, currentVersion, latestVersion, downloadUrl, releaseNotes, error}` | Answer to `checkForUpdates`. `available` is true when the server's `latestVersion` is newer than `currentVersion`; `error` is set when the request failed or its reply could not be read. Nothing is sent when the check was skipped |
| `runeFilesDropped` | `{paths: [...]}` | Rune UI only: sent by the JUCE adapter (`RuneUiEditor.cpp`), never the engine, with the full paths of files dropped on the Rune UI's window (Windows). The Rune UI handles each path as its own drop |
| `runeHttpResponse` | `{requestId, status, contentType, sessionId, contentDisposition, error, cancelled, bodyText? \| bodyBase64?}` | Rune UI only: sent by the JUCE adapter, never the engine, to answer an HTTP request the Rune UI made through the host bridge, matched by `requestId`. The body is `bodyBase64` when the request asked for binary, else `bodyText`; `sessionId` is the response's `x-session-id` header, which the Rune UI keeps as `toneSharing.sessionId` |
| `runePracticeTabEvent` | `{event, ...}` | Rune UI only: sent by the host adapter (`RuneUiEditor.cpp` / `RuneBridge.cpp`), never the engine, to report alphaTab WebView2 events (`ready`, `scoreLoaded`, `seek`, `unavailable`, `error`) back to the Practice Tool tablature view |
| `tunerStarted` | `{}` | Tuner activated |
| `scaleGuideCatalog` | `{keys, scales, chords, progressions, tunings}` | The reply to `scaleGuide {action: "catalog"}`: what the Scale Guide's pickers offer. `keys` are the twelve key names (`C♯/D♭`); scales carry `{id, name, group, formula}`, chords `{id, name, symbol}`, progressions `{id, name, numerals}`, tunings `{id, name, instrument, strings, stringNames}` (open strings as MIDI notes in the order they lie across the neck) |
| `scaleGuideView` | `{view, requestId?}` | The reply to `scaleGuide {action: "view"}`: the model the guide draws (`core/src/music/ScaleGuideView.h`). `view` has the strings, `dots` (every scale or chord tone on the neck: `string`, `fret`, `name`, `interval`, `degree`, `root`, `inPosition`), the scale `positions` or chord `shapes` (`frets`, `fingers`, `barres`, `position`, `caged`), the chosen `position`, `tones`, and `scale` or `chord` details. In `arpeggio` mode it has `arpeggio: {style, strings, stringChoices, advice, empty, runs}` in place of positions and shapes: `strings` is the count playing and `stringChoices` the counts this chord has runs on, each run is `{name, start, fretFrom, fretTo, fromString, toString, notes: [{string, fret, tone, name, interval, root, finger}], steps: [{note, stroke}]}` with `stroke` `down`, `up`, `hammer` or `pull`, and the dots of a chosen run gain `order` and `finger`. A chosen arpeggio run or scale position is also `run`, the shape the tab and Play read. A progression adds `progression: {id, name, step, next, chords}`, each chord `{name, numeral, rootPitchClass, shape}` with the shape voice-led from the one showing, walking on from the current step. `requestId` is the request's, so the UI can drop an answer a later change has overtaken |
| `scaleGuidePlayback` | `{notes: [{string, fret, midi, startMs, lengthMs}]}` | When each note of a played position falls, so the UI can follow along |
| `gateLearnStatus` | `{scope, nodeId, presetId?, state, progress?, levelDb?, noiseFloorDb?, spreadDb?, thresholdDb?, reason?, bands?}` | A noise gate Learn's progress. For a Multi-band Gate node the single `levelDb`, `noiseFloorDb`, `spreadDb` and `thresholdDb` are replaced by `bands`, one `{levelDb?, noiseFloorDb?, spreadDb?, thresholdDb?}` per band, low band first (live levels while listening, the results when done), and the UI applies each `thresholdDb` to `threshold1`..`threshold6`; it fails as `playing` if any band heard playing. `state` is `listening` (about every 100 ms, with `progress` 0..1 and the gate detector's `levelDb`), `done` (the `noiseFloorDb` it heard and the `thresholdDb` it suggests, which the UI applies as an ordinary param edit), `failed` (`reason`: `playing` when the noise floor stood more than 15 dB above the median slice or the floor was above -12 dBFS, `noSignal` when no audio reached the gate within 6 s, `notFound` when the gate is not in the running chain), or `cancelled` |
| `tunerStopped` | `{}` | Tuner deactivated |
| `modelLoaded` | `{path}` | NAM model loaded |
| `irLoaded` | `{path}` | IR cab loaded |
| `hostedPluginResourceLoadFailed` | `{nodeId, resourceType, resourceId?, filePath?, resourceIndex?, message}` | Hosted plugin failed to load; UI shows inline error and clears loading indicator |
| `hostedPluginResourceLoadCompleted` | `{nodeId, resourceType, resourceId?, resourceIndex?}` | Hosted plugin resource selection finished loading; UI clears loading indicator |
| `nodeResourceBrowseCancelled` | `{nodeId, resourceType, resourceIndex?, exposedResourceId?}` | Node resource browse dialog dismissed without a selection |
| `resourceImported` | `{resourceType, id, name, filePath, fileMissing?, requestId?}` | A resource was imported, or a library entry was edited (the reply to `updateLibraryResource`, which carries `fileMissing` so an entry whose file is gone stays marked) |
| `resourceImportFailed` | `{requestId?, message, detail}` | A resource import, an effect exported as an IR or a local save failed. The engine's own `error` message comes first and carries the same text. With a `requestId` the UI that asked shows the failure; without one it is a notification |
| `presetArchivesInstalled` | `{requestId, entryId, presetIds, resourceCount, missingRemote?, missingItems?}` | Answer to `installPresetArchives`: the new presets' ids and how many models and IRs it added (not counting ones the library already had). `missingRemote` names the remote models an `allowMissingRemote` install went ahead without, and `missingItems` the pack's presets that could not be downloaded |
| `presetArchivesInstallFailed` | `{requestId, entryId, message, detail}` | `installPresetArchives` wrote nothing: a download that is not a preset archive, or Tone3000 models the library lacks (named in `detail`). The engine's own `error` message carries the same text |
| `presetArchivePreviewed` | `{requestId, itemId, presetId, title, stagedCount, unavailable}` | Answer to `previewPresetArchive`, sent after the preview loaded (its `presetLoaded` comes first): the id it plays under, its preset's name, how many files were staged, and the names of the remote models it plays without |
| `presetArchivePreviewFailed` | `{requestId, itemId, message, detail}` | `previewPresetArchive` could not read the download; nothing was loaded. The engine's own `error` message carries the same text |
| `installedPresetArchiveDeleted` | `{id, presetIds}` | Answer to `deleteInstalledPresetArchive`: the presets it removed (none, after an `error`, when no install has that id) |
| `resourceDeleteFailed` | `{message, detail, resourceType?, id?, usageKind?, usageName?, presetName?, blendName?}` | A resource delete was refused. When `message` is `Resource is in use`, `detail` names the first thing that still uses it (`Used by preset: …`, `Used by effect preset: …`, `Used by blend: …`, `Used by composite: …`, `Used by custom effect: …`, `Used by global chain: pre-chain`), `usageKind` is `preset`, `effectPreset`, `blend`, `composite`, `customEffect` or `globalChain`, and `usageName` is its name. `presetName`/`blendName` repeat it for those two kinds. Presets are checked everywhere they live: the running one, other Multi-Rig slots (saved or not), and stored ones, read fresh |
| `resourceUsageInfo` | `{resourceType, id, inUse, usageKind, usageName, detail, presetName, blendName}` | Answer to `queryResourceUsage`: the same check and fields as a refused delete, empty strings when unused. `inUse` counts a model a blend plays, since presets store only a blend node's `blendId`. Stored presets and effect presets come from a cached index here, since it is asked once per row; the delete re-checks them fresh |
| `resourceThumbnails` | `{resourceType, requestId?, thumbnails: {resourceId: key}, files: {key: {file, path}}, fetch: {key: {url, imageUrl}}, lookup: [{toneId, title, resourceIds}]}` | Answer to `getResourceThumbnails`: the Tone3000 tone picture each asked resource shows, by a key every resource of the tone shares. `files` are in the engine's cache (`<profile>/data/v1/cache/resource-thumbnails`), loaded by the web UI from `resource-thumbnails/<file>` (the editor's resource route) and by a native UI from `path`. `fetch` is a picture the cache lacks: download `url` (Tone3000's storage serves a 96 px copy) and send it back with `saveResourceThumbnail`. `lookup` is a tone with no recorded picture: search Soundshed's Tone3000 relay by `title`, take the tone with `toneId`, and send what was found (or `imageUrl: ""`). Resources with no known picture are left out. The UIs make at most 12 lookups a session, one at a time, and fetch only while the Tone3000 feature is on |
| `uiBackgroundImageSelected` | `{url}` | Answer to `browseUiBackgroundImage`: the picture the player chose was copied into `<profile>/data/v1/ui-backgrounds` (named by a hash of its bytes, the folder's only file) and is loaded by the web UI from `url`, `ui-backgrounds/<16 hex>.<png|jpg|gif|webp>` (the editor's resource route). The UI stores `url` in the app setting `ui.visualizerBackground.image`. Not sent when the dialog is cancelled; a file that is not a PNG, JPEG, GIF or WebP of at most 32 MB is reported with `error` |
| `resourceFileContentHash` | `{path, resourceType, contentHash, error?}` | Answer to `hashResourceFile`: the file's content hash (`nam-content-v1:` or `ir-content-v1:` and 64 hex digits, as `metadata.contentHash` on library rows), or `""` with an `error` when the file is missing, unreadable, not a NAM capture or WAV, or the type is neither `nam` nor `ir` |
| `tone3000OAuthStatus` | `{status, authorizeUrl?, username?, error?}` | Tone3000 sign-in progress. `status` is `pending` (with the `authorizeUrl` to open in a browser), `connected` (with `username`; the engine has stored the session), `canceled`, `disconnected`, `expired` (a refresh found the session revoked, and the stored session is cleared) or `error` |
| `tone3000OAuthRefreshed` | `{requestId?, ok, invalidGrant, accessToken?, expiresAt?, error?}` | Answer to `refreshTone3000OAuth`, one per waiting `requestId`. On success it carries the new `accessToken` and its `expiresAt` (epoch milliseconds), and the engine has stored the session; `invalidGrant` means the user must sign in again |
| `blendExportSaved` | `{path}` | A blend `.namz` archive was written |
| `blendExportFailed` | `{message}` | A blend archive export failed or was cancelled |
| `libraryExportSaved` | `{path, presetCount?, resourceCount?, warnings?}` | A library archive was written (`exportLibraryArchive` or `saveLibraryArchive`). An `exportLibraryArchive` answer adds how many presets and models/IRs it carries, and `warnings` when a model or IR could not be read; the web UI shows each as an export warning |
| `libraryExportFailed` | `{message}` | A library export was refused (no presets or blends), cancelled in the dialog (`Save cancelled`) or could not be written |
| `presetExportSaved` | `{path, presetCount?, resourceCount?, warnings?}` | A preset archive was written (`exportPresetArchive` or `savePresetArchive`). An `exportPresetArchive` answer adds how many presets and models/IRs it carries, and `warnings` when something was left out (a preset that could not be found, a resource that could not be read, an effect preset whose model, IR or blend the archive could not carry); the web UI shows each as an export warning |
| `presetExportFailed` | `{message}` | A preset archive export failed (`No presets to export`, `Preset not found`, `Unable to create archive`, `Failed to save file`, ...) or was cancelled (`Save cancelled`) |
| `globalChain` | `{config}` | Global signal chain configuration |
| `effectCatalog` | `{catalog: [{type, name, category, requiresResource, parameters, ...}]}` | Available effect types. Each parameter is `{key, name, min, max, default, unit, group?, advanced?, step?, labels?, taper?, labelInfo?, control?}`; the optional fields are left out at their defaults. `taper: "log"` means knobs, custom-layout sliders and automation move by ratio across `min..max` (see fx-library.md, Parameter tapers); absent means linear. `control: "picker"` draws an enum as a flyout of its choices, `control: "dropdown"` as a plain list, and `labelInfo` (one `{group?, subgroup?, icon?, detail?}` per label) feeds it (see fx-library.md, Effect pickers) |
| `effectResponse` | `{requestId, effectType, supported, frequencies?, magnitudesDb?, summary?, bandsDb?}` | Reply to `getEffectResponse`: the effect's small-signal magnitude response in dB (to 0.01 dB) at log-spaced frequencies from 20 Hz to 20 kHz, both ends included. `supported` is false, and the arrays absent, for an effect with no fixed response (anything that varies in time or with level). `summary` is an object of named figures the curve leaves out, from `EffectProcessor::DescribeSettings`. Pickup Match uses it for its sides' peak, Q and level, and for a custom design's wire length, inductance, resistance and capacitance. It is absent for most effects. `bandsDb`, for a request with `bands` to an EQ (parametric or graphic), holds one curve per band that plays, in the effect's band order, at the same frequencies; they sum to `magnitudesDb`. |
| `effectPresets` | `{byEffectType: {[effectType]: [{id, name, parameters, resources?, config?}]}, factoryByEffectType: {…same}}` | Every user effect preset, keyed by canonical effect type. Sent on `getEffectPresets` and after each save or delete. A hosted plugin's state is scrubbed from `config` (`pluginStateBase64Length` stands in for it), as it is from graphs. Entries saved before resources and config were captured carry `parameters` only. `factoryByEffectType` holds the read-only presets the factory archives ship (their `effectPresets` section), which can choose the archive's models, IRs (`resources`, on the archive-scoped ids) and blends (`config.blendId`); it is empty while factory archive loading is off. The UIs list them with the effect's own factory presets, and apply them with `applyEffectPreset` like a user's |
| `simpleCabIrMatch` | `{requestId, resourceId?, params?, rmsErrorDb?, error?}` | Reply to `matchSimpleCabToIr`: the Simple Cabinet settings whose response shape is closest to the IR's, and the shape difference left over. Output, Auto Level and Speaker Drive are not in `params`, so applying it keeps the node's own. `error` instead when the library entry's file is missing or cannot be read. |
| `irAlignment` | `{requestId, sampleRate, waveformA, waveformB, normalizeGainA, normalizeGainB, alignedOffsetMs, invertB, match, onsetAMs, onsetBMs, maxOffsetSamples, matchByOffset}` or `{requestId, error}` | Reply to `analyzeIrAlignment`, all at `sampleRate` (48 kHz). `waveformA`/`waveformB`: the first 60 ms of each IR, mono, base64 little-endian float32; `normalizeGain*` is what the cab's Normalize multiplies each by. `alignedOffsetMs` is the `slotBOffset` that lines B up with A, and `invertB` whether it lines up inverted; `match` (0..1) is how alike they are there. `matchByOffset` is the signed match with B moved by each whole sample from `-maxOffsetSamples` to `+maxOffsetSamples` (10 ms). Asked about one IR, only `sampleRate` and that slot's `waveform*` and `normalizeGain*` come back. `error` instead when a file is missing, unreadable or silent. |
| `irAlignmentResponse` | `{requestId, slots, offsetMs, frequencies, summedDb, unrelatedDb?}` or `{requestId, error}` | Reply to `getIrAlignmentResponse`. `slots` is `both`, `a` or `b`; `frequencies` are log-spaced 20 Hz to 20 kHz; `summedDb` is the IRs summed with B `offsetMs` later, shaped as the cab plays them; `unrelatedDb` (a pair only) is their powers summed, so where `summedDb` falls below it they cancel. Each figure is the power average of 7 points across 1/6 octave, from the first 50 ms of each IR. `error` when no IR was given or a file is missing or unreadable. |
| `presetLevelMeasured` | `{requestId, presetId, sceneId, clipId, integratedLufs, peakDbfs, rmsDbfs, durationSeconds, sampleRate, latencySamples, slotGainDb, tailSeconds}` | Reply to `measurePresetLevel`. `integratedLufs` is BS.1770-4 integrated loudness (gated, as the content pipeline's `loudness.mjs` measures) and `rmsDbfs` the unweighted RMS, both over the clip's `durationSeconds` once the graph's `latencySamples` are allowed for; `peakDbfs` is the sample peak over the whole render, including the `tailSeconds` rendered past the clip for delays and reverbs to ring out. `slotGainDb` is the mix's gain on a lone centred rig, already in all three. A level is `null` when the output is silent or too short or quiet to gate. |
| `presetLevelMeasureFailed` | `{requestId, message, presetId?, missingResources?}` | `measurePresetLevel` measured nothing: an unknown preset, scene or clip, a preset with third-party plugins, an invalid graph, non-finite output, or too many requests waiting. `missingResources` (`[{nodeId, nodeType, resourceType, resourceId, name, filePath}]`) lists the models and IRs an enabled node names that have no file, which would make the level meaningless. |
| `dspPerformance` | `{stats: {totalProcessingTimeUs, realTimeUs, dspLoadPercent, peakDspLoadPercent, totalLatencySamples, nodeProcessingTimesUs, nodeLatencySamples}, sampleRate, blockSize}` | DSP timing at 5 Hz, for the performance panel and the per-node readouts. The totals are the last block's; `peakDspLoadPercent` is the heaviest single block since the previous frame (`MultiPresetMixer::TakePeakDspLoadPercent`), which the output meter's readout keeps for 10 s as its load peak. Both node maps are keyed `<scope>::<nodeId>` — `pre::`, `post::`, or the preset id — since a bare node id only identifies a node within one executor. A node missing from `nodeProcessingTimesUs` did not run last block; the UI blanks it rather than showing a zero. |
| `sldRoster` | `{seq, nodes: [[scope, presetId, nodeId, nodeType, hasAnalyzer]], spectrogramRange, barkRange}` | Signal diagnostics roster: everything about the node set that does not change frame to frame. Sent only when the node set changes, and after `getSignalDiagnostics`. |
| `sld` | `{seq, r, i, o, d}` | Signal level frame at 20 Hz. `i` is what the amp hears: the input the mode picks (or, in stereo, the inputs a rig is routed to) after the levelling trim. The input meter shows it, and its clip count includes samples that arrived over full scale, whatever the mode or the trim did to them. `r` is the same before the trim, for the preset's stored reference peak. `o` is the output; `d` holds one tuple per roster node, flattened in roster order. Every tuple is `[peakDbfs, rmsDbfs, clipCount, clipped, channelCount]`, the levels rounded to 0.1 dB; `headroomDb` is derived UI-side. `channelCount` (0 = the node did not run this block, 1 mono, 2 stereo) rides here rather than in the roster: it tracks the signal, so keeping it in the roster re-sent that whole message several times a second. Frames whose `seq` does not match the held roster are dropped. |
| `sldA` | `{seq, id, t, l, s, b}` | Analyzer telemetry for one node — levels `l`, spectrogram bins `s` and bark bands `b` in whole dBFS. Sent separately from `sld` because it is an order of magnitude larger than a level tuple. |
| `sldL` | `{scope, presetId?, id, l}` or `{slot: 1, scope: "output", l}` | Loudness of one node's output, for its DSP status readout, or with `slot: 1` of the app's output after the master volume, for the output meter's readout; each 10 Hz while its `setLoudnessWatch` is held and the UI is visible. `l = [momentaryLufs, shortTermLufs, integratedLufs, integratedSeconds]`: BS.1770 / EBU R128 momentary (400 ms) and short-term (3 s) loudness and integrated loudness gated over everything since the watch began, to 0.1 LU, each `null` until its window has filled, for silence, or (integrated) until a block passes the gates; `integratedSeconds` is how long that has been. The audio thread only copies the watched node's samples aside (`core/src/dsp/LoudnessTap.h`); the measuring runs on the message thread. |
| `sldS` | `{scope, presetId?, id, r, s, o?, b?}` | Spectrum of one node's input, for the EQ curve backdrop, ~30 Hz while a `setSpectrumWatch` is held and the UI is visible. `s` is 128 whole-dB bins log-spaced across `r = [minHz, maxHz, floorDb, ceilingDb]` (20 Hz-20 kHz, -96-0 dB), both ends included, tilted +3 dB/octave about 1 kHz so pink noise reads flat. For a node whose effect has band meters (the Multi-band Compressor and Distortion), `o` is its output's spectrum on the same bins and `b` its bands, low first, each `[lowHz, highHz, gainReductionDb, levelDb, thresholdDb]` (a range end of 0 is open; the reduction is the deepest since the last frame, and for the Distortion how far past its clipper's knee the band was driven; `thresholdDb` is the input level where the band's curve starts to act, and older engines leave it out). Nothing is sent for a node that is not there; the UI clears a spectrum that stops arriving. |
| `spatialPosition` | `{nodes: [{scope, presetId?, nodeId, azimuth, elevation, distance, itdUs, ildDb, rateHz, moving}]}` | Live source position for every 3D Spatial node, ~20 Hz. Purely cosmetic: it keeps the spatial panner's puck in sync with what is being heard, and the widget falls back to the anchor position if it never arrives. Only sent while at least one such node exists. |
| `riffLibraryState` | `{library: {path, riffs}, capture}` | Reply to `getRiffLibrary`: the riff library as it is on disk. The UI applies `library`; capture state reaches it through the live capture messages |
| `riffCaptureArmed` | `{takeId, tempoBpm, timeSigNum, timeSigDen, countInBars, bars, metronomeClickEnabled}` | Reply to `armRiffCapture`: counting in, then waiting for the first note. A stop now drops the take. Nano Q enters its armed state on it; the web UI enters it when it sends the request |
| `riffCaptureStarted` | `{takeId, bars, tempoBpm, timeSigNum, timeSigDen, countInBars, barAlignOffsetSamples?, estimatedSeconds?}` | Recording: at once for `startRiffCapture`, or for an armed take when its first note arrives (`barAlignOffsetSamples` is where the first bar starts) |
| `riffCaptureProgress` | `{capturedSamples, waveformPeaks}` | About every 250 ms of a take being recorded: 256 peaks (0..1) across the whole buffer the take can fill, each message replacing the last |
| `riffCaptureStopped` | `{takeId, bars, capturedSamples, sampleRate, hasAudio, metronomeClickEnabled, waveformPeaks, source?, tempoBpm?, timeSigNum?, timeSigDen?, originalTakeId?, trimStartRatio?, trimEndRatio?}` | A take waits to be trimmed, previewed and saved: captured (no `source`), or `source` `"import"`, `"trim"`, `"editLoad"` (with `originalTakeId`), `"looper"` (a layer exported as a riff) or `"autoRecord"` (all Auto Record holds, for New Riff to open on, with the last performance between `trimStartRatio` and `trimEndRatio`). `waveformPeaks` is 256 peaks over the take, 1,024 for `"autoRecord"` |
| `riffCaptureCanceled` | `{takeId, source?}` | The take was dropped: cancelled, or stopped before its first note. `source: "autoRecord"` answers `discardRiffTake`: the take waiting to be saved is gone |
| `riffSaved` | `{riffId, takeId, path, library, source?}` | `saveRiffTake` wrote the take; `riffLibraryState` follows. `source: "autoRecord"` is Keep and Continue (`saveAutoRecord` or its footswitch), which saves past the pending take: that one is still waiting |
| `autoRecordState` | `{available, enabled, seconds, effectiveSeconds, filledSeconds, performanceSeconds, performanceBars, paused}` | Auto Record: the last minutes of dry guitar, kept in memory. `available` is false in a plugin and with the Riff Library off. `seconds` is the length chosen, `effectiveSeconds` what is allocated (0 when off, less at high sample rates), `filledSeconds` how much there is, `performanceSeconds` how long the last thing played is, and `paused` that it waits in silence for the next note. Sent when it changes, at most once a second, and in answer to `getAutoRecordState` and `setAutoRecord` |
| `riffUpdated` | `{riffId, takeId, library}` | `updateRiff` updated a riff's metadata, timing, and/or non-destructive trim bounds in place; `riffLibraryState` follows |
| `riffExported` | `{mode, path, sampleRate}` | `exportRiffTake` wrote a DI (`"di"`) or rendered (`"rendered"`) 16-bit stereo WAV file |
| `riffExportFailed` | `{mode, message, canceled?}` | `exportRiffTake` failed or was cancelled (`canceled: true` when the user dismissed the save dialog) |
| `toneSharingPackDeleteFailed` | `{message}` | An installed pack's archive could not be deleted. The pack is already gone from the installed list; this only says its files were left behind |
| `toneSharingPresetArchives` | `{requestId, presetId, publicBase64?, privateBase64?, error?}` | Answer to `buildToneSharingPresetArchives`: two base64 preset archives (`preset.json` plus resource files) for publishing one preset. `privateBase64` carries every model and IR file; `publicBase64` names Tone3000 and other remote resources by reference instead. On failure only `error` is set |
| `packImagePicked` | `{requestId, fileName?, mimeType?, base64?, cancelled?, error?}` | Answer to `browsePackImage`: the chosen PNG, JPEG, WebP or GIF as base64, with its MIME type. `cancelled` when the dialog was closed; `error` for another file type, an unreadable file or one over 10 MB |
| `tone3000AudioFilePicked` | `{requestId, path?, fileName?, cancelled}` | Answer to `browseTone3000AudioFile`: the chosen local audio file path and filename for Tone3000 Tone2Vec audio search, or `cancelled: true` when dismissed |
| `previewResourceFailed` | `{nodeId, resourceType, error}` | Emitted when a URL-backed `previewRemoteResource` download fails so the UI can clear its downloading/previewing state |
| `metronomeState` | `{bpm, enabled, volumeDb, pan, clickType, clickTypes, beatPattern, timeSigNum, timeSigDen, grouping, subdivision, subdivisions}` | Metronome state. `beatPattern` is one character per beat — `H` accent, `M` medium, `L` normal, `S` silent — always exactly `timeSigNum` long. `grouping` is `"2+2+3"` for an odd meter, empty otherwise. `clickTypes` and `subdivisions` are the lists the pickers are built from. |
| `metronomeBeat` | `{beatIndex, beatsPerBar, level}` | One per beat while the click runs and the UI is visible, for the beat display. `level` is `accent`/`medium`/`normal`/`silent`. Subdivision ticks are not sent. |
| `layoutSaved` | `{effectType, blendId, lookupKey, layoutId, layout}` | Reply to `saveEffectLayout`: the layout and its index entry are written, and every image it draws on has been copied into its own folder. The designer waits for this (or `layoutSaveFailed`) before it closes |
| `layoutSaveFailed` | `{layoutId, message}` | Reply to `saveEffectLayout` when the layout or the index could not be written. The designer stays open with the work in it and shows `message` |
| `layoutLibraryLoaded` | `{layoutLibrary}` | The layout library: `{byEffectType: {[lookupKey]: [{layoutId, layout, isDefault, isFactory?, filePath}]}, defaults: {[lookupKey]: layoutId}, images: []}`, keyed by effect type or `effectType::blendId`. Sent on `uiReady` and after every layout save, delete or import. `images` is always empty: the list comes with `layoutImagesLoaded` |
| `layoutImagesLoaded` | `{images: [{imageId, fileName, url, version, bytes, width?, height?, renditions?, type?, factory?, license?, credit?}]}` | Reply to `requestLayoutImages`: every image a layout can draw on, served by URL (`layout-images/id/<id>?v=<version>`), never as data. `type` is the category the designer files it under (`knob`, `background`, `switch` or `general`, shown as Misc), absent for an image never filed; `factory` marks one that ships with the app, filed by its folder under `ui/assets/layout-images/<category>/`. `license` and `credit` are what `setLayoutImageCredit` recorded. `version` (a string) changes when the file does. Soundshed Nano Q, in-process with the engine, reads the files themselves (`PluginController::ResolveLayoutImageFile`) and uses the list to know when they changed |
| `layoutImported` | `{layout, importedImages, skippedImages}` | Reply to `importEffectLayout`: unpacked layout JSON with rewritten image ids; validated images have been copied into the target layout's folder and `layoutImagesLoaded` pushed |
| `layoutImportFailed` | `{message}` | Reply to `importEffectLayout` when the user cancelled or the archive was invalid |
| `compositeLibrary` | `{...}` | Composite effect library |
| `compositeDefinitionAdded` | `{...}` | Composite effect added |
| `compositeDefinitionRemoved` | `{...}` | Composite effect removed |
| `compositeEditState` | `{...}` | Composite edit mode state |
| `compositeEditModeExited` | `{}` | Exited composite edit mode |
| `compositePresetList` | `{compositePresets: [{id, name, description, tags, createdAt, modifiedAt, slots: [{slotId, presetId, mix, pan, mute, solo}], mixGainDb}]}` | Saved Multi-Rig presets; sent on request and after every save or delete. Older files' `masterGain`/`limiterEnabled` are ignored |
| `compositePresetSaved` | `{id, name}` | Multi-Rig saved. The UI treats this id as the loaded Multi-Rig (toolbar offers Update/Delete) until the mixer's membership changes |
| `compositePresetLoaded` | `{id, name}` | Multi-Rig applied to the mixer; a full `state` follows |
| `practiceToolFileLoaded` | `{path, title, durationSec, waveformPeaks}` | Practice Tool: backing-track file decoded and ready |
| `practiceToolTransportState` | `{state, positionSec}` | Practice Tool: playback state/position, pushed periodically while loaded |
| `practiceToolPlaybackEnded` | `{}` | Practice Tool: playback reached the end of the file (non-looping) |
| `practiceToolTabLoaded` | `{id, fileName, data}` | Practice Tool tab view: a score file's bytes (base64), just opened or recalled by `id` (its content hash in the document store) |
| `practiceToolTabFailed` | `{id, error}` | Practice Tool tab view: a recalled score `id` is no longer stored |
| `practiceToolStemsState` | `{engineAvailable, modelDownloaded, cachedAvailable, status, progress, stage, error, stems}` | Practice Tool stems: separation status (`"idle"`, `"downloading"`, `"separating"`, `"ready"`, `"error"`) and each stem's `{id, label, gain, muted, solo, waveformPeaks?}`; the peaks come once, when separation is ready |
| `practiceToolSmartMetronomeState` | `{enabled, valid, bpm, effectiveBpm, timeSigNum, timeSigDen, offsetSec, confidence, fromDrums}` | Practice Tool smart metronome: the detected beat grid; `effectiveBpm` follows the playback speed |
| `audioDeviceState` | `{available, error, state}` | Standalone: the whole audio/MIDI device setup, sent after every `audioDevice` request and every device manager change. `error` is the failed request's reason, else `""`. `available: false` (and no `state`) means a plugin format, where the host owns the devices. See [Audio Device](#audio-device) |
| `audioDeviceLevels` | `{input, xruns}` | Standalone: raw device input level in dB (floor −100) and the driver's dropout count (−1 if it cannot count), at 15 Hz while a `watchLevels` lease is held |
| `looperState` | `{available, enabled, state, playing, positionSec, lengthSec, canUndo, canRedo, layerCount, memoryMb, tempoLocked, click, clickBar, settings, projectId, projectTitle, dirty, recoverable, addingRiffs, bars?, barIndex?, tempoBpm?, countInBeatsLeft?, armWaitingSec?, recordedSec?, notice?}` | The looper (standalone). `state` is `empty`, `countIn`, `armed`, `recording`, `playing`, `overdubArmed`, `overdubbing` or `stopped`. `bars`, `barIndex` and `tempoBpm` come with a Bars loop, `countInBeatsLeft` while counting in, `armWaitingSec` while armed. `click` is the metronome's on/off, which is the loop's click, and `clickBar` where in the metronome's bar the loop starts (0..1). `settings` is the `setLooper` fields as stored. `projectId` and `projectTitle` name the looper project the loop was saved as or loaded from (empty for an unsaved loop), `dirty` says it has changed since, and `recoverable` that the last session ended with an unsaved loop. `notice` explains something once: a refused press (`disabled`, `noCapture`, `tooLong`, `noSpare`, `noLayerFree`, `noTempo`, `tooShort`, `memory`) or a project outcome (`nothingToSave`, `saveFailed`, `loadFailed`, `exported`, `exportFailed`, `projectExported`, `layersExported`, `projectExportFailed`, `nothingToExport`). `addingRiffs` is `[{takeId, progress}]` for the riffs on their way in as layers (`addRiffAsLooperLayer`), rendered one at a time. Sent on every change, and about 15 times a second while the loop runs or a take records |
| `looperLayers` | `{layers: [{id, title, order, recording, firstLayer, span: {startSec, lengthSec}, level, balance, muted, solo, diChannels, tone: {presetId, presetName, sceneId}, toneChanged, wetSource, canRevert, riffId, retone?: {progress}}]}` | The loop's layers, newest first, the one recording included. `toneChanged` is set when the preset or scene changed during the take. `wetSource` is `live` (as played) or `reamp` (rendered later, `tone` naming what through); `canRevert` says the recorded tone can come back; `retone.progress` (0..1, in steps of 0.05) while a re-tone renders; `riffId` names the riff take a layer came from. Sent when anything in it changes |
| `looperProjects` | `{projects: [{id, title, modified, lengthSec, layerCount, tempoBpm?, bars?}], recoverable, currentId}` | The looper projects in the riff library (the `looper-projects` index, newest first), on `getLooperProjects` and after a save, rename or delete |
| `looperProjectSaved` | `{projectId, title}` | A `saveLooperProject` finished; `looperProjects` follows |
| `looperWaveforms` | `{layers: {id: {peaksL[256], peaksR[256]}}, generation, live?: {layerId, bucketSamples, recordedSamples, peaks[256]}}` | Wet-sound peaks across the loop for each layer once it is finished (sent once per layer, again after `getLooperState`), and `live` peaks of the take being recorded about four times a second |

### UI → Engine Messages

| Type | Payload | Description |
|------|---------|-------------|
| `uiReady` | `{}` | WebView loaded and ready |
| `requestState` | `{}` | Request full state sync |
| `requestLayoutImages` | `{}` | Answered by `layoutImagesLoaded`. Both UIs ask the first time a custom layout draws, and again after the library reloads |
| `setLayoutImageCategory` | `{imageId, category}` | File a user image under `knob`, `background`, `switch` or `general` in the designer's image lists (dragged onto a category tab); kept in `layouts/indexes/image-categories.json`. Factory images keep their folder's category. No reply: the next `layoutImagesLoaded` lists it as `type` |
| `setLayoutImageCredit` | `{imageId, license, credit}` | Record a user image's licence (`CC0-1.0`, `CC-BY-4.0`, `CC-BY-SA-4.0`, `CC-BY-ND-4.0`, `CC-BY-NC-4.0`, `CC-BY-NC-SA-4.0`, `CC-BY-NC-ND-4.0`, `own` or `other`) and credit line (at most 300 bytes, one line) in `layouts/indexes/image-credits.json`; both empty forgets them. `saveLayoutImage` takes the same two fields from an imported archive. No reply |
| `importEffectLayout` | `{layoutId, effectType, blendId?}` | Open a file dialog to import a `.sgfxlayout.zip` archive into `layoutId`, unpacking its validated images into that layout's folder; answered by `layoutImported` or `layoutImportFailed` |
| `requestResourceLibrary` | `{}` | Send `resourceLibrary` now, even if this page has the current revision, with every `fileMissing`, `fileSizeBytes`, `inAppData`, `inUse`/`usedBy` and `storage` re-computed. Sent when Tones → Models & IRs is opened, and after a delete or a clean-up, which do not push the list themselves |
| `batchUpdateLibraryResources` | `{updates?: [{resourceType, resourceId, name?, category?, tags?, addTags?, removeTags?}], renameTag?: {from, to}, deleteTag?, syncLocalIndex?}` | Atomically apply per-item edits or a library-wide tag rename/merge/delete across non-built-in `ResourceLibrary` entries, optionally syncing updated tags to matching `LocalResourceIndex` entries by content hash or path, then broadcast one `resourceLibrary` update |
| `queryLocalIndex` | `{requestId?, scope?: "subfolders" \| "all", folderPath?, query?, resourceType?, status?: "present" \| "missing" \| "offline" \| "", duplicatesOnly?, tags?: [...], library?: "in" \| "notIn" \| "", favorites?, contentHash?, sort?: "name" \| "modified" \| "size", sortDescending?, offset?, limit?}` | Recursive or global search/health query against `LocalResourceIndex` (`local-index.db`); answered by `localIndexResults`. Every filter, the sort and the count apply to all matches in the index before the page (`offset`, default 0; `limit`, default 500, 1 to 2000) is cut, so the UI never filters or sorts a page itself. `library` keeps files that are (`"in"`) or are not (`"notIn"`) in the resource library, decided as `alreadyInLibrary` is; `favorites` keeps files whose library entry is in `resources.favorites`. `sort` defaults to `"name"`; `sortDescending` defaults to false for name and true for modified and size, and files with equal keys stay in name order. `contentHash` (a content hash or an `idx:` entry id) lists that one file's copies instead: a row for each location, present, offline or missing, with its own path, size and status |
| `updateLocalIndexEntry` | `{entryId?, contentHash?, filePath?, resourceType?, name?, category?, tags?}` | Update display name, category, and tags directly on a `LocalResourceIndex` entry (hashing/upserting on demand if not yet indexed) without forcing a `ResourceLibrary` import; syncs matching `ResourceLibrary` entries if present |
| `batchUpdateLocalIndexEntries` | `{updates?: [{entryId?, filePath?, resourceType?, addTags?, removeTags?}], renameTag?: {from, to}, deleteTag?, syncResourceLibrary?}` | Batch add/remove/rename/delete tags across `LocalResourceIndex` entries, optionally syncing matching `ResourceLibrary` entries |
| `removeMissingLocalIndexEntries` | `{}` | Prune all missing locations/entries from `LocalResourceIndex` without touching files on disk; answered by updated `localIndexStatus` (with `removedMissing`) |
| `getLocalIndexStatus` | `{}` | Request `localIndexStatus` |
| `reindexLocalFolders` | `{roots?: [{id, path}]}` | Scan these folders (without `roots`, the `resources.folderBrowser.roots` setting's) into `LocalResourceIndex`, pruning folders no longer listed; the pass is reported by `localIndexStatus`. Standalone only: the plugin just answers with a `localIndexStatus` whose `maintenanceAvailable` is false |
| `removeLocalIndexEntry` | `{entryId}` | Remove one entry from `LocalResourceIndex`, leaving the file on disk; answered by `localIndexStatus` |
| `saveLocalIndexExternalMetadata` | `{contentHash, metadata}` | Store metadata found for a file (the Folder tab's Tone3000 match) on the `LocalResourceIndex` entry with that content hash. Not answered |
| `revealFileInFolder` | `{path}` | Reveal a local file or folder in the OS file manager (Explorer `/select`, macOS `open -R`, Linux `xdg-open`) |
| `openDataFolder` | `{}` | Open Soundshed's settings folder (created if missing) in the OS file manager, as `revealFileInFolder` does |
| `looperCommand` | `{command}` | The looper's transport: `recPlayDub` (record, then play, then overdub), `record`, `play`, `overdub`, `stop`, `undo`, `redo`, `clear` (`undo` brings a cleared loop back, stopped, until something new is recorded or opened). Applied at the start of the engine's next block. A Bars take started with the metronome off counts in on the riff guidance click |
| `setLooper` | `{enabled?, maxSeconds?, memoryBudgetMb?, level?, start?, length?, bars?, countInBars?, clickWhileRecording?, afterRecord?, armThresholdDb?, alignOffsetMs?}` | Looper settings, kept in the app settings under `looper`. `start` is `press` or `armed`, `length` `free` or `bars`, `afterRecord` `play` or `overdub`; `maxSeconds` snaps to 30, 60, 120 or 300 |
| `setLooperLayer` | `{layerId, level?, balance?, muted?, solo?, title?}` | One layer's mix (ramped over 10 ms) or its name |
| `removeLooperLayer` | `{layerId}` | Remove any layer, as an undoable step |
| `saveLooperProject` | `{projectId?, title?}` | Save the loop as a looper project under `<riff library>/loops/<projectId>/`: the loaded project when no id is given (renamed when `title` differs), else a new one. 32-bit float WAVs per layer (DI over the span, wet over the span and tail) and `project.json`; see docs/data-models.md |
| `loadLooperProject` | `{projectId}` | Replace the loop with a saved project, Stopped, resampled when it was saved at another rate. A Bars project sets and locks the metronome's tempo and meter |
| `renameLooperProject` | `{projectId, title}` | Rename a saved project |
| `deleteLooperProject` | `{projectId}` | Delete a saved project's folder and index entry |
| `getLooperProjects` | `{}` | Send `looperProjects` |
| `recoverLooperSession` | `{}` | Load the session the last run left (`loops/.recover/`) as an unsaved loop, then forget it |
| `dismissLooperRecovery` | `{}` | Forget the last run's session |
| `retoneLooperLayer` | `{layerIds: [...] \| "all", presetId?, sceneId?, revert?}` | Render the layers' DI offline through a preset (the active preset and scene when none are named) with the global chains in force, twice round the loop, and swap the result in with an 8 ms crossfade while the loop plays; the recorded tone is kept. `revert` puts the recorded tone back. Refused (`notice: retoneFailed`, the reason in `noticeDetail`) for a preset with third-party plugins or missing resources |
| `addRiffAsLooperLayer` | `{takeId}` | A riff take as a new, undoable layer, its DI fitted to the loop (padded or cut) and rendered through the current rig; with no loop, the take becomes the loop. `looperState.addingRiffs` has it until it lands. `notice: disabled` when the looper is off |
| `exportLooperLayer` | `{layerId, as: "riff" \| "wetWav"}` | A layer's DI as a riff take (16-bit stereo, a mono DI on both sides), arriving as `riffCaptureStopped` with `source: "looper"` to be saved from the riff library; or its wet sound across the loop to a 32-bit float WAV the user picks |
| `exportLooperProject` | `{as: "mix" \| "stems", repeats?}` | The loop as it plays now, saved or not, as 32-bit float stereo WAVs at the engine's rate. `mix` is one file the user names: the audible layers at their level and balance and the loop's level, and the metronome while it is on, `repeats` (1 to 16) times round. `stems` is every layer at its level and balance, muted or not, numbered in the order they were played, then the metronome while it is on, in a new folder where the user picks. Unfinished takes are left out. Answered by `looperState.notice` (`projectExported`, `layersExported`, `projectExportFailed`, `nothingToExport`) |
| `getLooperState` | `{}` | Send `looperState`, `looperLayers` and every layer's waveform again on the next idle tick |
| `setParameter` | `{name, value}` | Set one global FX value by flat name; alias for `setGlobalChainParam` |
| `loadPreset` | `{presetId, sceneId?}` or `{preset, presetId?, sceneId?}` | Load a preset, on `sceneId` when it has a scene of that id (else its first). By id alone the engine reads the stored preset (user store, factory file or factory archive; an unknown id is refused with an `error`) and a load discards unsaved edits, even of the preset already playing. With a body, the body is loaded: for a preset the engine does not store (shared, tone-sharing, a new unsaved one), and for chain undo putting back an earlier graph of the preset being edited, which keeps its unsaved state. Answered by `presetLoaded` |
| `previewPreset` | `{preset, presetId, resources?: [{resourceType, resourceId, name, data}], blends?: [blend definition]}` | Audition a shared tone without installing it. `resources` are the `nam`/`ir` files (base64) the library lacks, under the id the preset's nodes name them by: the archive's own, and Tone3000 models the UI fetched. The engine writes them to a temp folder of this preview's own (`<settings>/temp/tone-preview/`, replaced by the next preview), points those nodes at them by file path, clears any other file path the preset carries, and loads it as `loadPreset` with a body. `blends` are the archive's blend definitions under their own ids: each blend node naming one is filled in from it and stops naming it, so it plays without the blend joining the blend library; a node naming any other blend plays the library's. Nothing reaches the library or the store. Answered by `presetLoaded`. Neither Tones panel sends it now (they send `previewPresetArchive`, which ends here); kept for a UI that has the preset in hand |
| `previewPresetArchive` | `{requestId?, itemId?, presetId?, title?, data, fetchedResources?: [{resourceType, resourceId, name, data}]}` | Audition a downloaded tone sharing archive without installing it: `data` is the download, base64, read as `installPresetArchives` reads one, and nothing is written. Its last preset is heard (named `title` when it is the only one), under `presetId` (default `preview-<itemId>`), without the sharer's global chain or trims. The archive's own models and IRs play from the library where it holds the same bytes (by content hash), else they are staged as for `previewPreset`; a model it names rather than carries plays the library's copy (matched as an install matches it), else the one the UI fetched for it in `fetchedResources` (under the reference's id; both UIs fetch only Tone3000 models, by their tone and model ids), else none. Its blends play as `previewPreset`'s. Answered by `presetArchivePreviewed` (after `presetLoaded`) or `presetArchivePreviewFailed`. Both UIs' Tones panels preview through it |
| `newPreset` | `{configuration?: "empty" \| "basic"}` | Make and load a new, unsaved preset with a new `user-` id, named "New Preset" in category User. The New button opens a flyout: Empty Preset connects input straight to output; Basic Signal Chain uses the existing template (input, bypassed gate and Neural FX, Neural Amp, bypassed IR cab, output). Omitting `configuration` preserves the basic template for older clients; unknown values are refused with an `error`. Answered by `presetLoaded` with `created: true` |
| `selectScene` | `{sceneId}` | Switch the active preset's scene, as a footswitch does (the outgoing scene's hosted-plugin state is banked first); answered by `presetLoaded`, an unknown scene by an `error`. When the preset shares a multi-preset mix, only its own slot is rebuilt and the other presets keep playing |
| `addScene` | `{fromSceneId?, title?}` | Add a scene to the active preset: a copy of `fromSceneId` (the playing scene when omitted), id `scene-N` with N counting up from the scene count plus one until the id is free, titled `title` or "Scene <count+1>". It becomes the active scene; answered by `presetLoaded` |
| `renameScene` | `{sceneId, title}` | Rename a scene; the title is trimmed, and an empty one becomes "Scene". Answered by `presetLoaded` |
| `moveScene` | `{sceneId, toIndex}` | Move a scene to `toIndex` in the preset's scene list (clamped to the list; an unknown scene or a missing index changes nothing). Only the order changes: the playing scene stays selected and nothing is rebuilt, though a footswitch or mapped scene number now reaches the scene at its new position. Answered by `presetLoaded` |
| `removeScene` | `{sceneId}` | Remove a scene. The last one is refused with an `error`. If it was playing, the scene now in its place (else the new last one) becomes active and is applied, rebuilding only the preset's own slot when it shares a multi-preset mix, as `selectScene` does. Answered by `presetLoaded` |
| `setPresetFavorite` | `{presetId, favorite}` | Mark or unmark one preset as a favourite, leaving the rest of the list alone; answered by `presetFavorites` |
| `setPresetRating` | `{presetId, rating}` | Rate one preset 1-5 (clamped); `0` clears its rating. Answered by `presetRatings` |
| `createPresetFolder` | `{name, parentId?}` | A new preset folder, at the top or inside `parentId`; the engine makes its id and shows it (`activeFolderId`); answered by `presetFolders` |
| `renamePresetFolder` | `{folderId, name}` | Rename a preset folder; answered by `presetFolders` |
| `movePresetFolder` | `{folderId, parentId}` | Put a folder inside another, or at the top level with an empty `parentId`; never inside itself or its own subfolder; answered by `presetFolders` |
| `deletePresetFolder` | `{folderId}` | Delete a folder and its subfolders (their presets stay in the library) and show All; answered by `presetFolders` |
| `movePresetToFolder` | `{presetId, folderId}` | Put a preset in one folder (out of any other), or out of all with `__all__` or an empty id; answered by `presetFolders` |
| `selectPresetFolder` | `{folderId}` | The folder the preset list shows: a real one, or `__all__`, `__favorites__`, `__recents__`; answered by `presetFolders` |
| `createSetlist` | `{name, bank?, id?}` | A new setlist (a bank number is one setlist's at most), made active with its cursor at the first slot; `id` names it if free. Answered by `setlists` and `setlistCursorChanged` |
| `updateSetlist` | `{setlistId?, name?, bank?}` | Rename a setlist or change its bank (`null` for none); the active one without `setlistId`. Answered by `setlists` and `setlistCursorChanged` |
| `deleteSetlist` | `{setlistId?}` | Delete a setlist; the next (else the previous) becomes active. Answered by `setlists` and `setlistCursorChanged` |
| `addSetlistSlot` | `{setlistId?, presetId}` | Add a preset at the end of a setlist (the active one without `setlistId`). Answered by `setlists` and `setlistCursorChanged` |
| `setSetlistSlot` | `{setlistId?, index, presetId}` | Put a preset in a slot (a pad), padding with empty slots; an empty `presetId` clears it. Answered by `setlists` and `setlistCursorChanged` |
| `moveSetlistSlot` | `{setlistId?, fromIndex, toIndex}` | Move a slot; the cursor stays on the slot it was on. Answered by `setlists` and `setlistCursorChanged` |
| `swapSetlistSlots` | `{setlistId?, fromIndex, toIndex}` | Two slots (pads) trade presets; either may be empty or past the end, not both. The cursor goes with its preset. Answered by `setlists` and `setlistCursorChanged` |
| `removeSetlistSlot` | `{setlistId?, index}` | Remove a slot, keeping the cursor on its slot (or in range). Answered by `setlists` and `setlistCursorChanged` |
| `getPresetRecents` | `{}` | Request `presetRecents` |
| `selectSetlist` | `{setlistId}` | Make a setlist the active one with its cursor on the first slot, as a bank select does, and store it; nothing is loaded. An unknown or already-active setlist is ignored. Answered by `setlistCursorChanged`. Edits to the setlists themselves still go whole with `setSetlists` |
| `setResourceFavorite` | `{resourceId, favorite}` | Add or remove one id in the `resources.favorites` app setting; answered by `appSettingChanged` |
| `setOutputMuted` | `{muted}` | Mute or unmute the output. The mixer applies it after the output gain, so an output level change or a chain rebuild leaves it alone. Not saved: it is reported as `outputMuted` in `state`, and answered by `outputMutedChanged` |
| `uiSettingsChanged` | `{patch}` | A JSON merge patch of what the player changed (a `null` removes a key) in the UI settings: `zoom`, `bounds`, `signalPathHeight`, `signalPathWrap`, `signalPathWrapCompact`, `controlBarCollapsed`, `signalPathCollapsed`, `layoutDesignerCollapsedGroups`, `fxFavorites`, `fxRecents`, `presetRecents`. The engine keeps them, with the app settings (with the project in a plugin), and every UI reads and writes the same keys: a UI has no entry of its own, and never sends back values it did not change |
| `uiViewStateChanged` | `{patch}` | A JSON merge patch of which panels and tabs are showing (`UiViewState` in `types.ts`), saved with the host state and shared by every UI as `uiSettingsChanged` is |
| `savePreset` | `{name, category?, description?, tags?, folderId?, designedPeakInputDbfs?, presetId?, saveMode?, preset?, sourcePresetId?, requireNewPresetId?, sceneId?, includeGlobalSignalChain?, globalSignalChain?}` | Save a preset to disk. `tags` replaces the preset's tags, `folderId` files it in that folder, and `designedPeakInputDbfs` sets the input peak it was designed at (the save dialog's Apply Current); without them it keeps its own. Without `saveMode`, or with `overwrite`, `save-as` or `save-new`, the working copy (or `preset`, when given) is saved under `presetId` (minted when absent; `save-as` or `requireNewPresetId` mints one when it equals `sourcePresetId`), hosted-plugin state is captured, and the saved preset becomes the active one, re-keying the playing slot to its id: answered by `presetSaved`. With `saveMode` `import` (a preset archive, a pack, the Tone Builder) the `preset` it must carry is stored under `presetId` and nothing about the preset playing changes: answered by `presetImported`. A `preset` that cannot be read, or an `import` without one, is refused with an `error` |
| `updatePresetDetails` | `{presetId, name, description, tags, folderId?}` | Change a stored user preset's name, description, tags and (with `folderId`) folder, and nothing else: its sound is written back as it is on disk, whatever is unsaved in the working copy. Answered by `presetDetailsUpdated` then `presetList`; a preset that is not the user's, or an empty name, is refused with an `error` |
| `loadModel` | `{filePath}` | Load NAM model by path |
| `loadIR` | `{filePath}` | Load IR cab by path |
| `browseModel` | `{}`, or `{ importOnly: true }` | Open model file browser; with `importOnly`, add the picked `.nam` or `.wav` to the library without loading it |
| `browseIR` | `{}` | Open IR file browser |
| `addSignalPathNode` | `{node, afterNodeId}` | Add effect to graph |
| `deleteSignalPathNode` | `{nodeId}` | Remove effect from graph |
| `replaceSignalPathNode` | `{nodeId, newNode}` | Replace effect in graph |
| `setSplitBranchCount` | `{splitterId, count}` | Give a split 2 to 4 parallel branches. A new branch is empty, from the splitter straight to a free input of the mixer the branches join at; only empty branches are removed (the last first), so effects are never deleted. The mixer input a branch leaves or takes has its `level_N`/`pan_N`/`delay_N`/`mute_N` cleared. The count is the splitter's outgoing edges, not a stored param. Answered by `state`; refused with an error toast |
| `reorderSignalPathNode` | `{nodeId, newIndex}` | Reorder effect in graph |
| `updateSignalPathNodeParam` | `{nodeId, paramId, value}` | Update effect parameter |
| `updateSignalPathNodeBypass` | `{nodeId, bypassed}` | Bypass/enable effect |
| `renameSignalPathNode` | `{nodeId, title}` | Give a node a name of the user's own, stored as the node's `title` in every scene. The title is trimmed and capped at 128 bytes; an empty one hands the node back its automatic name. Answered by `state` |
| `setSignalPathNodeChannelMode` | `{nodeId, channelMode}` | How a node takes a stereo input, stored as the node's `channelMode` in every scene: `""` follows the input; `mono`, `monoLeft` or `monoRight` fold a stereo input (summed, or one side), run the node mono and put out mono. Rebuilds the chain, since layout is resolved when a chain is built. Answered by `state` |
| `updateNodeResource` | `{nodeId, resource}` | Change node resource |
| `browseNodeResource` | `{nodeId}` | Browse for node resource |
| `addActivePreset` | `{presetId}` | Add preset to multi-mixer |
| `removeActivePreset` | `{presetId}` | Remove preset from mixer |
| `focusMixerPreset` | `{presetId}` | Make that mixer slot the one the editor shows and edits. The slot losing focus keeps its working copy, unsaved edits included, as what a switch back reloads and a host save stores. An edit to the focused slot's chain rebuilds only that slot; the others keep playing |
| `setPresetMix` | `{presetId, mix}` | Set mixer preset level |
| `setPresetPan` | `{presetId, pan}` | Set mixer preset pan |
| `setPresetMute` | `{presetId, mute}` | Mute mixer preset |
| `setPresetSolo` | `{presetId, solo}` | Solo mixer preset |
| `setPresetInputSource` | `{presetId, inputSource: "all" \| "input1" \| "input2"}` | Choose which input a mixer slot plays: both, or input 1 or 2 alone (dual mono). `value` is accepted in place of `inputSource`, as are `left`/`right` and `1`/`2`. Not answered |
| `setMixGain` | `{gainDb}` | The Multi-Rig's own level in dB, applied to the summed preset mix ahead of the global post-chain and output stage. Independent of `output.gain`; reported back as `mixer.mixGainDb`, saved with a Multi-Rig, and reset to 0 dB when a single preset is loaded |
| `saveCompositePreset` | `{name, description?, tags?, id?}` | Save the current mixer (slots, levels, mix gain) as a Multi-Rig preset; with `id`, update that one in place |
| `loadCompositePreset` | `{id}` | Replace the mixer with a saved Multi-Rig's slots, levels and mix gain. The instance's output gain is left alone, as with any preset load |
| `getCompositePresetList` | `{}` | Request `compositePresetList` |
| `removeCompositePreset` | `{id}` | Delete a saved Multi-Rig preset |
| `newComposite` | `{name?, category?}` | Start a new composite effect: the active chain becomes an empty draft (input wired to output) in composite edit mode, and the preset it replaced is kept for `cancelCompositeEdit`. A `state` follows |
| `openCompositeForEdit` | `{compositeId}` | Load a saved composite effect's inner graph as the active chain in composite edit mode. A `state` follows; an unknown id sends an `error` |
| `cloneComposite` | `{compositeId}` | As `openCompositeForEdit`, on a copy with a new id and " (Copy)" added to its name. Nothing is saved until `saveActiveAsComposite` |
| `updateActiveCompositeSpec` | `{effectCategory?, name?, description?, author?, tags?, exposedParams?, exposedResources?}` | Edit the composite being edited: its details and the parameters and resources it exposes. Fields left out are unchanged. A preset-scoped `state` follows |
| `saveActiveAsComposite` | `{saveAsNew?, id?, name?, effectCategory?, description?, author?, tags?, exposedParams?, exposedResources?}` | Save the active chain as a composite effect definition in `composites/user`, as a new one when `saveAsNew` is set or the chain is not a composite yet (`category` is read when `effectCategory` is absent). Answered by `compositeDefinitionAdded`, the effect catalog and `state`; a failure sends an `error` |
| `cancelCompositeEdit` | `{}` | Leave composite edit mode without saving, restoring the preset open before it (or a new default preset). A `state` follows |
| `setInputMode` | `{mode?, monoMode?, inputChannel?, dualMono?}` | Choose what the chains are fed. `mode` is `mono1`, `mono2`, `monoSum` (mono from input 1, input 2, or both summed), `stereo` or `dualMono`; the older `monoMode` + `inputChannel` (0, 1, or 2 for summed) + `dualMono` still work. In a DAW the track's bus decides mono or stereo and only `dualMono` takes effect. An empty payload just asks for the state. Locked against the audio thread. Replies `inputModeChanged`: `{mode, monoMode, inputChannel, dualMono, effectiveMode, hostControlled, inputChannels, outputChannels, dualMonoShared}`, where `effectiveMode` (`mono`, `stereo`, `dualMono`) is what is in force after the bus, the device's channel counts and the fallbacks (one input is mono; dual mono on one output is the inputs summed). `dualMonoShared` counts the effects still hearing both sides in dual mono: hosted plugins, which cannot be doubled up. Also sent when a device or bus change moves the channel counts |
| `setAmpCabState` | `{...}` | Set amp/cab enable state |
| `setMetronome` | `{bpm?, enabled?, volumeDb?, pan?, clickType?, clickConfig?, beatPattern?, timeSigNum?, timeSigDen?, grouping?, subdivision?}` | Update metronome settings. The engine normalises before storing: a grouping that does not add up to the bar is dropped, and a meter change re-seeds `beatPattern` unless the same message carries one. |
| `tuner` | `{action}` | Start/stop/configure tuner. `action: "listen"` with `{enabled, chroma?}` is the Scale Guide's LISTEN: readings without turning the tuner on, so a muting tuner setting never silences the player, and with `chroma` a chroma vector in each `tunerUpdate`: all zero while the guitar is silent, left out while its sound fades into the noise. Not acknowledged |
| `scaleGuide` | `{action, request?, requestId?}` | The Scale Guide (docs/plans/scale-guide.md). `action: "catalog"` answers `scaleGuideCatalog`. `action: "play"` sounds `request`'s chosen position through the preset: `previewStarted` with id `scale-guide`, then `scaleGuidePlayback`, then `previewComplete` or `previewStopped`. `action: "playScale"` does the same for a one-octave example of `request`'s scale, from its first position when `position` is 0, and `action: "playChord"` with `frets` (one per string, -1 unplayed) strums that shape on `request`'s strings. `action: "playNote"` with `midi` sounds one note with no reports, and `action: "stop"` ends any of them. `action: "view"` (the default) answers `scaleGuideView` for `request`: `{mode: "scale"\|"chord"\|"arpeggio", key 0-11, scale, chord, progression?, progressionChords?: ["I", "bVII", …], step?, tuning, strings?, instrument? (for `tuning: "custom"`), frets?, capo?, position?, notesPerString?, allowInversions?, previousFrets?, arpeggioStyle?: "sweep"\|"two"\|"box", arpeggioStrings?}`; anything missing or bad keeps its default. The engine keeps no state for it: the UI saves its choices in the `scaleGuide.view` app setting |
| `gateLearn` | `{action, scope, nodeId, presetId?}` | Noise gate or Multi-band Gate Learn. `action: "start"` listens to the gate's detector for about 2 s with the strings muted and answers with `gateLearnStatus`. `scope` is `global` (the global gate, `nodeId` `global_gate`) or `preset` (a node in the preset with mixer id `presetId`, else the active one). The chains are held awake while it listens. `action: "cancel"` stops the listen in progress. The engine never sets the threshold itself |
| `runSignalPathTest` | `{}` | Run signal path diagnostic |
| `previewDemoAudio` | `{clipId, repeat?}` or `{audio, region?}` | Play audio into the input as a demo. By `clipId` the engine reads the clip from `ui/demo/clips.json` itself (the ids the full `state` lists as `demoClips`; an unknown one is refused with an `error`), and with `repeat` it loops the whole clip in place until stopped, so no `previewComplete` comes between passes. `audio` is the older form: the file's bytes as base64 `{id, title, data, contentType}` |
| `renderDemoAudio` | `{clipId? , takeId?, audio?, title?, suggestedName?, renderSampleRate?}` | Render a demo clip (`clipId`, read by the engine), a riff take (`takeId`) or sent audio (`audio`, the older form) to a WAV file using the current preset. `renderSampleRate` accepts `44100`, `48000`, `88200`, `96000`, `176400`, or `192000`; omit or pass `0` for the current device rate. The save-dialog filename appends the resolved rounded kHz rate before `.wav`. |
| `stopDemoAudio` | `{}` | Stop demo audio playback |
| `setLoudnessWatch` | `{scope, nodeId, presetId?}` or `{}`; `{slot: 1, scope: "output"}` or `{slot: 1}` | Start, move or renew the loudness tap on one node's output, addressed as for `setSpectrumWatch`, with the same 5 s lease renewed every 2 s while a DSP status readout shows a loudness figure; `{}` stops it. Moving it to another node restarts the measurement, integrated value included; renewing it does not. `slot: 1` is a second, independent watch on the app's output (`MultiPresetMixer::ReadOutputLoudness`), held by the output meter's readout; `{slot: 1}` stops it. See `core/ui/ts/nodeLoudness.ts`. |
| `setSpectrumWatch` | `{scope, nodeId, presetId?}` or `{}` | Start, move or renew the spectrum tap on one node's input (`scope` is `pre`, `post` or `preset`; a preset node without `presetId` is looked up in the active preset). The watch lapses 5 s after the last renewal, so the UI re-sends it every 2 s while an EQ curve is on screen; `{}` stops it. See `core/ui/ts/eqSpectrum.ts`. |
| `getEffectResponse` | `{requestId, effectType, params, points?, bands?}` | Ask for an effect's response curve with these parameters (`points` 2-1024, default 160); answered by `effectResponse`. Built from a fresh instance at 48 kHz rather than the running node, so it needs no DSP lock and works for a node in no running graph. With `bands`, an EQ also reports each band's own curve. Every EQ, cabinet and pickup plot in the UI draws from this; the UI keeps no copy of the filter designs. See `core/ui/ts/effectResponse.ts`. |
| `exportEffectAsIr` | `{requestId, effectType, params, name?}` | Render the effect with these parameters as a 48 kHz 16-bit IR (mono unless its two sides differ) into the IR library. Answered by `resourceImported` or `resourceImportFailed` carrying the `requestId`. A name the library already has gets a number added, so an earlier export is never overwritten. |
| `matchSimpleCabToIr` | `{requestId, resourceId}` | Find the Simple Cabinet settings closest in shape to library IR `resourceId`; answered by `simpleCabIrMatch`. |
| `analyzeIrAlignment` | `{requestId, irA?, irB?}` | Find where an IR Cabinet node's IR B lines up with its IR A; answered by `irAlignment`. Send only the slot that has an IR to get that IR's waveform alone, for its response. `irA` and `irB` are the node's resource refs as it holds them, resolved the way the node's own are (library entry, else file path). Read from the files, not the running node, so it needs no DSP lock. See `core/ui/ts/irAlignment.ts`. |
| `getIrAlignmentResponse` | `{requestId, irA?, irB?, params, offsetMs?, points?}` | The IR Cabinet's two IRs summed, as its Alignment section draws them (one IR alone, given only that slot); answered by `irAlignmentResponse`. `params` are the node's; the engine applies them to a fresh IR Cabinet and takes its slot gains, Auto Gain Comp, Mic Position, Low Cut, High Cut and Air from it (`IRCabEffect::DescribeSlotSum`), so the curve cannot drift from what the cab plays. `offsetMs` overrides `params.slotBOffset`; `points` defaults to 160. The IRs' samples and spectra, and each pair's likeness for Auto Gain Comp, are cached by file, so a drag re-reads nothing. Speaker Drive, Quality truncation, L/R Split and pan are left out. The web UI asks on every offset or parameter change, one request in flight with the newest folded in (`core/ui/ts/irAlignment.ts`). |
| `measurePresetLevel` | `{requestId, preset?, presetId?, sceneId?, clipId?, maxSeconds?}` | Measure how loud a preset plays a demo clip; answered by `presetLevelMeasured` or `presetLevelMeasureFailed`. Send the preset whole (`preset`, as saved) or by `presetId` (stored, factory, or the active preset unsaved). `sceneId` picks a scene (default: its first); `clipId` a clip from `ui/demo/clips.json` (default `di-riff-03`, the demo DI); `maxSeconds` measures only the start. The engine builds the preset into a graph of its own, as a mixer slot would be, and renders it offline on a worker thread at the device rate (48 kHz without one): the live mixer, the active preset and the DSP lock are untouched, so the player plays on. It measures the preset as a lone rig is heard in the mix (the centred pan law, about -3 dB, is in the levels; the global chain, master and input levelling are not), with NAM nodes at the reference 12 dBu interface calibration. One render runs at a time and a few may wait. See `core/src/controller/PresetLevelMeter.h` and `core/ui/ts/presetLevel.ts` (`requestPresetLevel`). |
| `getEffectPresets` | `{}` | Request `effectPresets` |
| `saveEffectPreset` | `{effectType, name, nodeId?, parameters?}` | Save a user preset for an effect type (a name already saved is overwritten, keeping its id). With `nodeId`, the engine snapshots its own copy of that node in the chain being edited: parameters (not the injected NAM calibration), every resource slot, and config bar transient keys, with a hosted plugin's live state read from the running plugin. Without it, or when the node is not found, `parameters` is saved alone. Answered by `effectPresets` |
| `applyEffectPreset` | `{nodeId, effectType, presetId}` | Load user preset `presetId` of `effectType` into a node of that type, or a factory archive's (`factoryByEffectType` in `effectPresets`) when no user preset has that id; an unknown id reports `Effect preset not found`. Parameters are applied in the order the effect declares them, leaving out keys it no longer declares. When the entry carries resources or config that differ from the node's, they replace them and the chain is rebuilt, as choosing a model does; otherwise the parameters are set on the running chain with no rebuild. The node comes back in `state` |
| `deleteEffectPreset` | `{effectType, presetId}` | Delete a user effect preset; answered by `effectPresets` |
| `armRiffCapture` | `{tempoBpm, timeSigNum, timeSigDen, bars, countInBars, metronomeClickEnabled, patternType, patternId?, beatPattern?}` | Count in, then record from the first note heard, up to `bars` (both UIs send 64, which sets the live waveform's scale). Answered by `riffCaptureArmed`, then `riffCaptureStarted`, `riffCaptureProgress` and `riffCaptureStopped` |
| `stopRiffCapture` | `{canceled}` | End the take, keeping what was played (`riffCaptureStopped`), or drop it (`riffCaptureCanceled`): an armed take with no note yet is always dropped |
| `browseRiffImportFile` | `{tempoBpm, timeSigNum, timeSigDen}` | Nano Q's Import Audio: the host's file browser for a WAV, AIFF or MP3, then imported as a dropped file is (`importRiffWav`): it becomes the pending take, answered by `riffCaptureStopped` with `source: "import"` |
| `trimCapturedRiff` | `{startRatio, endRatio}` | Crop the pending take to the markers; answered by `riffCaptureStopped` with `source: "trim"` |
| `saveRiffTake` | `{riffId?, title, categories, tags, notes, favorite, tempoBpm?, timeSigNum?, timeSigDen?, bars?, presetId?, trimStartRatio?, trimEndRatio?, ...}` | Save the pending take as a new riff (keeping the full WAV and optional non-destructive trim bounds), or with `riffId` as another take of that riff; answered by `riffSaved`. An Auto Record take is written cropped to the trim bounds and 2 s either side |
| `discardRiffTake` | `{takeId}` | The user threw away the take waiting to be saved. The engine drops Auto Record's, and clears the buffer up to where it ended; answered by `riffCaptureCanceled` and `autoRecordState`. Any other take waits until the next one replaces it |
| `setAutoRecord` | `{enabled?, seconds?}` | Switch Auto Record, or change how much it keeps (30, 60, 120, 300 or 600; the nearest is taken). Stored as `riffLibrary.autoRecord.*`. Changing either empties it. In a plugin it changes and stores nothing. Answered by `autoRecordState` |
| `getAutoRecordState` | `{}` | Answered by `autoRecordState` |
| `saveAutoRecord` | `{}` | Keep and Continue: save the last performance as a riff at once, cut to whole bars at the metronome's tempo and meter (`performanceBars` of them). Answered by `riffSaved` with `source: "autoRecord"`, up to half a bar later when the last bar line is still to come. An error when there is less than half a bar. Does nothing in a plugin |
| `keepAutoRecord` | `{}` | Offer what Auto Record holds as the pending take, answered by `riffCaptureStopped` with `source: "autoRecord"`. It goes on recording, and forgets the take once it is saved or discarded. An error when nothing has been played or a take is being recorded |
| `updateRiff` | `{riffId, takeId?, title?, categories?, tags?, notes?, favorite?, used?, usedSongTitle?, tempoBpm?, timeSigNum?, timeSigDen?, metronomeClickEnabled?, patternType?, patternId?, beatPattern?, trimStartRatio?, trimEndRatio?}` | Update an existing riff's metadata, timing, and/or non-destructive start/end trim bounds in place without duplicating WAV files or takes; answered by `riffUpdated` |
| `exportRiffTake` | `{takeId, mode: "di"|"rendered", startRatio?, endRatio?, renderSampleRate?, suggestedName?}` | Export a riff take as a 16-bit stereo WAV — either raw DI (`"di"`) or rendered through the active signal chain (`"rendered"`, optional `renderSampleRate`), honouring `startRatio`/`endRatio` or the take's saved trim bounds; answered by `riffExported` or `riffExportFailed` |
| `previewCapturedRiff` | `{startRatio, endRatio, repeat}` | Play the captured riff take. The whole take goes over once; the markers travel as a region and the engine loops it in place, so repeating costs no further messages. |
| `setRiffPreviewRegion` | `{startRatio, endRatio, repeat}` | Retune the region/repeat of the preview already playing — for a marker dragged mid-playback. Debounced by the UI, since each one rebuilds the wrap crossfade behind the DSP lock. When the start moved, playback jumps to it at once, so send that when the marker rests or is let go. |
| `importRemoteResource` | `{requestId?, provider, resourceType, resourceId, name?, description?, category?, subfolder?, fileName?, metadata?, tags?, data}` | Import a downloaded resource (base64 `data`) into the library under `resources/content/<provider>/<subfolder>`; answered by `resourceImported` or `resourceImportFailed` carrying the `requestId`, and other instances are told through shared sync. The engine hashes the bytes itself; a `hash` in the payload is ignored. A file already at the name is replaced only when it is this resource's own; another resource's file is left alone and this one is written beside it with a hash suffix |
| `getResourceThumbnails` | `{resourceType: "nam"|"ir", resourceIds?, requestId?}` | Which tone picture each library resource of the type shows (all of them without `resourceIds`): answered by `resourceThumbnails`. Only resources from Tone3000 (provider `tone3000`, a `tone3000:` id, or a `toneId`) have one: the `imageUrl` the import recorded, another resource of the same tone's, or one a lookup found. Changes nothing |
| `hashResourceFile` | `{path, resourceType: "nam"|"ir"}` | Works out a file's content hash (core/src/models/ContentHash.h) on a worker thread, for the Folder tab's "Find on Tone3000" on a file the library does not have: answered by `resourceFileContentHash`. The folder scan does not hash its files. Changes nothing |
| `saveResourceThumbnail` | `{imageUrl, data?, toneId?}` | Keeps what a UI fetched for `resourceThumbnails`: `data` (base64) is the thumbnail of `imageUrl`, stored in the cache when it is a JPEG, PNG, WebP or GIF of at most 512 KB; `toneId` records a lookup's result, `imageUrl` the tone's picture or empty for none (a tone found to have none is looked up again after 30 days). Not answered; the resource library is not changed |
| `startTone3000OAuth` | `{apiOrigin?, relayBase?}` | Start Tone3000 sign-in through Soundshed's sign-in relay; progress arrives as `tone3000OAuthStatus`. The two fields override the default servers |
| `cancelTone3000OAuth` | `{}` | Stop a sign-in in progress; answered by `tone3000OAuthStatus` `canceled` |
| `disconnectTone3000OAuth` | `{}` | Sign out: clear the stored Tone3000 session; answered by `tone3000OAuthStatus` `disconnected` |
| `refreshTone3000OAuth` | `{requestId?, apiOrigin?}` | Get a new access token with the stored refresh token; answered by `tone3000OAuthRefreshed`. Requests made while one is running share its result |
| `browseUiBackgroundImage` | `{}` | Opens a file dialog for the play page's own background picture (Settings → User Interface → Effect Panel Background): answered by `uiBackgroundImageSelected`. Picking one removes the one before |
| `clearUiBackgroundImage` | `{}` | Removes the stored background picture. The UI clears `ui.visualizerBackground.image` itself. Not answered |
| `importPresetArchiveFile` | `{requestId?, path?}` | Import a preset archive file (`.soundshed.preset`, `.soundshed.presets` or a pack's `.zip`) as the web UI's Import Preset does: the file at `path`, or one the user picks in a file dialog when there is no `path` (nothing happens if they cancel). It is installed as `installPresetArchives` installs a download, under the entry id `requestId` (minted as `zip-<ms>` when absent) with `source: "zipImport"`, its presets in a folder named after the file. Answered by `presetArchivesInstalled` or `presetArchivesInstallFailed`. Nano Q sends it from the preset menu and for an archive dropped on the window; the web UI reads the archive itself |
| `installPresetArchives` | `{requestId?, entry: {id, title?, source?, packId?, archiveFileName?}, folder?, archives: [{title?, data, itemId?}], allowMissingRemote?, fetchedResources?: [{type, id}]}` | Install tones downloaded from tone sharing (both UIs' Tones panels send it): each `data` is a base64 zip in the web UI's archive format (`preset.json` or `presets.json` plus `resources/<file>`). Models and IRs go into the library (one it already holds, by content hash, is reused), blends get new ids, and the presets are saved under new user ids without replacing the running preset; a one-preset archive's preset takes the archive's `title`. With `folder`, the presets also get a top-level folder of that name (`tone-sharing::<packId>`); an archive's own `presetFolders` are rebuilt as subfolders of it, and the presets in none of them sit in it directly. The install is recorded under `entry.id` in the `toneSharing.installedPacks` app setting, in the web UI's schema (with `entry.archiveFileName` when given) plus the `blends` it added and, for archives that give their tone sharing `itemId`, `presetItems` (preset id to item id: which item a pack's preset came from, so a favourite or rating of it reaches the service), and announced with `appSettingChanged`, `presetList` and, with a folder, `presetFolders`. A model or IR the archive names rather than carries (its `remoteResources`, from any provider, or the older `tone3000Resources` list) must already be in the library, matched by library id, then provider and provider key, then content hash; with `allowMissingRemote` one that is not leaves its slot empty and is named in the reply (the web UI sets it after trying to fetch them). `fetchedResources` are the library resources the UI imported for this install just before sending it (the models it fetched): those the library holds are recorded with the install, so removing it removes them. Every archive is read and every remote reference resolved against the library before anything is written. Answered by `presetArchivesInstalled` or `presetArchivesInstallFailed` |
| `deleteInstalledPresetArchive` | `{id}` | Take an install out again: its presets (and them out of folders, favourites and ratings, dropping a folder they leave empty, or leave with only emptied subfolders), the blends it added that no preset uses, and the models and IRs it added that no remaining preset or blend uses, then its `toneSharing.installedPacks` entry. Answered by `installedPresetArchiveDeleted`, with the new `presetList`, `presetFolders`, `presetFavorites`, `presetRatings` and `appSettingChanged`; an id with no install is reported with an `error` and still answered. The running preset keeps playing; the web UI loads another when it was one of them |
| `buildToneSharingPresetArchives` | `{requestId, presetId}` | Build a preset's archives for publishing to tone sharing (Nano Q and the Rune UI); answered by `toneSharingPresetArchives` |
| `browsePackImage` | `{requestId}` | Open a file dialog for a tone-sharing pack's thumbnail; answered by `packImagePicked` |
| `browseTone3000AudioFile` | `{requestId}` | Open a native audio file dialog for Tone3000 Tone2Vec search-by-audio; answered by `tone3000AudioFilePicked` |
| `previewCommunityItem` | `{itemId, title?, requestId?}` | The engine downloads a tone-sharing item and previews it as `previewPresetArchive` does, with the same answers. For UIs that do not download it themselves (the Rune UI); `id` is accepted for `itemId` |
| `installCommunityItem` | `{itemId, title?, requestId?}` | The engine downloads a tone-sharing item and installs it as `installPresetArchives` does (with `allowMissingRemote`), with the same answers; a failed download sends `presetArchivesInstallFailed` |
| `installCommunityPack` | `{packId, title?, requestId?}` | As `installCommunityItem` for a whole pack: its combined archive, or each of its items in order when it has none |
| `armKeyLearn` | `{slotId}` | Map the next `automationKey` to this slot (`""` cancels; a per-preset slot takes no keys). Answered by `automation`, whose `keyLearnSlotId` names the slot waiting, and again when the key arrives |
| `automationKey` | `{key, repeat?, ctrl?, alt?, meta?}` | A key the UI did not use itself, named as `KeyboardEvent.key` names it; the engine runs the keyboard mappings for every UI. While a key learn waits (`armKeyLearn`) the key becomes the slot's mapping: Trigger on a trigger address, else Set Value 0.5, replacing the key's old mapping; Escape backs out, and Space and a bare modifier are waited through. Otherwise the first slot that maps the key fires (one character compared without regard to case; a held Trigger key fires once), and Space and a chord (`ctrl`, `alt`, `meta`) fire nothing. A UI passes no key typed into a text field, and holds back from its own use the keys a slot maps. See docs/automation-and-midi-mapping.md §5b |
| `exportPresetArchive` | `{presetIds, name?, folderId?, collection?}` | Write presets as a preset archive and save it through a save dialog. The web UI sends it for every export (the current preset, a folder, All Presets, an archive session; all but the current preset with `collection`) and builds no archive of its own; `savePresetArchive`, which saves bytes a UI built, is kept for older UIs. The format is the one the web UI defined and every importer reads. One id gives a `.soundshed.preset` (`preset.json`: `{formatVersion: 1, preset, resources, blends}`); several, or any number with `collection: true` (so a folder holding one preset keeps its folder), give a `.soundshed.presets` (`presets.json`: `{formatVersion: 1, createdAt, presets, resources, blends, presetFolders?, effectPresets?}`). Each model and IR the presets (and their blends) play is carried under `resources/<sha256>-<name>`, listed as `{id, name, category, type, fileName, hash, metadata?}` with `id` and `hash` both the SHA-256 of its bytes, and every reference to it in the presets and blends is moved onto that hash; the blends they play go with them. The preset being edited is exported from its working copy, others as stored; resource file paths and the rig's globals are left out. `folderId` (`__all__` or a folder's id) adds the folders the exported presets sit in, as `presetFolders` `[{name, presetIds?, children?}]`. With the Factory Preset Archive Tools on and `factoryPresets.exportIncludesEffectPresets` set, a collection also carries the user's effect presets (`effectPresets`, by effect type; hosted plugins left out). The suggested file name is `name` (or, for one preset, its name) sanitized. Answered by `presetExportSaved` or `presetExportFailed` |
| `exportLibraryArchive` | `{resources?}` | Write the library as one archive and save it through a save dialog (suggested name `Soundshed-Library.soundshed-library.zip`; a bare name chosen gets that extension). Settings > Library's Export in both UIs sends it; `saveLibraryArchive`, which saves bytes a UI built, is kept for older UIs. `library.json` is `{formatVersion: 1, createdAt, resourceMode, presets, blends, resources}`: the user's presets as the UI is sent them (the one being edited from its working copy, factory presets kept in the user's store left out), every blend, and the models and IRs the presets and the blends they play use (`resources` `"used"`, the default) or the whole library (`"all"`), each under `resources/nam/` or `resources/ir/` by its library file name (a name used twice gets `-2`) and listed as `{id, name, category, type, fileName, hash, tags}`. Unlike a preset archive every id is kept as the library has it, and `hash` is the SHA-256 of the file. Answered by `libraryExportSaved` or `libraryExportFailed` |
| `previewRemoteResource` | `{resourceType, tempResourceId, nodeId, resourceIndex, isZip, data, keepAs?}` | Play downloaded bytes on a node slot from a temp file without importing them. With `isZip`, the first `.nam`/`.json` (NAM) or `.wav`/`.ir` (IR) entry in the zip's order is used, as the UI's zip import does. A preview on the slot already previewing replaces it and keeps the slot's original for `cancelPreviewResource` to restore; one on another slot restores that slot first. `keepAs` holds the `importRemoteResource` fields (`resourceId`, `name`, `provider`, `subfolder`, `fileName`, `metadata`, ...) the file is imported under if the editor closes while it plays: the slot then keeps it from the library. Host state never saves the temp file; until then it saves the slot's original |
| `reloadPresetResources` | `{}` | Rebuild every running slot, after models or IRs they were missing have been imported |
| `cancelPreviewResource` | `{nodeId, resourceIndex, restoreOriginal?}` | End the preview and delete its temp file. `restoreOriginal` (default true) puts the slot's original resource back; `false` is for a caller that sets the slot itself straight after, as selecting a resource does |
| `updateSignalPathNodeConfig` | `{nodeId, key, value, persist?, capture?, presetId?}` | Set one node config value on the running node and, with `persist` (default), in the working preset. A blend node's per-node mode is `blendModeOverride` (`snap`, `interpolate`, or `""` to follow its blend) |
| `saveBlendDefinition` | `{blend}` | Add or replace a blend definition (see [data-models.md](data-models.md#blenddefinition)). Every running mixer slot with a node playing it is rebuilt, so the edit is heard. A saved edit of a factory blend is stored as the user's own copy |
| `deleteBlendDefinition` | `{blendId}` | Delete a blend. Refused with an `error` for a factory blend, a blend from an open preset archive, or one a preset plays (working copy, mixer slots, user or factory-archive presets). Deleting the user's copy of a factory blend brings the factory one back |
| `saveBlendArchive` | `{data, fileName}` | Save a base64 `.namz` blend archive through a save dialog; answered with `blendExportSaved` or `blendExportFailed` |
| `setSetting` | `{key, value}` | Persist and apply an app setting |
| `checkForUpdates` | `{force?}` | Ask Soundshed's server whether a newer version is out; answered by `updateCheckResult`. Without `force` nothing happens while the `app.updateCheckEnabled` setting is off. The request sends the app version, OS, CPU, whether this is the standalone, and `app.instanceId` |
| `setUserInputCalibrationTrainingActive` | `{active}` | The older form of `startInputLevellingTraining` / `stopInputLevellingTraining`, kept for older UIs |
| `getInputLevelling` | `{}` | Request the input levelling profiles; answered by `inputLevelling` and `inputLevellingTraining` |
| `selectInputLevellingProfile` | `{id}` | Make a profile the active one (`null` or `""`: no levelling); its trim applies at once. Answered by `inputLevelling` and `appSettingChanged` |
| `startInputLevellingTraining` | `{}` | Bypass the active profile's trim and follow the raw input's peak (before the mono fold and any trim) until stopped or saved; reported as `inputLevellingTraining` at about 15 Hz. Starting again starts the capture from silence |
| `stopInputLevellingTraining` | `{}` | End training without saving; the active profile's trim applies again |
| `resetInputLevellingTraining` | `{}` | Forget the captured peak and any clip, to capture again |
| `saveInputLevellingProfile` | `{name, description?}` | Save the peak captured since training started as a new profile and make it active: `gainDb` = target (-12 dBFS) − captured peak, within ±24 dB. Refused without a name, without a captured peak (training not running or nothing played) or after a clip. Ends training. Answered by `inputLevellingSaved`, `inputLevelling` and `appSettingChanged` for both settings |
| `renameInputLevellingProfile` | `{id, name, description?}` | Rename a profile (and replace its description when given) |
| `deleteInputLevellingProfile` | `{id}` | Delete a profile; deleting the active one leaves no levelling. The UI asks to confirm first |
| `setGlobalChainParam` | `{path, value}` | Set a global chain parameter by path: `gate.*`, `transpose.*`, `eq.*`, `doubler.*`, `input.gain`, `output.gain`, and `pickup.enabled` or `pickup.<id>` for any of Pickup Match's parameters (unknown ids are logged and ignored) |
| `getGlobalChain` | `{}` | Request global chain state |
| `getEffectCatalog` | `{}` | Request effect catalog |
| `getPresetList` | `{}` | Request preset list from disk |
| `audioDevice` | `{action, ...}` | Standalone: one audio/MIDI device request, answered with `audioDeviceState`. Actions: `getState {rescan?}`, `setDeviceType {deviceType}`, `setDevice {kind: "input"\|"output"\|"linked", name}` (`""` is no device), `setInputChannels {group}` / `setOutputChannels {group}` (group index, `-1` for none), `setSampleRate {sampleRate}`, `setBufferSize {bufferSize}`, `setInputMuted {muted}`, `playTestTone`, `showControlPanel`, `resetDevice`, `requestInputPermission`, `setMidiInputEnabled {identifier, enabled}`, `setMidiOutput {identifier}` (`""` is none), `watchLevels {enabled}` (a lease that lapses 5 s after the last renewal, so the UI renews it every 2 s while the controls are on screen) |
| `appClose` | `{state: "asking"\|"close"}` | Standalone: the answer to `confirmAppClose`. Handled by the JUCE adapter, never the engine |
| `setWindowChrome` | `{caption, text, border}` | Standalone: the header bar's colours as `"#rrggbb"`, for the native title bar (`ts/windowChrome.ts`). Sent on every `themeChanged`, so first when the `getTheme` answer arrives, and only when the colours change. Handled by the JUCE adapter, never the engine: the standalone window recolours its caption through DWM (Windows 11 takes all three; Windows 10 only goes light or dark, following the caption's brightness) and keeps them in its window state file, so the next launch opens with them. Answered with `windowChromeState`. Dropped in plugin formats and on Android; on macOS and Linux it is answered `customCaption: false` |
| `browsePracticeToolFile` | `{}` | Practice Tool: open native file browser for a backing track |
| `loadPracticeToolFile` | `{path}` | Practice Tool: load a backing track by native path |
| `loadPracticeToolFileData` | `{fileName, data}` | Practice Tool: load a backing track from base64 bytes — used for a drag-and-drop, where WebView2 never exposes the real file path |
| `browsePracticeToolTab` | `{}` | Practice Tool tab view: open a native file browser for a score (Guitar Pro, MusicXML, Capella, alphaTex); the file is stored and answered with `practiceToolTabLoaded` |
| `importPracticeToolTabData` | `{fileName, data}` | Practice Tool tab view: store a dropped score from base64 bytes (max 16 MB); answered with `practiceToolTabLoaded` |
| `requestPracticeToolTab` | `{id}` | Practice Tool tab view: ask for a stored score by id; answered with `practiceToolTabLoaded` or `practiceToolTabFailed` |
| `setPracticeToolTransport` | `{action}` | Practice Tool: `"play"`, `"pause"`, or `"stop"`. Stop rewinds to the active loop's start while looping, otherwise to the top of the track |
| `seekPracticeToolFile` | `{seconds}` | Practice Tool: seek to a position |
| `setPracticeToolSpeed` | `{ratio}` | Practice Tool: time-stretch ratio, clamped `[0.25, 2.0]` |
| `setPracticeToolPitch` | `{semitones}` | Practice Tool: pitch shift, clamped `[-12, 12]` semitones |
| `setPracticeToolGain` | `{gain}` | Practice Tool: linear output gain |
| `setPracticeToolBalance` | `{balance}` | Practice Tool: stereo balance, `-1` (full left) to `+1` (full right) |
| `setPracticeToolLoopRegion` | `{startSec, endSec, restart?}` or `{}` | Practice Tool: set (or, with bounds omitted, clear) the active loop region — the engine has no concept of the loop library itself. With `restart: true` it also turns looping on and jumps to the region's start, all as one change: what selecting a loop sends. Without it the bounds move and playback carries on (a handle being dragged) |
| `setPracticeToolLooping` | `{enabled}` | Practice Tool: enable/disable looping of the active region |
| `separatePracticeToolStems` | `{}` | Practice Tool stems: split the loaded track into stems (downloading the model first if needed); progress arrives as `practiceToolStemsState` |
| `cancelPracticeToolStems` | `{}` | Practice Tool stems: cancel a running separation |
| `setPracticeToolStem` | `{stem, gain?, muted?, solo?}` | Practice Tool stems: one stem's mix, by its `id`; omitted fields are unchanged |
| `resetPracticeToolStems` | `{}` | Practice Tool stems: put every stem back to unity, unmuted, no solo |
| `setPracticeToolSmartMetronome` | `{enabled?, bpm?, halfTime?, doubleTime?, timeSigNum?, timeSigDen?, offsetSec?, nudgeBeats?, reanalyze?}` | Practice Tool smart metronome: adjust the beat grid. `reanalyze: true` re-detects it and ignores the rest; `halfTime`/`doubleTime` apply when `bpm` is absent, `nudgeBeats` when `offsetSec` is absent |
| `setPracticeToolEq` | `{enabled?, params?}` | Practice Tool: backing-track EQ. Both fields optional and applied independently — the toggle alone, one band's `{lowGain, lowFreq, lowQ}` mid-drag, or the whole curve on a project recall. `params` keys are `ParametricEQEffect`'s own (`lowGain`/`lowFreq`/`lowQ`, `lowMid*`, `highMid*`, `high*`); unknown keys are ignored and every value is clamped by the effect |
| `runePracticeTab` | `{action, ...}` | Rune UI only: host-intercepted command (`RuneUiEditor.cpp` / `RuneBridge.cpp`, never routed to the engine) to control the Win32 WebView2 alphaTab tablature overlay (`load`, `bounds`, `track`, `stave`, `cursor`, `clear`) |
| `runeYouTubePlayer` | `{url, x, y, w, h, visible}` | Rune UI only: host-intercepted command (`RuneUiEditor.cpp` / `RuneBridge.cpp`, never routed to the engine) to position and load the Win32 WebView2 YouTube backing-track overlay |

The engine also answers a few requests the UI itself never sends:

| Type | Payload | Description |
|------|---------|-------------|
| `getPerformanceStats` | `{}` | Publish a `dspPerformance` frame now rather than on the next tick. A pull for tests and scripted debugging; the UI takes the pushed feed |
| `getSignalDiagnostics` | `{}` | Publish the next signal-level frame with its `sldRoster`, for a client that has no roster yet. Tests and scripted debugging only |
| `splitSignalPathEdge` | `{edge: {from, to, fromPort, toPort}}` | Insert a splitter/mixer pair on one edge of the edited graph, making two parallel lanes. The engine supports it; the UI has no gesture for it yet, though it can show, resize (`setSplitBranchCount`) and collapse (`collapseSignalPathSplit`) a split a preset already has. `collapseSignalPathSplit` takes `{splitterId, mixerId?}`; without `mixerId` the engine finds the mixer the branches join at. It removes the splitter and mixer; if one branch holds effects they move back into the main path in order (losing that branch's mixer level, pan, delay and mute), and it refuses when more than one does |
| `setMasterGain` | `{gain}` | Set the mixer's linear master multiplier directly. Kept for older UIs and scripted use; the UI mutes with `setOutputMuted`. Level changes go through `setGlobalChainParam` with path `output.gain`, since the engine derives the multiplier from that setting and re-derives it on every chain rebuild, which also undoes a mute made this way |

Retired on 19 September 2026, and now ignored: `setAutoLevel` (mixer-wide auto-level), `openAudioPreferences` (JUCE's audio dialog; use `audioDevice`), `setLimiterEnabled` (use the `audio.dsp.outputLimiterEnabled` app setting), `setGlobalChain` (use `setGlobalChainParam`), `setNodeEnabled`/`setNodeParam` (use `updateSignalPathNodeBypass`/`updateSignalPathNodeParam`), `setTunerEnabled`/`setTunerReference` (use `tuner`), `removePreset` (use `removeActivePreset`), `removeLocalLibraryResource` (use `deleteLibraryResource`, which also checks the resource is unused) and `importToneSharingPack` (packs are imported in the UI).

## State Object

Sent via `state` message on startup and major changes:

```json
{
  "parameters": {
    "input_trim": 0.0,
    "output_trim": -3.0,
    "amp1_drive": 0.65
  },
  "currentPreset": {
    "id": "preset-123",
    "name": "My Crunch Tone",
    "modified": true
  },
  "presets": [
    {"id": "preset-1", "name": "Clean", "category": "Clean"}
  ],
  "library": {
    "nam": [{"id": "plexi-bright", "name": "Plexi Bright", "category": "Marshall"}],
    "ir": [{"id": "4x12-sm57", "name": "4x12 SM57", "category": "Marshall"}]
  },
  "signalGraph": {
    "nodes": [...],
    "edges": [...]
  }
}
```

Fields for what the engine owns rather than the UI:

| Field | Scope | Meaning |
|-------|-------|---------|
| `activePresetDirty` | Both, with `preset` | The active preset's unsaved-changes flag, as `presetDirtyChanged` reports it |
| `mixer.presets[id].unsaved` | Both | The same flag for each Multi-Rig rig. The engine keeps a rig's baseline while another rig has the focus, so an edited rig still reads as unsaved after `focusMixerPreset` moves away and back |
| `outputMuted` | Both | The output mute (`setOutputMuted`) |
| `demoClips` | Full | `[{id, title}]`, the demo clips from `ui/demo/clips.json`, for `previewDemoAudio {clipId}` and `renderDemoAudio {clipId}` |
| `uiSettings.presetRecents` | Full | The recently played presets the engine records (`presetRecents`) |

### Broadcast scope

`state` comes in two scopes (`PluginController::StateScope`):

- **Full** — everything above. Sent on startup, on an explicit `requestState`/`uiReady`, and
  whenever library or settings state changes. ~80 KB on a developer profile, the app settings
  and the riff library the largest parts. It is followed by `compositeLibrary` and
  `effectCatalog` (~68 KB together, and ~25 ms of UI work for the catalog).
- **Preset-scoped** — sent when a preset or scene switch, or an edit to the active preset's
  chain (add, remove, move, replace, bypass, rename, a node's config, mode or resource), is the
  only thing that changed (~15 KB, no supplementary messages). Carries `preset`, `activePresetId`,
  `activeSceneId`, `activePresetDirty`, `activePresetIds`, `mixer`, `globalSignalChain`,
  `outputMuted` and `presetArchiveSession`; omits the riff/blend/custom-effect libraries,
  app settings, UI settings, UI view state, metronome, environment and automation, none of
  which those edits can change. Adding and removing a Multi-Rig slot sends it too.

Neither scope carries the resource library (~800 KB with 440 NAM models, plus a file stat per
entry). It goes as `resourceLibrary`, before the state, when `ResourceLibrary::GetRevision()`
has moved since this page was last sent it (`SendResourceLibraryToUI`), so an edit that only
asks for a preset-scoped broadcast still delivers a library it added to. A page that loads
(`uiReady`) has received nothing, so it gets the library with its first state.

Rules for anyone touching this:

- Every section the UI reads is behind a presence check, so omitting a key is a no-op there.
  Three keys are **not** safe to omit and are always sent: `activePresetId` (read
  unconditionally), `globalSignalChain` (its absence triggers a `getGlobalChain` round trip)
  and `presetArchiveSession` (its absence clears the UI's archive-session state).
- A full request queued in the same idle window wins over a preset-scoped one.
- The periodic telemetry feeds (`sld` at 20 Hz, `dspPerformance`) only
  drive on-screen meters and are suppressed while the UI reports itself hidden via
  `uiVisibility`, which also switches the DSP's signal diagnostics off. The page cannot
  report its own teardown, so the JUCE editor (`SoundshedEditorBase`) sends `uiVisibility {visible:false}` to the
  controller itself when it is destroyed, and `{visible:true}` when a new one opens.
  A minimised window, or an editor a host hides, is not a teardown: the WebView editor keeps
  the page loaded (`withKeepPageLoadedWhenBrowserIsHidden`, where JUCE's default would swap in
  `about:blank` and reload the UI on restore), so the page reports itself hidden through
  `visibilitychange` and comes back with its state intact.

## JavaScript Bridge

### Sending Messages (UI → Engine)
```typescript
window.NAMBridge.postMessage({
  type: "setGlobalChainParam",
  path: "gate.threshold",
  value: -52.0,
});
```

### Receiving Messages (Engine → UI)
```typescript
// Called by native code
window.IPlugReceiveData = function(jsonString) {
    const message = JSON.parse(jsonString);
    handleMessage(message);
};
```

## Synchronization

### Startup Sequence
1. WebView loads UI application
2. UI sends `uiReady` (and `requestState`)
3. Engine sends `resourceLibrary`, then the `state` message with a full snapshot
4. UI renders initial state

### Parameter Updates
```
UI changes a global FX value:
1. User adjusts control
2. UI updates local state immediately (optimistic)
3. UI sends setGlobalChainParam message (debounced 50ms)
4. Engine writes it into the global chain config — the single source of truth
5. Engine includes update in next state broadcast

UI changes a node parameter:
1. UI sends updateSignalPathNodeParam with {nodeId, paramKey, value}

Engine changes a value (automation):
1. DAW writes an automation slot value
2. Engine includes in state broadcast
3. UI updates display
```

### Conflict Resolution
Engine value is authoritative. If UI receives a state broadcast with a different value than it sent, it adopts the engine value.

### Scene Editing

Presets can expose multiple named scenes. The UI edits one scene at a time in the signal-path bar,
while the engine keeps the full preset definition synchronized. Existing single-graph presets are
treated as a one-scene preset automatically.

### Edits the engine makes

Some edits used to be made by the web UI to its own copy of a preset or document, which it then
sent back whole. So that Soundshed Guitar and Soundshed Nano Q cannot make the same edit two
different ways, the engine now makes them, asked by name (docs/plans/native-ui.md, "Engine-owned
edits"): the scene commands, `newPreset`, `loadPreset` by id, `setPresetFavorite`,
`setPresetRating`, the preset folder commands (`createPresetFolder`, `renamePresetFolder`,
`movePresetFolder`, `deletePresetFolder`, `movePresetToFolder`, `selectPresetFolder`), the setlist
commands (`createSetlist`, `updateSetlist`, `deleteSetlist`, `addSetlistSlot`, `setSetlistSlot`,
`moveSetlistSlot`, `swapSetlistSlots`, `removeSetlistSlot`),
`selectSetlist`, `setResourceFavorite` and `setOutputMuted`. Deleting a preset takes it out of
its folder too. The engine also records the recently played presets and tracks unsaved changes
itself. The web UI may still draw
the result before the answer arrives (a scene tab, a favourite heart), but the engine's answer is
what stands. The older whole-document forms (`setPresetFavorites`, `setPresetRatings`,
`setPresetFolders`, `setSetlists`, a `loadPreset` body) still work, and the web UI uses them for real bulk edits and for
presets the engine does not store. Installing and removing Tone Sharing tones are engine commands too
(`installPresetArchives`, `deleteInstalledPresetArchive`), so the web UI no longer rewrites favourites or ratings whole.

## UI Views

| View | Purpose |
|------|---------|
| **Main** | Amp panel, global controls, level meters |
| **Preset Browser** | Local preset management, search, load/save |
| **Community Browser** | Remote preset search and download |
| **Signal Chain Editor** | Visual node-based effect chain |
| **Resource Browser** | NAM model and IR selection |
| **Settings** | Audio preferences, storage, theme |

### Small displays (compact density)

`core/ui/ts/compactMode.ts` decides the shell for the window, UI zoom included, and stamps it
on `<html>`; every rule in `css/compact/` keys off those attributes. The pre-paint script in
`index.template.html` applies the same tests so the first frame is already right.

- **Density** (`data-density="compact"`): on Auto, width ≤ 980 or height ≤ 620 with a mouse;
  when the primary pointer is coarse (`(pointer: coarse)`, re-checked when it changes), width ≤
  1200 or height ≤ 850, so every iPad but the 12.9" Pro gets the compact shell split rather
  than the full shell. The Auto/Compact/Full setting (`ui.density`) pins it.
- **Layout** (`data-compact-layout`): `rail` when wider than tall (every Android phone, which
  runs landscape, tablets in landscape and short desktop windows) puts navigation in a rail
  down the left edge; `stack` keeps the bars on top.
- **Stage.** The chain and the selected effect show at once wherever they can
  (`data-compact-split`), the chain over the effect as in the full shell; taking turns on the
  stage (`compactStage.ts`: an effect opens in the chain's place, with a way back in its
  header) is the last resort.
  Split: stacked at least 600x800 (an app snapped to half a monitor, an iPad upright), on the
  rail at least 520 tall (an iPad in landscape, a 1024x600 tablet less its system bars). Phones
  and an 800x480 panel keep the turns. In split
  the pads view is the footer's pads button, the chain takes what its lines need up to 45% of the stage (`signalPath/layout.ts`) with the collapse chevron and the resize handle
  as at full density, and the effect panel is the full shell's (equipment picture, full-size
  knobs, the same centred card); `css/compact/effect-panel.css` is for the staged layout alone.
  The chain makes the room: when its full-size nodes would need more lines than its share, or
  the shared stage is under 480px, it takes its compact nodes by itself (`fitSplitChain`), and
  goes back to full ones once the stage or width grows or it loses a node. A size picked with
  the resize handle while split is kept until the density changes. Nano Q does the same with
  its icon tiles (`IconChain`, `kSplitCardsMinStage`).
- **The chain wraps** onto more lines by default here (below).
- **Adding an effect.** The floating + is for touch screens; with a mouse the +s on the connectors and after the
  scenes are enough. With the chain on its own stage, the floating + menu's Add FX… opens
  the effect chooser at the end of the chain, the list a + between two nodes opens, instead of
  the FX library, whose effects are added by dragging (`signalPath/addMenu.ts`). The library
  would have to open over the chain it drops onto. In split Add FX… opens the library, which
  drops over the effect down to the footer with two cards to a row. On a touch screen an
  effect is picked up by resting a finger on it for a moment (`TOUCH_DRAG_HOLD_MS`), since a
  swipe scrolls the list and the chain is above it.
- **Landscape phones.** An iPhone gives the WebView 667x375 (SE) to about 814x409 (Pro Max)
  once JUCE has taken the safe area off, 354px tall at the least (13 mini), so check there.
  The looper strip is one row, the preset library's tags are one row that scrolls sideways,
  and on the rail its folder toolbar sits under the folder tree so the preset list runs the
  full height. Small controls grow an invisible hit area under `(pointer: coarse)`
  (`css/compact/shell.css`). Touch sizes go by the pointer, not the density: the
  `(pointer: coarse)` size-ups (footer buttons, preset and settings buttons, the + add button,
  effect header controls, the looper's buttons, tag chips, hit areas) apply to the full shell
  on a touch screen too.
- **Touch hit areas and text** (`css/touch.css`). Under `(pointer: coarse)` every tap
  control's hit area is at least 44x44 where its bar or row allows and never under 40: an
  `::after` with a negative inset grows past the drawing, the gaps between neighbours are
  twice the growth so no two hit areas overlap, and a mouse sees no change. Bars grew only
  where they had to (compact footer 38 to 40, scene tray to 40, full-density and stacked
  header 36 to 44, the chain's resize handle 8 to 24, the narrow top strip 10px, Tones and
  Jam tab rows 12px). In split the floating + moves to the scene tray's row (40px, the row's height), so
  the chain needs no clearance beside it; elsewhere the chain keeps 48px clear of it.
  Icons inside buttons take no pointer events, so a tap on an icon is a tap on its button
  (`css/base.css`). Text read to operate a control is 11px or more at every density
  (`css/text-floor.css`); badges and units may be 10 (the effect's ON/OFF switch is 48px
  wide for it), and a narrow effect header drops its type words before the title is cut.
  Custom layouts scale their text with the rest, so `layoutTextFloor.ts` gives the CSS
  their scale to hold the floor against.
- **The stage grows with the window** (`ts/stageZoom.ts`): at full density the chain and the
  effect panel take a CSS zoom of their own, on top of the UI zoom on the body. Both grow alike up to
  `ui.stageZoom.max` (percent, 130 by default, 200 at most); in a small window the chain goes down to
  0.85 and `css/text-floor.css` holds its text to 11px. Inside them,
  divide client rects by `getEffectiveZoom(element)`, not `getUiZoom()`; flyouts hung from
  the body still use `getUiZoom()`.
- **The one-line control bar** (`html[data-control-strip]`, `ts/controlStrip.ts`, `css/control-strip.css`) is the
  preset bar and a Controls button that opens the input and output groups as a sheet. Compact density has it on
  every view, full density on every view but Play.
- **The preset name keeps its room.** The preset bar is New, Save and "..." over previous, heart, name and next,
  or all on one line in the one-line control bar; all other commands are in the "..." menu
  (`ts/presets/actionsMenu.ts`), so nothing has to be fitted by measuring. The bar is a size container: where one
  line is narrow, New and Save drop their words.
- **Large dialogs are pages at compact density** (`ts/modalPages.ts`, `css/compact/modal-pages.css`):
  mark a dialog `modal-page`, or `modal-page-full` to take the bars' height as well, and it fills the
  main area there while staying a dialog at full size. The rules are in
  [ui-spec/shell.md](ui-spec/shell.md#dialogs-as-pages). The preset bar stays usable, so a page that
  remembers a node or a preset has to cope with another preset being loaded under it.
- **Escape closes the top dialog** (`ts/modalEscape.ts`) by clicking its own × (or Cancel),
  for the dialogs without Escape handling of their own; the riff capture and the dialogs
  that handle Escape themselves are left alone, and a field in the dialog that uses Escape
  wins.
- **Tones and Jam put results first** (`css/compact/panels.css`). A Tones section scrolls as
  one, so its search and paging move away with the results; the community search is one
  line; a feed of one row drops the heading its chip already says; pack cards are 150px; and
  the List layout (Tones Panel Notes) fits many more results.
  Jam shows four smaller backing-track cards to a row; Riff Library lists the riffs straight
  after New Riff, with the storage path last; and the Practice Tool drops its title and how-to
  lines and has a 130px waveform. The Scale Guide scrolls as one: its controls flow as one
  wrapping row (the mode tabs, Key and Scale or Chord, then Position, Dots, Play and the
  instrument), two lines on a landscape phone, with the labels visually hidden and Play its
  triangle alone in a panel under 620px. The neck is no taller than the stage leaves under them
  (`--sg-above-neck`, measured by `scaleGuide/neckSpace.ts`), and what LISTEN heard is a chip over
  the neck's top right corner, so a played note never reflows the controls. On the rail the neck
  fits the width; held upright it keeps its sideways scroll.
- **Touch screens.** Nothing that takes a tap may appear on `:hover` alone: iOS WebKit plays a
  tap as a hover first and, when that hover brings a button into view, holds the click back,
  so the tap only reveals it. Put such reveals under `@media (hover: hover)` (the chain's
  node buttons and + buttons do; on a touch screen the node buttons show on the selected
  node). There is no page zoom (the viewport meta), no text-size adjustment, and no callout
  on a held press; fields stay selectable. A swipe on a chain node scrolls the chain; a finger
  rested on it for 250ms picks it up to reorder, and it lifts to say so (`TOUCH_DRAG_HOLD_MS`,
  `touch-held`). Nano Q's cards do the same with touch sizes (`widgets/TouchHold.h`).
- **Narrow (≤ 540px).** The preset name takes the whole first line of the top strip, and
  Controls and the preset actions share the second. Below 600px the effect header, the preset
  library (folders over presets), the FX library (category chips over two columns) and the
  Tones sidebar stack their parts instead of placing them side by side.
- **Tucked away, not removed.** Compact hides nothing that has no other route. The looper
  strip's More button (…) opens a sheet above the strip with Redo, Clear, the modes (Press/Armed,
  Free/Bars and the bar count, Click, Tempo, Options) and the loop's name, Save and Loops; it
  closes on a tap outside, Escape, Save, opening a loop or leaving compact. At 480px wide or
  less the waveform takes a second line of the strip, under the buttons. The layers panel
  keeps its sliders and exports, wrapping a row onto two lines. The preset load history's
  back/forward buttons become the first two entries of the preset "…" menu. The Factory/User
  badge shows when the name's pill is at least 340px wide (a container query), since it is
  what explains a disabled Save.
- **The footer bar keeps the full bar's order** (`ts/footerFit.ts`, `css/compact/footer.css`).
  The demo clip's chooser and play/stop are first, at the left (the chooser narrows first), then
  Perform and Tuner; Record, Loop, the tempo (a tap opens the metronome), the Metronome button
  and the metronome's play join the bar in that priority while they fit on one line, measured
  on every resize, with OPTIONS at the right. Undo/redo, A/B and Copy are always in the OPTIONS
  sheet, its first row ("Chain"); the sheet's demo row keeps the clip's repeat and Render. On
  the landscape rail the Tuner and Looper are labelled buttons over the settings gear
  (`#nav-rail-tuner-btn`, `#nav-rail-looper-btn`; the Looper lights while its strip is open),
  and the bar shows neither; held upright (no rail) the footer has both. What does not fit is
  in the sheet. The sheet's rows are labelled (Chain, Demo audio, MIDI, Tap tempo, Metronome,
  Click, Theme, Layout; Theme opens the theme flyout, which holds the zoom), repeat nothing on the bar, and stay open for TAP and Click; the
  bar is not re-fitted while the sheet is open. Nano Q's compact frame (`ShellFrame.cpp`) has
  the same bar, sheet and rail.
- **Short screens** (`data-compact-short`: compact and 500px tall or less, a phone held
  sideways or an 800x480 panel). The preset library has Presets, Multi-Rig and Setlists tabs,
  a folder drop-down beside the tag chips in place of the tree, and two-line cards (three
  whole at 667x375, four at 844x390, five at 800x480); a long press on a card moves it to a
  folder. The metronome is two columns (tempo, TAP, Rhythm, play and the beat dots; then
  Volume, Pan, Time Signature, Sound) under a header that stays put. The Global EQ curve
  shrinks so the four bands sit under it in one row. The model browser's filters are one row
  that scrolls sideways and its Cancel and OK sit in the header beside the title, so five
  rows show at 667x375 and 844x390.
- **One close control.** The preset library and the FX library close with the dialogs' ×
  (`.modal-close`: 28px, 30 at compact, the same hit area on touch).
- **Effect group titles** (`paramGroupBlockHtml` in `ts/parameterControlMarkup.ts`) are left
  off where they say nothing, at every density: over parameters an effect leaves ungrouped
  (once "Other") and over a group whose one control has the same name ("Swell"). Such a block
  keeps an empty title line only beside a titled one, so knobs stay in line.

## Settings → User Interface

UI collects what changes how the app looks and behaves rather than how it sounds, as two
sub-tabs (`activateSettingsSubTab` in `core/ui/ts/settings/tabs.ts`; markup in
`ui-components/panels/settings-ui.html`):

- **Interface**: Layout Density, Transition animations, Mouse wheel adjusts controls and Effect
  Panel Background. Transition animations (`ui.transitionAnimations`, off by default, in all three
  UIs) says whether view, panel, and overlay changes may be animated. So far only Rune follows it
  (`AppState::transition_animations`, applying `El::instant_changes` to the root when off); any
  transition added to a UI later should too. The
  choice between the standard and native UI is the theme flyout's App UI (below).
- **Features**: the feature toggles (`settings-features.html`) and the Factory Preset Archives
  options. A saved view or link that names the old `features` section tab opens here
  (`MOVED_EQUIPMENT_TABS`).

The signal path's cable lighting (`signalPath/signalFlow.ts`, `uiclient/SignalFlow.h`) is always
on; it used to be the "Animate signal flow" setting (`ui.signalFlowAnimation`, now ignored).

### Features

Four core switches, on until switched off (`core/ui/data/features.json`): **Online Tones** (`onlineTones`), **Jam**
(`jamPage`), **Recording and Looper** (`recording`) and **Multi-Rig** (`multiRig`). They replace eleven. The engine turns
a profile's old switches into these when it loads the settings, and a project's when it restores it
(`core/src/config/OldFeatureSwitches.h`, from the file's `replaces` and `alwaysOn`), so no UI reads an old key. A switch
that covers several is off only if all of them were off. Factory presets, the resource library and blends have no switch.

**App UI** (`ui.nativeEditor`, `core/ui/ts/settings/nativeEditor.ts`) is a Standard | Native
(Nano) choice at the bottom of the footer's theme flyout, shown only when `environment.nativeEditor`
is true: the host can build either editor (`IPluginHost::SupportsNativeEditor`: Windows and macOS
where Rune can run, and never the JUCE iOS or Android builds, which are not shipped). Linux has no
choice to show: it uses the native UI only (below). Native is the default. On, the JUCE app draws itself with the Rune UI
(`juce/source/RuneUiEditor.*`, see [nano-rune](../nano-rune/README.md)) instead of the WebView. Where
Rune cannot run (32-bit Windows, a missing library, no usable GPU) the Standard UI opens, whatever was
chosen, with no App UI choice. The setting has no stored default: until the player chooses,
`PluginProcessorAdapter::wantsNativeEditor` answers Rune where it can run. A stored choice, either
way, is kept. The older native UI, Nano Q, is not in a release: only a development build with
`SOUNDSHED_NANOQ_UI=ON` has it (`juce/source/NanoQUiEditor.*`,
[plans/nano-q-ui-in-juce.md](plans/nano-q-ui-in-juce.md)), where it stands in for Rune if the native
UI was chosen. It is an
ordinary `setSetting`; the JUCE adapter also passes the change to the standalone window, which swaps its
editor in place with no relaunch (`MainWindow::switchEditorIfChosen` in `juce/source/Main.cpp`). A
plugin's next editor follows the setting, so in a DAW it applies when the plugin window is next opened,
for every instance (the flyout says so under the choice). The way back is the same App UI choice in the
native UI's own theme flyout (`Shell::BuildAppUiChoice`, `nanoq/src/ui/shell/ThemeFlyout.cpp`), under
the same condition; Nano Q's own app never shows it. While the Standard UI is up the standalone's window
title ends in "(Standard UI)", and "(Nano Q UI)" for Nano Q (`MainWindow::updateTitle`).

Neither native UI can be read by a screen reader. When one is running as the native UI opens, the app
offers to go back to the standard UI, in the system's own dialog for Rune
(`RuneUiEditor::offerStandardUiToScreenReader`). Not where the native UI is the only one.

Two more ways to choose, from outside the app:

- **Command line** (the standalone on Windows and macOS): `--native-ui` (or `--nano`) and
  `--web-ui` store the setting before the first editor is built
  (`PluginProcessorAdapter::setLaunchEditorChoice`, read in `juce/source/Main.cpp`), so the
  choice lasts.
- **Native UI only** (Linux, always): the app and plugins open Rune
  (`IPluginHost::NativeEditorOnly`). `ui.nativeEditor` is ignored, the command-line flags do nothing,
  and the native UI shows no App UI choice or Settings note. WebKitGTK is not loaded, so it need not be
  installed to run the app; building still needs its headers. Only where Rune cannot run does the
  Standard UI open instead, which does need WebKitGTK and says so if it is missing.
- **Native UI only** (Windows): the installer's advanced task "Use only the native (Nano) UI"
  (not in the 32-bit installer, which has no Rune) writes `NativeUiOnly=1` under `Software\Soundshed\Soundshed Guitar\Installer` (HKLM, or HKCU for a
  per-user install), and the app and plugins then build only the native UI
  (`IPluginHost::NativeEditorOnly`, broadcast as `environment.nativeEditorOnly`). The same happens
  when the WebView2 runtime is not installed at all. Neither applies where Rune cannot run. The native
  UI then hides the App UI choice, and its Settings → User Interface → Interface says why. The installer's other advanced task, "Don't
  install the Microsoft Edge WebView2 runtime", skips only the runtime (so does Nano-only); both
  can be passed to a silent install, `/TASKS="nativeuionly"`.

### Every UI in tabs (`ui.compareEditors`, a debug setting)

For comparing the UIs. **Settings → User Interface → UI Comparison (Debug) → Show all UIs in tabs**
is in all three UIs, shown with the **Capture Debug State** Power Feature on (or while the comparison
is) where the host supports it (`IPluginHost::SupportsEditorComparison`, broadcast as
`environment.compareEditors`): the desktop app, unless it is native UI only. A plugin
ignores the setting. On, the standalone's editor is `UiCompareEditor` (`juce/source/UiCompareEditor.*`):
a bar of tabs, **Web**, **Rune** and, in a development build that has it, **Nano Q**, over the real
editor for each. The tab the App UI choice asks for opens first. The others are built when first opened and then
kept, so each UI stays on the screen it was left on while another is in front. The window title ends in
"(UI comparison)", and **Close comparison** on the bar switches the setting off.

All the tabs run on the one engine. Every message the engine sends goes to each open editor
(`PluginProcessorAdapter::setWebMessageCallback` keeps a callback per editor), so a change made in one
shows in the others, and each also receives the answers to what another asked for. `UiCompareEditor`
is the window's editor: it alone drives `OnIdle()`, reports `uiVisibility` and remembers the size, and
its tabs are told to leave those alone (`SoundshedEditorBase::setHostedInComparison`). The web page's
own `uiVisibility` is dropped while it is a tab, since it reports itself hidden behind another tab.

## Settings → Audio & MIDI

The Settings panel's own tab strip (`core/ui/ts/settings/tabs.ts`, markup in
`ui-components/panels/settings-panel.html`): **Audio & MIDI**, General, DSP Performance,
UI, Help. Where the app has no devices of its own (a plugin) General comes first, and Settings opens
on the first tab until the player has used one (`arrangeEquipmentTabs`). General is Software Updates,
then Tone3000, then the library export; the version and the API check are at the end of Help. Audio &
MIDI holds the two device sections below. DSP Performance shows DSP Load, Peak
Load and Chain latency over three sub-tabs: **Diagnostics** (the input/output levels, the load plot
and the per-node table, `ts/dspNodeTable.ts`: one dense row per node, grouped by chain and in
signal order), **Processing** (cores, Fast NAM Engine, NAM quality) and **Levels & Switching**
(Preset Switching and Advanced DSP Level Targets). A section's sub-tabs are a
`[data-sub-tabs]` bar beside `[data-sub-panel]` panels. Each tab is one partial under
`ui-components/panels/`, and its id is `equipment-tab-<tabId>`; a new one needs the button,
the partial's include, and the tab id in `resolveEquipmentTabId()`.

### Theme and zoom (`core/ui/ts/themeFlyout.ts`)

The footer's Theme button opens a flyout hung from the body: the zoom picker (75% to 200%, with
135% between 125% and 150%) and a tile per theme with its picture. It carries
`data-footer-popover` and `data-control-bar-popover`, so neither compact sheet closes for a click in
it; tiles are updated in place, never redrawn, when a theme is chosen. See `docs/theme-system.md`.

### Space above the effect panel

At full density the play page's effect panel (`#panel-visualizer`) has a top margin that grows
with the window's height, `clamp(0px, 4vh - 24px, 24px)` in `css/amp.css`: none below 600px, 8px at
800px, 16px at 1000px. It is on the tab panel, so a theme's backdrop there moves down with it.
Compact density has none.

### Audio Device

The standalone app's audio and MIDI device controls (`core/ui/ts/settings/audioDevice.ts`,
engine side `juce/source/StandaloneAudioSettings.cpp`; Soundshed Nano Q's standalone answers the
same messages from `nanoq/src/StandaloneDevices.cpp` over clap-wrapper's RtAudio host, with the
gaps listed there and in [plans/nano-q.md](plans/nano-q.md)). They replace JUCE's Audio/MIDI
Settings dialog: that is a window JUCE draws itself, which on Android cannot share the screen
with the WebView, and which elsewhere looks nothing like the app. The approach follows the
tone3000 plugin's `StandaloneAudioSettings`: the engine owns every device decision and sends
the whole setup back as one snapshot, and the UI keeps no device state of its own.

The section shows only when `environment.audioDeviceSettings` is true (the standalone app).
In a DAW the host owns the devices. The Android apps of Nano Q and the Rust Rune UI set only
`environment.midiDeviceSettings`: they have the MIDI half (`setMidiInputEnabled`, `setMidiOutput`)
and Android chooses the audio devices, so their native UIs show the MIDI Devices card alone. It is
true wherever `audioDeviceSettings` is.

**Same semantics as JUCE's dialog**, so a setup made in one reads back unchanged in the other:
driver type; input and output device, or one "Device" for drivers such as ASIO that open both
sides together; the active channels, picked in groups as wide as the plugin's main bus (stereo
pairs), at most one group per side; sample rate and buffer size from the device's own lists
(the shown value is what the device runs at); the driver's control panel, a device reset and
the test tone; MIDI inputs and the MIDI output; and the holder's feedback-loop input mute.
The MIDI inputs are one full-width row per port (names are long), so the list has a
*MIDI Inputs* heading of its own above it; with no port it still shows, over the word
**None**, so the section never looks as if inputs were left out.
A list the device offers only one entry for is shown disabled, with a line saying who sets it
(an ASIO driver's buffer size, Windows shared mode's sample rate).

**What it does that the dialog did not:**
- *Input mute, remembered per device pair.* JUCE keeps the mute only on desktop and starts a
  phone muted on every launch. Here a pair seen for the first time is muted only if it looks
  like a built-in microphone playing into speakers (device names containing "microphone" and
  "speaker", on every platform); a mute set by hand sticks for that pair. On the first run
  with this in place, a desktop keeps the mute its JUCE dialog last saved.
- *Saves straight away.* JUCE writes the device setup on a clean exit, which a phone rarely
  gives an app; every change here is written to the settings file at once.
- *Android record permission.* If it was refused, an alert offers to ask again, and the input
  side is reopened once it is granted — including when it is granted from the system settings
  while the app keeps running.
- *MIDI ports that come and go.* The MIDI inputs and output turned on here are remembered
  (`soundshedMidiDevices` in the settings file) and reopened whenever they appear: switched
  on or plugged in while the app runs, or present at the next launch. JUCE's device manager
  reopens a returning port only if the setup it loaded at startup named it, and keeps a dead
  connection to a port that went away, which it still reports as enabled. A port is matched
  by identifier, else by name. Desktop only: on Android the holder opens every MIDI input
  that appears.
- *Latency and dropouts.* The driver's reported input and output latency, and its dropout
  count while the section is on screen.

Errors from a request appear in an alert at the top of the section, with a Reset Device
button, and stay until the next request.

### Input Levelling

The live product uses named input levelling profiles instead of the older NAM interface calibration reference model. They are edited in the flyout under the input meter (the chevron), on its Levelling tab. The feature was called Input Calibration until 1.6.0, and the code, settings keys (`audio.userInputCalibration.*`) and messages still use that name, so saved profiles carry over.

**Behavior**
- A profile stores one fixed gain value in dB.
- The active profile applies that gain once at the mixer input before the pre-chain and preset graphs.
- While levelling training is active, the live levelling gain is bypassed temporarily so the capture reflects the raw input.
- The engine owns the profiles, the training and the trim maths (`core/src/controller/PluginControllerInputLevelling.cpp`): it follows the raw input's peak on the audio thread (`InputLevelHold`, armed only while training, so it works with signal diagnostics off), and saves the captured peak under the name the UI sends. The web UI (`core/ui/ts/settings/inputCalibration.ts`) and Soundshed Nano Q (`nanoq/src/ui/settings/InputLevelling.cpp`) only draw what it reports and send commands.

### Advanced DSP Level Targets

Two advanced settings affect runtime level behavior immediately:

- **Nominal Operating Level**: shared loudness target used by NAM output normalization when resource-owned normalization data is unavailable.
- **Output Protection Ceiling**: final ceiling used by mixer output protection.

**Defaults**
- Nominal operating level: **-18 dBFS**
- Output protection ceiling: **-1 dBFS**

## Parameter Controls

| Control | Usage |
|---------|-------|
| Knob | Continuous parameters (gain, drive) |
| Slider | Linear parameters (trim, mix) |
| Toggle | On/off states (bypass) |
| Dropdown | Selection (effect type, category) |
| Button | Actions (load, save, browse) |

The knob widget itself is `core/ui/ts/knob.ts` (`GenericKnob`): drag to change,
double-click to reset, double-click the value to type an exact one. It lives
apart from `controls.ts` so any module can use one without importing that file
and joining an import cycle with it; `controls.ts` re-exports it for the modules
that already import it from there.

### EQ panel (`core/ui/ts/eqPanel.ts`)

**One EQ UI, however many EQs the app grows.** `EqPanel` is the whole
parametric control surface — the band knobs, the draggable curve, the enable
toggle, an optional reset — and it is what both the Global EQ modal and the
Practice Tool's Backing Track EQ render. Adding an EQ to a future feature means
writing a binding, not another panel.

- **The binding is the only thing a feature supplies.** An `EqPanelBinding` says
  where the values live (`readParams`) and how a change reaches the engine
  (`writeParams(changed, commit)`), plus the same pair for the enabled flag.
  The Global EQ binds to the post-chain `global_eq` node and sends
  `setGlobalChainParam`; the Practice Tool binds to `uiState.practiceTool.eq`
  and sends `setPracticeToolEq`, coalescing in-progress drags (`commit: false`)
  and flushing at the end of a gesture. Neither owns any control code.
- **The bands come from the topology, not from markup.** Rows are generated from
  `EQ_BAND_KEYS` / `EQ_BAND_RANGES` / `EQ_FREQ_DEFAULTS` in `eqBands.ts`, which
  already mirror `ParametricEQEffect`, so a band added there appears in every
  panel. Host markup is one empty div. Knob ids are namespaced by `idPrefix` so
  two panels can be open at once without colliding. A band's shape opens the effect
  panel's own picker flyout (`enumPicker.ts`) with a definition built from `eqBands.ts`.
- **More than four bands show one at a time.** Given a `bandPickerHost`, the panel
  offers 4, 6 or 8 bands (the `bands` parameter) and, past four, draws the band
  buttons (`eqBandStrip.ts`) and hides every band but the picked one. The effect
  editor uses the same buttons over its own controls (`paramsPanel/eq.ts`). Which
  band is picked belongs to the page and is never saved. It is also the one band whose
  Q handles the curve draws (`EqCurveInteraction.setSelectedBand`), with four bands as
  with eight, once it has been tapped. Nano Q's bands are in
  `uiclient/EqBands.h` and Rune's in `eq_bands.rs`.
- **Curve and knobs stay in step.** Dragging a band handle updates its knobs and
  vice versa; a `syncing` guard stops a render echoing the whole curve straight
  back to the engine. The curve is built lazily, because a canvas inside a
  `display: none` modal measures zero and would draw nothing.
- **Dimming is the component's.** It toggles `is-eq-enabled` on its bands host
  whenever the flag changes, so a panel outside an `.eq-section` gets the
  disabled affordance without the host arranging for it.
- **The live spectrum is the component's too.** Given a `spectrumSource`, the
  panel draws the source node's *input* behind the curve while the curve is on
  screen (an `IntersectionObserver` on the canvas), so the user sees where the
  energy is before the EQ touches it. The Global EQ passes its post-chain node;
  the Practice Tool passes none, having no graph node to tap.

### EQ spectrum backdrop (`core/ui/ts/eqSpectrum.ts`, `core/ui/ts/eqPlot.ts`)

Every EQ curve — the Global EQ, and a Parametric or Graphic EQ in the chain —
shows a live spectrum of what is arriving at that EQ, on the same log frequency
axis as its handles (`eqCurveFreqToX` is the one mapping for both).

- **One watch for the whole UI.** The engine taps one node at a time.
  `subscribeEqSpectrum` keeps a stack: the newest subscriber is the one served,
  a displaced one is told it has nothing, and it gets the feed back when the
  newer one goes, which is what the Global EQ modal over a node's panel needs.
- **Only while visible, and never stuck on.** `EqSpectrumWatcher` subscribes
  while its canvas is on screen. The watch is a 5 s lease renewed every 2 s, a
  dropped subscription is released after 250 ms (so a panel rebuild does not
  restart the tap), and a spectrum that stops arriving is cleared after 500 ms.
- **Where it comes from.** `SpectrumTap` (`core/src/dsp/SpectrumTap.h`) copies
  the node's input into a ring on the audio thread and nothing more; the FFT
  (~6 Hz bins, whatever the host block size), log binning and attack/release
  smoothing run on the message thread in `TelemetryPublisher`. It is separate
  from the Signal Analyzer's spectrogram, which resolves no finer than the block
  size. A node inside a composite being edited has no spectrum.

### DSP status readouts (`core/ui/ts/dspStatusReadout.ts`, `outputStatus.ts`, `nodeLoudness.ts`)

Two readouts show live DSP figures as a row of tiles: an effect's (the meter
button on its panel) and the app output's (the chevron under the output meter,
below the mute button, a flyout hung from the body like the input mode one).

- **The user picks the tiles.** Each tile has a × that removes it; the + after
  them opens a menu of the figures not shown, grouped Levels, Loudness and DSP.
  The choice is an app setting per readout (`ui.dspStatus.items`,
  `ui.outputStatus.items`), so it lasts and follows the user into every
  instance. An effect's readout starts with Peak, RMS, Processing and Latency;
  the output's with DSP load, Load peak, Latency, Peak and RMS.
- **What the output's figures are.** Peak, RMS, headroom and loudness are of the
  app's output after the master volume, measured where the output meter measures
  it. Processing and Latency are the whole chain's. DSP load is the chain's
  processing time as a share of real time, averaged; Load peak is the heaviest
  single block in the last 10 s (`peakDspLoadPercent`), which the averaged and
  sampled figures miss.
- **Free unless shown.** Loudness is measured only while a readout is open and
  shows a loudness tile; an effect's watch follows the selected node, and
  `updateSelectedNodeDspStatus` re-points it on every refresh, which costs nothing
  when nothing changed. With no watch the audio thread pays one pointer load per
  node; with one, two copies of one block, made after that node's timing so its
  reported time is unaffected. The load peak is the per-block chain times the
  executors already measure, summed in the mixer.
- **Redraws wait for the click.** Removing or adding a tile redraws the row on the
  next frame, and the + menu closes before it applies a choice, so the compact
  Controls sheet's outside-click check never walks up from a detached node.
- **Where it comes from.** `LoudnessTap` (`core/src/dsp/LoudnessTap.h`) copies the
  node's output into a ring on the audio thread. `StreamingLoudnessMeter`
  (`core/src/dsp/Loudness.h`) does the K-weighting, the 100 ms granules and the
  gating on the message thread when `TelemetryPublisher` reads it at 10 Hz.
  Its integrated value agrees with the offline meter `measurePresetLevel` uses.
  The output's loudness comes from a tap of the same kind on the mixer's output.
- **What the numbers mean.** Each is a dash until its window has filled, or for
  silence. Integrated runs from when the readout opened on that node: moving to
  another node, or closing and reopening it, starts it again, and so does a preset
  swap, which is a new signal. A graph that sleeps on silence counts as silence.


### Waveform range selection (`core/ui/ts/waveform/`)

**One two-handle range gesture, shared by every waveform editor.** The Practice
Tool's loop editor and the Riff Capture crop editor present the same interaction —
two handles dragged across a canvas — and used to implement it twice. The copies
drifted, and each had learned a lesson the other had not: the Practice Tool had a
handle hit radius and a click/drag threshold, the Riff editor had Home/End keys,
and dragging one handle past the other was broken in both, differently.

- **Three modules: model, gesture, picture.** `range.ts` is headless — no DOM
  beyond a pointer-to-ratio helper, no bridge, no state — so it unit-tests
  directly. `rangeSelect.ts` owns which handle is being steered, when a press
  becomes a drag, and when a gesture is finished. `render.ts` draws the canvas.
  Hosts keep the range and say what it means; they track no drag state and make
  no canvas calls of their own.
- **One themed palette, two emphases.** Every colour resolves from CSS custom
  properties (`--waveform-*`), the same way `eqCurve.ts` does, so the three themes
  restyle these canvases without touching TypeScript. Callers name meanings — an
  active range, a candidate range, a recording in progress — never colours.
  Defaults live in `variables.css` and are the dark values, so dark needs no
  override; light and classic override in `css/waveform.css`, alongside the rest
  of the component (`themes/light.css` is already a thousand lines and should not
  keep growing). The palette is resolved once per theme, not once per draw:
  `getComputedStyle` forces a style recalc and the Practice Tool repaints every
  animation frame while a track plays. Both editors repaint on the `themeChanged`
  event, because a canvas does not restyle itself. The one deliberate divergence is what a range does to
  what it covers: a loop region *tints what it includes*, a crop range *darkens
  what it will discard*. Those say different things, so both are kept — and they
  sit on opposite sides of the trace to match, a shade going down before it so the
  excluded peaks stay legible, a tint over it because it is colouring what it
  covers. Stereo lanes are just `lanes.length`, and the Riff editor's recording
  overlay is `traceLimitRatio` + `shadeAfterRatio` + a coloured playhead rather
  than a second code path.
- **Crossing swaps and retargets.** `clampRatioRange` reports a `swapped` flag when
  the bounds arrive inverted, and the controller flips the steered handle in
  response. Without the flip a caller keeps writing the bound it is no longer
  holding, so every subsequent event re-crosses — the Practice Tool's region used
  to shrink to one pointer-step wide and slide along, and the Riff editor's
  trailing marker was dragged onto the leading one, destroying it.
- **Steps are seconds, not ratios.** Both editors used to nudge by a fraction of
  the material, so the same arrow key moved 10ms on a short riff and half a second
  on a long backing track. Hosts now declare `nudgeStepSec` and supply duration.
- **The host decides what the gesture means.** `onCreate`/`onSeek` are optional:
  omit `onSeek` and a click does nothing (the Riff editor has no transport to seek).
  `onCommit` fires once at the end of a gesture — including after a burst of
  keyboard repeats collapses — which is where a debounced send is flushed and
  state persisted.
- **Pointer events, with capture.** Same reasoning as `pointerDrag.ts`: touch and
  pen work, and a drag survives the pointer leaving the canvas or the window. The
  shared `.waveform-range` class (`css/waveform.css`) carries the cursor rules,
  including the `is-resizing` affordance that only appears once a press is held
  past `CURSOR_HOLD_MS`.

## Effect presentation (`core/ui/data/effect-presentation.json`)

How each effect and category looks is one data file, shared with Soundshed Nano Q so the
two UIs cannot drift: the FX library's categories (order, name, colour), the icon for each
category and effect, the chain node's colour class, the gear categories shown as amps, the FX
library category a blend is listed under, and the effect view's background gradient and stock
artwork. Effects are keyed by their `EffectGuids` constant, with the guid alongside.

- **Web UI:** `node tools/gen-effect-presentation.mjs` writes it as typed constants to
  `core/ui/ts/generated/effectPresentation.ts` (never edit that by hand). `fxSelector.ts`
  (`CATEGORY_METADATA`, the blend categories), `iconAssets.ts`, `signalPath/nodeTypes.ts` (node
  classes, `getNodeCategory`) and `signalPath/visualization.ts` build their tables from it. The
  file's images are relative to `core/ui`; the web UI prefixes them with `../`, and turns each
  `visualBackground` pair into `linear-gradient(145deg, <first> 0%, <second> 100%)`.
- **Nano Q:** `core/src/uiclient/EffectPresentation.cpp` reads the file at run time.
- **Checks:** `npm run check:presentation` (part of `npm run verify`, and in CI) runs
  `tools/check-effect-presentation.mjs`. It fails when an effect's name or guid is not in
  `core/src/dsp/EffectGuids.h`, a category the file refers to is not defined, a colour is not
  `#rgb`, `#rrggbb`, `rgb()` or `rgba()`, an icon or image file is missing, or the generated
  module is out of date. An icon the file names must also be an `IconKey` in `iconAssets.ts`,
  or the typecheck fails.

To change an effect's look, edit the JSON, then run the generator.

## Signal Chain Editor Notes

- To create parallel paths, add the **Splitter** effect from the Utility category. The join **Mixer** node is inserted automatically and is not user-addable.
- A split starts with two branches. Selecting the splitter shows a **Branches** control (2, 3 or 4, one per mixer input), built by `signalPath/paramsPanel/splitBranches.ts`; it sends `setSplitBranchCount`. A count below the number of branches holding effects is disabled. The chain draws each branch's route from the splitter and into the mixer for any count (`css/signal-path/parallel.css`): elbows on the outer branches, a T on the middle ones.

### The FX library and replacing an effect (`core/ui/ts/fxSelector.ts`, `signalPath/replaceChooser.ts`)

The FX library (Add FX…) drops over the chain. Its effects are dragged onto a connection to
add them, or onto a node to replace it. The labelled Close button in its header and Escape
close it; Escape counts only from the library or the chain (or nothing focused), so Escape in
a dialog over them closes just the dialog.

- **Replacing.** Double-clicking a node opens the library on that node's category to replace
  it: the title names the node, the effect in it now is marked Current, and a click on another
  effect (or Enter on a focused one) replaces the node and closes the library, with no drag.
  The replacement goes through the same path as a drop on the node, and its controls come up
  as an added effect's do. Choosing the Current effect closes without a change, so a model or
  dialled-in settings are not reset by accident. Dragging still works while replacing.
- **When it stops replacing.** Closing the library, opening it from Add FX…, or the node going
  away (deleted, or another preset shown) leaves an ordinary library. An effect dropped on the
  node meanwhile retitles it. A splitter or mixer cannot be replaced, so double-clicking one
  opens the ordinary library.
- **The + chooser.** A + between two nodes opens the same library as a flyout hung from that
  button (`signalPath/addEffectDropdown.ts`): one effect per row, a click (or Enter, or Enter
  in the search for its first match) adds it at that point and closes the flyout. Its effects
  can be dragged too. It follows its + across re-renders, closes once that insertion point is
  gone, and closes on Escape or a click outside. Both are one `FxBrowser`
  (`fxLibrary/fxBrowser.ts`) over one catalogue (`fxLibrary/catalog.ts`), so they list the
  same effects, blends, custom effects and composites.
- **Favourites and Recent.** Every effect has a heart; the rail's first two tabs list the
  favourite effects (in the order they were added) and the last 12 put in the chain by a
  drop, a pick or a replacement (most recent first). Both are keys in the UI settings
  (`uiSettings.fxFavorites`, `uiSettings.fxRecents`; `fxLibrary/favorites.ts`), so they are
  shared between instances like the other UI settings. A key whose blend or custom effect has
  been deleted is skipped, not removed. The flyout opens on Favourites when there are any,
  else Recent when it has anything, else the category last browsed there.

### Wrapping the chain (`core/ui/ts/signalPath/chainRow.ts`, `css/signal-path/wrap.css`)

The toggle in the chain bar's top-right corner (`#signal-path-wrap-btn`) wraps the chain onto
more lines instead of scrolling it sideways. The choice is remembered per display density: at
full density it is `uiSettings.signalPathWrap`, off unless set; at compact density (small
displays) it is `uiSettings.signalPathWrapCompact`, on unless set to false. The toggle changes
the one for the density on screen, and the chain follows as a window crosses the compact
threshold. Both are the web UI's own.

- **Segments.** The main row is built from `.signal-chain-segment`s: the input, then each
  connector with what it leads into. A splitter's segment also carries its parallel block and
  join mixer, because the branch routes reach under both. Unwrapped, a segment is
  `display: contents`, so the row lays out as the flat list it always was; wrapped, the row
  breaks only between segments. A line never ends on a connector, and each later line starts
  with the connector (and "+") leading into its first node.
- **Return routes.** After layout, `updateSignalChainWrapRoutes` groups the segments into the
  lines the browser made and draws an SVG path from each line's end, round under it, to the
  next line's start. It also narrows the row to its widest line, which keeps every line break,
  so the container centres the block. A `ResizeObserver` on the rendered chain redraws the
  routes when the bar's width or a segment's size changes; it is re-armed only for a newly
  rendered chain, because observing always reports once.
- **Height.** The bar grows to show every line, up to half the window, and scrolls beyond
  that. On the compact chain stage the chain has the whole stage and scrolls within it.
- **Dragging between lines.** Moving a node to another line is a vertical drag, which is also
  the bypass flick. A drag released on a different line with no drop target does nothing
  (`releasedOnAnotherLine` in `signalPathDropTargets.ts`); a flick that ends on its own line,
  between lines or off the chain still toggles bypass.
- **What still scrolls sideways.** A single segment wider than the bar, in practice a
  parallel block on a phone, cannot be split.

### Chain undo/redo and A/B (`core/ui/ts/signalPath/history.ts`, `historyModel.ts`)

Undo/redo over the active preset's signal chain — nodes, wiring, parameters,
bypass and per-node config — plus an A/B pair of chains in the footer
(`#footer-chain-history`; at compact density, the OPTIONS sheet's Chain row). Not to be confused with the preset **navigation**
history in `presets.ts`, which steps between presets and restores nothing
unsaved.

- **What is recorded.** Every chain edit ends up on `uiState.activePresetDraft`
  (or the focused mixer slot). Rather than instrument each of the ~20 senders
  that can change it, the module listens for `presetDirtyChanged` — raised by
  `setPresetDirty()`, which all of them call — and, after a 320 ms debounce,
  compares the live graph's signature with the top of the stack. An unchanged
  graph records nothing, so a broad trigger is harmless and cannot miss a path.
  The debounce also lets a topology edit's engine round trip land first, and
  coalesces a knob drag into one step.
- **How a restore is applied.** Reloading the whole preset rebuilds the DSP
  graph and every NAM model, which is audible. So a restore whose topology
  matches the live chain is replayed as targeted
  `updateSignalPathNodeParam` / `...Bypass` / `...Config` messages instead;
  only a structural difference — added/removed/reordered/replaced nodes,
  changed edges or gains, a swapped resource — falls back to a full
  `loadPreset`. `diffNodeStates()` decides, returning `null` for anything the
  targeted messages cannot express.
- **A and B.** Two independent stacks, one live at a time, both seeded from the
  preset as loaded. Switching applies the other slot's current chain and leaves
  each cursor untouched, so A/B is a comparison rather than an undo step. The
  ⇄ button forks the live chain into the other slot as an undoable step there.
  Loading a different preset or scene re-seeds both and makes A live.
- **Dirty flag.** A full restore round-trips through `loadPreset`, whose
  `presetLoaded` echo overwrites `uiState.activePresetSnapshot` — the app's
  record of the preset as last saved. History puts the real one back afterwards
  and recomputes the flag, so stepping back through edits does not silently
  look like a save and drop the discard-changes prompt.
- **Keys.** Ctrl/Cmd+Z undoes, Ctrl/Cmd+Shift+Z and Ctrl/Cmd+Y redo. Suppressed
  while a text field has focus, while any `.modal` is open (the Layout Designer
  has its own undo on the same chord), and in composite edit mode.

### Spatial panner (`core/ui/ts/spatialPanner.ts`)

The **3D Spatial** effect gets a bespoke widget in its parameter panel, mounted the same
way the EQ curve is (see `updateSpatialVisualization` in `signalPath.ts`).

- **Top-down radar** — azimuth and distance. The listener is at the centre facing up the
  screen; distance rings are logarithmic so the near field, where the cues change
  fastest, is actually draggable. The source puck shrinks with distance and shifts
  colour when it passes behind.
- **Elevation arc** — height, linked back to ear level by a dashed drop line so the two
  views read as one object rather than two unrelated controls.
- **Motion** — while the motion engine is running, the dashed ring is the anchor you
  dragged and the filled puck is what you are actually hearing, driven by the
  `spatialPosition` message. A fading trail shows the trajectory.
- **Honesty** — with `listenMode = Speakers` the elevation pane is dimmed and the rear
  half of the radar is shaded, because the DSP is no longer delivering those cues. The
  header hint switches from "Best on headphones" to say so.
- **Interaction** — pointer and touch drag, Shift for fine adjustment, double-click to
  reset just the axis you clicked, and full keyboard control: arrows pan and tilt,
  Alt+Up/Down changes distance, Home re-centres. The canvas is focusable with a live
  `aria-label` describing the position in words.
- Redraws are coalesced through a single `requestAnimationFrame`; there is no free-running
  animation loop.

### Effect layout selection (`core/ui/ts/layoutPreferences.ts`, `layoutPicker.ts`)

Every effect renders either the **standard** auto-generated controls or a **custom
layout** from the layout library. One button (`.node-layout-switch-btn`) in the effect
shell's meta rail shows which is on screen by its icon and opens a menu
(`signalPath/layoutSwitch.ts`) of **Standard controls**, **Custom layout** and **Choose…**.
`selectStandardControls()` and `selectCustomLayout()` record the choice at the scope of the
rule that decided what is showing (that preset or keyword, else the effect type), since a
broader rule would lose to it. *Custom layout* is `customLayoutEntryFor()`: the first
matching rule that names a layout the effect has, else the library default, else the first
layout; the shared cases in `data/logic-cases.json` hold all three UIs to it. *Choose…* opens
the layout picker popover, the entry point for picking among layouts, their rules and the
designer, so the button stays visible whenever the `EffectLayout` feature flag is on — even
before the effect has any layouts — and otherwise only when the effect has layouts to switch
between.

- **No global off switch** — the layout menu's *Standard controls* replaced the popover's
  *Use Effect Layouts* checkbox (`ui.effectLayoutsEnabled`), which was added after 1.5.0
  and removed before it shipped. The setting is no longer read, so a profile that had it
  off shows its layouts again.
- **Picker** — two radio options, "Standard controls" and "Custom layout". Because an
  effect type can accumulate many layouts, the custom ones sit behind a `<details>`
  dropdown rather than one radio each: the trigger shows the selected layout (thumbnail,
  name, control count, Factory badge) and the expanded list shows all layouts available
  for the node's lookup keys (`effectType::blendId` first, then `effectType`). Picking an
  item writes its id into the custom radio's `value`, which is what Apply reads. The
  popover is appended to `<body>` with fixed positioning because `.default-effect-shell`
  clips its overflow.
- **Rules** — a choice is saved as a preference rule scoped to one of:
  *every use of this effect* (`effectType`), *amps/FX matching a keyword*
  (`keyword`, matched case-insensitively against the node's display name, loaded
  resource/model names and effect name — the picker suggests keywords parsed from
  that same text), or *one preset* (`preset`, pinned to `uiState.activePresetId`).
  Rules are persisted in app settings under `ui.effectLayoutPreferences`.
- **Tabs** — the popover has a **Layout** tab (the options and the "remember this for"
  scope) and a **Rules** tab listing the saved rules for this effect, each with its own
  delete button; there is no bulk clear. The tab bar carries the rule count. Switching
  tabs only toggles `hidden` on the panels, so a pending layout selection survives it,
  and the active tab is held in `openLayoutPicker`'s scope so deleting a rule (which
  re-renders) leaves the user on the Rules tab. *Apply* is hidden outside the Layout
  tab, since it commits that tab's selection.
- **Resolution order** — preset rule → keyword rule (longest matching
  keyword wins) → effect-type rule → layout library default → standard controls. With no rules
  saved the behaviour is identical to the library default, so existing installs are
  unaffected. `STANDARD_LAYOUT_ID` (`__standard__`) is a valid rule target, which is
  how "always use the standard controls for this amp" is expressed.
- **Design actions** — the footer offers *New layout…*, which opens the Layout Designer
  on a fresh auto-generated layout for that effect type (and blend, where applicable).
  A pencil button sits next to the dropdown trigger (edits the selected layout) and next
  to every item in the expanded list, opening the designer on that specific layout via
  `findLayoutById`; on a Factory layout it opens the editable fork the designer creates,
  since factory layouts are read-only. All of these close the popover first — the
  designer is a modal that would otherwise sit under it — and all are driven by the
  picker's optional `onDesignLayout(layoutId | null)` callback, which `signalPath.ts`
  only supplies while the `EffectLayout` feature flag is on.
- The signal-path node avatar uses the same resolver, so the thumbnail on the chain
  bar always matches what the parameter panel will render.
- **Soundshed Nano Q** draws the same layouts (rendering only; designing stays here).
  `core/src/uiclient/EffectLayouts.h` resolves them by the same rules and setting, sizes
  them by `computeLayoutScale`'s rule and holds the colour and image-knob arithmetic;
  `nanoq/src/ui/effects/LayoutView.cpp` draws and plays them, and `EffectLayoutPage.cpp` places them
  in the effect editor with a *Standard / Layout* chooser in its header, which writes the
  rule `selectStandardControls` would (a layout is recorded at the same scope).

### Layout Designer structure (`core/ui/ts/layoutDesigner.ts`, `layoutDesigner/`)

What the designer does is specified in [designers.md](ui-spec/designers.md#layout-designer), for every
UI. In the web UI `layoutDesigner.ts` holds the open design and the selection, and hands the rest out:

| Part | Files in `layoutDesigner/` |
|---|---|
| The surface: panning and zoom, drawing, presses and drags | `surfaceView.ts`, `layoutCanvas.ts`, `surfaceInput.ts` |
| Elements and where they may go, with no drawing in it | `elements.ts`, `geometry.ts` |
| Undo | `editHistory.ts`: a step belongs to an element and a property, and joins the last one like it within a second or while a picker is open |
| Toolbar, Add list, layers, menu, keys, status line | `designerToolbar.ts`, `addList.ts`, `layersList.ts`, `elementMenu.ts`, `shortcuts.ts`, `statusLine.ts` |
| Properties | `elementProperties.ts`, `canvasProperties.ts`, `defaultControlsProperties.ts`, over the rows in `fields.ts` and `colourField.ts` |
| Preview | `livePreview.ts`: the effect panel's own bindings, on the node the designer was opened from. `chainChanged()` redraws it when the model or IR changes |

Nano Q keeps the same rules in `core/src/uiclient/LayoutEditing*`, and Rune in
`nano-rune/src/ui/designers/layout_*.rs`.

### Layout Designer name (`core/ui/ts/layoutDesigner.ts`)

The designer toolbar starts with a **Name** field bound to `EffectLayout.name` — the
title shown in the layout picker and the layout library list. It is committed on
blur/Enter as a single undo step, and again on save so an uncommitted edit is not lost.
Leaving it blank falls back to the effect display name (plus blend name for per-blend
layouts), which is also the name pre-filled for a new layout; forking a factory layout
appends " (copy)" so the two are distinguishable in the picker.

### Layout Designer saving, closing and import (`layoutDesigner/layoutStore.ts`, `layoutImport.ts`)

- **Save waits for the engine.** `saveEffectLayout` is answered by `layoutSaved` or
  `layoutSaveFailed`. The designer disables Save and stays open on either answer, with
  the error on the second one kept in view until the next save. After 15 s without an answer it re-enables Save.
  It closes on the first only when the save was asked for by closing.
- **Closing asks first.** ✕ and Escape (with nothing selected) compare the layout with how it was
  last saved, including a name or value still being typed, and offer to save it. While the confirm (or any dialog) is up the designer ignores the
  keyboard: the dialog marks its Escape handled.
- **Reset keeps identity.** It replaces the design but keeps `layoutId`, `name`, `blendId`
  and `createdAt`, so Save overwrites the layout rather than adding a second one.
- **Background layers** take the lowest free `layerIndex` (`nextFreeBackgroundLayer`), and a
  layout that opens with two layers on one index is renumbered in order.
- **Import does not trust the archive.** `prepareLayoutImport` takes only what has a layout's
  shape. The layout takes the identity of the one open in the designer (its id, effect type and
  blend), so Save overwrites that one and no other. Each image gets a new id and file name
  (plain characters plus a unique suffix), its references are repointed, and it is sent with
  `saveLayoutImage` into the open layout's folder. Manifest names with a folder, drive or
  unknown type are skipped, and the toast counts skipped images and controls that don't match
  the effect.
- **The engine checks again.** `saveLayoutImage` refuses any name that is not a bare image file
  name whose stem is the image id, content that does not start like its type, or anything over
  64 MB (`LayoutSupport.h`). Every save copies each image the layout draws on into its own
  folder (`CopyMissingLayoutImages`, searching other layouts, the legacy shared folder and the
  factory layouts). Before a delete removes a layout's folder, every other layout takes its own
  copy of what it borrowed.

## Looper strip (`core/ui/ts/looper.ts`, `core/ui/ts/looper/`)

Behind the Recording and Looper feature switch (Settings → User Interface → Features) and only in the standalone app
(`looperState.available`). The flag drives the engine: the strip sends `setLooper {enabled}` when
the two disagree. The footer's Loop button opens a strip docked above the footer, so it stays over
every panel: the one-button transport (Rec, then Play, then Dub), Stop, Undo, Redo and Clear; a
summary waveform of the audible layers (scaled to the loudest moment) with the take being recorded
over it, bar lines and the playhead; the state, time, bar and layer count; Press | Armed and
Free | Bars with a bar stepper; a tempo chip (locked under a Bars loop) that opens the metronome;
and Options (count-in, click while recording, after a Bars take, longest loop, timing offset). A
count-in shows the beats left in large type, and Armed pulses.

Layers opens a row per layer, newest first: name (editable), the preset it was played through
(with a marker when the preset or scene changed during the take), level, balance, mute, solo and
remove. Click switches the metronome, which is the loop's click: while a loop has a length the click stops with it, starts again with it in time, and stays on the loop through its wraps. The tone chip re-amps the layer through the current rig (showing its progress), ↺ brings the recorded tone back, and Re-amp all does every layer. The panel's first row is the drums: the metronome's start and stop, level, pan and sound (`looper/drums.ts`). The Export menu saves the loop as WAV files (Mix, Mix × 4 or Each layer: `exportLooperProject`). The Loops menu opens and deletes the saved loops, and lists the riffs, each added as a layer when clicked; the state reads "Adding riff N%" while one is rendered. The strip redraws its markup only when its shape changes (`shapeKey` in `looper.ts`); while
the loop runs it moves the time, bar and playhead in place, and a slider being dragged is left
alone. At compact density only the transport's state button, Stop and Undo and the waveform
remain. The buttons that open the strip (the footer's Loop and the side rail's Looper) take the state as
`data-looper-state`, which colours their icon, and in their name and tooltip, so it can be read with the
strip shut. The transport buttons and the loop level have the MIDI Learn menu. The first `getLooperState` is sent after `uiReady`, since replies sent before the page
registers its receiver are lost.

## Tones Panel Notes

**Four tabs** (`core/ui/ts/tonesPanel/tabs.ts`, strip in `ui-components/panels/sharing-panel.html`):
**Community Presets** is tone sharing, everything below this paragraph; **Your Presets** is the
presets on this machine as a grid of cards with the folders down the side
(`tonesPanel/localPresets.ts`); **Tone 3000** is the full Tone3000 browser (`tone3000Browser.ts`),
which used to be Settings → Library's first tab; **Models & IRs** is the library and the user's
folders on one page (`tonesPanel/models/`, panel `ui-components/panels/tones-models.html`).

- **Models & IRs** replaced the Resource Library and Local Folders tabs. A rail down the left
  picks the source: the library (All, Favourites, each saved filter) or the folders (All folders,
  which is the whole local index, and each saved folder). The source is also the search scope.
  One toolbar serves every source (search, Kind, favourites, Tags, Sort, a Filters popover and a
  ⋯ tools menu); at compact density, or when the page is 660 px wide or less, the rail becomes a
  drop-down at the start of the toolbar.
- **Collections**, at the end of the rail, are the blends, effect layouts and composite effects, which
  used to be a tab in Settings. `models/collections.ts` shows one in place of the files; the lists
  still belong to `blendManager.ts`, `layoutManager.ts` and `compositeEditor.ts`.
  Every row, library entry or file, is drawn by `resourceBrowser/resourceRow.ts`, which the slot
  dialog uses too, with the same actions (listen, favourite, details, ⋯ menu; a file also has
  "Add to library"). The library list is filtered and sorted in the page (`models/model.ts`); a
  folder source asks the engine with `queryLocalIndex` a page at a time and fetches the next as
  the list nears its end. Where it was left is the shared setting `resources.modelsIrs.source`
  (`library:all`, `library:favourites`, `library:saved:<name>`, `folders:all`,
  `folders:root:<id>`), which Nano Q's page reads and writes too. The design is
  `docs/plans/models-irs-page.md`; Nano Q's page is `nanoq/src/ui/library/ModelsIrs*.cpp` over
  `core/src/uiclient/ModelsIrs.h`.

- Community Presets and Tone 3000 follow the Online Tones feature; Your Presets has
  none, so the Tones panel itself is always available and falls back to it.
- A tab starts (its first request to a server, its first render) only once it is on screen: when
  it is picked with Tones open, or when Tones opens on it. Selecting one while Tones is closed,
  as a restored view does, only marks it.
- The tab is `uiViewState.tonesTab` (`community`, `local`, `tone3000` or `models`; a stored `resources` or `folders` opens `models`). `switchMainPanel`
  takes `"tones-community"`, `"tones-local"` and `"tones-tone3000"` to open Tones on a tab, and
  everything that means "go to tone sharing" uses the first; plain `"sharing"` opens the tab
  Tones was left on. navigation.ts reaches the panel through `tonesPanelLink.ts`, because the
  panel loads presets and preset loading imports navigation.
- Your Presets and the library under the preset name are one list in two places
  (`presets/listView.ts`): rows (`presets/presetRows.ts`), folder tree (`presets/folderTree.ts`), search,
  source, tags and sort are shared, so each always shows what was chosen in the other. Both redraw
  when the library does (`onPresetUIRendered` in `presets/refresh.ts`), if they are on screen. Rows
  are drawn a part at a time as they come into view (`growingList.ts`): with 4000 presets, drawing
  them all took 0.7 s for each letter typed in the search.
- **Tone 3000 asks Tone3000 as little as it can** (`tone3000BrowserCache.ts`). Every page of
  results shown in the last hour is kept in memory under its request (mode, category, search,
  sort, page), and the one last on screen is also in localStorage, so a category, the sort, a
  page, the mode, coming back to the tab and reopening the app all reuse what was fetched.
  A request goes out only when there is nothing under an hour old for what is being shown, or
  when the user presses Search (or Enter in the field) or Refresh, which sits beside the
  results' age ("Updated 12 min ago"). The cache is looked up before a session is started, so
  cached results cost no session request either; Details and Import start one when needed.
  A tab left open past the hour is not refreshed until it is shown again. The first search can
  run before the app settings say how to reach Tone3000 (a restored view); it then waits and
  `retryTone3000BrowserAccess` runs it when they arrive.
- **The Tone 3000 tab opens on Discover** (`tone3000Discover.ts`, `tone3000DiscoverModel.ts`,
  `css/tone3000-discover*.css`), with Search and Favourites beside it. Discover is a hero
  carousel of this week's trending top 10 with the "Hot list" chart beside it, and "Creators",
  the most downloaded creators. It is two requests (`tones/trending`, `users?sort=downloads`),
  kept together for an hour in memory and localStorage (`guitarfx.tone3000Discover.v1`) and
  fetched again only when stale or on Refresh/Retry; an answer with a failed part is shown but
  not kept. The carousel advances every 8 seconds, paused on hover or keyboard focus and stopped
  under reduced motion. A creator opens Search limited to them
  (`creators=<username>`, categories hidden, a "Tones by" chip clears it); the creator is part of
  the cached request's key. Typing a search on Discover moves to Search. The last search is
  restored behind Discover, so Search shows it again from the cache.
- **A tone opens as a page of its own** (`tone3000TonePage.ts`, `tone3000TonePageModel.ts`,
  `css/tone3000-tone-page.css`), in place of the old Details dialog, from Discover's Details and
  from a search card's Details. It covers the tab's list (Back, or Escape, returns to it and names
  where it goes): a banner over the tone's blurred picture with the title, creator, facts (hot-list
  rank, models, licence, published date, whether it is in the library), the stats and Import /
  Import & create blend / Tone3000 ↗; the description (clamped, Show more), captured gear and
  tags, each a search; the model list, with the models not yet in the library ticked; then "More
  from <creator>" and "Similar tones" (the captured gear, else the first descriptive tag kept to
  the tone's gear) as poster rows. A poster opens its tone's page over this one and Back steps
  down the stack. Requests: the model list once per page (kept with it, so a slow list never lands
  on another tone's page), and one search per row, sent when the row scrolls into view and kept in
  memory for an hour, so a second tone by the same creator sends none for its first row.
  `tone3000Markup.ts` (avatars, creator links) and `tone3000LibraryStatus.ts` (what is imported)
  are shared by the cards, Discover and the page.
- Each tab fills the panel and has one scrolling region (`css/tones.css`); at compact density a
  tab scrolls as one, as the Community sections do. The card grids set `grid-auto-rows:
  max-content`: their cards clip their corners, so with `auto` rows a grid of fixed height
  shrinks them rather than scrolling.

**Presets** (browse mode `items`) is the community preset search, and an empty search is its
default list: the newest presets from `/items`, paged with Load More. While nothing is searched
or tagged, the featured packs from `/home` sit over that list as a strip that scrolls sideways;
`/home`'s preset rows are not shown, the list covers them (`featuredPackRows` and
`loadStandardBrowsePage` in `toneSharingPanel/feed.ts`). A failed `/home` leaves the list on its
own. There is no separate Featured or Community Presets section any more.

**Cards or List.** The switch under the sections (beside the chips at compact density) lays
every section's results out as cards or as one line each (title, chips, creator, actions), so a
small screen shows many more. The choice is the `toneSharing.feedLayout` app setting and a
class on the feed (`applyFeedLayout`); its styles are `css/tone-sharing-list.css`.

## Jam Panel Notes

### Practice Tool (`core/ui/ts/practiceTool.ts`, `core/ui/ts/practiceTool/`)

A fourth Jam-panel section (alongside backing-track search, Scales, and the Riff
Library) that loads a local audio file — a WAV, AIFF, or MP3 backing track — and
mixes it directly into the native audio engine post-chain, independent of the
guitar signal path, with its own tempo (speed) and pitch controls and a set of
named loop regions for drilling difficult passages.

`practiceTool.ts` is the facade — waveform, loops, transport, faders. Behind it,
`practiceTool/projects.ts` owns all persistence (the per-file loop store and
saved projects) plus the seams the panel can only *request* through,
`practiceTool/projectsPanel.ts` is the project bar's controls,
`practiceTool/projectLinksPanel.ts` is the selected project's Links section,
`practiceTool/faders.ts` is the four faders and the debounced sends they share,
`practiceTool/eq.ts` / `eqSend.ts` / `eqModal.ts` are the backing-track EQ's
state, its engine sends and the binding that points the shared `EqPanel` at it,
`practiceTool/trackImport.ts` is the drop zone and the reset confirmation the
Browse button shares with it, and
`practiceTool/playhead.ts` dead-reckons the track position between transport reports,
`practiceTool/tab.ts` (over `practiceTool/tab/`) is the tab view (see
[practice-tool-tablature.md](practice-tool-tablature.md)), and
`practiceTool/types.ts` holds the state shapes (re-exported from `ts/types.ts`).
None of those import the facade back. `eq.ts` additionally takes no bridge or
DOM import at all, because `state.ts` seeds the default EQ from it and
eq → bridge → state would otherwise close a cycle.

- **Engine has no loop library.** The engine only ever knows the *currently-active*
  loop's bounds and an on/off flag (`setPracticeToolLoopRegion`/`setPracticeToolLooping`).
  The full named-loop list — add, rename, delete, and the section-name templates — is
  100% client-side state, persisted via `setAppSetting` under
  `practiceTool.loops`, keyed by a fingerprint of the loaded file (`path` +
  `durationSec`, the only stable identifiers `practiceToolFileLoaded` provides) so
  loops reappear when the same file is reopened. No message round-trips through the
  engine for loop CRUD.
- **List, not overlay bands.** Because loops can legitimately overlap (a short lick
  nested inside a longer solo region), the saved-loop list is the source of truth
  rather than always-visible waveform bands. The waveform only ever shows one
  editable start/end handle pair at a time — whichever loop is selected in the list
  (or, with none selected, the in-progress drag-selection for a new loop). The
  handle gesture itself is the shared one in `ts/waveform/rangeSelect.ts`, the same
  controller the riff-take trim editor in `riffLibrary.ts` drives.
- **Selecting = activating.** Clicking a loop row applies the loop's own track
  settings, then sends `setPracticeToolLoopRegion` with `restart` — region, looping
  and the jump to its start as one engine change — and shows its handles on the
  waveform for fine-tuning. Sent as three messages (seek, region, looping) the render
  thread could act on the seek while the previous loop's bounds were still live and
  wrap straight back into that loop. Engine-side every jump (seek, loop selected, new
  file) restarts the time-stretcher pre-rolled at the target (`JumpTo`): streamed
  through, a jump played ~120 ms of the stretcher's history — the audio from before
  it — at the top of every loop. Dragging a handle live-updates the loop's bounds
  locally and re-sends the region (debounced, no `restart`) if it is the active loop.
  Clicking the already-active loop's row deactivates it (`setPracticeToolLoopRegion`
  with bounds omitted). Each row also has its own ▶, which selects the loop and plays
  it from its start, and turns into ■ (stop, back to the loop's start) while that
  loop plays; it is updated in place from the transport reports, never by rebuilding
  the list.
- **Each loop keeps its own track settings.** A loop records Volume, Balance, Speed and
  Pitch (`settings` on the loop): a new loop takes the current ones, moving a fader
  while a loop is active updates that loop (saved on release), and selecting a loop
  puts its settings back. A loop saved before this existed adopts whatever is current
  the first time it is selected. The EQ stays per track.
- **Starting a new loop from the waveform.** With a loop active, a press outside it
  lets the loop go: a drag sweeps out a new selection, and a plain click moves
  playback there and drops a default-length (`DEFAULT_NEW_LOOP_LENGTH_SEC`) selection
  at that point, waiting on "+ Add Loop". A press inside the active loop seeks (click)
  or does nothing (drag); with no loop active a click is just a seek.
- **Naming.** A new loop (dragged on the waveform then "+ Add Loop", or "+ New Loop")
  is added to the list immediately — auto-named, auto-selected — and opens for
  name/start/end editing inline in its own row, committed on blur/Tab/Enter. There is
  no separate naming dialog. Common song-section templates (`LOOP_NAME_TEMPLATES` —
  Intro, Verse, Pre-Chorus, Chorus, Bridge, Solo, Outro, Turnaround, Breakdown) are
  offered as `<datalist>` suggestions on every name field, so the same control serves
  both naming and renaming. A template auto-suffixes a number against existing loop
  names on the same track (`suggestLoopTemplateName`: "Verse" → "Verse 1", pick it
  again → "Verse 2"), so a whole song structure can be laid down in a few clicks.
  Deleting is likewise dialog-free: the loop goes immediately and an inline
  "Deleted *X*. [Undo]" banner keeps it reversible for `DELETE_UNDO_WINDOW_MS`.
- **Backing-track EQ.** The panel's "EQ" button (next to play/stop) opens its own
  modal — the panel already carries a waveform, a loop list and four faders, and
  a curve editor does not fit alongside them. Everything inside it is the shared
  `EqPanel` component (see below), so it is the same control surface as the
  Global EQ; all this feature adds is the binding. The DSP is likewise the same
  four-band `ParametricEQEffect` the signal path uses, but a separate instance
  owned by `PracticeToolService`
  and applied in `RenderPostChain()` to the popped backing-track frames only —
  the guitar signal never passes through it. Like gain and balance it is applied
  at mix time rather than baked into the render-ahead ring, so it needs no flush
  and a drag is heard immediately; the setters take `mDSPMutex`, which the audio
  callback already `try_lock`s. UI state (`practiceTool/eq.ts`) is keyed by the
  effect's own parameter names end to end, so nothing translates between the
  curve, the saved project and the `setPracticeToolEq` message. Loading a new
  file resets it to flat and off, exactly as it resets the faders. The panel
  button lights only when the EQ is on *and* has real gain on some band, so a
  switched-on-but-flat EQ reads as the no-op it is.
- **Projects.** The bar on the panel's title row saves the whole practice session
  under a name — the loaded track, its loop list, which loop was active, all four
  fader settings, the EQ curve, and (with the "Preset" box ticked) the preset that
  was selected at save time. Also client-side, stored via `setAppSetting` under
  `practiceTool.projects` (`practiceTool/projects.ts`), so nothing round-trips
  through the engine except the file load and the settings sends a recall replays.
  Saving under an existing name offers to overwrite it rather than accumulating
  duplicates. Opening a track (not by recall) fills the name field with the file's
  name, extension dropped. Picking a project in the list loads it — there is no Load
  button. Recall is the mirror of save: if the project's track is already
  loaded its settings are applied straight away, otherwise `loadPracticeToolFile`
  is sent and the project is parked until `practiceToolFileLoaded` answers for
  that path (`consumePendingProjectRecall`) — which is also what lets a recall
  override the fader reset a fresh file load otherwise performs. A track that was
  *dragged* in has no real path to reopen (WebView2 never exposes one), so those
  projects say so and ask for the file to be opened again first. A project's
  preset is reloaded through `applyPresetFromLibrary`, handed in by `main.ts`
  because the Practice Tool cannot import the preset library directly without
  closing a cycle.
- **Links.** The section under the loops and faders keeps web pages with the
  selected saved project — the tablature, a lesson video, the lyrics
  (`practiceTool/projectLinksPanel.ts`, drawn for whichever project the bar has
  selected). Links are stored on the project itself (`links` in
  `practiceTool.projects`), added and removed straight away with no Save, and
  carried over when Save overwrites the project. With no project selected the
  section asks for one to be saved first. Only http(s) addresses are kept — a bare
  `songsterr.com/…` gains `https://` — because the editor opens nothing else; each
  row is a plain anchor, which `main.ts`'s document click handler sends to the
  system browser as `openUrl`.
- **Transport.** Play/pause/stop plus four faders — Volume, Balance, Speed (25%–200%)
  and Pitch (±12 semitones) — each sending its own bridge message per change
  (`setPracticeToolGain`/`setPracticeToolBalance`/`setPracticeToolSpeed`/
  `setPracticeToolPitch`). The faders share one normalized slider domain so every
  control's default sits dead center regardless of how asymmetric its real range is;
  each has an adjoining text field for a typed exact value, and double-clicking a
  slider resets it. Speed/pitch sends are debounced during a drag (each one flushes
  the engine's render-ahead ring) and flushed on release. Looping follows loop
  selection rather than a separate toggle. Playback state itself is authoritative
  from the engine (`practiceToolTransportState`), not assumed optimistically in the UI.
- Gated behind `Features.JamPage` (`features.jamPage.enabled`,
  default on), included in `JAM_PANEL_FEATURE_IDS` so the Jam panel experience as a
  whole still shows if only this section is enabled.

## Shared Thin-UI Backend Services (`UiBackendService` & `UiBackendBlendLayoutService`)

To keep WebView, Nano Q, and Rust Rune thin and prevent business-logic drift, shared non-visual workflows run in `core/src/controller/UiBackendService.cpp` and `core/src/controller/UiBackendBlendLayout.cpp`:

| Message | Direction | Purpose |
|---------|-----------|---------|
| `validatePreset` | UI → Engine | Validates a preset JSON object (or active preset) via `PresetInspect`. |
| `presetValidationResult` | Engine → UI | Returns `{ valid, errors[], json }`. |
| `cleanupPreset` | UI → Engine | Strips unknown/blank fields and normalizes legacy resource refs via `PresetInspect`. |
| `presetCleanupResult` | Engine → UI | Returns `{ cleaned, removedKeys[], normalizedAliases, removedGlobalEq, report[] }`. |
| `duplicatePreset` | UI → Engine | Duplicates any stored preset by ID onto disk with a new UUID and optional folder. |
| `presetDuplicated` | Engine → UI | Confirms `{ sourcePresetId, presetId, name, folderId }`. |
| `getResourceTagFacets` | UI → Engine | Computes tag counts across `ResourceLibrary` + `LocalResourceIndex` and near-duplicate merge suggestions. |
| `resourceTagFacets` | Engine → UI | Returns `{ resourceType, tags[], mergeSuggestions[] }`. |
| `saveResourceFilter` | UI → Engine | Validates and persists a named filter under `resources.savedFilters`. |
| `deleteResourceFilter` | UI → Engine | Removes a saved filter by ID from `resources.savedFilters`. |
| `deleteResourceGroup` | UI → Engine | Deletes unused resources in a group/pack while keeping in-use entries. |
| `resourceGroupDeleted` | Engine → UI | Reports `{ deletedCount, skippedInUseCount, skippedNames[] }`. |
| `armControlMidiLearn` | UI → Engine | Resolves/creates global or per-preset automation slot, enforces slot limits, and arms MIDI learn. |
| `midiLearnArmed` | Engine → UI | Confirms `{ slotId, address, scope }` armed for MIDI learn. |
| `clearControlMidiLearn` | UI → Engine | Clears a control's MIDI mapping and removes empty per-preset slots. |
| `practiceProjectAction` | UI → Engine | Unified Practice Tool CRUD (`save`, `recall`, `delete`, `addLink`, `removeLink`, `jumpBack`, `resetEq`). |
| `scaleGuideProgressionAction` | UI → Engine | Saves or deletes custom user progressions under `scaleGuide.progressions`. |
| `getCollectionUsage` | UI → Engine | Computes usage counts across stored presets, scenes, active preset, and layout rules. |
| `collectionUsage` | Engine → UI | Returns `{ blends, composites, layouts }` usage maps (`inUse`, `count`, `usedBy[]`). |
| `blendToolAction` | UI → Engine | Runs backend blend tools (`matchLevels`, `validate`, `inferParams`). |
| `blendToolResult` | Engine → UI | Returns the result payload for the requested blend tool action. |
| `layoutPreferenceAction` | UI → Engine | Lists, sets, deletes, or resolves `ui.layoutPreferences` rules with keyword suggestions. |
| `layoutPreferenceResult` | Engine → UI | Returns `{ action, rules[], resolvedLayoutId?, activeRule?, sourceNote?, suggestedKeywords? }`. |
| `patchEffectLayout` | UI → Engine | Merge-safe layout save preserving unedited fields (`overlays`, `textLabels`, `shadows`, etc.). |
| `toneSharingAction` | UI → Engine | Dispatches backend Tone Sharing API requests (`fetchFeed`, `auth*`, `getProfile`/`updateProfile`, `getConsent`/`acceptConsent`, `fetchItemDetail`, `fetchPackDetail`, `savePack`/`deletePack`/`publishPack`, `toggleFavorite`, `rateItem`, `adminModerate`). |
| `toneSharingResult` | Engine → UI | Returns `{ action, ok, status, data?, error? }` for `toneSharingAction`. |
| `tone3000Action` | UI → Engine | Dispatches backend TONE3000 proxy/OAuth API requests (`discover`, `search`, `favorites`, `getToneModels`, `creatorTones`, `similarTones`, `toggleFavorite`). |
| `tone3000Result` | Engine → UI | Returns `{ action, ok, status, data?, error? }` for `tone3000Action`. |
| `jamBackingAction` | UI → Engine | Dispatches backend YouTube backing track search (`search`) and canonical `jam.favorites` mutations (`toggleFavorite`, `removeFavorite`). |
| `jamBackingResult` | Engine → UI | Returns `{ action, ok, items?, favorites?, nextPageToken?, error? }` for `jamBackingAction`. |

## Performance Targets

| Metric | Target |
|--------|--------|
| Initial Load | < 500ms |
| View Switch | < 100ms |
| Parameter Response | < 50ms |
| Frame Rate | 60fps |

## Error Handling

| Error Type | Presentation |
|------------|--------------|
| Validation | Inline message near control |
| Operation Failure | Toast notification |
| Connection Error | Status indicator |
| Critical Error | Modal dialog |

## Accessibility

- Tab order for all controls
- ARIA labels on interactive elements
- Keyboard navigation (arrows for lists, Enter/Space for activation)
- Sufficient color contrast, scalable text

## See Also
- [Theme System](theme-system.md) — CSS theming
- [Architecture Overview](architecture-overview.md) — System layers
- [Signal Chain](signal-chain.md) — Graph modification messages
