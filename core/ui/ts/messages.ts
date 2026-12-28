/**
 * Incoming messages from the native host — the routing table and nothing else.
 *
 * Every message type maps to one handler, and the handlers are grouped by what
 * they change in ./messages/. Keeping the table here means the whole protocol
 * surface is readable in one place: if a message type is not in this map, the UI
 * does not react to it.
 */

import { onScaleGuideCatalog, onScaleGuideView } from "./scaleGuide/panel.js";
import { onScaleGuidePlayback } from "./scaleGuide/playback.js";
import { onPracticeToolTabFailed, onPracticeToolTabLoaded } from "./practiceTool/tab.js";
import { Features, isFeatureEnabled } from "./featureFlags.js";
import { onGateLearnStatus } from "./gateLearn.js";
import { onAudioDeviceLevels, onAudioDeviceState } from "./messages/audioDeviceHandlers.js";
import { onDemoAudioRenderFailed, onDemoAudioRenderSaved, onMetronomeBeat, onPracticeToolFileLoaded, onPracticeToolPlaybackEnded, onPracticeToolSmartMetronomeState, onPracticeToolStemsState, onPracticeToolTransportState, onPreviewComplete, onPreviewStarted, onPreviewStopped, onRiffCaptureCanceled, onRiffCaptureProgress, onRiffCaptureStarted, onRiffCaptureStopped, onRiffExported, onRiffExportFailed, onRiffLibraryState, onRiffSaved, onRiffUpdated } from "./messages/captureHandlers.js";
import { onAutomation, onMidiLearnCapture, onMidiLog } from "./messages/controlSurfaceHandlers.js";
import { applyAutoRecordState } from "./autoRecord.js";
import { onLooperLayers, onLooperProjectSaved, onLooperProjects, onLooperState, onLooperWaveforms } from "./messages/looperHandlers.js";
import { DEBUG_SNAPSHOT_SKIP_TYPES, onCaptureDebugSnapshot, onDebugSnapshotWritten, scheduleUiDebugSnapshot } from "./messages/debugSnapshot.js";
import { onCompositeDefinitionAdded, onCompositeDefinitionRemoved, onCompositeLibrary, onCompositePresetList, onCompositePresetLoaded, onCompositePresetSaved, onCustomEffectLibrary, onCustomEffectSaved, onEffectCatalog, onEffectResponse, onGeneratedCustomEffectBundleExportFailed, onGeneratedCustomEffectBundleExportSaved, onIrAlignment, onIrAlignmentResponse, onSimpleCabIrMatch } from "./messages/effectHandlers.js";
import { onLayoutExportFailed, onLayoutExportSaved, onLayoutImageRenditionSaved, onLayoutImageSelected, onLayoutImagesLoaded, onLayoutLibraryLoaded, onLayoutSaveFailed, onLayoutSaved } from "./messages/layoutHandlers.js";
import { onNavigateToToneSharingDeepLink } from "./messages/mixerHandlers.js";
import { onPresetLevelMeasureFailed, onPresetLevelMeasured } from "./messages/presetLevelHandlers.js";
import { onEffectPresets, onPresetArchiveSessionEnded, onPresetArchiveSessionFailed, onPresetArchiveSessionStarted, onPresetData, onPresetDirtyChanged, onPresetExportFailed, onPresetExportSaved, onPresetFavorites, onPresetFolders, onPresetImported, onPresetDetailsUpdated, onPresetList, onPresetLoaded, onPresetRatings, onPresetRecents, onPresetSaved, onSetlistCursorChanged, onSetlists } from "./messages/presetHandlers.js";
import { onBlendExportFailed, onBlendExportSaved, onHostedPluginResourceLoadCompleted, onHostedPluginResourceLoadFailed, onIrLoaded, onLibraryExportFailed, onLibraryExportSaved, onLocalIndexResults, onModelLoaded, onNodeResourceBrowseCancelled, onResourceCleanupResult, onResourceData, onResourceDataFailed, onResourceDeleteFailed, onResourceFolderListing, onResourceFolderListingFailed, onResourceFolderMetadata, onResourceFolderPicked, onResourceImported, onResourceImportFailed, onResourceRemoved, onResourceUsageInfo, onToneSharingPackDeleteFailed } from "./messages/resourceHandlers.js";
import { onResourceFileContentHash } from "./resourceBrowser/folderTone3000.js";
import { onLocalIndexStatus } from "./tonesPanel/models/data.js";
import { onResourceThumbnails } from "./resourceBrowser/libraryThumbnails.js";
import { onUiBackgroundImageSelected } from "./visualizerBackground.js";
import { onSharedSyncState, onSharedSyncUpdated } from "./messages/sharedSync.js";
import { onTone3000OAuthRefreshed, onTone3000OAuthStatus } from "./tone3000.js";
import { onInputLevelling, onInputLevellingSaved, onInputLevellingTraining } from "./settings/inputCalibration.js";
import { onGlobalSignalChainChanged, onSignalPathNodeConfigUpdated, onSignalPathNodeParamUpdated, onSignalPathTestResult, onSpatialPosition } from "./messages/signalPathHandlers.js";
import { onAmpCabStateChanged, onAppInfo, onAppSettingChanged, onError, onInputModeChanged, onOtherInputSignalDetected, onOtherInputSignalEnded, onOutputMutedChanged, onResourceLibrary, onState, onTheme } from "./messages/stateHandlers.js";
import { onInstalledPresetArchiveDeleted, onPresetArchivesInstalled, onPresetArchivesInstallFailed } from "./toneSharingPanel/install.js";
import { onPresetArchivePreviewed, onPresetArchivePreviewFailed } from "./toneSharingPanel/preview.js";
import { onDspPerformance, onSld, onSldA, onSldL, onSldRoster, onSldS } from "./messages/telemetry.js";
import { onTunerLiveModeChanged, onTunerReferenceChanged, onTunerStarted, onTunerStopped, onTunerUpdate } from "./messages/tunerHandlers.js";
import type { MessageHandler } from "./messages/types.js";
import { onOpenSettings } from "./navigation.js";
import { onConfirmAppClose } from "./unsavedChanges.js";
import { onUpdateCheckResult } from "./updateCheck.js";
import { onWindowChromeState } from "./windowChrome.js";

export { handleMixerStateMessage } from "./messages/mixerHandlers.js";

/**
 * Every message the backend can send, and what handles it.
 *
 * This replaced a single 1,451-line `switch (type)`. Each arm is now an
 * independently readable — and independently testable — function.
 */
const MESSAGE_HANDLERS: Record<string, MessageHandler> = {
  "state": onState,
  "resourceLibrary": onResourceLibrary,
  "metronomeBeat": onMetronomeBeat,
  "riffCaptureProgress": onRiffCaptureProgress,
  "riffCaptureStarted": onRiffCaptureStarted,
  "riffCaptureStopped": onRiffCaptureStopped,
  "riffCaptureCanceled": onRiffCaptureCanceled,
  "riffSaved": onRiffSaved,
  "riffUpdated": onRiffUpdated,
  "riffExported": onRiffExported,
  "riffExportFailed": onRiffExportFailed,
  "riffLibraryState": onRiffLibraryState,
  "practiceToolFileLoaded": onPracticeToolFileLoaded,
  "practiceToolTransportState": onPracticeToolTransportState,
  "practiceToolPlaybackEnded": onPracticeToolPlaybackEnded,
  "practiceToolStemsState": onPracticeToolStemsState,
  "practiceToolSmartMetronomeState": onPracticeToolSmartMetronomeState,
  "practiceToolTabLoaded": onPracticeToolTabLoaded,
  "practiceToolTabFailed": onPracticeToolTabFailed,
  "autoRecordState": applyAutoRecordState,
  "looperState": onLooperState,
  "looperLayers": onLooperLayers,
  "looperWaveforms": onLooperWaveforms,
  "looperProjects": onLooperProjects,
  "looperProjectSaved": onLooperProjectSaved,
  "resourceCleanupResult": onResourceCleanupResult,
  "presetLoaded": onPresetLoaded,
  "presetDirtyChanged": onPresetDirtyChanged,
  "signalPathTestResult": onSignalPathTestResult,
  "previewStarted": onPreviewStarted,
  "previewComplete": onPreviewComplete,
  "previewStopped": onPreviewStopped,
  "demoAudioRenderSaved": onDemoAudioRenderSaved,
  "demoAudioRenderFailed": onDemoAudioRenderFailed,
  "error": onError,
  "modelLoaded": onModelLoaded,
  "irLoaded": onIrLoaded,
  "resourceImported": onResourceImported,
  "resourceImportFailed": onResourceImportFailed,
  "resourceRemoved": onResourceRemoved,
  "toneSharingPackDeleteFailed": onToneSharingPackDeleteFailed,
  "presetArchivePreviewed": onPresetArchivePreviewed,
  "presetArchivePreviewFailed": onPresetArchivePreviewFailed,
  "presetArchivesInstalled": onPresetArchivesInstalled,
  "presetArchivesInstallFailed": onPresetArchivesInstallFailed,
  "installedPresetArchiveDeleted": onInstalledPresetArchiveDeleted,
  "resourceDeleteFailed": onResourceDeleteFailed,
  "resourceUsageInfo": onResourceUsageInfo,
  "resourceFolderPicked": onResourceFolderPicked,
  "resourceFolderListing": onResourceFolderListing,
  "resourceFolderMetadata": onResourceFolderMetadata,
  "resourceFileContentHash": onResourceFileContentHash,
  "localIndexStatus": onLocalIndexStatus,
  "localIndexResults": onLocalIndexResults,
  "resourceFolderListingFailed": onResourceFolderListingFailed,
  "resourceThumbnails": onResourceThumbnails,
  "hostedPluginResourceLoadFailed": onHostedPluginResourceLoadFailed,
  "hostedPluginResourceLoadCompleted": onHostedPluginResourceLoadCompleted,
  "nodeResourceBrowseCancelled": onNodeResourceBrowseCancelled,
  "resourceData": onResourceData,
  "resourceDataFailed": onResourceDataFailed,
  "blendExportSaved": onBlendExportSaved,
  "blendExportFailed": onBlendExportFailed,
  "libraryExportSaved": onLibraryExportSaved,
  "libraryExportFailed": onLibraryExportFailed,
  "presetExportSaved": onPresetExportSaved,
  "presetExportFailed": onPresetExportFailed,
  "presetSaved": onPresetSaved,
  "presetImported": onPresetImported,
  "presetArchiveSessionStarted": onPresetArchiveSessionStarted,
  "presetArchiveSessionEnded": onPresetArchiveSessionEnded,
  "presetArchiveSessionFailed": onPresetArchiveSessionFailed,
  "presetDetailsUpdated": onPresetDetailsUpdated,
  "presetList": onPresetList,
  "appInfo": onAppInfo,
  "updateCheckResult": onUpdateCheckResult,
  "appSettingChanged": onAppSettingChanged,
  "uiBackgroundImageSelected": onUiBackgroundImageSelected,
  "inputLevelling": onInputLevelling,
  "inputLevellingTraining": onInputLevellingTraining,
  "inputLevellingSaved": onInputLevellingSaved,
  "outputMutedChanged": onOutputMutedChanged,
  "audioDeviceState": onAudioDeviceState,
  "audioDeviceLevels": onAudioDeviceLevels,
  "sharedSyncUpdated": onSharedSyncUpdated,
  "sharedSyncState": onSharedSyncState,
  "tone3000OAuthStatus": onTone3000OAuthStatus,
  "tone3000OAuthRefreshed": onTone3000OAuthRefreshed,
  "presetData": onPresetData,
  "presetFolders": onPresetFolders,
  "presetFavorites": onPresetFavorites,
  "presetRatings": onPresetRatings,
  "presetRecents": onPresetRecents,
  "setlists": onSetlists,
  "effectPresets": onEffectPresets,
  "setlistCursorChanged": onSetlistCursorChanged,
  "automation": onAutomation,
  "midiLog": onMidiLog,
  "midiLearnCapture": onMidiLearnCapture,
  "theme": onTheme,
  "windowChromeState": onWindowChromeState,
  "openSettings": onOpenSettings,
  "confirmAppClose": onConfirmAppClose,
  "tunerUpdate": onTunerUpdate,
  "tunerStarted": onTunerStarted,
  "scaleGuideCatalog": onScaleGuideCatalog,
  "scaleGuideView": onScaleGuideView,
  "scaleGuidePlayback": onScaleGuidePlayback,
  "gateLearnStatus": onGateLearnStatus,
  "tunerStopped": onTunerStopped,
  "tunerReferenceChanged": onTunerReferenceChanged,
  "tunerLiveModeChanged": onTunerLiveModeChanged,
  "captureDebugSnapshot": onCaptureDebugSnapshot,
  "debugSnapshotWritten": onDebugSnapshotWritten,
  "inputModeChanged": onInputModeChanged,
  "otherInputSignalDetected": onOtherInputSignalDetected,
  "otherInputSignalEnded": onOtherInputSignalEnded,
  "ampCabStateChanged": onAmpCabStateChanged,
  "dspPerformance": onDspPerformance,
  "sldRoster": onSldRoster,
  "sld": onSld,
  "sldA": onSldA,
  "sldS": onSldS,
  "sldL": onSldL,
  "spatialPosition": onSpatialPosition,
  "signalPathNodeConfigUpdated": onSignalPathNodeConfigUpdated,
  "signalPathNodeParamUpdated": onSignalPathNodeParamUpdated,
  "globalChain": onGlobalSignalChainChanged,
  "layoutLibraryLoaded": onLayoutLibraryLoaded,
  "layoutSaved": onLayoutSaved,
  "layoutSaveFailed": onLayoutSaveFailed,
  "layoutImagesLoaded": onLayoutImagesLoaded,
  "layoutImageRenditionSaved": onLayoutImageRenditionSaved,
  "layoutImageSelected": onLayoutImageSelected,
  "layoutExportSaved": onLayoutExportSaved,
  "layoutExportFailed": onLayoutExportFailed,
  "compositeLibrary": onCompositeLibrary,
  "customEffectLibrary": onCustomEffectLibrary,
  "customEffectSaved": onCustomEffectSaved,
  "generatedCustomEffectBundleExportSaved": onGeneratedCustomEffectBundleExportSaved,
  "generatedCustomEffectBundleExportFailed": onGeneratedCustomEffectBundleExportFailed,
  "effectCatalog": onEffectCatalog,
  "effectResponse": onEffectResponse,
  "simpleCabIrMatch": onSimpleCabIrMatch,
  "irAlignment": onIrAlignment,
  "irAlignmentResponse": onIrAlignmentResponse,
  "presetLevelMeasured": onPresetLevelMeasured,
  "presetLevelMeasureFailed": onPresetLevelMeasureFailed,
  "compositeDefinitionAdded": onCompositeDefinitionAdded,
  "compositeDefinitionRemoved": onCompositeDefinitionRemoved,
  "compositePresetList": onCompositePresetList,
  "compositePresetSaved": onCompositePresetSaved,
  "compositePresetLoaded": onCompositePresetLoaded,
  "navigateToToneSharingDeepLink": onNavigateToToneSharingDeepLink,
};

export function handleIncomingMessage(message: string): void {
  const payload = JSON.parse(message) as Record<string, unknown>;
  const type = typeof payload.type === "string" ? payload.type : "";
  // Frequent diagnostics messages; avoid spamming console.
  if (type !== "dspPerformance" && type !== "sld" && type !== "sldA" && type !== "sldS" && type !== "sldL" && type !== "sldRoster" && type !== "spatialPosition" && type !== "audioDeviceLevels") {
    console.log("[JS] handleIncomingMessage received:", message.substring(0, 200));
    console.log("[JS] Parsed message type:", type);
  }

  const handler = MESSAGE_HANDLERS[type];
  if (handler) {
    handler(payload);
  } else {
    console.warn("Unknown message type", payload.type);
  }

  // Building this snapshot serializes the whole of uiState — resource library, preset cache
  // and all — which is tens of MB, on the main thread, and then ships it over the bridge for
  // the backend to write to disk. It is a diagnostic for the Debug State Capture feature, so
  // it must not run at all unless that feature is switched on.
  if (isFeatureEnabled(Features.DebugStateCapture) && !DEBUG_SNAPSHOT_SKIP_TYPES.has(type)) {
    scheduleUiDebugSnapshot(`incoming:${type}`);
  }
}
