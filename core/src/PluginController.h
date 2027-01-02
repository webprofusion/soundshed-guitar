#pragma once

/**
 * PluginController — Framework-agnostic orchestration layer.
 *
 * Owns the DSP engine (MultiPresetMixer), resource library, preset storage,
 * composite library, and all shared plugin state. Communicates with the
 * framework-specific host through the IPluginHost interface.
 *
 * The framework adapter creates one PluginController instance, implements
 * IPluginHost, and delegates audio processing and UI message handling to
 * the controller.
 */

#include "IPluginHost.h"
#include "MessageHandlerRegistry.h"
#include "automation/AutomationSlotTable.h"
#include "controller/RiffTake.h"
#include "controller/SetlistMidiOut.h"
#include "dsp/MultiPresetMixer.h"
#include "dsp/effects/CompositeEffectProcessor.h"
#include "dsp/effects/NAMOversampling.h"
#include "dsp/effects/NAMSlimmableSettings.h"
#include "models/ModelHasher.h"
#include "presets/PresetTypes.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "resources/CustomEffectLibrary.h"
#include "resources/ResourceLibrary.h"
#include "storage/JsonStore.h"
#include "storage/LocalResourceIndex.h"
#include "storage/StorageMigration.h"
#include "util/FileSystem.h"

#include <nlohmann/json.hpp>

#include <array>
#include <atomic>
#include <chrono>
#include <cstdint>
#include <filesystem>
#include <functional>
#include <limits>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <span>
#include <string>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <vector>

namespace guitarfx
{
class ControlSurfaceQueue;
class ControllerDisplayFeed;
class DemoPreviewService;
class MetronomeService;
class SignalTestService;
class ResourceFolderScanner;
class LocalFolderIndexer;
class ResourceThumbnailService;
class UiBackgroundService;
class PresetLevelMeter;
struct PresetLevelJob;
class TelemetryPublisher;
class TunerService;
class GateLearnService;
class PracticeToolService;
class LooperService;
class Tone3000OAuthService;
class RemoteContentService;

namespace net
{
class CancelToken;
}
class UiBackendService;
class UiBackendBlendLayoutService;
class ToneSharingBackendService;
class RemoteDiscoveryBackendService;

namespace looper_render
{
struct Graphs;
}
class HostStateRelay;
class AutoRecordService;
class RiffRecorder;

/// How ApplySettingsToRuntime() treats settings a plugin instance owns rather than shares.
enum class SettingsApplyMode
{
    /// Derive everything from mAppSettings. Startup, and restoring host state.
    kApplyAll,
    /// Re-assert this instance's own NAM quality and editor layout over what was just
    /// reloaded from the shared store. Degrades to kApplyAll in the standalone app,
    /// which owns those keys itself.
    kPreserveInstanceOwned
};

/**
 * Shared plugin controller — all business logic lives here.
 *
 * Thread safety model:
 *   - Audio thread calls ProcessAudio() under a try-lock on mDSPMutex.
 *   - UI thread calls message handlers through MessageDispatcher.
 *   - Host's RunOnMainThread() is used for deferred operations.
 */
class PluginController
{
  public:
    explicit PluginController(IPluginHost& host);
    ~PluginController();

    PluginController(const PluginController&) = delete;
    PluginController& operator=(const PluginController&) = delete;

    // ── Lifecycle ──────────────────────────────────────────────────
    /// Called once at startup after the host is fully initialized.
    void Initialize();

    /// Prepare DSP for playback (called from host's prepareToPlay / OnReset).
    void Prepare(double sampleRate, int blockSize);

    /// Reset DSP state.
    void Reset();

    // ── Audio processing ───────────────────────────────────────────
    /**
     * Process a block of audio. Called from the audio thread.
     * Buffers are float, stereo (inputs[0]=L, inputs[1]=R).
     * Returns false if the lock could not be acquired (caller should output silence).
     */
    bool ProcessAudio(float** inputs, float** outputs, int numSamples);

    // ── State serialization (for DAW save/restore) ─────────────────
    /// Safe on any thread. The blob is only ever built on the message thread; a call from
    /// anywhere else is handed to it, and answered with the last blob built there if it
    /// cannot start in time (see HostStateRelay). On the message thread, a restore or program
    /// change still queued from another thread is applied first.
    [[nodiscard]] std::string SerializeState() const;
    /// Safe on any thread. The restore only ever runs on the message thread; a call from
    /// anywhere else is handed to it and waited for. Returns false when the message thread did
    /// not start on it in time: the restore then stays queued, saves are answered with `json`
    /// until it lands, and the host hears IPluginHost::NotifyDeferredStateRestored() once it has.
    bool DeserializeState(const std::string& json);

    // ── UI message handling ────────────────────────────────────────
    /// Handle an incoming JSON message from the WebView UI.
    void HandleUIMessage(const std::string& jsonMessage);

    /// Called periodically from the host's idle/timer callback.
    void OnIdle();

    /// Message thread: applies the setlist steps, bank changes and scene switches that MIDI and
    /// DAW automation parked (see ControlSurfaceQueue), after anything the host queued before
    /// them, and folds the node changes automation made into the working copy first
    /// (FoldAutomationNodeChanges). OnIdle does this too, but only an open editor drives OnIdle,
    /// so the plugin also calls this off a timer of its own. Returns at once when there is nothing
    /// to do.
    void DrainControlSurfaceRequests();

    /// Called when the WebView content has finished loading.
    void OnWebContentLoaded();

    // ── Accessors ──────────────────────────────────────────────────
    [[nodiscard]] MultiPresetMixer& GetMixer()
    {
        return mPresetMixer;
    }

    [[nodiscard]] const MultiPresetMixer& GetMixer() const
    {
        return mPresetMixer;
    }

    [[nodiscard]] ResourceLibrary& GetResourceLibrary()
    {
        return mResourceLibrary;
    }

    [[nodiscard]] std::optional<std::filesystem::path> ResolveResourceRef(const ResourceRef& ref) const;

    [[nodiscard]] const std::optional<Preset>& GetActivePreset() const
    {
        return mActivePreset;
    }

    [[nodiscard]] const nlohmann::json& GetAppSettings() const
    {
        return mAppSettings;
    }

    /// Takes what other instances have written to the shared store since this one last loaded it.
    /// The host calls it before choosing an editor by a shared setting: an instance whose editor is
    /// closed otherwise catches up only once its UI has loaded (uiReady), too late for that choice.
    /// Message thread.
    void CatchUpWithSharedSettings()
    {
        CatchUpWithSharedStore();
    }

    // ── Editor window size ─────────────────────────────────────────
    /// The size, in the wrapper's own logical units, that this instance's editor window
    /// was last left at. Zero in either field means "never sized".
    struct EditorWindowSize
    {
        int width = 0;
        int height = 0;

        [[nodiscard]] bool IsValid() const
        {
            return width > 0 && height > 0;
        }
    };

    /**
     * Editor size for *this* instance, persisted in host state so a DAW hands it back
     * when the project — or just the editor window — is reopened.
     *
     * Deliberately not the same thing as uiSettings["bounds"], which the web UI captures
     * from window.outerWidth/screenX. Those are the WebView's own CSS pixels, which stop
     * agreeing with the wrapper's logical units as soon as DPI scaling is in play (see
     * PluginEditor::applyHostScaleWorkaround), and a WebView cannot resize the native
     * window it sits in anyway. The editor reports its real bounds here instead.
     *
     * Position is not stored: the DAW owns where a plugin window sits on screen, and no
     * plugin wrapper API lets us ask for a placement.
     */
    [[nodiscard]] EditorWindowSize GetEditorWindowSize() const
    {
        return mEditorWindowSize;
    }

    /// Record the editor's current size. Non-positive or absurd values are ignored, so a
    /// transient zero-sized layout pass cannot wipe the remembered size.
    void SetEditorWindowSize(int width, int height);

    /// The editor window is being destroyed (not merely hidden), on the message thread. A
    /// Tone3000 model still previewing then counts as chosen: it goes into the library and the
    /// slot keeps it (KeepActiveResourcePreview), rather than playing on from a temp file that
    /// the project cannot keep.
    void OnEditorClosed();

    /**
     * Tell the controller whether the host is rendering offline (bounce/freeze/export)
     * rather than in real time. Called from the host adapter's setNonRealtime(), on any
     * thread: JUCE's VST3 wrapper calls it from process() every block, LV2's from run().
     *
     * It only records the mode. While offline, ProcessAudio waits for the DSP lock instead
     * of giving up the block, since a block given up is silence written into the render.
     * The chain itself is left alone: a bounce renders exactly what plays back.
     */
    void SetOfflineRendering(bool offline);

    [[nodiscard]] bool IsOfflineRendering() const
    {
        return mOfflineRendering.load(std::memory_order_relaxed);
    }

    /// NAM quality tier owned by this plugin instance.
    struct NamQualityConfig
    {
        double slimmableSize = kNamSlimmableSizeDefault;
        int oversamplingIndex = kNamOversamplingIndexDefault;
        int antiAliasPhaseIndex = kNamAntiAliasPhaseIndexDefault;
    };

    /// True for the NAM quality keys (slimmable size, oversampling, anti-alias phase).
    [[nodiscard]] static bool IsNamQualitySettingKey(const std::string& key);

    /// True for the UI layout keys (zoom, window bounds, signal-path split) and their
    /// legacy flattened aliases.
    [[nodiscard]] static bool IsUiLayoutSettingKey(const std::string& key);

    /// True when `key` belongs to this instance rather than the shared app.json — that is,
    /// a NAM quality key while hosted as a plugin. Instance-owned keys are persisted in
    /// host state, are never written to disk, and survive a shared-settings reload.
    [[nodiscard]] bool IsInstanceOwnedSettingKey(const std::string& key) const;

    /// True for the settings that belong to the user's accounts rather than to any one
    /// instance or project: API keys, sign-in sessions and the Tone3000 connection mode.
    /// They live only in the shared store, so entering one anywhere makes it available
    /// everywhere. Host state never carries them, in either direction.
    [[nodiscard]] static bool IsAccountSettingKey(const std::string& key);
    /// A list or map the user builds up across every project (practice projects, favourites, saved
    /// folders). Kept out of host state: each is stored whole, so an old project's copy would be
    /// written over the newer one by the next edit made in that project.
    [[nodiscard]] static bool IsUserCollectionSettingKey(const std::string& key);
    /// A setting that describes this PC or this installation: a folder on its disk, how it runs the
    /// DSP, which UI it opens. It means nothing in a project opened on another one.
    [[nodiscard]] static bool IsMachineSettingKey(const std::string& key);
    /// Any of the three above. Host state is neither written with such a key nor takes one from an
    /// older project.
    [[nodiscard]] static bool IsKeptOutOfHostState(const std::string& key);

    [[nodiscard]] IPluginHost& GetHost()
    {
        return mHost;
    }

    // ── Automation (public API for host adapters) ───────────────────
    /// Queue a MIDI event from the audio thread. Non-blocking and allocation-free; the next
    /// ProcessAudio() applies it under the DSP lock, ahead of the block it belongs to.
    void EnqueueMidi(const MidiEvent& ev);
    /// Applies the queued MIDI without a block. Takes the DSP lock with try_lock, so it never
    /// stalls the caller, and leaves the events queued for next time if it cannot. ProcessAudio()
    /// drains the same queue under the lock it already holds, so a host need not call this.
    void ProcessQueuedMidi();
    /// Enable/disable forwarding of raw MIDI events to the UI diagnostics log.
    void SetMidiLogEnabled(bool enabled);
    /// Audio thread: copies the preset-name SysEx waiting for the MIDI controller's display
    /// into `out` and returns its length, or 0 when there is none. Never blocks or allocates;
    /// the adapter adds it to the block's MIDI output. See ControllerDisplayFeed.
    [[nodiscard]] std::size_t TakeControllerDisplaySysEx(std::span<std::uint8_t> out);
    /// Audio thread: copies the Bank Select and Program Change telling the MIDI device about a
    /// bank or setlist slot picked in the app into `out` and returns how many, or 0 when there
    /// are none. Never blocks or allocates; the adapter adds them to the block's MIDI output.
    /// See SetlistMidiOut.
    [[nodiscard]] std::size_t TakeSetlistMidiOut(std::span<SetlistMidiOut::ShortMessage> out);
    /// Audio thread, after each ProcessAudio(): the notes Guitar to MIDI sends out of the app
    /// (Send MIDI Out), at their offsets in the block. Valid until the next block. If they do not
    /// all fit in `room` messages, none are taken and the next block catches up. Never blocks or
    /// allocates. See HostNoteOutput.
    [[nodiscard]] std::span<const NoteMidiMessage> TakeHostNotes(
        std::size_t room = std::numeric_limits<std::size_t>::max());
    /// Audio thread, in place of ProcessAudio() for a block the host bypasses: lets go of any
    /// note sent. Collect it with TakeHostNotes() as usual.
    void ReleaseHostNotes();
    /// Any thread, never with mDSPMutex held: the host's program change and the UI's. From a
    /// host's own thread (an AU factory preset, an LV2 program preset) it is handed to the
    /// message thread and waited for, as a restore is (see DeserializeState), and stays queued
    /// if that does not start in time. Automation's setlist steps, bank changes and scene
    /// switches are parked for the message thread instead (see DrainControlSurfaceRequests).
    void ApplySetlistPresetByIndex(int index);
    /// 0-based index of the active preset's current scene, or -1 when unavailable.
    [[nodiscard]] int GetActiveSceneIndex() const;
    [[nodiscard]] int GetSetlistLength() const;
    [[nodiscard]] int GetSetlistBankBase() const;
    [[nodiscard]] int GetSetlistBankNumber() const;

    /// Index of the currently selected setlist slot (DAW "program"). Any thread.
    [[nodiscard]] int GetSetlistCursorIndex() const
    {
        return mSetlistCursorIndex.load(std::memory_order_relaxed);
    }

    /// Preset ID at the given active-setlist slot, or empty if out of range.
    [[nodiscard]] std::string GetSetlistSlotPresetId(int index) const;

    [[nodiscard]] std::vector<std::string> GetAutomationSlotIds() const
    {
        return mAutomationSlots.GetSlotIds();
    }

    [[nodiscard]] AutomationSlotTable& GetAutomationSlots()
    {
        return mAutomationSlots;
    }

    [[nodiscard]] const AutomationSlotTable& GetAutomationSlots() const
    {
        return mAutomationSlots;
    }

    /// Apply a normalized 0..1 value from the DAW host to a slot. Takes DSP lock.
    void ApplyAutomationFromDAW(const std::string& slotId, float normalized);

    /// Applies queued DAW parameter changes, each a parameter index into `slotIds` and a
    /// normalized value, under the DSP lock. With `mayBlock` false, as on the audio thread, the
    /// lock is only taken if it is free right now; otherwise nothing is applied and it returns
    /// false, and the caller keeps the changes for its next block, as MIDI waits in
    /// ProcessQueuedMidi.
    bool ApplyAutomationFromDAW(std::span<const std::pair<int, float>> changes, std::span<const std::string> slotIds,
                                bool mayBlock);

    /// Message thread, once, as the host adapter registers its parameters: the slot behind each
    /// DAW parameter, in parameter order (see AutomationSlotTable::BindDawParameters).
    void BindDawParameters(const std::vector<std::string>& slotIds);

    /// Any thread, without a lock: the normalized 0..1 value of DAW parameter `parameterIndex`,
    /// for the host to read back. Hosts read parameters on the audio thread as well, and while
    /// the message thread is replacing the slots.
    [[nodiscard]] float GetDawParameterValue(int parameterIndex) const
    {
        return mAutomationSlots.GetDawParameterValue(parameterIndex);
    }

    // ── Parameter bridging ─────────────────────────────────────────
    // Global FX have no flat parameter mirror: GlobalSignalChainConfig on the mixer is
    // the single source of truth, read back via GetMixer().GetGlobalChainConfig().
    // DAW-visible parameters are the automation slots above, registered by the host
    // adapter — they were never bound to the retired ParameterId enum.

    // ── Multi-preset mixer controls ────────────────────────────────
    bool AddActivePreset(const Preset& preset, const std::string& presetId, const std::string& name);
    bool AddActivePresetById(const std::string& presetId);
    /// Loads presetId from storage and makes it *the* active preset, swapping the whole mixer
    /// down to that single instance via ApplyPreset()'s gapless crossfade. This is the
    /// "change preset" verb — as opposed to AddActivePresetById(), which is the Multi-Rig
    /// "add another rig to the mix" verb. Also notifies the UI with "presetLoaded".
    bool ApplyActivePresetById(const std::string& presetId);
    void RemoveActivePreset(const std::string& presetId);
    void SetActivePresetMix(const std::string& presetId, double value);
    void SetActivePresetPan(const std::string& presetId, double pan);
    void SetActivePresetMute(const std::string& presetId, bool mute);
    void SetActivePresetSolo(const std::string& presetId, bool solo);
    void SetActivePresetInputSource(const std::string& presetId, PresetInputSource source);
    void SetMasterGain(double value);
    void SetMixGainDb(double dB);
    void SetLimiterEnabled(bool enabled);
    /// Switches the editing focus (mActivePreset) to an already-active mixer slot without
    /// touching the running DSP instances, so signal-chain edits target the correct preset.
    void FocusMixerPreset(const std::string& presetId);
    /// Rebuilds one already-active mixer slot in place (e.g. a scene switch on a preset
    /// that is one of several active mixer presets) without disturbing any other slot.
    /// Returns false if presetId is not currently an active mixer slot.
    bool ReplaceActiveMixerPresetInPlace(const Preset& preset, const std::string& presetId, const std::string& name);
    /// Rebuilds the working copy after an edit to it (a node added, moved, replaced or removed, a
    /// resource changed, a scene switched): only its own slot when it is one of several presets
    /// in the mix, otherwise through ApplyPreset(). ApplyPreset() is the "change preset" swap: it
    /// retires every live instance, so in a Multi-Rig mix it would fade the other rigs out and
    /// drop their unsaved edits.
    void ApplyActivePresetInItsSlot();

    /// The file a layout image id resolves to, as the layout library resolves it
    /// (CollectLayoutImageSources), for the editor's `layout-images/id/<id>` resource route.
    /// Safe from any thread; the lookup is cached and rebuilt when layouts or images change.
    [[nodiscard]] std::optional<std::filesystem::path> ResolveLayoutImageFile(const std::string& imageId);
    /// The smaller copy of a layout image with this longest edge (1024, 2048 or 4096), only while it
    /// was made from the image's current file; nullopt when there is none. Thread-safe as above.
    [[nodiscard]] std::optional<std::filesystem::path> ResolveLayoutRenditionFile(const std::string& imageId, int edge);
    /// The file and MIME type for a UI resource path of the form `layout-images/id/<id>` (no
    /// query), or nullopt when the path is not one or names no image.
    [[nodiscard]] std::optional<std::pair<std::filesystem::path, std::string>> ResolveLayoutImageResource(
        const std::string& resourcePath);

    // ── Signal path test ───────────────────────────────────────────
    /// Injects a test tone and reports what reached the output. Returns false
    /// if the host has no sample rate yet. See controller/SignalTestService.h.
    bool StartSignalPathTest(double frequencyHz = 440.0, double durationSeconds = 1.0);

    /// Whether any preset playing has unsaved changes. The Standalone asks before it closes over them.
    [[nodiscard]] bool HasUnsavedRigs();

  private:
    friend class MessageDispatcher;

    // ── Internal handler methods ───────────────────────────────────
    // These are called by MessageDispatcher and operate on controller state.
    void HandleStateRequest();
    /// `requestResourceLibrary`: sends the resource library now, whatever was sent before, so
    /// its `fileMissing` flags are re-checked against the disk.
    void HandleResourceLibraryRequest();
    void HandleCaptureDebugSnapshotRequest(const nlohmann::json& payload);
    void HandleDebugReportUiStateRequest(const nlohmann::json& payload);
    void HandlePresetLoadRequest(const nlohmann::json& payload);
    void HandleSetParameterRequest(const nlohmann::json& payload);
    void HandleSetGlobalChainParamRequest(const nlohmann::json& payload);
    void HandleSignalTestRequest(const nlohmann::json& payload);
    void HandleLoadModelRequest(const nlohmann::json& payload);
    void HandleLoadIRRequest(const nlohmann::json& payload);
    void HandleSavePresetRequest(const nlohmann::json& payload);
    /// Name, description, tags and folder of a stored preset, without saving the sound being edited.
    void HandleUpdatePresetDetailsRequest(const nlohmann::json& payload);
    void HandleDeletePresetRequest(const nlohmann::json& payload);
    void HandleStartPresetArchiveSessionRequest(const nlohmann::json& payload);
    void HandleEndPresetArchiveSessionRequest();
    void HandleGetPresetByIdRequest(const nlohmann::json& payload);
    void HandleBrowseModelRequest(const nlohmann::json& payload);
    void HandleBrowseIRRequest();
    void HandleAudioDeviceRequest(const nlohmann::json& payload);
    void HandleSetInputModeRequest(const nlohmann::json& payload);
    /// setSignalPathNodeChannelMode {nodeId, channelMode}: "" follows the input, "mono" folds a
    /// stereo input by summing, "monoLeft"/"monoRight" take one side. Rebuilds the chain.
    void HandleSetSignalPathNodeChannelModeRequest(const nlohmann::json& payload);
    /// Pushes inputModeChanged: the chosen mode, what is in force, and what the input and
    /// output can carry. After a setInputMode, and whenever the channel counts change.
    void SendInputModeToUI();
    /// Follows OtherInputDetector: otherInputSignalDetected when sustained audio arrives on the
    /// unselected mono input channel in standalone mode, otherInputSignalEnded once it stops.
    void PollOtherInputSignalHint();
    void HandleSetAmpCabStateRequest(const nlohmann::json& payload);
    void HandleDeleteLayoutRequest(const nlohmann::json& payload);
    void HandleSetMetronomeRequest(const nlohmann::json& payload);
    void HandleUpdateSignalPathNodeParamRequest(const nlohmann::json& payload);
    void HandleUpdateSignalPathNodeBypassRequest(const nlohmann::json& payload);
    /// Switches a stomp's effects off or on together. Off remembers which of them played, and on
    /// brings back those alone, or all of them when none is remembered. Returns those that changed.
    std::vector<std::string> SwitchStompNodes(const std::string& stomp, std::vector<GraphNode*> nodes, bool enabled);
    /// Message thread: switches a stomp a pedal or a DAW lane asked for, by its place in
    /// kStompGroups. The effects are those of its kind in the chain playing.
    void SwitchStompFromAutomation(int index, bool enabled);
    /// The stomp that switches `node`, as its place in kStompGroups, or -1. Message thread.
    [[nodiscard]] int StompOf(const GraphNode& node);
    void RegisterAutomationStomps();
    void HandleRenameSignalPathNodeRequest(const nlohmann::json& payload);
    void HandleUpdateSignalPathNodeConfigRequest(const nlohmann::json& payload);
    void HandleUpdateNodeResourceRequest(const nlohmann::json& payload);
    void HandleBrowseNodeResourceRequest(const nlohmann::json& payload);
    void HandleAddSignalPathNodeRequest(const nlohmann::json& payload);
    void HandleSplitSignalPathEdgeRequest(const nlohmann::json& payload);
    void HandleCollapseSignalPathSplitRequest(const nlohmann::json& payload);
    void HandleSetSplitBranchCountRequest(const nlohmann::json& payload);
    void HandleReplaceSignalPathNodeRequest(const nlohmann::json& payload);
    void HandleReorderSignalPathNodeRequest(const nlohmann::json& payload);
    void HandleDeleteSignalPathNodeRequest(const nlohmann::json& payload);
    void HandleImportRemoteResourceRequest(const nlohmann::json& payload);
    void HandleSaveLocalLibraryResourceRequest(const nlohmann::json& payload);
    void HandleDeleteLibraryResourceRequest(const nlohmann::json& payload);
    void HandleQueryResourceUsageRequest(const nlohmann::json& payload);
    void HandleUpdateLibraryResourceRequest(const nlohmann::json& payload);
    void HandleBatchUpdateLibraryResourcesRequest(const nlohmann::json& payload);
    void HandleQueryLocalIndexRequest(const nlohmann::json& payload);
    void HandleUpdateLocalIndexEntryRequest(const nlohmann::json& payload);
    void HandleBatchUpdateLocalIndexEntriesRequest(const nlohmann::json& payload);
    void HandleRemoveMissingLocalIndexEntriesRequest();
    void HandleRevealFileInFolderRequest(const nlohmann::json& payload);
    void HandleOpenDataFolderRequest();
    void HandleBrowseLibraryResourcePathRequest(const nlohmann::json& payload);
    void HandleBrowseResourceFolderRequest();
    void HandleBrowseTone3000AudioFileRequest(const nlohmann::json& payload);
    void HandleDeleteImportedToneSharingPackRequest(const nlohmann::json& payload);
    void HandlePreviewRemoteResourceRequest(const nlohmann::json& payload);
    void HandleCancelPreviewResourceRequest(const nlohmann::json& payload);
    void ApplyPreviewResourceBytes(const nlohmann::json& payload, const std::vector<std::uint8_t>& bytes, bool isZip);
    /// Imports the model or IR being previewed into the library as its preview request
    /// described it (`keepAs`), points the slot at the library entry and ends the preview.
    /// Returns false, leaving the preview as it is, when there is nothing to keep.
    bool KeepActiveResourcePreview();
    /// Rebuilds the running slots after models or IRs they were missing have been imported
    /// (the UI's download of a project's missing Tone3000 models), so they play them.
    void HandleReloadPresetResourcesRequest(const nlohmann::json& payload);
    void HandleSaveBlendDefinitionRequest(const nlohmann::json& payload);
    void HandleDeleteBlendDefinitionRequest(const nlohmann::json& payload);
    void HandleSaveCustomEffectEntryRequest(const nlohmann::json& payload);
    void HandleSaveCurrentCustomEffectRequest(const nlohmann::json& payload);
    void HandleImportGeneratedCustomEffectRequest(const nlohmann::json& payload);
    void HandleExportGeneratedCustomEffectBundleRequest(const nlohmann::json& payload);
    void HandleDeleteCustomEffectEntryRequest(const nlohmann::json& payload);
    void HandleRequestResourceDataRequest(const nlohmann::json& payload);
    void HandleSaveBlendArchiveRequest(const nlohmann::json& payload);
    void HandleSavePresetArchiveRequest(const nlohmann::json& payload);
    // controller/PluginControllerArchiveExport.cpp: presets written as a preset archive
    void HandleExportPresetArchiveRequest(const nlohmann::json& payload);
    void HandleBuildToneSharingPresetArchivesRequest(const nlohmann::json& payload);
    void HandleBrowsePackImageRequest(const nlohmann::json& payload);
    void HandleExportLibraryArchiveRequest(const nlohmann::json& payload);
    void HandleSaveLibraryArchiveRequest(const nlohmann::json& payload);
    // controller/PluginControllerArchiveInstall.cpp: tones downloaded from tone sharing
    void HandleInstallPresetArchivesRequest(const nlohmann::json& payload);
    void HandleDeleteInstalledPresetArchiveRequest(const nlohmann::json& payload);
    // PluginControllerArchiveImport.cpp: a preset archive file picked or dropped, installed as a
    // zip import.
    void HandleImportPresetArchiveFileRequest(const nlohmann::json& payload);
    void ImportPresetArchiveFile(const std::filesystem::path& path, std::string requestId);
    // controller/PluginControllerTonePreview.cpp: a shared tone auditioned without installing it
    void HandlePreviewPresetRequest(const nlohmann::json& payload);
    /// The same from a downloaded archive, read here and writing nothing (previewPresetArchive).
    void HandlePreviewPresetArchiveRequest(const nlohmann::json& payload);
    void HandleSaveEffectLayoutRequest(const nlohmann::json& payload);
    void HandleExportEffectLayoutRequest(const nlohmann::json& payload);
    void HandleImportEffectLayoutRequest(const nlohmann::json& payload);
    void HandleBrowseLayoutImageRequest(const nlohmann::json& payload);
    void HandleSaveLayoutImageRequest(const nlohmann::json& payload);
    /// Stores a smaller copy of a large layout image, made by the UI, in the renditions folder.
    void HandleSaveLayoutImageRenditionRequest(const nlohmann::json& payload);
    /// Files a user image under a category for the designer's image lists (setLayoutImageCategory).
    void HandleSetLayoutImageCategoryRequest(const nlohmann::json& payload);
    /// Records a user image's licence and credit (setLayoutImageCredit).
    void HandleSetLayoutImageCreditRequest(const nlohmann::json& payload);
    void HandleRequestLayoutImagesRequest();
    void HandleCleanupResourceLibraryRequest(const nlohmann::json& payload);
    void HandleSaveCompositeDefinitionRequest(const nlohmann::json& payload);
    void HandleDeleteCompositeDefinitionRequest(const nlohmann::json& payload);
    void HandleOpenCompositeForEditRequest(const nlohmann::json& payload);
    void HandleNewCompositeRequest(const nlohmann::json& payload);
    void HandleCloneCompositeRequest(const nlohmann::json& payload);
    void HandleSaveActiveAsCompositeRequest(const nlohmann::json& payload);
    void HandleUpdateActiveCompositeSpecRequest(const nlohmann::json& payload);
    void HandleCancelCompositeEditRequest();
    void RememberPresetBeforeCompositeEdit();
    void RebuildSlotsUsingComposite(const std::string& compositeId);
    [[nodiscard]] bool CompositeGraphCreatesCycle(const std::string& compositeId, const SignalGraph& graph) const;
    void HandlePreviewDemoRequest(const nlohmann::json& payload);
    void HandleRenderDemoAudioRequest(const nlohmann::json& payload);
    void HandleStopDemoRequest();
    void HandleGetRiffLibraryRequest();
    void HandleSetRiffLibraryPathRequest(const nlohmann::json& payload);
    void HandleArmRiffCaptureRequest(const nlohmann::json& payload);
    void HandleStartRiffCaptureRequest(const nlohmann::json& payload);
    void HandleStopRiffCaptureRequest(const nlohmann::json& payload);
    void HandleImportRiffWavRequest(const nlohmann::json& payload);
    /// Asks the host for an audio file, then imports it as importRiffWav does (Nano Q's Import
    /// Audio; the web drops a file instead).
    void HandleBrowseRiffImportFileRequest(const nlohmann::json& payload);
    void HandleTrimCapturedRiffRequest(const nlohmann::json& payload);
    void HandleLoadRiffTakeForEditRequest(const nlohmann::json& payload);
    void HandleSaveRiffTakeRequest(const nlohmann::json& payload);
    void HandleUpdateRiffRequest(const nlohmann::json& payload);
    void HandleExportRiffTakeRequest(const nlohmann::json& payload);
    void HandleDeleteRiffRequest(const nlohmann::json& payload);
    void HandleSetRiffFavoriteRequest(const nlohmann::json& payload);
    void HandleMarkRiffUsedRequest(const nlohmann::json& payload);
    void HandlePreviewRiffTakeRequest(const nlohmann::json& payload);
    void HandlePreviewCapturedRiffRequest(const nlohmann::json& payload);
    void HandleSetRiffPreviewRegionRequest(const nlohmann::json& payload);

    // Composite presets (Multi-Rig)
    void HandleSaveCompositePresetRequest(const nlohmann::json& payload);
    void HandleLoadCompositePresetRequest(const nlohmann::json& payload);
    void HandleGetCompositePresetListRequest();
    void HandleRemoveCompositePresetRequest(const nlohmann::json& payload);

    // Signal diagnostics / performance
    void HandleGetSignalDiagnosticsRequest();
    void HandleGetPerformanceStatsRequest();
    void HandleSetSignalDiagnosticsEnabledRequest(const nlohmann::json& payload);
    void HandleSetSpectrumWatchRequest(const nlohmann::json& payload);
    void HandleSetLoudnessWatchRequest(const nlohmann::json& payload);
    void HandleGetEffectCatalogRequest();
    void HandleGetPresetListRequest();
    void HandleGetPresetFoldersRequest();
    void HandleSetPresetFoldersRequest(const nlohmann::json& payload);
    void HandleGetPresetFavoritesRequest();
    void HandleSetPresetFavoritesRequest(const nlohmann::json& payload);
    void HandleGetPresetRatingsRequest();
    void HandleSetPresetRatingsRequest(const nlohmann::json& payload);
    void HandleGetSetlistsRequest();
    void HandleGetEffectPresetsRequest();
    void HandleSaveEffectPresetRequest(const nlohmann::json& payload);
    void HandleApplyEffectPresetRequest(const nlohmann::json& payload);
    void HandleDeleteEffectPresetRequest(const nlohmann::json& payload);
    void BroadcastEffectPresets();
    /// Calls visit(ref, presetName, presetId, effectType) for every resource reference the saved
    /// effect presets carry, library or not, read fresh from storage, then for those the factory
    /// archives' carry.
    void ForEachEffectPresetResourceRef(
        const std::function<void(const ResourceRef& ref, const std::string& presetName, const std::string& presetId,
                                 const std::string& effectType)>& visit) const;
    void HandleSetSetlistsRequest(const nlohmann::json& payload);

    // Engine-owned preset edits (controller/PluginControllerPresetEdits.cpp): what every UI asks
    // for instead of editing a copy and sending it back whole (docs/plans/native-ui.md, rule C3).
    void HandleSelectSceneRequest(const nlohmann::json& payload);
    void HandleAddSceneRequest(const nlohmann::json& payload);
    void HandleRenameSceneRequest(const nlohmann::json& payload);
    void HandleMoveSceneRequest(const nlohmann::json& payload);
    void HandleRemoveSceneRequest(const nlohmann::json& payload);
    void HandleNewPresetRequest(const nlohmann::json& payload);
    void HandleSetPresetFavoriteRequest(const nlohmann::json& payload);
    void HandleSetPresetRatingRequest(const nlohmann::json& payload);
    // Preset folders (PluginControllerPresetFolders.cpp), edited by name.
    void HandleCreatePresetFolderRequest(const nlohmann::json& payload);
    void HandleRenamePresetFolderRequest(const nlohmann::json& payload);
    void HandleMovePresetFolderRequest(const nlohmann::json& payload);
    void HandleDeletePresetFolderRequest(const nlohmann::json& payload);
    void HandleMovePresetToFolderRequest(const nlohmann::json& payload);
    void HandleSelectPresetFolderRequest(const nlohmann::json& payload);
    /// Takes a deleted preset out of every folder.
    void RemovePresetFromFolders(const std::string& presetId);
    [[nodiscard]] nlohmann::json LoadPresetFoldersDocument();
    /// Stores the folder tree (or the archive session's) and sends it to the UI.
    void SavePresetFoldersDocument(const nlohmann::json& document);
    // Setlists (PluginControllerSetlists.cpp), edited by name.
    void HandleCreateSetlistRequest(const nlohmann::json& payload);
    void HandleUpdateSetlistRequest(const nlohmann::json& payload);
    void HandleDeleteSetlistRequest(const nlohmann::json& payload);
    void HandleAddSetlistSlotRequest(const nlohmann::json& payload);
    void HandleSetSetlistSlotRequest(const nlohmann::json& payload);
    void HandleMoveSetlistSlotRequest(const nlohmann::json& payload);
    void HandleSwapSetlistSlotsRequest(const nlohmann::json& payload);
    void HandleRemoveSetlistSlotRequest(const nlohmann::json& payload);
    [[nodiscard]] nlohmann::json LoadSetlistsDocument();
    /// Stores setlists.json and sends the setlists and the cursor to the UI.
    void SaveSetlistsDocument(const nlohmann::json& document);
    /// At start-up: stores "Setlist 1" as the active setlist when setlists.json holds none.
    void EnsureDefaultSetlist();
    /// The setlist a command names (setlistId), else the active one; null if neither exists.
    [[nodiscard]] nlohmann::json* SetlistToEdit(nlohmann::json& document, const nlohmann::json& payload);
    void HandleGetPresetRecentsRequest();
    void HandleSelectSetlistRequest(const nlohmann::json& payload);
    /// The UI's pick of a slot in the active setlist: loads it as a footswitch would, and tells
    /// the MIDI device when the settings ask for it (see SendSetlistPickToMidi).
    void HandleSetSetlistCursorRequest(const nlohmann::json& payload);
    void HandleSetResourceFavoriteRequest(const nlohmann::json& payload);
    void HandleSetOutputMutedRequest(const nlohmann::json& payload);
    void SendActivePresetLoaded(bool created = false);
    /// The demo clips in ui/demo/clips.json as [{id, title}]; a clip's file (empty if unknown).
    [[nodiscard]] nlohmann::json LoadDemoClipManifest() const;
    [[nodiscard]] std::filesystem::path FindDemoClipFile(const std::string& clipId, std::string* title) const;
    void RecordPresetRecent(const std::string& presetId);
    /// Unsaved-changes tracking: the working copy against a baseline taken when a preset is
    /// loaded or saved (CaptureActivePresetBaseline), compared in PresetComparisonForm(); checked
    /// from OnIdle. What automation moves is not an edit: FoldAutomationNodeChanges gives the
    /// baseline the same value, unless the user had already changed that parameter by hand.
    void ResetActivePresetBaseline();
    void CaptureActivePresetBaseline();
    void UpdateActivePresetDirty();
    /// Moves the focused rig's baseline to mUnfocusedRigBaselines, before the focus leaves it.
    void StoreFocusedRigBaseline();
    /// Takes back the baseline of the rig that has just been focused, if it has one.
    void RestoreFocusedRigBaseline();
    /// Whether a rig in the mix has unsaved changes, focused or not.
    [[nodiscard]] bool IsRigDirty(const std::string& presetId) const;
    [[nodiscard]] static std::string PresetComparisonForm(const Preset& preset);

    // Effect analysis (controller/PluginControllerEffectAnalysis.cpp): an effect's response
    // curve, exporting it as an IR, and matching the Simple Cabinet to a library IR.
    void HandleGetEffectResponseRequest(const nlohmann::json& payload);
    void HandleExportEffectAsIrRequest(const nlohmann::json& payload);
    void HandleMatchSimpleCabToIrRequest(const nlohmann::json& payload);
    void HandleAnalyzeIrAlignmentRequest(const nlohmann::json& payload);
    /// The IR Cabinet's two IRs summed, as its Alignment section draws them (dsp/IrPairResponse.h).
    void HandleGetIrAlignmentResponseRequest(const nlohmann::json& payload);

    // Automation & MIDI mapping (handler methods — called by MessageDispatcher)
    void HandleGetAutomationRequest();
    void HandleSetAutomationSlotRequest(const nlohmann::json& payload);
    void HandleRemoveAutomationSlotRequest(const nlohmann::json& payload);
    void HandleSetAutomationValueRequest(const nlohmann::json& payload);
    void HandleArmMidiLearnRequest(const nlohmann::json& payload);
    void HandleCancelMidiLearnRequest();
    /// Keyboard mappings, run here for every UI: a key learn armed on a slot ("" cancels it),
    /// and a key a UI did not use itself, which fires a mapping or completes the learn.
    void HandleArmKeyLearnRequest(const nlohmann::json& payload);
    void HandleAutomationKeyRequest(const nlohmann::json& payload);
    /// Drops a deleted preset's per-preset MIDI mappings.
    void ForgetPresetAutomation(const std::string& presetId);
    /// Message thread, never with mDSPMutex held: replaces the automation slots with those
    /// automation.json `automation` describes, their values taken from `values` if given (the
    /// state a DAW saved) and 0 otherwise. Built off the DSP lock and swapped in under it.
    void ReplaceAutomationSlots(const nlohmann::json& automation, const nlohmann::json* values);
    /// Hands the automation table the active preset id when it has changed (idle tick).
    void SyncAutomationActivePreset();
    /// Message thread: stores the active scene as the Scene parameter's value when it has
    /// changed (each drain of the control surface queue).
    void SyncAutomationSceneValue();
    void SyncAutomationTunerValue();
    /// Message thread: notes which stomps are on, for the slots that drive one (each drain).
    void SyncAutomationStomps();
    /// Re-resolves the slots' node.* addresses when effect types have come or gone since (idle
    /// tick). Built off the DSP lock and swapped in under it.
    void RefreshAutomationBindings();
    /// Message thread: folds the node parameter and bypass changes automation made into the
    /// working copy, and into the unsaved-changes baseline since they are not edits, and tells
    /// the UI. OnIdle calls it, and so does DrainControlSurfaceRequests, which the plugin's own
    /// timer runs while no editor is open (controller/PluginControllerPresetEdits.cpp).
    void FoldAutomationNodeChanges();
    /// Hands the controller-display feed the active preset's name (idle tick).
    void SyncControllerDisplay();
    /// Message thread, after the app itself picked a bank or a slot: queues the active
    /// setlist's Bank Select and, given a slot, its Program Change for the MIDI output, when the
    /// midi.setlistOut settings ask for it. Never called for a pick from MIDI or the DAW.
    void SendSetlistPickToMidi(std::optional<int> slotIndex);
    void HandleGetThemeRequest();
    void HandleSetThemeRequest(const nlohmann::json& payload);
    void HandleGetSharedSyncStateRequest();

    [[nodiscard]] std::optional<LibraryResource> SaveLocalLibraryResource(const nlohmann::json& payload,
                                                                          std::string& error, bool allowCreate = true);
    /// Tells the UI the outcome of a SaveLocalLibraryResource call: the refreshed state and
    /// `resourceImported`, or an error and `resourceImportFailed`. `requestId` is echoed when set.
    void AnnounceSavedLocalResource(const LibraryResource& saved, const std::string& requestId = {});
    void AnnounceLocalResourceSaveFailure(const std::string& error, const std::string& requestId = {});
    void HandleGetAppInfoRequest();
    void HandleGetGlobalChainRequest();

    // ── Internal helpers ───────────────────────────────────────────
    /// How much of the app state a broadcast carries.
    ///
    /// The resource library is in neither: it goes as its own `resourceLibrary` message when
    /// its revision moved (SendResourceLibraryToUI). The full payload still carries the app
    /// settings, riff library, automation and the other app-wide sections, and is followed by
    /// the effect-catalog and composite-library resends. None of that changes when the user
    /// switches preset or edits the chain, so those ask for `PresetOnly` (~15 KB). Every
    /// section the UI reads is already guarded by a presence check, so omitting them is a
    /// no-op there.
    enum class StateScope
    {
        PresetOnly,
        Full,
    };
    void BroadcastState(StateScope scope = StateScope::Full);
    void ApplyPreset(const Preset& preset);
    /// Builds the preset a DAW instance's Initialize() chose to start on, if it is still waiting
    /// (see mDeferredStartupPreset); nothing otherwise. Message thread.
    void BuildDeferredStartupPreset();
    /// What ApplyPreset() does to a preset before the engine builds it, shared with the in-slot
    /// rebuild so a working copy comes out the same whether or not other rigs share the mix:
    /// scenes normalised and `sceneId` resolved, WASM descriptors refreshed, legacy NAM level
    /// params stripped, blends hydrated, hosted plugins remapped, boundary gain nodes ensured, and
    /// the global chain in force recorded. Returns the scene it resolved.
    std::string PreparePresetForEngine(Preset& preset, const std::string& sceneId,
                                       const GlobalSignalChainConfig& chainConfig);
    /// measurePresetLevel's message-thread half (PluginControllerPresetLevel.cpp): the preset
    /// resolved, prepared and built into a graph of its own for mPresetLevelMeter to render.
    /// Nullopt with `failure` ({message, ...}) filled when it cannot be. The looper's re-tone builds
    /// its rig the same way, `forPlayer`: a stereo input and this player's NAM interface calibration
    /// rather than the reference level, so it renders as the live rig plays.
    std::optional<PresetLevelJob> BuildPresetLevelJob(const nlohmann::json& payload, nlohmann::json& failure,
                                                      bool forPlayer = false);
    /// The looper's render graphs (PluginControllerLooper.cpp): the preset and scene asked for (the
    /// active ones when empty) with the global chains in force. Null with `error` set when it cannot
    /// be rendered offline.
    std::unique_ptr<looper_render::Graphs> BuildLooperRenderGraphs(const std::string& presetId,
                                                                   const std::string& sceneId, std::string& error);
    /// Builds a new instance for an active mixer slot from `slotPreset`, as it is, off the DSP
    /// lock, and swaps it in for the running one under the lock, which keeps the slot's mix
    /// settings. Leaves the slot's cache entry and the host latency to the caller. Returns false
    /// if presetId is not an active mixer slot.
    bool ReplaceMixerSlotInstance(const Preset& slotPreset, const std::string& presetId, const std::string& name);
    /// The working copy changed in place: re-serialises it into mActivePresetJson and its mixer
    /// slot's cache entry. That entry is all a rig has while it is not focused: a rig-tab switch
    /// reloads it and a host save stores it.
    void MirrorActivePresetJson();
    /// Call with mDSPMutex held: the lookups walk instances the audio thread erases. Safe
    /// for a hosted plugin too, whose SetRuntimeConfigChangedCallback only stores the callback.
    void AttachRuntimeConfigCallbacks(const std::string& presetId, const Preset& preset);
    void HandleRuntimeNodeConfigChanged(const std::string& presetId, const std::string& nodeId, const std::string& key,
                                        const std::string& value);
    void TryRemapHostedPluginResources(Preset& preset) const;
    void TryRemapHostedPluginResourcesInGraph(SignalGraph& graph) const;
    void PersistHostedPluginResourceMetadata(const GraphNode& node, const std::string& key, const std::string& value);
    bool ReportHostedPluginResourceLoadFailure(const std::string& nodeId, const ResourceRef& ref,
                                               int resourceIndex = -1);
    void NotifyHostedPluginResourceLoadCompleted(const std::string& nodeId, const ResourceRef& ref,
                                                 int resourceIndex = -1);
    void DiscardFailedHostedPluginResourceSelection(const std::string& nodeId, const ResourceRef& ref,
                                                    int resourceIndex = -1);
    /// Reads the chain's latency under mDSPMutex and tells the host after releasing it, so
    /// never call this with the lock held. A host can answer a latency change by asking for
    /// state straight away (SerializeState), which takes the lock again. Held back while host
    /// calls are held (see RunHostChangeOnMessageThread).
    void UpdateHostLatency();
    int mLastReportedLatency = -1; ///< Guards against redundant host latency notifications. mDSPMutex.
    /// Message thread, without mDSPMutex: builds the rebuilds effects' SetParam left waiting (see
    /// DeferredRebuild) off the lock, and installs them under it.
    void ApplyDeferredNodeRebuilds();
    std::uint64_t mDeferredRebuildRequestsSeen = 0; ///< DeferredRebuild::RequestCount() at the last pass.
    /**
     * Runs `change` on the message thread for a host call made on another thread, through
     * HostStateRelay::ApplyOnMessageThread, and returns whether it ran before this returned.
     *
     * The host thread waits while it runs and may hold a lock the host takes to hear from the
     * plugin, so the message thread must not call into the host meanwhile: calls made during
     * `change` (latency, state changed) are held and made once that thread has been let go.
     * A restore (`isRestore`) that ran after its caller gave up also reports itself to the host
     * then, through IPluginHost::NotifyDeferredStateRestored().
     */
    bool RunHostChangeOnMessageThread(std::function<void()> change, bool isRestore,
                                      std::optional<std::string> pendingState);
    /// Message thread: makes the host calls held back during a relayed change.
    void ReleaseHeldHostCalls();
    /// Message thread, inside a host's call: holds host calls until that call has returned, and
    /// posts a task to the message thread that makes them then. See DeserializeState.
    void HoldHostCallsUntilHostReturns();
    /// Message thread only. See RunHostChangeOnMessageThread.
    bool mHostCallsHeld = false;
    /// Message thread only. Set by HoldHostCallsUntilHostReturns until its posted task runs.
    bool mHostCallsHeldForHostCall = false;
    bool mHeldLatencyReport = false;
    bool mHeldStateChange = false;
    /// Expires with the controller, so a task it posted to the message thread can tell.
    std::shared_ptr<const bool> mAliveForPostedTasks = std::make_shared<const bool>(true);
    /// The restore itself, on the message thread. See DeserializeState.
    void RestoreHostState(const std::string& json);
    /// Points a restored preset's models and IRs whose library entries are gone at the copies
    /// their saved sources describe (RepairResourceRefs), and logs what is still missing.
    void RepairRestoredResourceRefs(Preset& preset) const;
    /**
     * Tell the host that the state it would save has changed (marks the DAW project dirty).
     *
     * Silent while DeserializeState() is restoring: the host already holds that state, and
     * hearing it changed marks a project modified the moment it opens, or lands as a new step
     * in the middle of the host's own undo. Call this rather than mHost.NotifyStateChanged().
     */
    void NotifyHostStateChanged();
    /// Where BuildHostState() takes hosted plugin state from.
    enum class HostedPluginStateSource
    {
        Live,        ///< asked of each running plugin, as a save must
        WorkingCopy, ///< as last captured into the working copy; no plugin is asked anything
    };
    /// The blob SerializeState() hands the host. Message thread only.
    [[nodiscard]] std::string BuildHostState(HostedPluginStateSource source) const;
    /// Rebuilds, from the working copy, the blob the host is answered with when the message
    /// thread cannot build one (see HostStateRelay). Message thread only. A live capture would
    /// pass each hosted plugin's audio through while it runs, and the working copy already
    /// follows their changes. A build that throws leaves the previous blob in place.
    void RememberHostStateFromWorkingCopy() const;
    /// Fills each blend node's models in from the blend library. A saved preset carries only
    /// the node's blendId, so every chain build has to run this first.
    void ApplyBlendDefinitions(Preset& preset);
    /// Rebuilds every running mixer slot with a node playing `blendId`, so a saved edit to
    /// the blend is heard straight away.
    void RebuildSlotsUsingBlend(const std::string& blendId);
    /// RebuildSlotsUsingBlend() for each blend that differs between `previousLibrary` and the
    /// library now, including one that has gone.
    void RebuildSlotsForChangedBlends(const nlohmann::json& previousLibrary);
    /// The first preset (working copy, mixer slot, user or factory archive) with a node
    /// playing `blendId`, in any scene.
    [[nodiscard]] std::optional<std::string> FindFirstBlendUsage(const std::string& blendId) const;
    /**
     * A node's config as its running processor in mixer slot `presetId` reports it, or the
     * slot graph's stored value when the node has no processor. Empty if there is no such slot.
     *
     * The slot lookup walks instances the audio thread erases as their fades finish, so it is
     * made under mDSPMutex. A hosted plugin is then asked after the lock is released: it
     * serialises its state under its own lock and can take a while, and holding the DSP lock
     * across that would silence every slot. Anything else answers under the lock. mDSPMutex
     * is not recursive, so never call this with it held.
     *
     * Message thread only: that is the one thread on which the hosted plugin cannot be
     * retired and destroyed between the lookup and the read.
     */
    [[nodiscard]] std::string ReadLiveNodeConfig(const std::string& presetId, const std::string& nodeId,
                                                 const std::string& key) const;
    /// The live mixer slots' ids, or their whole configs, copied under mDSPMutex so the
    /// caller can work through them without it. Never call these with the lock held.
    [[nodiscard]] std::vector<std::string> SnapshotActivePresetIds() const;
    [[nodiscard]] std::vector<MultiPresetMixer::InstanceConfig> SnapshotActivePresetConfigs() const;
    /**
     * Fill in hosted plugin state across `preset`'s graphs: live state for the graph the DSP
     * is running, stored state from the working copy for the other scenes.
     *
     * Pass `runningGraph` when `preset` did not come from the working copy, e.g. a UI payload
     * that may hold a different graph. Live state is then only taken for a node that still
     * points at the plugin running under its id.
     */
    void CaptureRuntimePluginStates(Preset& preset, const std::string& presetId,
                                    const SignalGraph* runningGraph = nullptr) const;
    /**
     * Fold live hosted plugin state back into the focused preset's working copy.
     *
     * Every graph edit tears down and rebuilds all processors, and a rebuilt hosted plugin
     * is restored from node.config — so anything the live plugin knows that node.config
     * does not is lost. Auto-capture usually keeps the two in step, but it depends on the
     * plugin telling us it changed, and plenty of plugins mutate non-parameter state
     * (internal preset browsers, sample/IR loaders) without ever notifying the host.
     *
     * Call this before any operation that rebuilds or replaces the working copy so the
     * rebuild starts from what is actually loaded rather than from the last notification.
     * Cheap: it only touches hosted plugin nodes, and no-ops when nothing changed.
     */
    void CaptureLiveHostedPluginStateIntoActivePreset();
    /**
     * Fold live hosted plugin state for a mixer slot that is not the editing focus into a
     * copy of its preset.
     *
     * Non-focused slots have no live Preset object — their working copy is the JSON in
     * mMixerPresetJsonCache — so the focused-preset paths cannot reach them.
     */
    void CaptureMixerSlotHostedPluginState(Preset& preset, const std::string& presetId) const;
    /// Apply one runtime config change to a non-focused mixer slot's cached working copy.
    void ApplyRuntimeNodeConfigToMixerCache(const std::string& presetId, const std::string& nodeId,
                                            const std::string& key, const std::string& value);
    /// Drop hosted plugin state that belongs to a plugin the node no longer hosts.
    /// Returns true when a stale chunk was removed.
    static bool ClearStaleHostedPluginState(GraphNode& node, const std::string& previousIdentity);
    /// Restores the hosted plugin state carried in standalone host state onto the preset
    /// that startup already loaded from the store. See the definition for why standalone
    /// takes this narrow path instead of the full DeserializeState restore.
    void RestoreStandaloneHostedPluginState(const std::string& json);
    /// The mixer slot id the focused preset runs under, when `presetId` names that preset
    /// (directly or through a factory-archive alias); nullopt for any other preset.
    [[nodiscard]] std::optional<std::string> ResolveActivePresetSlotId(const std::string& presetId) const;
    std::optional<Preset> TryLoadStoredPresetById(const std::string& presetId);
    /**
     * Push mAppSettings into the running DSP and UI state.
     *
     * The one definition of "apply the settings", shared by startup, host-state restore
     * and shared-settings reload — keeping three hand-maintained lists in step is what
     * previously let restored values be merged but never applied.
     *
     * The individual helpers below sanitise mAppSettings but never persist; the `bool`
     * returned here is true when sanitising changed something, so the caller can save
     * once for the whole batch (or decline to, as a host-state restore does).
     */
    [[nodiscard]] bool ApplySettingsToRuntime(SettingsApplyMode mode);

    void ApplyInputModeSettingsFromAppSettings();
    /// Standalone only: records the mixer's input mode in app settings, which ApplyPreset reads
    /// back on every preset load. Called by setInputMode, so every UI's choice survives a switch.
    void PersistInputModeToAppSettings();
    void ApplyGlobalFxSettingsFromAppSettings();
    void PersistGlobalFxSettingsToAppSettings();
    /// Return true when sanitising changed mAppSettings, and never persist — see above.
    /// Advisory: a caller that saves unconditionally anyway can ignore it.
    bool ApplyDspLevelTargetSettingsFromAppSettings();
    /// Sanitises the tail-spill length and writes back a missing or malformed entry, so the
    /// settings UI reads the same default the engine does. Nothing is pushed to the mixer
    /// here: the length is tempo-relative, so it is resolved per swap by
    /// UpdatePresetSwapTailBudget() against the tempo the player is on at that moment.
    bool ApplyPresetSwitchSettingsFromAppSettings();
    /// Pushes this host's multi-core setting (standalone or plugin key) to the mixer.
    void ApplyMultiCoreSettingFromAppSettings();
    /// Pushes the Fast NAM Engine setting to the model cache. When that changes the engine this
    /// instance's NAM models were built on, rebuilds every running preset slot and the global
    /// chain, since a built model keeps its engine.
    void ApplyNamEngineSettingFromAppSettings();
    /// Pushes the Custom Effects feature setting to WasmEffect's process-wide gate, and rebuilds
    /// the running slots when that changes what this instance's Custom Effects were built under.
    void ApplyCustomEffectsSettingFromAppSettings();
    /// Rebuilds every running preset slot and the global chain from their current configs, for a
    /// setting that changes how effects are built rather than what the presets say.
    void RebuildRunningSlotsAndGlobalChain();
    /// The standalone follows the mono-output makeup setting; a plugin instance takes it once,
    /// when it is new, and after that owns the value (mMonoOutputUnityOwned).
    void ApplyMonoOutputUnityFromAppSettings();
    /// Tells the mixer how long the outgoing preset may ring after the swap it is about to
    /// be asked for: the stored bar count at the current tempo and meter.
    void UpdatePresetSwapTailBudget();
    bool ApplyNamQualitySettings();
    bool ApplyUserInputCalibrationSettingsFromAppSettings();
    // Input levelling (PluginControllerInputLevelling.cpp): the profiles kept in
    // audio.userInputCalibration.*, training on the raw input's peak, and the trim maths.
    [[nodiscard]] nlohmann::json ReadInputLevellingProfiles() const;
    void SendInputLevellingState();
    void SendInputLevellingTraining();
    void SetInputLevellingTraining(bool active);
    void PollInputLevellingTraining();
    void HandleSelectInputLevellingProfile(const nlohmann::json& payload);
    void HandleSaveInputLevellingProfile(const nlohmann::json& payload);
    void HandleRenameInputLevellingProfile(const nlohmann::json& payload);
    void HandleDeleteInputLevellingProfile(const nlohmann::json& payload);
    void HandleResetInputLevellingTraining();
    /// Saves the settings, reports the changed keys and re-applies the active profile's trim.
    void CommitInputLevellingSettings(bool profilesChanged);
    void PushNamQualityToDsp();
    void RestoreInstanceOwnedSettings();
    void ApplyNamInterfaceCalibrationFromAppSettings();
    void ApplyUiSettingsFromAppSettings();
    [[nodiscard]] bool IsFactoryPresetArchiveLoadingEnabled() const;
    [[nodiscard]] bool IsPresetArchiveSessionActive() const;
    [[nodiscard]] std::filesystem::path GetEffectiveUserPresetDirectory() const;
    [[nodiscard]] std::filesystem::path GetEffectiveSettingsDirectory() const;
    void RefreshPresetLibraryViews();
    void ClearActivePresetMixerState();
    void StartPresetArchiveSession(const std::string& archiveFileName, const std::vector<std::uint8_t>& archiveBytes);
    void EndPresetArchiveSession(bool notifyUi = true);
    void SendPresetArchiveSessionStateToUI(const char* messageType = nullptr, const std::string& detail = {});
    void SendMessageToUI(const std::string& jsonMessage);
    void ReportErrorToUI(const std::string& message, const std::string& detail = {});
    void SendGlobalChainStateToUI();
    void SendCompositeLibraryToUI();
    /// The `resourceLibrary` message. With `onlyIfChanged` it is skipped when this page already
    /// has the library at its current revision, which is how every broadcast calls it. With
    /// `includeUsageAndDiskStats` false (used on initial startup broadcast when the usage index
    /// has not been built yet), the expensive cross-preset usage scan and per-file disk stats
    /// are omitted so the chain can render immediately; `requestResourceLibrary` sends the full
    /// stats when a library or picker opens.
    void SendResourceLibraryToUI(bool onlyIfChanged, bool includeUsageAndDiskStats = true);
    void SendLocalIndexStatusToUI(int removedMissing = 0);
    void SendCustomEffectLibraryToUI();
    void SendEffectCatalogToUI();
    void SendPresetListToUI();
    void SendCompositePresetListToUI();
    void SendRiffLibraryStateToUI();

    // Signal path edit helpers
    [[nodiscard]] SignalGraph* ResolveEditTarget();
    [[nodiscard]] std::string GetResolvedActiveSceneId() const;
    void SyncActivePresetSceneGraph();

    // Resource helpers
    bool UpdateResourceForNodeType(const std::string& nodeType, const std::string& resourceType,
                                   const std::filesystem::path& filePath, bool applyPreset = true);
    bool UpdateResourceForNodeId(const std::string& nodeId, const ResourceRef& ref, bool applyPreset = true);
    void RefreshWasmNodeDescriptor(GraphNode& node);

    /// Something that refers to a library resource. `kind` is "preset", "effectPreset", "blend",
    /// "composite", "customEffect" or "globalChain"; `name` is what the user knows it by, `id`
    /// identifies the target to load or edit, and `effectType` is set for effect presets.
    struct ResourceUse
    {
        std::string kind;
        std::string name;
        std::string id;
        std::string effectType;
    };
    /// Where a usage walk gets what is stored (presets and effect presets): read fresh, or from
    /// the usage index. Anything that deletes a file on the answer reads fresh; the index can
    /// lag another instance's saves, and effect preset saves never invalidate it across instances.
    enum class StoredUseSource
    {
        Fresh,
        UsageIndex
    };
    /// Calls visit("type:id", use) for every library resource reference anything holds, in the
    /// order a refusal names them: the running preset, the Multi-Rig's other slots (saved or not),
    /// stored presets (every scene), effect presets, blends' models, composites (the one being
    /// edited too), custom effects, and the global chain.
    void ForEachResourceUse(StoredUseSource storedUses,
                            const std::function<void(const std::string& key, const ResourceUse& use)>& visit) const;
    /// The stored half of that walk, read fresh: stored presets, then effect presets.
    void ForEachStoredResourceUse(
        const std::function<void(const std::string& key, const ResourceUse& use)>& visit) const;
    /// The first thing ForEachResourceUse finds using the resource, if anything does.
    [[nodiscard]] std::optional<ResourceUse> FindFirstResourceUse(const std::string& resourceType,
                                                                  const std::string& resourceId,
                                                                  StoredUseSource storedUses) const;
    void EnsureResourceUsageDiskIndex() const;
    void InvalidateResourceUsageIndex();
    /// Calls visit for each stored preset, read fresh: the user's, then the factory presets,
    /// then the factory archives'. That order is the usage index's tie-break.
    void ForEachStoredPreset(const std::function<void(const Preset&)>& visit) const;
    /// "type:id" for every library resource ForEachResourceUse finds. Read fresh, not from the
    /// usage index, since a cleanup deletes files on the strength of it.
    [[nodiscard]] std::unordered_set<std::string> CollectResourceKeysInUse() const;
    void AppendUserLibraryResource(const LibraryResource& resource);
    /// Writes a model or IR into the library's content folder and adds it to the user library,
    /// for importRemoteResource and archive installs alike. Does not broadcast. On failure
    /// returns nullopt with `error` set.
    [[nodiscard]] std::optional<LibraryResource> ImportResourceFile(
        LibraryResource resource, const std::string& provider, const std::string& subfolder,
        const std::string& fileName, const std::vector<std::uint8_t>& bytes, std::string& error);
    void RemoveUserLibraryResource(const std::string& type, const std::string& id);
    void EnsureBasicGraph();
    bool ExtractFirstResourceFromZip(const std::vector<std::uint8_t>& zipData, const std::string& resourceType,
                                     const std::filesystem::path& outputPath);

    // NAM level-state normalization
    void ResetNamNodeLevelState(const std::string& nodeId);
    /// Pushes mNamInterfaceCalibrationLevelDbu, or its absence, to one NAM node. Call with
    /// mDSPMutex held.
    void InjectNamInterfaceCalibration(const std::string& presetId, const std::string& nodeId);
    /// InjectNamInterfaceCalibration() for every calibratable NAM node of a slot just built
    /// from `preset`. Call with mDSPMutex held.
    void InjectNamInterfaceCalibrationIntoSlot(const std::string& presetId, const Preset& preset);
    void ClearNamCalibrationParams(GraphNode& node) const;

    // Settings persistence
    void SaveAppSettings() const;
    /// Record the current mAppSettings as already-published, so nothing in it is pending
    /// a write to the shared store. Instance-owned keys keep their prior baseline value.
    void AdoptAppSettingsAsBaseline() const;
    bool CleanupLegacyAppSettingsOnLoad();
    void LoadAppSettings();
    void ApplyBundledAppSettingDefaults();
    /// Takes into mAppSettings each shared setting the store has changed since this instance
    /// last read or wrote it, and leaves every other one alone, a DAW project's restored values
    /// included. Applies nothing; returns whether mAppSettings changed.
    bool MergeAppSettingsChangedInStore();
    void LoadLastSessionState();
    [[nodiscard]] std::optional<Preset> LoadPresetById(const std::string& presetId) const;
    [[nodiscard]] std::optional<std::string> FindPresetIdByTitle(const std::string& presetTitle) const;
    /// The first preset `matches` accepts: user presets, then factory files, then the factory
    /// archives when they are enabled. In a preset-archive session, only its own presets.
    [[nodiscard]] std::optional<std::string> FindPresetIdWhere(const std::function<bool(const Preset&)>& matches) const;
    bool TryLoadConfiguredDefaultPreset();
    /// Loads `presetId` as the active preset at startup; false when it cannot be loaded.
    bool TryActivateStartupPreset(const std::string& presetId, const std::string& logLabel);
    /// There is always an active preset: when none could be restored, the configured default,
    /// else the first preset in the library, else a new unsaved one.
    void LoadFallbackPreset();
    /// Makes a new, unsaved preset (BuildNewPreset) the active one. The caller sets its baseline.
    void ActivateNewPreset(bool empty = false);
    /// Standalone only: records the active preset as the one to restore next launch. A
    /// tone-sharing preview is never recorded; it lives only in memory.
    void RememberActivePresetAsLast();
    void LoadResourceLibraries();
    void CollapseDoubledHashFileNamesOnStartup();
    void CleanupResourceLibraryCategoriesOnStartup();
    void LoadFactoryPresetArchives();
    /// The stored blends, then the factory-archive and preset-archive session blends.
    void LoadBlendLibrary();
    /// Re-adds the factory-archive and session blends to mBlendLibrary, replacing any earlier
    /// registration. A stored edit of a factory blend is kept instead of the archive's.
    void MergeTransientBlends();
    void SaveBlendLibrary() const;
    void LoadCustomEffectLibrary();
    void SaveCustomEffectLibrary() const;
    void LoadCompositeLibrary();
    void LoadLayoutLibrary();
    /// Every layout image's id, file name, URL, pixel size and byte size. The UI fetches the
    /// pixels from the URL, so this carries no image data.
    [[nodiscard]] nlohmann::json BuildLayoutImages();
    /// One image's entry as BuildLayoutImages lists it, with the smaller copies kept for it.
    [[nodiscard]] nlohmann::json LayoutImageEntry(const std::string& imageId, const std::filesystem::path& path) const;
    /// Drops the cached id → file lookup ResolveLayoutImageFile keeps; call after any write to a
    /// layout's images or the layout index.
    void InvalidateLayoutImageIndex();
    /// False when the document store refused the write; the caller reports it.
    [[nodiscard]] bool SaveLayoutToFile(const std::string& layoutId, const nlohmann::json& layoutJson);
    [[nodiscard]] nlohmann::json LoadUiStorageJson(const std::string& filename, const nlohmann::json& fallback) const;
    void SaveUiStorageJson(const std::string& filename, const nlohmann::json& payload) const;
    /// Legacy UI-storage filename → document id ("setlists.json" → "setlists").
    [[nodiscard]] static std::string UiStorageDocumentId(const std::string& filename);

    // ── Document store ─────────────────────────────────────────────
    /**
     * The document store, opened (and migrated) on first use.
     *
     * Initialize() opens it eagerly so the migration log lands at startup, but
     * everything goes through here: a code path that touches storage before
     * Initialize() must not silently drop the write.
     */
    [[nodiscard]] storage::JsonStore& Store() const;
    [[nodiscard]] std::filesystem::path ResolveDocumentStorePath() const;
    /// Semi-permanent local folder index (`local-index.db`), opened lazily on first touch.
    [[nodiscard]] storage::LocalResourceIndex& LocalIndex() const;
    [[nodiscard]] std::filesystem::path ResolveLocalResourceIndexPath() const;
    void OpenLocalResourceIndex() const;
    /// Standalone-only: queues a lightweight incremental background index over configured folder roots.
    void ScheduleLocalFolderIndexFromSettings();
    /// Standalone-only: turns the indexer's timed passes on or off as the Active indexing setting
    /// says, over the folder roots saved now.
    void ApplyActiveIndexingSettingFromAppSettings();
    /// Message thread: heals library resources, stored/active presets, effect presets, and
    /// global chain references whose paths pointed into removed folders or missing files when
    /// a surviving copy is present in `LocalIndex()`.
    void HealReferencesFromLocalIndex(const storage::LocalIndexPruneResult& pruned);
    /// Directory that resource file paths are stored relative to.
    [[nodiscard]] std::filesystem::path ResolveResourcesRoot() const;

    // User-preset access. These route to the store normally, and to the
    // throwaway sandbox directory while a preset-archive session is active —
    // session presets shadow the real library and must never enter it.
    [[nodiscard]] std::optional<Preset> LoadUserPreset(const std::string& presetId) const;
    [[nodiscard]] std::vector<Preset> LoadAllUserPresets() const;
    [[nodiscard]] bool UserPresetExists(const std::string& presetId) const;
    bool SaveUserPreset(const Preset& preset);
    bool DeleteUserPreset(const std::string& presetId);
    /// Opens the store and runs the one-time legacy import. A failure here is
    /// logged, not fatal: the store stays closed and every read returns empty.
    void OpenDocumentStore() const;
    void TouchSharedSyncState(const std::vector<std::string>& domains) const;
    [[nodiscard]] std::uint64_t ReadSharedSyncVersion() const;
    void ReloadSharedSyncSourcesFromDisk();
    /// ReloadSharedSyncSourcesFromDisk(), if anything has been written since this instance
    /// last loaded the shared sources (see mSharedSyncVersionLoaded).
    void CatchUpWithSharedStore();
    void PollSharedSyncState();
    [[nodiscard]] std::filesystem::path ResolveRiffLibraryPath() const;
    [[nodiscard]] nlohmann::json LoadRiffLibraryIndex() const;
    bool SaveRiffLibraryIndex(const nlohmann::json& payload) const;
    [[nodiscard]] std::string BuildRiffTakeId() const;
    [[nodiscard]] std::string BuildRiffId() const;
    [[nodiscard]] std::string BuildTimestampUtcIso() const;
    [[nodiscard]] std::optional<nlohmann::json> FindRiffTakeById(const std::string& takeId) const;
    /// Hands `left` and `right` (each the longest take allowed) to the recorder and starts `take`,
    /// counting in and then recording, or listening for the first note when `armed`. False when a
    /// take is already counting in, armed or recording.
    bool BeginRiffRecording(std::shared_ptr<RiffTake> take, std::vector<float> left, std::vector<float> right,
                            bool armed, double samplesPerBar);
    void FinalizeRiffCapture(bool canceled);
    /// Constructs the looper's service and connects it to the riff library: its folder, the
    /// looper-projects index, and a layer exported as a riff arriving as the take to save.
    /// Defined in PluginControllerRiffs.cpp.
    void CreateLooper(const std::function<void(const std::string&)>& sendToUI);
    // Auto Record's side of the riff library, in PluginControllerAutoRecord.cpp.
    void CreateAutoRecord(const std::function<void(const std::string&)>& sendToUI);
    /// Auto Record's audio (`right` empty for a mono input) as a riff take marked from one of its
    /// samples to another.
    [[nodiscard]] std::shared_ptr<RiffTake> MakeAutoRecordTake(std::vector<float> left, std::vector<float> right,
                                                               double sampleRate, std::int64_t markStart,
                                                               std::int64_t markEnd) const;
    /// Everything Auto Record holds as a riff take, with the last performance's marks in it. Null,
    /// with the reason told to the UI, when it holds nothing to keep.
    [[nodiscard]] std::shared_ptr<RiffTake> TakeFromAutoRecord();
    /// Offers that take to the New Riff dialog, as the one waiting to be saved.
    void OfferAutoRecordTake();
    /// Keep and Continue: its last performance straight to the riff library, cut to whole bars. Saved
    /// at once, or by FinishAutoRecordBars() when the last bar line is still to come.
    void SaveAutoRecordToLibrary();
    /// Saves the bars chosen, once they have been played. Each idle tick asks.
    void FinishAutoRecordBars();
    /// `take` was saved or thrown away: if it is Auto Record's, the buffer forgets it.
    void ClearAutoRecordOf(const RiffTake& take);
    /// The user threw away the take waiting to be saved. Only Auto Record's is let go of; any other
    /// waits until the next one replaces it.
    void DiscardAutoRecordTake(const std::string& takeId);
    /// Writes `capture` to the riff library as saveRiffTake's `payload` describes it.
    bool SaveRiffTake(const std::shared_ptr<const RiffTake>& capture, const nlohmann::json& payload);
    /// Message thread: what the take being recorded has done since the last call — started (an
    /// armed take heard its first note), progressed, filled up — sent to the UI. The recorder
    /// publishes it; nothing is sent from the audio thread.
    void PublishRiffCaptureNotices();
    /// Message thread: the recorder's take is over. Its audio becomes the take to trim, preview or
    /// save, and the UI is told it stopped.
    void FinishRecordedRiff();

    /// Atomic: readers see the old file or all of the new one (util::WriteFileAtomic).
    /// Defined in PluginControllerStorage.cpp.
    bool WriteFile(const std::filesystem::path& target, const std::vector<std::uint8_t>& data) const;

    void AppendSessionLog(const std::string& message) const;
    void ProcessAudioLocked(float** inputs, float** outputs, int numSamples);
    /// Under mDSPMutex: applies the queued MIDI to the automation slots.
    void DrainQueuedMidiLocked();
    /// Message thread, never with mDSPMutex held: each loads a preset or rewrites the setlist.
    /// Automation, which applies under the lock, parks these (see DrainControlSurfaceRequests).
    /// Returns whether the slot held a preset, and so the cursor moved to it.
    bool ApplySetlistPresetByIndexDirect(int index);
    void SetlistBankChangeDirect(int delta);
    void SelectSetlistBankDirect(int bankNumber);
    void SelectSceneByIndexDirect(int index);
    void StepPresetDirect(int delta);

    // ── State ──────────────────────────────────────────────────────
    IPluginHost& mHost;

    // DSP engine
    MultiPresetMixer mPresetMixer;
    mutable std::mutex mDSPMutex;

    /**
     * Every app-owned document — settings, presets, resource metadata, blends,
     * layouts — lives here. Content files (.nam/.wav/.wasm) stay on disk and the
     * store holds only their paths and metadata.
     *
     * Mutable so const accessors can read: sqlite needs a non-const handle even
     * for a SELECT, and the store serializes itself internally.
     */
    mutable storage::JsonStore mStore;
    /// Guards the lazy open. Store() is reached from the message thread and from
    /// background workers (folder scans), so this has to be a real
    /// once-primitive rather than a bool — and a failed open must not be retried
    /// on every subsequent access.
    mutable std::once_flag mStoreOpenOnce;

    mutable storage::LocalResourceIndex mLocalIndex;
    mutable std::once_flag mLocalIndexOpenOnce;

    // Resources and libraries
    ResourceLibrary mResourceLibrary;
    nlohmann::json mBlendLibrary = nlohmann::json::array();
    CustomEffectLibrary mCustomEffectLibrary;
    /// The ids of the blends in mBlendLibrary that are served from mFactoryArchiveBlends and
    /// mPresetArchiveSessionBlends. Neither kind is stored; see MergeTransientBlends().
    std::unordered_set<std::string> mFactoryArchiveBlendIds;
    std::unordered_set<std::string> mPresetArchiveSessionBlendIds;
    nlohmann::json mFactoryArchiveBlends = nlohmann::json::array();
    nlohmann::json mPresetArchiveSessionBlends = nlohmann::json::array();
    /// Effect presets the factory archives ship, by canonical effect type, their models, IRs
    /// and blends already on the archive-scoped ids. Read-only, never stored; rebuilt by
    /// LoadFactoryPresetArchives().
    nlohmann::json mFactoryArchiveEffectPresets = nlohmann::json::object();
    std::unordered_set<std::string> mFactoryArchivePresetIds;
    std::unordered_set<std::string> mTrackedFactoryArchivePresetIds;
    std::unordered_map<std::string, std::string> mFactoryArchivePresetAliases;
    CompositeEffectLibrary mCompositeLibrary;
    std::optional<Preset> mPresetBeforeCompositeEdit;
    std::string mPresetIdBeforeCompositeEdit;
    std::string mSceneIdBeforeCompositeEdit;
    /// ResolveLayoutImageFile's cache: id → file, built on first use after an invalidation.
    std::mutex mLayoutImageIndexMutex;
    std::optional<std::map<std::string, std::filesystem::path>> mLayoutImageIndex;
    FileSystem mFileSystem;
    ModelHasher mHasher;

    // Paths
    std::filesystem::path mResourceRoot;
    std::filesystem::path mUserPresetsPath;
    std::map<std::string, Preset> mFactoryArchivePresets;

    struct PresetArchiveSessionState
    {
        std::string archiveKey;
        std::string archiveName;
        std::filesystem::path rootPath;
        std::filesystem::path presetDir;
        std::size_t presetCount = 0;
        // The session's preset-folders document, which stands in for the user's while the session
        // lasts. The document store does not move for a session, so writing this there replaced
        // the user's folders for good.
        nlohmann::json folders = nlohmann::json::object();
    };

    std::optional<PresetArchiveSessionState> mPresetArchiveSession;

    // Cached index of what is stored that references each library resource: presets (user >
    // factory > archive), then effect presets. Maps "resourceType:resourceId" -> all deduplicated
    // stored uses. Only the usage query / library broadcast reads it; everything in memory is live.
    mutable std::unordered_map<std::string, std::vector<ResourceUse>> mResourceUsageDiskIndex;
    mutable bool mResourceUsageDiskIndexValid{false};

    // Active preset state
    std::optional<Preset> mActivePreset;
    std::string mActivePresetJson;
    std::string mActivePresetId;
    std::string mActiveSceneId;

    // Unsaved changes (UpdateActivePresetDirty) and the output mute (setOutputMuted). The baseline
    // is the preset as loaded or saved: kept as a Preset so automation's changes can be folded
    // into it too (FoldAutomationNodeChanges), and as the comparison form the check compares,
    // re-serialised at the next check once a fold has made it stale.
    std::optional<Preset> mActivePresetBaselinePreset;
    std::string mActivePresetBaseline;
    std::string mActivePresetBaselineId;
    bool mActivePresetBaselineStale = false;
    double mNextDirtyCheckSeconds = 0.0;
    bool mActivePresetDirty = false;
    bool mOutputMuted = false;

    /// A Multi-Rig rig's baseline while another rig has the focus, so its unsaved edits are still
    /// known then and when it is focused again. FocusMixerPreset() puts it away and takes it back;
    /// a rig never focused has none, as nothing has edited it.
    struct UnfocusedRigBaseline
    {
        std::optional<Preset> preset;
        std::string comparisonForm;
        bool stale = false;
        bool dirty = false;
    };

    std::map<std::string, UnfocusedRigBaseline> mUnfocusedRigBaselines;

    // Per-slot preset JSON cache, kept in sync with MultiPresetMixer instances.
    // Used by BroadcastState to send full graph data to the UI for each mixer slot.
    std::map<std::string, std::string> mMixerPresetJsonCache;

    // Deferred broadcast. mPendingStateBroadcast means "a full broadcast is pending" — a
    // full request always wins over a preset-only one queued in the same idle window.
    bool mPendingStateBroadcast = true;
    bool mPendingPresetStateBroadcast = false;
    /// The effects each stomp switched off, by "scene/stomp", for the preset named here.
    std::string mStompMemoryPresetId;
    std::map<std::string, std::vector<std::string>> mStompMemory;

    struct StompType
    {
        int stomp = -1;
        bool isNeuralFx = false; ///< goes by its type, whatever category its node names
    };

    /// What StompOf found for each effect type, until the registry's types change.
    std::map<std::string, StompType> mStompOfType;
    std::uint64_t mStompOfTypeGeneration = 0;

    // Whether the editor UI is on screen. Set from the UI's "uiVisibility" message; gates
    // the periodic telemetry feeds, which exist only to drive visible meters.

    // App settings
    nlohmann::json mAppSettings = nlohmann::json::object();
    /**
     * The settings this instance is *not* responsible for publishing — normally what
     * the store held the last time this instance loaded or saved them.
     *
     * SaveAppSettings() diffs against this instead of rewriting every key, so a
     * setting another instance changed since our last load is left alone rather
     * than overwritten with our stale copy. Mutable because SaveAppSettings() is
     * const.
     *
     * Values restored from host state are folded in here too (see
     * AdoptAppSettingsAsBaseline): they are the DAW project's, so this instance must
     * not push them to the shared store, and the cleanest way to say that is to
     * record them as already-published.
     */
    mutable nlohmann::json mAppSettingsBaseline = nlohmann::json::object();

    /**
     * The settings as the store held them when this instance last read or wrote them.
     *
     * Not the baseline: a host-state restore folds the project's values into that, so it
     * no longer says what the store held. A shared reload compares the store with this to
     * tell a setting changed elsewhere, which it takes, from one only this instance holds
     * differently, which it keeps (MergeAppSettingsChangedInStore).
     */
    mutable nlohmann::json mStoreAppSettingsSnapshot = nlohmann::json::object();

    /// True while DeserializeState() is restoring host state, during which
    /// SaveAppSettings() and NotifyHostStateChanged() are no-ops. Set only by its scope guard.
    bool mRestoringHostState = false;

    /**
     * A DAW instance's start-up preset, chosen by Initialize() but not built yet. The project
     * restore that usually follows at once replaces it, so building it there (models, IRs,
     * hosted plugins) was work thrown away; plugin scanners never play it at all. While
     * mDeferStartupBuild is set (in Initialize() only) ApplyPreset() makes the preset the
     * working copy and parks it here, and BuildDeferredStartupPreset() builds it: from a task
     * Initialize() posts, from Prepare() for a host that never runs that task, or at the end of
     * a restore that left nothing playing. Not from Prepare() otherwise: REAPER prepares a
     * plugin before restoring the project into it. A restore that brings its own preset or slots supersedes it. Until
     * then the mixer has no slot, and SnapshotActivePresetConfigs() reports the one it will
     * have, so a state saved in between restores the same. Message thread only.
     */
    std::optional<Preset> mDeferredStartupPreset;
    bool mDeferStartupBuild = false;
    bool mBuildingDeferredStartupPreset = false; // the build tells the host nothing: the state was already the preset

    /// The user presets' list fields, read again only for presets written since the last list.
    PresetSummaryCache mPresetSummaryCache;

    /**
     * The user's NAM quality tier, owned by *this* plugin instance.
     *
     * Persisted in host state (SerializeState) rather than app.json when running as a
     * plugin, so two instances in one DAW project can sit at different tiers. app.json
     * only seeds a brand-new instance. In standalone it stays app.json-backed.
     *
     * This always holds what the user chose, and it is what the DSP runs at, offline too.
     */
    NamQualityConfig mNamQuality;

    /// Set once a plugin instance holds its own mono-output makeup: seeded from the shared
    /// setting when it is new, or restored from its project (absent there means off, the level
    /// every project saved before the setting existed was made with). Not used in standalone.
    bool mMonoOutputUnityOwned = false;
    // The engine this instance's NAM models were last built on (nammodelcache::IsFusedEngineEnabled).
    // Per instance: the engine is process-wide, so in a DAW the first instance to apply a change
    // flips it for all, and each other instance still has to rebuild its own models.
    bool mNamEngineFused = true;
    // Whether Custom Effects could load when this instance's slots were last built
    // (WasmEffect::IsHostingEnabled). Per instance for the same reason as mNamEngineFused.
    bool mCustomEffectsHosting = false;

    /// True while the host renders offline (bounce/freeze/export). Set from any thread, read by
    /// the audio thread — see SetOfflineRendering().
    std::atomic<bool> mOfflineRendering{false};

    nlohmann::json mUiSettings = nlohmann::json::object();
    nlohmann::json mUiViewState = nlohmann::json::object();

    /// Size of this instance's editor window — see GetEditorWindowSize(). Written by the
    /// editor as the user drags it, read back when the editor is next created.
    EditorWindowSize mEditorWindowSize;
    /// The size the editor has most recently reported, not yet accepted as the remembered
    /// one. OnIdle promotes it once it has survived a tick without changing; a size that
    /// only existed while the window was being torn down never gets that far, because the
    /// editor stops driving OnIdle when it is destroyed. See SetEditorWindowSize().
    std::optional<EditorWindowSize> mPendingEditorWindowSize;
    bool mEditorWindowSizeChangedSinceIdle = false;
    bool mUserInputCalibrationTrainingActive = false;
    /// When the training status was last sent; it goes at ~15 Hz while training runs.
    std::chrono::steady_clock::time_point mInputLevellingLastSent{};
    /// The interface calibration level injected into NAM nodes; empty while NAM auto input
    /// calibration is switched off. See InjectNamInterfaceCalibration().
    std::optional<double> mNamInterfaceCalibrationLevelDbu;

    // Metronome facade. The click engine itself is MetronomeService; these
    // stay on the controller because their callers are spread across the
    // riff, demo and broadcast paths, and because ActivateRiffGuidance is
    // where a RiffCaptureConfig is translated into the service's own terms.
    [[nodiscard]] double GetEffectiveTempoBpm() const;
    void ActivateRiffGuidance(const RiffCaptureConfig& config, bool forPreview);
    void DeactivateRiffGuidance(bool previewOnly = false);

    // UI messages a service answers itself (the Practice Tool's, for one), registered by the
    // service as it is constructed. MessageDispatcher tries these before its own routes, so a
    // feature owned outright by a service needs no Handle* forwarding method here.
    MessageHandlerRegistry mMessageHandlers;

    std::unique_ptr<ControlSurfaceQueue> mControlSurface;
    std::unique_ptr<ControllerDisplayFeed> mControllerDisplay;
    std::unique_ptr<SetlistMidiOut> mSetlistMidiOut;
    std::unique_ptr<MetronomeService> mMetronome;
    std::unique_ptr<SignalTestService> mSignalTest;
    /// Answers "listResourceFolder" itself. Shut down explicitly in the destructor, ahead of
    /// the members its detached workers publish through.
    std::unique_ptr<ResourceFolderScanner> mResourceFolderScanner;
    /// Standalone-only background indexer for Local Folders (`local-index.db`).
    std::unique_ptr<LocalFolderIndexer> mLocalFolderIndexer;
    /// Answers "getResourceThumbnails" and "saveResourceThumbnail": the browser's tone pictures.
    std::unique_ptr<ResourceThumbnailService> mResourceThumbnails;
    /// Answers "browseUiBackgroundImage" and "clearUiBackgroundImage": the play page's own picture.
    std::unique_ptr<UiBackgroundService> mUiBackground;
    /// Answers "measurePresetLevel" itself, rendering on a worker of its own. Shut down
    /// explicitly in the destructor, ahead of the resource library its graphs read.
    std::unique_ptr<PresetLevelMeter> mPresetLevelMeter;
    std::unique_ptr<TelemetryPublisher> mTelemetry;
    std::unique_ptr<TunerService> mTuner;
    /// Answers "gateLearn" itself: the noise gate learning the noise floor.
    std::unique_ptr<GateLearnService> mGateLearn;
    std::unique_ptr<DemoPreviewService> mDemoPreview;
    std::unique_ptr<PracticeToolService> mPracticeTool;
    /// The looper's message-thread half (LooperService.h): answers the looper messages itself.
    std::unique_ptr<LooperService> mLooper;
    std::unique_ptr<AutoRecordService> mAutoRecord;
    std::unique_ptr<Tone3000OAuthService> mTone3000OAuth;
    void InitUiBackendServices();
    /// Runs `fn` on the message thread, unless this is gone by then. An exception it lets out is logged.
    void PostToMainThread(std::function<void()> fn);
    std::unique_ptr<RemoteContentService> mRemoteContent;
    std::unique_ptr<UiBackendService> mUiBackend;
    std::unique_ptr<UiBackendBlendLayoutService> mUiBackendBlendLayout;
    std::unique_ptr<ToneSharingBackendService> mToneSharingBackend;
    std::unique_ptr<RemoteDiscoveryBackendService> mRemoteDiscoveryBackend;
    std::unique_ptr<HostStateRelay> mHostStateRelay;
    /// Idle-tick divider for the practice tool's transport updates.
    int mPracticeToolUpdateCounter = 0;

    mutable std::mutex mRiffLibraryMutex;
    nlohmann::json mRiffLibraryIndex = nlohmann::json::object();
    /// The finished take waiting to be trimmed, previewed or saved (RiffTake.h). Swapped under
    /// mDSPMutex, as it always has been, and replaced whole, never edited.
    std::shared_ptr<RiffTake> mRiffCapture;
    /// Riff capture's recorder, the looper's own (RiffRecorder.h). Started, closed and released
    /// holding mDSPMutex; processed by the audio thread under it.
    std::unique_ptr<RiffRecorder> mRiffRecorder;
    /// Message thread: the take mRiffRecorder is recording — its id and settings, no audio yet —
    /// and what PublishRiffCaptureNotices() has told the UI about it.
    std::shared_ptr<RiffTake> mRiffRecordingTake;
    bool mRiffRecordingArmed = false;
    bool mRiffStartedSent = false;
    std::int64_t mRiffProgressSent = 0;

    // Resource preview state (for temp loading from Tone3000)
    struct PreviewState
    {
        bool active = false;
        std::string nodeId;
        int resourceIndex = 0;
        std::string resourceType;
        std::filesystem::path tempFilePath;
        std::optional<ResourceRef> originalResourceRef;
        /// How to import the file if the preview is kept: the importRemoteResource fields
        /// (resourceId, name, provider, subfolder, fileName, metadata, ...). Null when the UI
        /// sent none, and the preview is then never kept.
        nlohmann::json keepAs;
    };

    PreviewState mPreviewState;
    std::uint64_t mPreviewFetchGeneration = 0;
    std::shared_ptr<net::CancelToken> mPreviewFetchCancel;

    /// The folder holding the files the previewed shared tone plays (HandlePreviewPresetRequest),
    /// kept until the next preview replaces it. Empty when nothing was staged.
    std::filesystem::path mTonePreviewDir;

    // UI state
    bool mUIReady = false;
    /// The input the page was last told has a signal while another one is selected, or -1.
    int mReportedOtherInput = -1;
    /// The ResourceLibrary revision the page last received, or none since it loaded.
    std::optional<std::uint64_t> mResourceLibraryRevisionSent;
    mutable std::uint64_t mSharedSyncVersionSeen = 0;
    mutable bool mSharedSyncVersionSeenInitialized = false;
    std::uint64_t mSharedSyncVersionHandled = 0;
    /// The shared-sync version this instance's copies of the shared sources reflect: read
    /// before Initialize() or a reload loads them, and moved on by this instance's own write
    /// only when nothing was written in between. Unlike mSharedSyncVersionSeen it never moves
    /// without a load, so an editor opened after changes it missed knows to catch up.
    mutable std::uint64_t mSharedSyncVersionLoaded = 0;
    std::chrono::steady_clock::time_point mNextSharedSyncPollAt{};

    // Automation
    AutomationSlotTable mAutomationSlots;
    /// The slot waiting for a key to map (armKeyLearn), or empty. Message thread only.
    std::string mKeyLearnSlotId;
    /// automation.json as this instance last read or wrote it. A DAW project restores its own
    /// slots, so a shared reload replaces them only when the store's have changed since.
    mutable nlohmann::json mStoreAutomationSnapshot = nlohmann::json::object();
    /// The scene index last stored as the Scene parameter's value (SyncAutomationSceneValue), or
    /// -1 when the slots have been replaced since. Message thread only.
    int mAutomationSceneIndexStored = -1;
    /// The tuner active state last stored as the Tuner parameter's value (SyncAutomationTunerValue).
    bool mAutomationTunerActiveStored = false;
    /// A bit for each stomp in the chain playing with an effect on, which a toggle reads on the
    /// audio thread. Kept up to date only while a slot drives a stomp (SyncAutomationStomps).
    std::atomic<std::uint32_t> mStompsOn{0};
    /// The bits last stored as the slots' values, or none when the slots have changed since.
    /// Message thread only.
    std::optional<std::uint32_t> mStompsStored;
    /// Written on the message thread; a host reads it as its current program on any thread.
    std::atomic<int> mSetlistCursorIndex{0};
    int mSetlistBankSize = 8;
};
} // namespace guitarfx
