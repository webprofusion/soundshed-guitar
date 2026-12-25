/**
 * The big periodic state message, and the host-level settings that arrive
 * alongside it.
 */

import { applyVisualizerBackground } from "../visualizerBackground.js";
import { applyAutomationState } from "../automationPanel.js";
import { renderBlendList } from "../blendManager.js";
import { recordAppSetting, replaceAppSettings } from "../appSettingsStore.js";
import { requestGlobalChainState } from "../bridge.js";
import { applyDensityAppSettings } from "../compactMode.js";
import { renderCompositeList } from "../compositeEditor.js";
import { handleCompositeLibrary } from "../compositeEffects.js";
import type { CompositeEffectDefinition } from "../compositeTypes.js";
import { applyOutputMuted, handleAmpCabStateChanged, syncControlsFromState } from "../controls.js";
import { applyStoredInputChannel, handleInputModeChanged, handleOtherInputSignalDetected, handleOtherInputSignalEnded } from "../inputMode.js";
import type { InputModeChangedPayload, OtherInputSignalDetectedPayload } from "../inputMode.js";
import { handleCustomEffectLibrary } from "../customEffects.js";
import { applyDemoClips, applyStoredDemoAudioSelection, refreshDemoAudioSelectors } from "../demoAudio.js";
import { refreshFxSelector } from "../fxSelector.js";
import { applyJamAppSettings } from "../jam.js";
import { appendLog } from "../logging.js";
import { applyEnvironmentState, applyMetronomeState } from "../metronome.js";
import { reconcileActiveCompositePreset } from "../multiPresetMixer.js";
import { applyUiViewState } from "../navigation.js";
import { replaceNavigationViewState } from "../navigationState.js";
import { showNotification } from "../notifications.js";
import { applyPerformancePadAppSettings, refreshPerformancePads } from "../performancePads.js";
import { PRESET_SOURCE_FILTER_SETTING, applyPresetArchiveSessionState, applyPresetRecentsFromAppSettings, populatePresetDropdown, refilterPresets, rejectPendingPresetRequest, renderActivePreset, updatePresetActionButtons, updatePresetDropdownSelection } from "../presets.js";
import { normalizePresetScenes } from "../presetScenes.js";
import { migratePresetNodeTypes } from "../presetV2.js";
import { applyRiffLibraryState } from "../riffLibrary.js";
import { refreshSettingsView } from "../settings.js";
import { setResourceStorageStats } from "../settings/libraryCleanup.js";
import { refreshLibraryView } from "../settings/libraryView.js";
import { refreshTagManagerModal } from "../resourceBrowser/tagManagerModal.js";
import { applyMonoOutputUnityInstance } from "../settings/monoOutputUnity.js";
import { applyEnginePresetDirty, clonePreset, setActivePresetDraft, setActivePresetIsNew, setActivePresetSnapshot, uiState } from "../state.js";
import { normalizePresetInputSource, replaceMixerState } from "../mixerStore.js";
import { cachePreset, putLibraryPresetFirst, setActivePresetId, setActivePresetSceneId, setPresetLoadingId } from "../presetLibraryStore.js";
import { normalizeThemeName, themeSwitcher } from "../theme-switcher.js";
import { applyToneSharingAppSettings } from "../toneSharingPanel.js";
import type { AppSettings, AppSettingValue, AutomationSlot, BlendLibrary, CustomEffectLibrary, EnvironmentState, GlobalSignalChainConfig, MixerPresetState, MixerState, Preset, PresetArchiveSessionState, ResourceLibrary, RiffLibrary, UiSettings, UiViewState } from "../types.js";
import { triggerUpdateCheck } from "../updateCheck.js";
import { applyUiSettings } from "../windowSettings.js";
import { offerMissingPresetResources } from "../presets/missingResources.js";
import { shouldIgnoreStatePreset } from "./echoGuard.js";
import { normalizeGlobalSignalChain, normalizePresetResources } from "./normalize.js";
import type { IncomingPayload } from "./types.js";
import { tr, useLanguage } from "../i18n.js";
import { ENGINE_PRESET_EVENT, notePresetSaveAnswer } from "../presets/saveOutcome.js";

let themeAppliedFromState = false;
let firstStateAppliedCallback: (() => void) | null = null;
let firstStateApplied = false;

/** Registers a one-shot hook that runs right after the first `state` message renders. */
export function onFirstStateApplied(callback: () => void): void {
  if (firstStateApplied) {
    callback();
    return;
  }
  firstStateAppliedCallback = callback;
}

export function onState(payload: IncomingPayload): void {
  const activeSceneId = (payload as { activeSceneId?: string }).activeSceneId;
  setActivePresetId((payload as { activePresetId?: string }).activePresetId ?? null);
  setActivePresetSceneId(activeSceneId ?? uiState.activePresetSceneId ?? null);
  const parameters = (payload as { parameters?: Record<string, unknown> }).parameters;
  if (parameters) {
    uiState.parameters = {
      values: Array.isArray((parameters as { parameters?: unknown }).parameters)
        ? ((parameters as { parameters: [] }).parameters as [])
        : [],
    };
  }
  const missingNodeResources = (payload as { missingNodeResources?: Array<{ nodeId?: string; resourceType?: string; resourceId?: string; filePath?: string }> }).missingNodeResources;
  if (Array.isArray(missingNodeResources)) {
    uiState.missingNodeResources = missingNodeResources
      .filter((entry) => entry && typeof entry.nodeId === "string")
      .map((entry) => ({
        nodeId: entry.nodeId ?? "",
        resourceType: typeof entry.resourceType === "string" ? entry.resourceType : undefined,
        resourceId: typeof entry.resourceId === "string" ? entry.resourceId : undefined,
        filePath: typeof entry.filePath === "string" ? entry.filePath : undefined,
      }));
  } else {
    uiState.missingNodeResources = [];
  }
  const blendLibrary = (payload as { blendLibrary?: unknown[] }).blendLibrary;
  if (Array.isArray(blendLibrary)) {
    uiState.blendLibrary = blendLibrary as BlendLibrary;
    refreshFxSelector();
    renderBlendList();
  }
  const customEffectLibrary = (payload as { customEffectLibrary?: unknown[] }).customEffectLibrary;
  if (Array.isArray(customEffectLibrary)) {
    handleCustomEffectLibrary(customEffectLibrary as CustomEffectLibrary);
    refreshFxSelector();
  }
  const compositeLibrary = (payload as { compositeLibrary?: CompositeEffectDefinition[] }).compositeLibrary;
  if (Array.isArray(compositeLibrary)) {
    handleCompositeLibrary(compositeLibrary);
    refreshFxSelector();
    renderCompositeList();
  }
  const appSettings = (payload as { appSettings?: Record<string, unknown> }).appSettings;
  if (appSettings) {
    replaceAppSettings(appSettings as AppSettings);
    const nextTheme = normalizeThemeName(appSettings.theme);
    if (!themeAppliedFromState || themeSwitcher.getCurrentTheme() !== nextTheme) {
      themeAppliedFromState = true;
      themeSwitcher.applyTheme(nextTheme);
    }
    applyDensityAppSettings(appSettings);
    applyVisualizerBackground();
    applyStoredDemoAudioSelection();
    applyToneSharingAppSettings(appSettings);
    applyJamAppSettings();
    applyPresetRecentsFromAppSettings();
    applyPerformancePadAppSettings(appSettings as AppSettings);
    triggerUpdateCheck();
  }
  applyPresetArchiveSessionState((payload as { presetArchiveSession?: PresetArchiveSessionState | null }).presetArchiveSession ?? null);
  const globalSignalChain = (payload as { globalSignalChain?: GlobalSignalChainConfig }).globalSignalChain;
  if (globalSignalChain) {
    uiState.globalSignalChain = normalizeGlobalSignalChain(globalSignalChain) ?? uiState.globalSignalChain;
  } else {
    requestGlobalChainState();
  }
  const uiSettings = (payload as { uiSettings?: UiSettings }).uiSettings;
  if (uiSettings) {
    uiState.uiSettings = uiSettings;
    applyUiSettings(uiSettings);
  }
  const uiViewState = (payload as { uiViewState?: UiViewState }).uiViewState;
  if (uiViewState) {
    replaceNavigationViewState(uiViewState);
    applyUiViewState(uiViewState);
  }
  const environment = (payload as { environment?: Partial<EnvironmentState> }).environment;
  if (environment) {
    applyEnvironmentState({
      standalone: Boolean(environment.standalone),
      audioDeviceSettings: environment.audioDeviceSettings === true,
      nativeEditor: environment.nativeEditor === true,
      compareEditors: environment.compareEditors === true,
      language: environment.language,
      languages: environment.languages,
      version: environment.version ?? uiState.environment?.version,
      os: environment.os ?? uiState.environment?.os,
      cpu: environment.cpu ?? uiState.environment?.cpu
    });
    refreshSettingsView();
    useLanguage(environment.language);
  }
  // Apply stored input channel AFTER environment so isStandaloneUi() is correct.
  if (appSettings) {
    applyStoredInputChannel();
  }
  const metronome = (payload as { metronome?: Record<string, unknown> }).metronome;
  if (metronome) {
    applyMetronomeState(metronome);
  }
  const riffLibrary = (payload as { riffLibrary?: RiffLibrary }).riffLibrary;
  if (riffLibrary) {
    applyRiffLibraryState(riffLibrary);
    refreshDemoAudioSelectors();
  }
  // The demo clips the engine reads, plays and renders itself (ui/demo/clips.json).
  applyDemoClips((payload as { demoClips?: unknown }).demoClips);
  const outputMuted = (payload as { outputMuted?: unknown }).outputMuted;
  if (typeof outputMuted === "boolean") {
    applyOutputMuted(outputMuted);
  }
  const automation = (payload as { automation?: AutomationSlot[] }).automation;
  if (automation) {
    applyAutomationState({ slots: automation });
  }
  const mixer = (payload as { mixer?: MixerState }).mixer;
  if (mixer) {
    const activePresetIds = Array.isArray(mixer.activePresetIds) ? mixer.activePresetIds.slice() : [];
    const presets = mixer.presets ?? {};
    const resolvedPresets: Record<string, MixerPresetState> = {};

    const ensurePreset = (id: string) => {
      const entry = presets[id] as (MixerPresetState & { name?: string }) | undefined;
      resolvedPresets[id] = {
        id,
        name: typeof entry?.name === "string" ? entry.name : undefined,
        mix: typeof entry?.mix === "number" ? entry.mix : 1.0,
        pan: typeof entry?.pan === "number" ? entry.pan : 0.0,
        mute: Boolean(entry?.mute),
        solo: Boolean(entry?.solo),
        inputSource: normalizePresetInputSource(entry?.inputSource),
        unsaved: Boolean(entry?.unsaved),
      };
    };

    activePresetIds.forEach((id) => ensurePreset(id));
    Object.keys(presets).forEach((id) => {
      if (!resolvedPresets[id]) ensurePreset(id);
    });

    replaceMixerState({
      activePresetIds,
      presets: resolvedPresets,
      masterGain: typeof mixer.masterGain === "number" ? mixer.masterGain : uiState.mixer?.masterGain ?? 1.0,
      mixGainDb: typeof mixer.mixGainDb === "number" ? mixer.mixGainDb : uiState.mixer?.mixGainDb ?? 0,
    });
    // What this instance runs on a mono output, for the line under the settings toggle.
    applyMonoOutputUnityInstance((mixer as { monoOutputUnity?: unknown }).monoOutputUnity);

    // Populate presetCache with full graph data for each mixer slot.
    // The C++ includes these so the UI can display signal chains even for
    // slots that the user has never explicitly loaded as the active preset.
    const presetGraphs = (mixer as { presetGraphs?: Record<string, unknown> }).presetGraphs;
    if (presetGraphs && typeof presetGraphs === "object") {
      for (const [slotId, presetData] of Object.entries(presetGraphs)) {
        if (presetData && typeof presetData === "object") {
          const existing = uiState.presetCache.get(slotId);
          // Only overwrite stubs (entries without graph nodes)
          if (!existing?.graph?.nodes?.length) {
            const p = presetData as Preset;
            migratePresetNodeTypes(p);
            normalizePresetResources(p);
            normalizePresetScenes(p);
            cachePreset(p, slotId);
          }
        }
      }
    }
    reconcileActiveCompositePreset();
  }
  uiState.signalTest = null;
  const preset = (payload as { preset?: Preset }).preset;
  if (preset) {
    if (!shouldIgnoreStatePreset(preset)) {
      normalizePresetResources(preset);
      // The engine's scene, not uiState's: applying the app settings above redraws the chain
      // from the preset shown before this one, which leaves that preset's scene there. A
      // reopened editor then opened on the first scene while the last one played.
      setActivePresetSceneId(normalizePresetScenes(preset, activeSceneId ?? uiState.activePresetSceneId ?? undefined));
      const preserveNewDraft = Boolean(uiState.activePresetIsNew && uiState.activePresetId === preset.id);
      setActivePresetIsNew(preserveNewDraft);
      const snapshot = uiState.activePresetSnapshot;
      const isNewPreset = !snapshot || snapshot.id !== preset.id;
      // The engine owns the unsaved-changes flag (activePresetDirty).
      applyEnginePresetDirty((payload as { activePresetDirty?: unknown }).activePresetDirty, isNewPreset);
      if (isNewPreset) {
        setActivePresetSnapshot(preset);
        cachePreset(clonePreset(preset));
        if (!uiState.presets.some((p) => p.id === preset.id)) {
          putLibraryPresetFirst(clonePreset(preset));
          refilterPresets();
          populatePresetDropdown();
        }
      }
      setActivePresetDraft(preset);
      document.dispatchEvent(new CustomEvent(ENGINE_PRESET_EVENT, { detail: { presetId: preset.id } }));
    } else {
      appendLog(`state preset ignored ← ${preset.name ?? preset.id ?? "unknown"} (stale post-save state)`);
    }
  }
  renderActivePreset();
  // renderActivePreset has just drawn the chain.
  refreshPerformancePads({ signalPath: false });
  syncControlsFromState();
  updatePresetActionButtons();
  updatePresetDropdownSelection();
  refreshSettingsView();
  if (!firstStateApplied) {
    firstStateApplied = true;
    const cb = firstStateAppliedCallback;
    firstStateAppliedCallback = null;
    cb?.();
  }
  // A project or preset whose models have left the library: name them, offer to fetch them.
  void offerMissingPresetResources();
}

/**
 * The resource library, which is not part of `state`: the engine sends it when it changed
 * since this page last received it (right before the state that follows the change), and
 * when asked with `requestResourceLibrary`. `revision` counts the engine's library edits.
 */
export function onResourceLibrary(payload: IncomingPayload): void {
  const library = (payload as { resourceLibrary?: unknown }).resourceLibrary;
  if (!library || typeof library !== "object") {
    return;
  }
  const rawStorage = (library as { storage?: unknown }).storage;
  if (rawStorage && typeof rawStorage === "object") {
    const s = rawStorage as Record<string, unknown>;
    setResourceStorageStats({
      appDataTotalBytes: Number(s.appDataTotalBytes ?? 0),
      appDataNamBytes: Number(s.appDataNamBytes ?? 0),
      appDataIrBytes: Number(s.appDataIrBytes ?? 0),
      appDataUnusedBytes: Number(s.appDataUnusedBytes ?? 0),
      appDataUnusedNamBytes: Number(s.appDataUnusedNamBytes ?? 0),
      appDataUnusedIrBytes: Number(s.appDataUnusedIrBytes ?? 0),
      appDataUnusedCount: Number(s.appDataUnusedCount ?? 0),
    });
  }
  uiState.resourceLibrary = library as ResourceLibrary;
  const revision = (payload as { revision?: unknown }).revision;
  appendLog(`resource library ← revision ${typeof revision === "number" ? revision : "?"}`);
  refreshLibraryView();
  refreshTagManagerModal();
}

export function onError(payload: IncomingPayload): void {
  console.error("Plugin error", payload);
  const requestId = (payload as { requestId?: string }).requestId;
  if (requestId) {
    rejectPendingPresetRequest(requestId, (payload as { message?: string }).message ?? tr("app.anErrorOccurred"), (payload as { detail?: string }).detail);
  }
  showNotification((payload as { message?: string }).message ?? tr("app.anErrorOccurred"), (payload as { detail?: string }).detail ?? "");
  // An error while a save is awaited is taken as that save's: at worst the user is asked again.
  notePresetSaveAnswer(null);
  if (uiState.presetLoadingId) {
    // A backend-driven load (e.g. a setlist step onto a missing preset) failed, so the
    // "presetLoaded" that would clear the loading state is never coming.
    setPresetLoadingId(null);
    renderActivePreset();
  }
}

/** The output mute changed: the engine's answer to "setOutputMuted". */
export function onOutputMutedChanged(payload: IncomingPayload): void {
  applyOutputMuted((payload as { muted?: unknown }).muted === true);
}

/**
 * The engine changed one app setting itself, as the answer to an edit command
 * ("setResourceFavorite"). It is recorded as it stands, and not sent back.
 */
export function onAppSettingChanged(payload: IncomingPayload): void {
  const change = payload as { key?: unknown; value?: AppSettingValue };
  if (typeof change.key === "string" && change.key) {
    recordAppSetting(change.key, change.value ?? null);
    if (change.key === PRESET_SOURCE_FILTER_SETTING) {
      renderActivePreset();
    }
  }
}

export function onAppInfo(payload: IncomingPayload): void {
  const infoPayload = payload as { version?: string; os?: string; cpu?: string };
  applyEnvironmentState({
    standalone: uiState.environment?.standalone ?? false,
    audioDeviceSettings: uiState.environment?.audioDeviceSettings ?? false,
    nativeEditor: uiState.environment?.nativeEditor ?? false,
    compareEditors: uiState.environment?.compareEditors ?? false,
    language: uiState.environment?.language,
    languages: uiState.environment?.languages,
    version: infoPayload.version ?? uiState.environment?.version,
    os: infoPayload.os ?? uiState.environment?.os,
    cpu: infoPayload.cpu ?? uiState.environment?.cpu,
  });
  refreshSettingsView();
}

export function onTheme(payload: IncomingPayload): void {
  const themePayload = payload as { theme?: unknown };
  themeSwitcher.applyTheme(normalizeThemeName(themePayload.theme));
}

export function onInputModeChanged(payload: IncomingPayload): void {
  const modePayload = payload as InputModeChangedPayload;
  handleInputModeChanged(modePayload);
  appendLog(`Input mode changed: ${modePayload.mode ?? "?"} (in force: ${modePayload.effectiveMode ?? "?"})`);
}

export function onOtherInputSignalEnded(): void {
  handleOtherInputSignalEnded();
}

export function onOtherInputSignalDetected(payload: IncomingPayload): void {
  handleOtherInputSignalDetected(payload as OtherInputSignalDetectedPayload);
}

export function onAmpCabStateChanged(payload: IncomingPayload): void {
  const statePayload = payload as { ampEnabled?: boolean; cabEnabled?: boolean };
  handleAmpCabStateChanged(
    statePayload.ampEnabled ?? true,
    statePayload.cabEnabled ?? true
  );
  appendLog(`Amp: ${statePayload.ampEnabled ? tr("common.on") : tr("common.offCaps")}, Cab: ${statePayload.cabEnabled ? tr("common.on") : tr("common.offCaps")}`);
}

