/**
 * PluginController.cpp — Framework-agnostic plugin orchestration.
 *
 * Shared business logic that was previously duplicated across host-framework
 * plugin entry points. Every host operation goes through the IPluginHost
 * interface, so nothing here knows which framework it is running under.
 *
 * This file holds the parts that belong to no single feature: construction and
 * lifecycle, the audio callback, the idle loop, and the handful of request
 * handlers too small to be an area of their own. The rest of the class
 * is defined alongside the feature it serves, in core/src/controller/
 * PluginController*.cpp — see docs/agent-quickstart.md for the map. Free
 * functions shared between those files live in core/src/controller/internal/,
 * in namespace guitarfx::controller_detail.
 */
#include "PluginController.h"
#include "MessageDispatcher.h"
#include "config/AppConfig.generated.h"
#include "controller/AutoRecordService.h"
#include "controller/ControlSurfaceQueue.h"
#include "controller/ControllerDisplayFeed.h"
#include "controller/DemoPreviewService.h"
#include "controller/HostStateRelay.h"
#include "controller/MetronomeService.h"
#include "controller/LocalFolderIndexer.h"
#include "controller/PresetLevelMeter.h"
#include "controller/ResourceFolderScanner.h"
#include "controller/ResourceThumbnailService.h"
#include "controller/UiBackgroundService.h"
#include "controller/ScaleGuideMessages.h"
#include "controller/SignalTestService.h"
#include "controller/TelemetryPublisher.h"
#include "controller/TunerService.h"
#include "controller/GateLearnService.h"
#include "controller/LooperService.h"
#include "controller/PracticeTabMessages.h"
#include "controller/PracticeToolService.h"
#include "controller/RiffRecorder.h"
#include "controller/Tone3000OAuthService.h"
#include "controller/RemoteContentService.h"
#include "controller/RemoteDiscoveryBackendService.h"
#include "controller/ToneSharingBackendService.h"
#include "controller/UiBackendBlendLayout.h"
#include "controller/UiBackendService.h"
#include "controller/internal/ControllerUtils.h"
#include "controller/internal/RemoteResourceRefs.h"
#include "controller/internal/SettingsKeys.h"
#include "dsp/EffectRegistry.h"
#include "dsp/NamModelCache.h"
#include "dsp/effects/BuiltinEffects.h"
#include "util/PathEncoding.h"

#include <utility>

#include "GuitarFXConfig.h"
#include "i18n/Strings.h"

using namespace guitarfx::controller_detail;

namespace guitarfx
{
// ════════════════════════════════════════════════════════════════════
// Construction / Lifecycle
// ════════════════════════════════════════════════════════════════════

PluginController::PluginController(IPluginHost& host) : mHost(host)
{
    RegisterAllEffects();

    // In a DAW another instance may already have switched the process-wide engine; this one's
    // models will be built on whatever it is now.
    mNamEngineFused = nammodelcache::IsFusedEngineEnabled();
#if defined(GUITARFX_ENABLE_WASM_EFFECTS)
    mCustomEffectsHosting = WasmEffect::IsHostingEnabled();
#endif

    // Every service publishes through these two. `this` outlives them all.
    const auto sendToUI = [this](const std::string& json) { SendMessageToUI(json); };
    const auto onError = [this](const std::string& msg, const std::string& detail) { ReportErrorToUI(msg, detail); };

    mControlSurface = std::make_unique<ControlSurfaceQueue>(sendToUI);
    mControllerDisplay = std::make_unique<ControllerDisplayFeed>();
    mSetlistMidiOut = std::make_unique<SetlistMidiOut>();
    mMetronome = std::make_unique<MetronomeService>(mHost, mAppSettings, mResourceRoot, sendToUI);
    mTelemetry = std::make_unique<TelemetryPublisher>(mHost, mPresetMixer, sendToUI);
    mSignalTest = std::make_unique<SignalTestService>(sendToUI);
    mResourceFolderScanner = std::make_unique<ResourceFolderScanner>(sendToUI, mResourceLibrary, &mLocalIndex);
    mResourceFolderScanner->RegisterMessageHandlers(mMessageHandlers);
    mLocalFolderIndexer = std::make_unique<LocalFolderIndexer>(
        sendToUI, mLocalIndex, mHost.IsStandalone(),
        [this]() -> std::vector<IndexedFolderRoot> {
            if (!mAppSettings.is_object())
            {
                return {};
            }

            const auto it = mAppSettings.find(settings::kResourcesFolderBrowserRoots);

            if (it == mAppSettings.end())
            {
                return {};
            }

            return LocalFolderIndexer::ParseRootsFromSetting(*it);
        },
        [this](const storage::LocalIndexPruneResult& pruned) {
            mHost.RunOnMainThread([this, alive = std::weak_ptr<const bool>(mAliveForPostedTasks), pruned]() {
                if (alive.expired())
                {
                    return;
                }

                HealReferencesFromLocalIndex(pruned);
                SendLocalIndexStatusToUI();
            });
        },
        [this]() { SendLocalIndexStatusToUI(); });
    mLocalFolderIndexer->RegisterMessageHandlers(mMessageHandlers);
    mResourceThumbnails = std::make_unique<ResourceThumbnailService>(sendToUI, mResourceLibrary);
    mResourceThumbnails->RegisterMessageHandlers(mMessageHandlers);
    mUiBackground = std::make_unique<UiBackgroundService>(mHost, sendToUI, onError);
    mUiBackground->RegisterMessageHandlers(mMessageHandlers);
    mPresetLevelMeter = std::make_unique<PresetLevelMeter>(
        mHost, sendToUI, [this](const nlohmann::json& payload, nlohmann::json& failure) {
            return BuildPresetLevelJob(payload, failure);
        });
    mPresetLevelMeter->RegisterMessageHandlers(mMessageHandlers);
    mTuner = std::make_unique<TunerService>(sendToUI, mPresetMixer, mDSPMutex);
    mTuner->RegisterMessageHandlers(mMessageHandlers);
    RegisterScaleGuideMessages(
        mMessageHandlers, sendToUI,
        {[this] { return mHost.GetSampleRate(); }, [this] { return GetEffectiveTempoBpm(); },
         [this] { return mMetronome->BarSeconds(); },
         [this](std::vector<float> samples, double sampleRate, bool announce, bool onBar, float gain) {
             // Exclude synthetic Scale Guide playback from the tuner / LISTEN so LISTEN only hears
             // the user's own guitar input.
             return mDemoPreview->StartPreviewFromSamples(std::move(samples), sampleRate, "scale-guide", "Scale Guide",
                                                          announce, onBar ? &mMetronome->Clock() : nullptr, gain, true);
         },
         [this](float gain) {
             if (mDemoPreview)
             {
                 mDemoPreview->SetPlaybackGain(gain);
             }
         },
         [this] { HandleStopDemoRequest(); }});
    mGateLearn = std::make_unique<GateLearnService>(sendToUI, mPresetMixer, mDSPMutex, [this]() {
        return mActivePresetId.empty() ? std::string("p1") : mActivePresetId;
    });
    mGateLearn->RegisterMessageHandlers(mMessageHandlers);
    mDemoPreview = std::make_unique<DemoPreviewService>(mHost, mPresetMixer, mDSPMutex, mSignalTest->ActiveFlag(),
                                                        onError, sendToUI);
    mPracticeTool = std::make_unique<PracticeToolService>(mHost, mDSPMutex, onError, sendToUI);
    mPracticeTool->SetMetronomeSyncCallback([this](double bpm, int timeSigNum, int timeSigDen) {
        if (mMetronome && mMetronome->ApplySmartSyncTempo(bpm, timeSigNum, timeSigDen))
        {
            mPendingStateBroadcast = true;
        }
    });
    mRiffRecorder = std::make_unique<RiffRecorder>();
    CreateLooper(sendToUI);
    CreateAutoRecord(sendToUI);
    mPracticeTool->RegisterMessageHandlers(mMessageHandlers);
    RegisterPracticeTabMessages(mMessageHandlers,
                                {[this](std::function<void(const BrowseFileResult&)> done) {
                                     mHost.BrowseFileAsync(BrowseFileType::TablatureFile, Tr("engine.openTablature"),
                                                           std::move(done));
                                 },
                                 [this]() -> storage::JsonStore& { return Store(); }, sendToUI, onError});
    mTone3000OAuth = std::make_unique<Tone3000OAuthService>(
        Tone3000OAuthService::Callbacks{
            [this](std::function<void()> fn) {
                std::weak_ptr<const bool> alive = mAliveForPostedTasks;
                mHost.RunOnMainThread([alive = std::move(alive), fn = std::move(fn)]() mutable {
                    if (!alive.expired() && fn)
                    {
                        fn();
                    }
                });
            },
            sendToUI,
            [this](const std::string& line) { AppendSessionLog(line); },
            [this](const std::string& key) -> std::optional<nlohmann::json> {
                if (mAppSettings.is_object() && mAppSettings.contains(key))
                {
                    return mAppSettings[key];
                }

                return std::nullopt;
            },
            [this](const net::Tone3000OAuthTokens& tokens, const std::string& username) {
                if (!mAppSettings.is_object())
                {
                    mAppSettings = nlohmann::json::object();
                }

                mAppSettings[controller_detail::kTone3000OAuthAccessTokenSettingKey] = tokens.accessToken;

                if (!tokens.refreshToken.empty())
                {
                    mAppSettings[controller_detail::kTone3000OAuthRefreshTokenSettingKey] = tokens.refreshToken;
                }

                mAppSettings[controller_detail::kTone3000OAuthExpiresAtSettingKey] = tokens.expiresAtMs;

                if (!username.empty())
                {
                    mAppSettings[controller_detail::kTone3000OAuthUsernameSettingKey] = username;
                }

                SaveAppSettings();
                nlohmann::json syncMsg = {{"type", "sharedSyncState"}, {"appSettings", mAppSettings}};
                SendMessageToUI(syncMsg.dump());
            },
            [this]() {
                if (mAppSettings.is_object())
                {
                    mAppSettings.erase(controller_detail::kTone3000OAuthAccessTokenSettingKey);
                    mAppSettings.erase(controller_detail::kTone3000OAuthRefreshTokenSettingKey);
                    mAppSettings.erase(controller_detail::kTone3000OAuthExpiresAtSettingKey);
                    mAppSettings.erase(controller_detail::kTone3000OAuthUsernameSettingKey);
                    SaveAppSettings();
                    nlohmann::json syncMsg = {{"type", "sharedSyncState"}, {"appSettings", mAppSettings}};
                    SendMessageToUI(syncMsg.dump());
                }
            },
        },
        mHost.MakeHttpTransport());
    mTone3000OAuth->RegisterMessageHandlers(mMessageHandlers);
    mRemoteContent = std::make_unique<RemoteContentService>(
        RemoteContentService::Callbacks{
            [this](std::function<void()> fn) {
                std::weak_ptr<const bool> alive = mAliveForPostedTasks;
                mHost.RunOnMainThread([alive = std::move(alive), fn = std::move(fn)]() mutable {
                    if (!alive.expired() && fn)
                    {
                        fn();
                    }
                });
            },
            sendToUI,
            [this](const std::string& key) -> std::optional<nlohmann::json> {
                if (!mAppSettings.is_object())
                {
                    return std::nullopt;
                }

                const auto it = mAppSettings.find(key);

                if (it == mAppSettings.end())
                {
                    return std::nullopt;
                }

                return *it;
            },
            [this](const std::string& key, const nlohmann::json& value) {
                if (!mAppSettings.is_object())
                {
                    mAppSettings = nlohmann::json::object();
                }

                if (value.is_null())
                {
                    mAppSettings.erase(key);
                }
                else
                {
                    mAppSettings[key] = value;
                }

                SaveAppSettings();
                SendMessageToUI(nlohmann::json{{"type", "sharedSyncState"}, {"appSettings", mAppSettings}}.dump());
            },
            [this](const nlohmann::json& payload) { HandlePreviewPresetArchiveRequest(payload); },
            [this](const nlohmann::json& payload) { HandleInstallPresetArchivesRequest(payload); },
            []() -> std::string { return GUITARFX_APP_VERSION; },
            []() -> std::string {
#if defined(_WIN32)
                return "Windows";
#elif defined(__APPLE__)
                return "macOS";
#elif defined(__linux__)
                return "Linux";
#else
                return "Unknown";
#endif
            },
            []() -> std::string {
#if defined(_M_ARM64EC)
                return "arm64";
#elif defined(__x86_64__) || defined(_M_X64)
                return "x64";
#elif defined(__i386__) || defined(_M_IX86)
                return "x86";
#elif defined(__aarch64__) || defined(_M_ARM64)
                return "arm64";
#else
                return "Unknown";
#endif
            },
            [this]() -> bool { return mHost.IsStandalone(); },
            [this](const nlohmann::json& reference) {
                return !FindRemoteResource(mResourceLibrary, reference).empty();
            },
            [this](const nlohmann::json& payload) { HandleImportRemoteResourceRequest(payload); },
        },
        mHost.MakeHttpTransport());
    mRemoteContent->RegisterMessageHandlers(mMessageHandlers);
    InitUiBackendServices();
    mHostStateRelay = std::make_unique<HostStateRelay>(mHost);
}

PluginController::~PluginController()
{
    // Tasks this posted to the message thread that have not run yet find it gone.
    mAliveForPostedTasks.reset();

    // An instance unloaded mid-bounce no longer counts as rendering offline.
    SetOfflineRendering(false);

    // Before anything else goes: a restore or program change the host stopped waiting for can
    // still be queued for the message thread, or running there.
    mHostStateRelay->Shutdown();

    // Release retired hosted processors while their callbacks' controller services still exist.
    mPresetMixer.CollectRetiredMainThread();

    if (mPresetArchiveSession)
    {
        std::error_code ec;
        std::filesystem::remove_all(mPresetArchiveSession->rootPath, ec);
    }

    // Supersede any in-flight folder scans and wait for their detached workers here,
    // rather than leaving it to the scanner's own destructor: the workers publish through
    // SendMessageToUI, so they must stop while the members it reaches into are still
    // alive, not part-way through member teardown.
    mResourceFolderScanner->Shutdown();

    if (mLocalFolderIndexer)
    {
        mLocalFolderIndexer->Shutdown();
    }

    // Likewise the level meter's worker, whose graphs read the resource library.
    mPresetLevelMeter->Shutdown();

    // Stop the looper worker before the riff library mutex/index declared after mLooper tear down.
    if (mLooper)
    {
        mLooper->Shutdown();
    }

    if (mTone3000OAuth)
    {
        mTone3000OAuth->Shutdown();
    }

    if (mRemoteContent)
    {
        mRemoteContent->Shutdown();
    }

    // Close after the workers are done, since they can still write through it.
    // This checkpoints the WAL so the -wal file does not grow across sessions.
    // Deliberately not Store(): a controller torn down without ever touching
    // storage should not open a database just to close it again.
    mLocalIndex.Close();
    mStore.Close();
}

void PluginController::ScheduleLocalFolderIndexFromSettings()
{
    if (!mHost.IsStandalone() || !mLocalFolderIndexer)
    {
        return;
    }

    if (!mAppSettings.is_object())
    {
        return;
    }

    const auto it = mAppSettings.find(settings::kResourcesFolderBrowserRoots);

    if (it == mAppSettings.end() || !it->is_array())
    {
        return;
    }

    auto roots = LocalFolderIndexer::ParseRootsFromSetting(*it);

    if (!roots.empty() || LocalIndex().GetStats().totalEntries > 0)
    {
        (void)LocalIndex();
        mLocalFolderIndexer->RequestIndexRoots(std::move(roots));
    }
}

void PluginController::ApplyActiveIndexingSettingFromAppSettings()
{
    if (!mHost.IsStandalone() || !mLocalFolderIndexer)
    {
        return;
    }

    bool enabled = kActiveIndexingDefault;
    std::vector<IndexedFolderRoot> roots;

    if (mAppSettings.is_object())
    {
        if (const auto it = mAppSettings.find(kActiveIndexingSettingKey); it != mAppSettings.end() && it->is_boolean())
        {
            enabled = it->get<bool>();
        }

        if (const auto it = mAppSettings.find(kLocalFolderRootsSettingKey); enabled && it != mAppSettings.end())
        {
            roots = LocalFolderIndexer::ParseRootsFromSetting(*it);
        }
    }

    if (!roots.empty())
    {
        // Opened here: the worker skips its pass while the index is closed.
        (void)LocalIndex();
    }

    mLocalFolderIndexer->SetActiveRefresh(enabled, std::move(roots));
}

void PluginController::Initialize()
{
    mResourceRoot = mHost.GetUserDataPath();
    mUserPresetsPath = mFileSystem.ResolvePresetDirectory() / "user";

    AppendSessionLog("Initializing. Resource root: " + util::PathToUtf8(mResourceRoot));

    // Ensure essential directories exist on first launch
    const auto settingsRoot = mFileSystem.ResolveSettingsDirectory();

    for (const auto& dir : {mResourceRoot, settingsRoot, mUserPresetsPath, settingsRoot / "resources"})
    {
        if (!mFileSystem.EnsureDirectory(dir))
        {
            AppendSessionLog("Could not create the folder " + util::PathToUtf8(dir));
        }
    }

    // The document store, settings and imports all live under here. A folder that exists but
    // refuses writes (one left owned by another account, say) otherwise fails quietly, one
    // save at a time.
    if (const auto problem = mFileSystem.CheckWritable(settingsRoot))
    {
        AppendSessionLog("The data folder " + util::PathToUtf8(settingsRoot) + " is not writable: " + *problem +
                         ". Presets, settings and imports will not be saved until its permissions are fixed.");
    }

    // Eagerly, so the migration log lands at startup rather than on first use.
    // Goes through Store() so the once-flag is consumed here and a later access
    // does not try to open again.
    (void)Store();
    (void)LocalIndex();

    mPresetMixer.SetResourceLibrary(&mResourceLibrary);

    // When hosted in a DAW the host controls the input configuration; disable
    // app-side mono folding/channel selection so the input is used as provided.
    mPresetMixer.SetHostControlledInput(!mHost.IsStandalone());

    // Before anything shared is loaded, so a write by another instance while this runs is
    // still newer than what gets loaded (see CatchUpWithSharedStore).
    mSharedSyncVersionLoaded = ReadSharedSyncVersion();

    LoadAppSettings();

    // Once for the process: a second plugin instance must not change the first one's language.
    static std::once_flag languageChosen;
    std::call_once(languageChosen, [this] {
        const auto it = mAppSettings.find(settings::kUiLanguage);
        SetLanguage(it != mAppSettings.end() && it->is_string() ? it->get<std::string>()
                                                                : settings::kUiLanguageDefault);
    });

    if (ApplySettingsToRuntime(SettingsApplyMode::kApplyAll))
    {
        SaveAppSettings();
    }

    if (!IsPresetArchiveSessionActive())
    {
        LoadResourceLibraries();
    }

    if (!IsPresetArchiveSessionActive())
    {
        LoadBlendLibrary();
    }

    LoadCustomEffectLibrary();
    LoadFactoryPresetArchives();
    LoadCompositeLibrary();

    // Standalone-only: kick off a lightweight background incremental index of configured
    // Local Folder roots after libraries are loaded so move-tolerant resolution, duplicates,
    // metadata, and legacy missing-file auto-healing stay current.
    ScheduleLocalFolderIndexFromSettings();
    {
        std::lock_guard<std::mutex> riffLock(mRiffLibraryMutex);
        mRiffLibraryIndex = LoadRiffLibraryIndex();
    }
    // Defer the expensive DSP graph build (NAM models, IRs, hosted plugins) when the host
    // supports it: DAW projects usually replace it straight after, and the standalone app can
    // paint the full signal chain before models finish loading (see mDeferredStartupPreset).
    mDeferStartupBuild = mHost.DeferStartupPresetBuild();
    LoadLastSessionState();

    if (mDeferStartupBuild)
    {
        // Building the start-up preset is what gave the global chain's config its default graphs,
        // and that now waits. A state saved meanwhile has to carry them all the same (a host can
        // save an instance it never ran): a restore fills them in, so a state saved without them
        // came back as a different one, which clap-validator's state tests fail. Nothing is built
        // here, as the mixer is not prepared yet.
        mPresetMixer.PrepareGlobalChainSwap(mPresetMixer.GetGlobalChainConfig());
        std::lock_guard<std::mutex> lock(mDSPMutex);
        mPresetMixer.CommitGlobalChainSwap();
    }

    mDeferStartupBuild = false;

    if (mDeferredStartupPreset)
    {
        mHost.RunOnMainThread([this, alive = std::weak_ptr<const bool>(mAliveForPostedTasks)] {
            if (!alive.expired())
            {
                BuildDeferredStartupPreset();
            }
        });
    }

    ApplyInputModeSettingsFromAppSettings();

    // What was playing when the app started is the unsaved-changes baseline, not a preset
    // just played: as in the web UI before, Recents gets only what is played from here on.
    CaptureActivePresetBaseline();

    // Initialize automation system
    mAutomationSlots.SetMixer(&mPresetMixer);
    mAutomationSlots.SetEffectRegistry(&EffectRegistry::Instance());
    // A setlist step, bank change or scene switch from automation arrives under mDSPMutex (MIDI on
    // the audio thread, a DAW parameter, the UI), and applying it takes that lock, so each is
    // parked for the message thread (see DrainControlSurfaceRequests).
    mAutomationSlots.InitializeRegistry(
        mPresetMixer, [this]() { return static_cast<double>(mSetlistCursorIndex.load(std::memory_order_relaxed)); },
        [this](int idx) { mControlSurface->RequestSetlistPreset(idx); },
        [this](int steps) { mControlSurface->AddSetlistBankDelta(steps); },
        [this](int steps) { mControlSurface->AddSetlistBankDelta(-steps); }, [this]() { return GetSetlistLength(); },
        [this]() { return GetSetlistBankBase(); },
        [this](int bankNumber) { mControlSurface->RequestSetlistBankSelect(bankNumber); },
        [this]() { return GetSetlistBankNumber(); }, [this](int index) { mControlSurface->RequestScene(index); },
        [this]() { return GetActiveSceneIndex(); }, [this](int delta) { mControlSurface->AddPresetDelta(delta); },
        [this](bool enabled) { mControlSurface->RequestTuner(enabled); },
        [this]() { return mTuner && mTuner->IsActive(); }, [this]() { mControlSurface->RequestKeepAutoRecord(); });
    RegisterAutomationStomps();

    // Load automation.json
    const auto automationData = LoadUiStorageJson("automation.json", nlohmann::json::object());
    mStoreAutomationSnapshot = automationData;

    if (!automationData.empty())
    {
        ReplaceAutomationSlots(automationData, nullptr);
    }

    // Load setlist cursor/bankSize from setlists.json, with a first bank for a profile that has none.
    EnsureDefaultSetlist();
    const auto setlistsData = LoadUiStorageJson("setlists.json", nlohmann::json::object());
    mSetlistBankSize = setlistsData.value("bankSize", 8);
    mSetlistCursorIndex = setlistsData.value("cursorIndex", 0);

    mNextSharedSyncPollAt = std::chrono::steady_clock::now();

    // Something to answer a host that asks from another thread before the message thread
    // has built anything (see SerializeState).
    RememberHostStateFromWorkingCopy();
}

void PluginController::Prepare(double sampleRate, int blockSize)
{
    // A host with no loop to run the build task gets the start-up preset now rather than an empty
    // chain. One with a loop waits for the task: REAPER prepares a plugin it is opening a project
    // into before it hands over the project's state, so building here was the work thrown away.
    if (mDeferredStartupPreset && !mHost.RunsPostedTasks() && mHost.IsMessageThread())
    {
        BuildDeferredStartupPreset();
    }

    bool channelCountsChanged = false;

    // A device or bus that now carries two channels can switch dual mono on; its second
    // instances are built here, off the lock.
    if (mPresetMixer.IsDualMono())
    {
        mPresetMixer.StageDualMono();
    }

    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        // Before Prepare(), so the chains it builds are built for the layout they will run in.
        const int inputsBefore = mPresetMixer.GetInputChannelCount();
        const int outputsBefore = mPresetMixer.GetOutputChannelCount();
        const auto channels = mHost.GetAudioChannelCounts();
        mPresetMixer.SetAudioChannelCounts(channels.inputs, channels.outputs);
        channelCountsChanged = mPresetMixer.GetInputChannelCount() != inputsBefore ||
                               mPresetMixer.GetOutputChannelCount() != outputsBefore;
        mPresetMixer.Prepare(sampleRate, blockSize);
        mRiffRecorder->Prepare(sampleRate, blockSize);
        mLooper->Prepare(sampleRate, blockSize);

        if (mPracticeTool)
        {
            mPracticeTool->Prepare(sampleRate, blockSize);
        }

        // A stream that has just started may be feeding a MIDI output the user has only now
        // picked (the standalone restarts its callbacks when the output changes), or a
        // controller that was power-cycled meanwhile. Its display may be blank either way.
        mControllerDisplay->RequestRefresh();

        if (mHost.IsStandalone())
        {
            mMetronome->ResetTransport();
            mMetronome->RefreshClickSamples(sampleRate);
        }
    }

    mAutoRecord->Prepare(sampleRate);

    // Report initial latency to the host (e.g. IR cab partition size may be
    // known only after Prepare sets the sample rate).
    UpdateHostLatency();

    // A different device or bus can change what the input mode can be, so the UI hears it, and a
    // chain that turned stereo builds the right-hand NAM models it now needs. Here rather than
    // waiting for the editor's idle tick: a DAW can change a bus with the editor closed.
    if (channelCountsChanged)
    {
        ApplyDeferredNodeRebuilds();
        SendInputModeToUI();
    }
}

void PluginController::Reset()
{
    std::lock_guard<std::mutex> lock(mDSPMutex);
    mPresetMixer.Reset();
    mMetronome->RequestReset();
}

// ════════════════════════════════════════════════════════════════════
// Audio processing
// ════════════════════════════════════════════════════════════════════

bool PluginController::ProcessAudio(float** inputs, float** outputs, int numSamples)
{
    // Auto Record first, and off the lock: a block given up below is a dropout the player hears, not
    // a hole in what is kept.
    if (!mOfflineRendering.load(std::memory_order_relaxed))
    {
        mAutoRecord->Process(inputs, numSamples);
    }

    // Try to acquire the DSP lock without blocking the audio thread.
    std::unique_lock<std::mutex> lock(mDSPMutex, std::try_to_lock);

    if (!lock.owns_lock())
    {
        // In real time a block given up is a short dropout, and waiting would miss the deadline.
        // A bounce has no deadline and asks for the next block at once, so giving up would write
        // silence into the render for as long as the message thread holds the lock. Wait instead.
        // Every path takes JUCE's callback lock before this one, and nothing holding this one
        // waits for the audio thread, so the wait cannot deadlock.
        if (!mOfflineRendering.load(std::memory_order_relaxed))
        {
            return false; // Caller should output silence
        }

        lock.lock();
    }

    ProcessAudioLocked(inputs, outputs, numSamples);
    return true;
}

void PluginController::ProcessAudioLocked(float** inputs, float** outputs, int numSamples)
{
    // The block's MIDI first, so a footswitch pressed before it lands on it and not the next.
    DrainQueuedMidiLocked();

    // Watch raw hardware inputs before demo preview or test tones are mixed in, so only real
    // input on the unselected channel can prompt an input switch.
    if (!mOfflineRendering.load(std::memory_order_relaxed) && !(mDemoPreview && mDemoPreview->IsPreviewActive()) &&
        !mSignalTest->IsActive())
    {
        mPresetMixer.ObserveRawHardwareInput(inputs, numSamples);
    }

    // Riff capture records the host input ahead of the demo clip and calibration, applying the
    // mixer's configured input fold (so a mono guitar on input 2 lands on both channels rather than
    // playing back right-only); a take that fills up stops the click.
    const auto fold = RiffRecorder::FoldOf(mPresetMixer);
    mAutoRecord->NoteFold(fold);

    if (mRiffRecorder->HasTake())
    {
        if (mRiffRecorder->Process(inputs, numSamples, fold))
        {
            DeactivateRiffGuidance(false);
        }
    }

    // Feed the tuner / Scale Guide LISTEN from raw guitar input ahead of synthetic Scale Guide
    // playback so LISTEN only hears the user's own instrument.
    bool tunerAlreadyFed = false;

    if (mDemoPreview && mDemoPreview->IsPreviewActive() && mDemoPreview->IsExcludedFromTuner())
    {
        tunerAlreadyFed = mPresetMixer.FeedTuner(inputs, numSamples);
    }

    // Mix in demo audio preview if active
    if (mDemoPreview)
    {
        mDemoPreview->MixIntoInput(inputs, numSamples);
    }

    // Deactivate guidance for preview only once the preview has been active and then stopped.
    // This avoids a race where guidance is deactivated before DemoPreview has loaded the buffer.
    if (mMetronome->IsGuidanceForPreview() && mDemoPreview)
    {
        if (mDemoPreview->IsPreviewActive())
        {
            mMetronome->SetGuidancePreviewWasActive(true);
        }
        else if (mMetronome->GuidancePreviewWasActive())
        {
            DeactivateRiffGuidance(true);
            mMetronome->SetGuidancePreviewWasActive(false);
        }
    }

    mSignalTest->InjectInput(inputs, numSamples);

    // Push current tempo to any tempo-aware effect nodes
    mPresetMixer.SetTempo(GetEffectiveTempoBpm());

    // Main DSP processing
    mPresetMixer.Process(inputs, outputs, numSamples, tunerAlreadyFed);
    mLooper->AfterMixer(); // a looper count-in or Bars wrap restarts this block's click

    // When the looper isn't owning the click, let the Practice Tool's Smart Metronome
    // phase-lock the click to the backing track's beat grid.
    if (mPracticeTool && !mMetronome->HasLoopClickSync())
    {
        if (const auto sync = mPracticeTool->BuildClickSync(); sync.following)
        {
            mMetronome->SetLoopClickSync(sync);
        }
    }

    // Add metronome click on top of processed audio (standalone only)
    mMetronome->Render(outputs, numSamples);

    // Mix in the local backing-track player, post-chain (like the
    // metronome) — it is not the guitar signal and must never be routed
    // through the amp/cab chain. Audio-thread-safe: pops from a lock-free
    // ring only, never blocks.
    if (mPracticeTool)
    {
        mPracticeTool->RenderPostChain(outputs, numSamples);
    }

    mSignalTest->CollectOutput(outputs, numSamples);
}

void PluginController::DrainQueuedMidiLocked()
{
    // Nearly every block has nothing waiting, and the check is two atomic loads.
    if (!mControlSurface->HasMidiToApply())
    {
        return;
    }

    mControlSurface->DrainMidiForApply([this](const MidiEvent& event) { mAutomationSlots.HandleMidi(event); });
}

// ════════════════════════════════════════════════════════════════════
// UI message entry point
// ════════════════════════════════════════════════════════════════════

void PluginController::HandleUIMessage(const std::string& jsonMessage)
{
    try
    {
        const auto msg = nlohmann::json::parse(jsonMessage);

        if (msg.is_object() && msg.value("type", std::string{}) == "uiBootstrapError")
        {
            const auto source = msg.value("source", std::string{"unknown"});
            const auto details = msg.value("details", std::string{"(no details)"});
            AppendSessionLog("UI bootstrap error (" + source + "): " + details);
            return;
        }
    }
    catch (const std::exception&)
    {
        // Defer malformed payload handling to the dispatcher.
    }

    // Delegate to the MessageDispatcher which routes by message type.
    MessageDispatcher::Dispatch(*this, jsonMessage);
}

// ════════════════════════════════════════════════════════════════════
// Idle processing
// ════════════════════════════════════════════════════════════════════

void PluginController::OnIdle()
{
    // A restore or program change from a host thread normally arrives as a task of its own.
    // Applied here as well, ahead of everything below, so the idle refresh cannot replace the
    // pending restore's blob with the working copy it is about to overwrite.
    mHostStateRelay->ApplyQueued();

    mPresetMixer.CollectRetiredMainThread();
    ApplyDeferredNodeRebuilds();
    PollSharedSyncState();
    PublishRiffCaptureNotices();
    mLooper->OnIdle();
    mAutoRecord->OnIdle();

    // Has the editor's reported size settled? Commit it as the remembered size and tell
    // the host its saved state is stale so the project keeps it. Deferred by one idle tick
    // so a drag costs one notification rather than one per frame — and, more importantly,
    // so a size that only ever existed while the window was being torn down is dropped
    // rather than remembered (see SetEditorWindowSize).
    if (mPendingEditorWindowSize.has_value())
    {
        if (mEditorWindowSizeChangedSinceIdle)
        {
            mEditorWindowSizeChangedSinceIdle = false;
        }
        else
        {
            mEditorWindowSize = *mPendingEditorWindowSize;
            mPendingEditorWindowSize.reset();

            if (!mHost.IsStandalone())
            {
                NotifyHostStateChanged();
            }
        }
    }

    SyncAutomationActivePreset();
    SyncControllerDisplay();

    // Only while a UI is ticking this: the flag exists to be drawn.
    if (mUIReady)
    {
        UpdateActivePresetDirty();
    }

    // MIDI learn capture polling
    if (mAutomationSlots.IsMidiLearnArmed())
    {
        // The learn state (mMidiLearnSlotId/mMidiLearnCapture) is written by the
        // audio thread in HandleMidi under mDSPMutex, so read + commit it under the
        // same lock. Disk I/O and UI sends are done afterwards, outside the lock.
        nlohmann::json captureMsg;
        bool committed = false;
        {
            std::lock_guard<std::mutex> lock(mDSPMutex);
            const auto slotId = mAutomationSlots.GetMidiLearnSlot();
            auto captured = mAutomationSlots.PollMidiLearnCapture();

            // A slot removed while it listened (a per-preset mapping cleared mid-learn, say) has
            // nothing to commit to: committing would recreate it as an addressless custom slot.
            if (captured.has_value() && !slotId.empty() && mAutomationSlots.FindSlot(slotId))
            {
                const auto* slot = mAutomationSlots.FindSlot(slotId);
                const bool isDefault = slot && slot->isDefault;
                const auto presetId = slot ? slot->presetId : std::string{};
                const auto label = slot ? std::optional<std::string>(slot->label) : std::nullopt;
                const auto address = slot ? std::optional<std::string>(slot->address) : std::nullopt;
                const auto nodeSelector = slot ? std::optional<std::string>(slot->nodeSelector) : std::nullopt;
                const auto keyMaps = slot ? std::optional<std::vector<KeyboardMap>>(slot->keyMaps) : std::nullopt;

                if (isDefault)
                {
                    mAutomationSlots.SetDefaultSlotOverrides(slotId, label, *captured, keyMaps);
                }
                else if (!presetId.empty())
                {
                    mAutomationSlots.SetPresetSlot(slotId, presetId, label, address, nodeSelector, *captured);
                }
                else
                {
                    mAutomationSlots.SetCustomSlot(slotId, label, address, nodeSelector, *captured, keyMaps);
                }

                captureMsg["type"] = "midiLearnCapture";
                captureMsg["slotId"] = slotId;
                captureMsg["eventType"] = static_cast<int>(captured->eventType);
                captureMsg["channel"] = captured->channel;
                captureMsg["controller"] = captured->controller;
                committed = true;
            }
        }

        if (committed)
        {
            SaveUiStorageJson("automation.json", mAutomationSlots.SaveToJson());
            SendMessageToUI(captureMsg.dump());
            HandleGetAutomationRequest();
        }
    }

    // Broadcast pending state. A full request supersedes any preset-only request queued
    // alongside it — the full payload is a superset.
    if (mPendingStateBroadcast)
    {
        mPendingStateBroadcast = false;
        mPendingPresetStateBroadcast = false;
        mHostStateRelay->MarkStale();
        BroadcastState(StateScope::Full);
    }
    else if (mPendingPresetStateBroadcast)
    {
        mPendingPresetStateBroadcast = false;
        mHostStateRelay->MarkStale();
        BroadcastState(StateScope::PresetOnly);
    }

    // A change the UI has just been told about is one a host may ask for from another thread,
    // at a moment the message thread cannot build it (see SerializeState).
    if (mHostStateRelay->TakeRefreshDue(std::chrono::steady_clock::now()))
    {
        RememberHostStateFromWorkingCopy();
    }

    RefreshAutomationBindings();

    FoldAutomationNodeChanges();

    mControlSurface->PublishMidiLog();

    DrainControlSurfaceRequests();

    mSignalTest->OnIdle();

    mTuner->OnIdle();

    mGateLearn->OnIdle();

    PollInputLevellingTraining();

    PollOtherInputSignalHint();

    mTelemetry->OnIdle();

    mMetronome->OnIdle(mUIReady && mTelemetry->IsUiVisible());

    if (mDemoPreview)
    {
        mDemoPreview->OnIdle();
    }

    if (mPracticeTool)
    {
        mPracticeToolUpdateCounter++;

        if (mPracticeToolUpdateCounter >= 60 / kPracticeToolRateHz)
        {
            mPracticeToolUpdateCounter = 0;
            mPracticeTool->OnIdle();
        }
    }
}

void PluginController::DrainControlSurfaceRequests()
{
    // A retired chain holding a hosted plugin is freed only on this thread. OnIdle frees it while
    // the editor is open; this frees it while it is closed, when a host's automation or program
    // changes switch presets, and until then it can hold a sampler's hundreds of MB. One atomic
    // load when there is nothing to free.
    if (mPresetMixer.HasRetiredMainThreadWork())
    {
        mPresetMixer.CollectRetiredMainThread();
    }

    // A rebuild the audio thread asked for, with the editor closed as much as open: a parameter
    // that needs one moved by automation, or a right-hand NAM model for a chain that was built
    // while its stereo input was folded to mono and has just turned stereo. One atomic load when
    // nothing was asked for.
    ApplyDeferredNodeRebuilds();

    // A scene or tuner state changed in the UI, or by a preset load, since the last tick.
    SyncAutomationSceneValue();
    SyncAutomationTunerValue();
    SyncAutomationStomps();

    // Polled off the plugin's own timer, so the common case, nothing to do, costs two atomic loads.
    const bool nodeChanges = mAutomationSlots.HasNodeChanges();

    if (!nodeChanges && !mControlSurface->HasPending())
    {
        return;
    }

    // Anything the host queued earlier goes first, a restore especially: it would replace the
    // preset a parked step or scene switch is about to change.
    mHostStateRelay->ApplyQueued();

    // Automation's node changes reach the working copy, and so what a host saves, from here as
    // well as from OnIdle, which only an open editor drives. Before a parked preset load replaces
    // the preset they were made to.
    if (nodeChanges)
    {
        FoldAutomationNodeChanges();
    }

    if (!mControlSurface->HasPending())
    {
        return;
    }

    // These all load presets or rewrite the setlist, which needs the DSP lock the audio thread
    // was holding when it asked. In the order they were asked for, so a controller's bank select
    // lands before the preset it picks in that bank.
    using Kind = ControlSurfaceQueue::Request::Kind;

    for (const auto& request : mControlSurface->TakePending())
    {
        switch (request.kind)
        {
        case Kind::SetlistPreset:
            ApplySetlistPresetByIndexDirect(request.value);
            break;
        case Kind::SetlistBankDelta:
            SetlistBankChangeDirect(request.value);
            break;
        case Kind::SetlistBankSelect:
            SelectSetlistBankDirect(request.value);
            break;
        case Kind::Scene:
            SelectSceneByIndexDirect(request.value);
            break;
        case Kind::PresetDelta:
            StepPresetDirect(request.value);
            break;
        case Kind::KeepAutoRecord:

            // A plugin keeps no performance, so a footswitch mapped in the app does nothing here.
            if (mHost.IsStandalone())
            {
                SaveAutoRecordToLibrary();
            }

            break;
        case Kind::Stomps: {
            const auto switches = ControlSurfaceQueue::StompSwitches::Unpack(request.value);

            for (int i = 0; i < ControlSurfaceQueue::StompSwitches::kMaxStomps; ++i)
            {
                if ((switches.asked & (1 << i)) != 0)
                {
                    SwitchStompFromAutomation(i, (switches.on & (1 << i)) != 0);
                }
            }

            break;
        }
        case Kind::Tuner:

            if (mTuner)
            {
                mTuner->SetEnabled(request.value != 0);
            }

            break;
        }
    }

    SyncAutomationSceneValue();
    SyncAutomationTunerValue();
    SyncAutomationStomps();
}

void PluginController::OnWebContentLoaded()
{
    mUIReady = true;
    mReportedOtherInput = -1;
    // A page that just loaded has no resource library, whatever an earlier page was sent.
    mResourceLibraryRevisionSent.reset();

    // Only an open editor polls for other instances' changes, so a plugin instance whose editor
    // was closed, or never opened, has missed every one since: a resource imported, a blend
    // edited, a key entered. The first poll after an editor opens takes the store's version as
    // seen without loading it, and a notice sent while a reopened page loads has nobody to
    // hear it. The state this UI is about to be sent has to include all of them.
    CatchUpWithSharedStore();

    // Push the initial state immediately on uiReady rather than waiting for the next 60 Hz
    // OnIdle() tick (and behind any other startup requests queued right after uiReady).
    mPendingStateBroadcast = false;
    mPendingPresetStateBroadcast = false;
    mHostStateRelay->MarkStale();
    BroadcastState(StateScope::Full);

    // Send custom layouts right after the chain state so effect panels can resolve custom skins.
    LoadLayoutLibrary();
}

// ════════════════════════════════════════════════════════════════════
// Messaging helpers
// ════════════════════════════════════════════════════════════════════

void PluginController::SendMessageToUI(const std::string& jsonMessage)
{
    mHost.SendMessageToUI(jsonMessage);
}

void PluginController::ReportErrorToUI(const std::string& message, const std::string& detail)
{
    nlohmann::json msg;
    msg["type"] = "error";
    msg["message"] = message;

    if (!detail.empty())
    {
        msg["detail"] = detail;
    }

    SendMessageToUI(msg.dump());
}

// ════════════════════════════════════════════════════════════════════
// Request handlers
// ════════════════════════════════════════════════════════════════════

void PluginController::HandleStateRequest()
{
    mPendingStateBroadcast = true;
}

void PluginController::HandleResourceLibraryRequest()
{
    SendResourceLibraryToUI(false);
}

void PluginController::HandleAudioDeviceRequest(const nlohmann::json& payload)
{
    // The devices belong to the host framework, so the whole request goes to it.
    mHost.HandleAudioDeviceRequest(payload.dump());
}

void PluginController::HandleGetEffectCatalogRequest()
{
    SendEffectCatalogToUI();
}

void PluginController::HandleGetPresetListRequest()
{
    SendPresetListToUI();
}

void PluginController::HandleGetThemeRequest()
{
    std::string theme = "dark";

    const auto appThemeIt = mAppSettings.find("theme");

    if (appThemeIt != mAppSettings.end() && appThemeIt->is_string())
    {
        theme = appThemeIt->get<std::string>();
    }

    nlohmann::json msg;
    msg["type"] = "theme";
    msg["theme"] = theme;
    SendMessageToUI(msg.dump());
}

void PluginController::HandleSetThemeRequest(const nlohmann::json& payload)
{
    mAppSettings["theme"] = payload.value("theme", "dark");
    SaveAppSettings();
}

void PluginController::HandleGetAppInfoRequest()
{
    nlohmann::json msg;
    msg["type"] = "appInfo";
    msg["version"] = GUITARFX_APP_VERSION;

#if defined(_WIN32)
    msg["os"] = "Windows";
#elif defined(__APPLE__)
    msg["os"] = "macOS";
#elif defined(__linux__)
    msg["os"] = "Linux";
#else
    msg["os"] = "Unknown";
#endif

#if defined(_M_ARM64EC)
    // Before x64: MSVC defines _M_X64 for ARM64EC too. The machine is arm64, and the update
    // check picks an installer by this.
    msg["cpu"] = "arm64";
#elif defined(__x86_64__) || defined(_M_X64)
    msg["cpu"] = "x64";
#elif defined(__i386__) || defined(_M_IX86)
    msg["cpu"] = "x86";
#elif defined(__aarch64__) || defined(_M_ARM64)
    msg["cpu"] = "arm64";
#else
    msg["cpu"] = "Unknown";
#endif

    SendMessageToUI(msg.dump());
}

// ════════════════════════════════════════════════════════════════════
// Internal helpers
// ════════════════════════════════════════════════════════════════════

void PluginController::UpdateHostLatency()
{
    // A host thread is waiting on this change and may hold what the host needs to hear it, or
    // the host's own call into the plugin has not returned yet.
    if (mHost.IsMessageThread() && (mHostCallsHeld || mHostCallsHeldForHostCall))
    {
        mHeldLatencyReport = true;
        return;
    }

    int latency = 0;
    {
        std::lock_guard<std::mutex> lock(mDSPMutex);
        latency = mPresetMixer.GetTotalLatencySamples();

        if (latency == mLastReportedLatency)
        {
            return;
        }

        mLastReportedLatency = latency;
    }

    mHost.NotifyLatencyChanged(latency);
}
} // namespace guitarfx
