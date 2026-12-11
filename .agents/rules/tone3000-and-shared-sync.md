---
trigger: model_decision
description: "App-side Tone3000 caching/pagination/import rules, Tone Sharing preview staging, cross-instance shared sync, store-only account settings, and preset authoring guidelines"
---

# Tone3000 Integration, Shared Sync & Preset Authoring

## Tone3000 Client Behaviour & Rate-Limit Hygiene
- **Minimise Tone3000 API queries:** Always check the client cache (`core/ui/ts/tone3000BrowserCache.ts`) before issuing any Tone3000 request (including session initialisation in API-key mode). Results are cached for **1 hour**; fetch only on cache miss, stale (>1 hour) revisit, or explicit user Search/Refresh. Never add polling timers or refetch on tab/category/page switches. Verify request counts over CDP (`Network.requestWillBeSent`).
- **Pagination & A2 models:**
  - Paginated endpoints return `{ data, page, page_size, total, total_pages }` (never request past `total_pages` — returns HTTP 500). Walk all pages via `fetchAllTone3000ModelPages` (`core/ui/ts/tone3000Api.ts`).
  - `models?tone_id=` without `architecture` returns A1/custom models; A2 models require `architecture=2` (note A2 listings do not preserve creator display order; some newer tones are A2-only).
  - Response `gear` values are `amp`, `amp-cab`, `pedal`, `outboard`, `cab`, `space`, `experimental` (filters also accept `full-rig` and `ir`).
- **Remote import & preview invariants (`Tone3000ResourceWorkflowTests`):**
  - `importRemoteResource` computes its own FNV-1a 64 hash via `ModelHasher` (ignoring browser SHA-256 hashes), bumps shared sync for `resourceLibrary`, and never overwrites an existing filename (writes `<stem>-<hash12>.ext`).
  - `previewRemoteResource` (`isZip`) selects the first `.nam`/`.json` or `.wav`/`.ir` entry in zip order; replacing an active preview keeps the original resource intact (do not send `cancelPreviewResource { restoreOriginal: false }` first).
  - Preserve creator attribution, metadata, and licence fields whenever listing or importing tones.

## Tone Sharing Preview Staging
- Tone3000 resources are never embedded in shared archives. Previewing a shared tone (`previewPreset` in `controller/PluginControllerTonePreview.cpp`) stages missing remote models/IRs into `<settings>/data/v1/temp/tone-preview/<stamp>/` with `filePath` set (keeping library `id` so installed library items win), and bakes archive blends (`BakePreviewBlends`) without writing to the user's resource or blend libraries.
- Never prompt for an API key during passive preview staging.

## Account Settings & Cross-Instance Shared Sync
- **Store-only account settings:** Credentials and account-scoped settings (`PluginController::IsAccountSettingKey`: `tone3000.apiKey`, `toneSharing.sessionId`, `jam.youtubeApiKey`, `tone3000.useSoundshedToneSearchApi`) are excluded from DAW host state (`BuildHostState` / `RestoreHostState`) so DAW project files never leak user secrets. Put any new credential under `IsSensitiveDebugKey` or `IsAccountSettingKey`.
- **Closed-editor sync behaviour:** `OnIdle` (`PollSharedSyncState`) only runs while a plugin editor is open. Do not assume an unopened plugin instance's `mAppSettings` is current.
- **Editor-open catch-up (`docs/data-models.md` "Settings Ownership"):** `mSharedSyncVersionLoaded` tracks loaded state separately from `mSharedSyncVersionSeen`. On `OnWebContentLoaded`, `CatchUpWithSharedStore()` diffs against `mStoreAppSettingsSnapshot` (`MergeAppSettingsChangedInStore`) so only externally changed keys merge over project state, and carries automation slot values across `automation.json` reloads. Resource-library reloads call `mResourceLibrary.LoadFromStore` directly (avoiding startup's full NAM header scan on the message thread).

## Preset Authoring & Content Verification
- **Keep few scenes per preset (1–3 max):** Use scenes only for mid-song variations of a single rig (e.g., pedal toggle, lead boost/delay, same-amp channel switch). Put different amps/captures, different effect voicings, different tunings, or comparisons in **separate presets**.
- **Always build from current `HEAD` for content & level checks:** Never author presets, level checks, or audio renders against an outdated Standalone or `AudioSnapshot` binary. Verify the exe's mtime against the latest `core/src` commit and rebuild Release `AudioSnapshot` (`cmake --build core/build --config Release --target AudioSnapshot --parallel`) whenever DSP has changed.
