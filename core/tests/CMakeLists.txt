# Tests for SoundshedGuitarCore

set(TEST_SOURCES
    ArpeggioTests.cpp
    ScalePlaybackTests.cpp
    ScalePlaybackMessageTests.cpp
    AtomicFileWriteTests.cpp
    AudioDeviceRequestTests.cpp
    AutoArpEffectTests.cpp
    AutomationBypassEndToEndTests.cpp
    AutomationNodeParamRangeTests.cpp
    AutomationNodeRealtimeTests.cpp
    AutomationPerNodeTests.cpp
    AutomationPresetMappingTests.cpp
    AutomationSlotMidiToggleTests.cpp
    AutomationSlotThreadTests.cpp
    BiquadDesignTests.cpp
    BiquadNyquistTests.cpp
    BuiltinAmpEffectTests.cpp
    BuiltinAmpGlideTests.cpp
    BuiltinAmpLegacyMigrationTests.cpp
    BlendDefinitionWorkflowTests.cpp
    BlendEffectTests.cpp
    BoundaryNodeGainTests.cpp
    ChannelLayoutTests.cpp
    ChordPathTests.cpp
    CompositeEditWorkflowTests.cpp
    CompressorEffectTests.cpp
    ContentHashTests.cpp
    ControlSurfaceDrainTests.cpp
    ControllerDisplayFeedTests.cpp
    CustomEffectLibraryTests.cpp
    DefaultPresetIntegrityTests.cpp
    DelayCharacterTests.cpp
    DriveLegacyMigrationTests.cpp
    DrivePedalTests.cpp
    DSPPerformanceTests.cpp
    DualLanePlacementTests.cpp
    DualMonoTests.cpp
    EffectAliasParityTests.cpp
    EffectFactoryPresetTests.cpp
    EffectModeTests.cpp
    EffectParamParityTests.cpp
    EffectPresetWorkflowTests.cpp
    EffectProcessorTests.cpp
    FastMathNanTests.cpp
    FusedWaveNetBenchmark.cpp
    FusedWaveNetTests.cpp
    GaplessSwitchingTests.cpp
    SwapLatencyAlignmentTests.cpp
    GlobalChainEditorTests.cpp
    GlobalChainEngineTests.cpp
    GraphicEQFlatBandTests.cpp
    GuitarToMidiEffectTests.cpp
    GuitarToMidiPolyphonicTests.cpp
    HostNoteOutputTests.cpp
    HarmonizerEffectTests.cpp
    ParamGlideTests.cpp
    PlateReverbTests.cpp
    HallReverbTests.cpp
    LoFiReverbTests.cpp
    ReverseReverbTests.cpp
    SplitterRoutingTests.cpp
    StartupPresetDeferralTests.cpp
    PresetRetirementTests.cpp
    DemoPreviewLoopTests.cpp
    HostedPluginCaptureLockTests.cpp
    HostedPluginStateWorkflowTests.cpp
    HostRestoreThreadTests.cpp
    ConcurrentInstancesTests.cpp
    HostStateThreadTests.cpp
    UiViewStateTests.cpp
    UiBackendServiceTests.cpp
    RemoteBackendServicesTests.cpp
    CommunityToneModelsTests.cpp
    IdenticalInputFoldTests.cpp
    OtherInputDetectorTests.cpp
    IRBuildOnPrepareTests.cpp
    IRCabAutomationRealtimeTests.cpp
    IRCabBlendCompTests.cpp
    IRCabLoneSlotTests.cpp
    IRCabMonoInputTests.cpp
    IRCabReloadTests.cpp
    IrAlignmentTests.cpp
    IrZeroLatencyTests.cpp
    IrResourceCategoryTests.cpp
    IRConvolutionTests.cpp
    IRLeadingSilenceTests.cpp
    IRReverbAutomationRealtimeTests.cpp
    IRReverbQualityTests.cpp
    ImpulseResamplerTests.cpp
    InputAnalyzerChannelTests.cpp
    LayoutStorageWorkflowTests.cpp
    LoudnessTests.cpp
    LoudnessTapTests.cpp
    LooperEngineTests.cpp
    LooperServiceTests.cpp
    LooperProjectTests.cpp
    LooperRetoneTests.cpp
    LooperExportTests.cpp
    LooperClearTests.cpp
    LooperClickTests.cpp
    MixerLooperTests.cpp
    PracticeToolCrossfadeTests.cpp
    PracticeToolStemsAndBeatGridTests.cpp
    PracticeTabMessagesTests.cpp
    MessageDispatchTypeErrorTests.cpp
    MessageHandlerRegistryTests.cpp
    MetronomeServiceTests.cpp
    MidiBankSelectTests.cpp
    MixerInstanceLockTests.cpp
    InputMeterTests.cpp
    MixerTelemetryTests.cpp
    ModulationStereoTests.cpp
    MonoOutputLevelTests.cpp
    MultiCoreSettingTests.cpp
    MultiPresetMixerTests.cpp
    MultiRigEditWorkflowTests.cpp
    NamCalibrationProbe.cpp
    NamEngineSettingTests.cpp
    NamModelCacheTests.cpp
    NamUpstreamFixesTests.cpp
    NamQualityPolicyTests.cpp
    NamResamplerResetTests.cpp
    NamResourceMetadataTests.cpp
    NAMDualLaneBenchmark.cpp
    ToneCorrectionTests.cpp
    NAMPerformanceBenchmark.cpp
    NodeTelemetryHoldTests.cpp
    NoiseGateTests.cpp
    MultibandGateEffectTests.cpp
    MultibandCompressorEffectTests.cpp
    MultibandDistortionEffectTests.cpp
    NoiseGateLearnTests.cpp
    NoiseReductionEffectTests.cpp
    NonAsciiPathWorkflowTests.cpp
    NotePlayerTests.cpp
    NoteTrackerTests.cpp
    PolyNoteDetectorTests.cpp
    OctaveEngineTests.cpp
    PassiveToneStackTests.cpp
    PickupMatchEffectTests.cpp
    PitchShiftEngineTests.cpp
    PitchTrackerTests.cpp
    PitchTrackerRealGuitarTests.cpp
    PluginBinaryInfoTests.cpp
    PluginPathUtilsTests.cpp
    PresetDSPLoadingTests.cpp
    PresetArchiveInstallTests.cpp
    PresetArchiveExportTests.cpp
    PresetEditCommandsTests.cpp
    ParamFormatTests.cpp
    ParamUnitsTests.cpp
    PresetInspectTests.cpp
    PresetLevelMeasureTests.cpp
    PresetManagementWorkflowTests.cpp
    UiClientTests.cpp
    UiClientLayoutTests.cpp
    LayoutEditingClientTests.cpp
    PresetStorageTests.cpp
    PresetSummaryCacheTests.cpp
    PresetVoicePoolTests.cpp
    JsonStoreConcurrencyTests.cpp
    JsonStoreTests.cpp
    LocalResourceIndexTests.cpp
    LocalIndexRelinkTests.cpp
    LocalIndexFacetsTests.cpp
    LocalIndexQueryTests.cpp
    LocalIndexQueryMessageTests.cpp
    LocalIndexActiveRefreshTests.cpp
    InterruptibleIoTests.cpp
    ResourceFilePathTests.cpp
    ResourceLibraryDeleteWorkflowTests.cpp
    ResourcePreviewWorkflowTests.cpp
    RealtimeConvolverTests.cpp
    RealtimeTaskPoolTests.cpp
    ResourceLoadBenchmark.cpp
    ReverbPresetTests.cpp
    VerbalTests.cpp
    RiffCaptureNoticeTests.cpp
    RiffEditAndExportTests.cpp
    RiffRecorderTests.cpp
    AutoRecordTests.cpp
    AutoRecordBarsTests.cpp
    RingModEffectTests.cpp
    DispersalEffectTests.cpp
    EffectEdgeCaseSweepTests.cpp
    PitchTrackingEqEffectTests.cpp
    RotaryVibeEffectTests.cpp
    NamResamplerLatencyTests.cpp
    SampleRateConverterTests.cpp
    SceneSelectAutomationTests.cpp
    PluginEditHostReportTests.cpp
    SetlistMidiOutTests.cpp
    StemConvolutionTests.cpp
    StemSegmentRunnerTests.cpp
    StorageMigrationTests.cpp
    StompAutomationTests.cpp
    SignalChainMutationStressTest.cpp
    SignalChainThreadingBenchmark.cpp
    SteadyStateProfiler.cpp
    TelemetryPublisherTests.cpp
    TunerEngineTests.cpp
    SignalGraphExecutorTests.cpp
    SignalPathNodeConfigLockTests.cpp
    SignalTestServiceTests.cpp
    SilenceSleepGateTests.cpp
    SimpleCabEffectTests.cpp
    SpeakerDriveTests.cpp
    SpectrumTapTests.cpp
    SpliceTransposerTests.cpp
    SplitBranchTests.cpp
    NestedSplitTests.cpp
    Spatial3DEffectTests.cpp
    StereoProcessingTests.cpp
    SynthSawEffectTests.cpp
    TestWavLoad.cpp
    Tone3000ResourceWorkflowTests.cpp
    ResourceThumbnailTests.cpp
    ResourceThumbnailClientTests.cpp
    MissingModelsClientTests.cpp
    PerformancePadsClientTests.cpp
    NativePageRulesTests.cpp
    PickupMatchClientTests.cpp
    UiBackgroundTests.cpp
    TonePreviewTests.cpp
    ToneSharingLinkTests.cpp
    TonesBrowseTests.cpp
    JamPracticeToolTests.cpp
    ScaleGuideTests.cpp
    ScaleGuideListenTests.cpp
    ScaleGuideUiClientTests.cpp
    TunerIntonationTests.cpp
    FolderToneGroupTests.cpp
    Tone3000EntryLookupTests.cpp
    LibraryManagerTagTests.cpp
    ModelsIrsTests.cpp
    UiStringsTests.cpp
    LogicCasesTests.cpp
    TransposeBenchmark.cpp
    TransposeEffectTests.cpp
    WahEffectTests.cpp
    WahEnvelopeTests.cpp
    WahLegacyMigrationTests.cpp
    Tone3000OAuthTests.cpp
    Tone3000AudioSearchTests.cpp
)

if(GUITARFX_CORE_ENABLE_WASM_EFFECTS)
    list(APPEND TEST_SOURCES WasmEffectHostTests.cpp CustomEffectsSettingTests.cpp)
endif()

# SignalChainMutationStressTest is a concurrency fuzzer: it runs for ~15 minutes, seeds itself
# from the clock, and a failure needs manual triage from its trace file rather than a rerun.
# The binary is always built, but it is not registered with ctest unless this is ON, so a
# normal `ctest` run stays fast and deterministic. To run it: enable this option, or just
# invoke the executable directly (see GUITARFX_STRESS_* env vars in its header comment).
option(GUITARFX_TEST_STRESS "Register the signal-chain mutation stress test with ctest" OFF)

# The benchmarks print measurements and assert nothing about them, so under ctest they only
# catch a crash, yet they were over three minutes of a Debug run (TransposeBenchmark alone about
# three, and it leaves ~36 MB of WAVs under the build tree each time). They are always built;
# this registers them, labelled `benchmark`, for `ctest -L benchmark`.
set(GUITARFX_TEST_BENCHMARK_NAMES
    FusedWaveNetBenchmark
    NAMDualLaneBenchmark
    NAMPerformanceBenchmark
    ResourceLoadBenchmark
    SignalChainThreadingBenchmark
    TransposeBenchmark
)
option(GUITARFX_TEST_BENCHMARKS "Register the benchmarks with ctest" OFF)

option(GUITARFX_TEST_EXTENDED_DSP "Build extended DSP diagnostic tests" OFF)
if(GUITARFX_TEST_EXTENDED_DSP)
    list(APPEND TEST_SOURCES
        NAMModelDiagnosticTests.cpp
        OfflineProcessingTest.cpp
        PresetDSPProcessingTests.cpp
        RealAudioProcessingTests.cpp
        SampleRateBufferTests.cpp
    )
endif()

set(GUITARFX_TEST_RESOURCES_DIR "${CMAKE_CURRENT_SOURCE_DIR}/testdata")

# Copy the shared library data files (JSON catalogue) into testdata at configure time.
# The NAM and IR asset files are copied manually into testdata/assets/ and are not
# part of the UI deployment – they live here for test purposes only.
file(MAKE_DIRECTORY "${CMAKE_CURRENT_SOURCE_DIR}/testdata/data")
foreach(_data_file audiofx-models.json ir-library.json default-presets.json)
    configure_file(
        "${CMAKE_CURRENT_SOURCE_DIR}/../ui/data/${_data_file}"
        "${CMAKE_CURRENT_SOURCE_DIR}/testdata/data/${_data_file}"
        COPYONLY
    )
endforeach()

foreach(test_source IN LISTS TEST_SOURCES)
    get_filename_component(test_name "${test_source}" NAME_WE)
    add_executable(${test_name} ${test_source})
    target_link_libraries(${test_name} PRIVATE SoundshedGuitarCore)
    if(TARGET NeuralAmpModelerCore)
        target_link_libraries(${test_name} PRIVATE NeuralAmpModelerCore)
    elseif(TARGET nam)
        target_link_libraries(${test_name} PRIVATE nam)
    endif()
    target_include_directories(${test_name}
        PRIVATE
            ${CMAKE_CURRENT_SOURCE_DIR}
            ${CMAKE_CURRENT_SOURCE_DIR}/helpers
    )
    target_compile_definitions(${test_name}
        PRIVATE
            GUITARFX_TEST_RESOURCES_DIR="${GUITARFX_TEST_RESOURCES_DIR}"
            GUITARFX_DEMO_AUDIO_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui/demo"
    )

    if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/test-resources")
        add_custom_command(TARGET ${test_name} POST_BUILD
            COMMAND ${CMAKE_COMMAND} -E copy_directory
                "${CMAKE_CURRENT_SOURCE_DIR}/test-resources"
                "$<TARGET_FILE_DIR:${test_name}>/test-resources"
            COMMENT "Copying test resources"
        )
    endif()

    if(MSVC)
        target_compile_options(${test_name} PRIVATE /bigobj)
    endif()

    target_compile_options(${test_name} PRIVATE
        $<TARGET_PROPERTY:SoundshedGuitarCore,COMPILE_OPTIONS>
    )

    set_target_properties(${test_name} PROPERTIES
        CXX_STANDARD 20
        CXX_STANDARD_REQUIRED ON
        FOLDER "GuitarFX/Tests"
    )

    # Reuse core library's precompiled header
    target_precompile_headers(${test_name} REUSE_FROM SoundshedGuitarCore)

    # The stress test and the benchmarks are opt-in; everything else is registered normally.
    set(_register_test TRUE)
    if(test_name STREQUAL "SignalChainMutationStressTest" AND NOT GUITARFX_TEST_STRESS)
        set(_register_test FALSE)
    endif()
    if(test_name IN_LIST GUITARFX_TEST_BENCHMARK_NAMES AND NOT GUITARFX_TEST_BENCHMARKS)
        set(_register_test FALSE)
    endif()

    if(_register_test)
        if(test_name STREQUAL "SteadyStateProfiler")
            # A profiler, not a test: under ctest it is a smoke check of its stack sampler,
            # which fails if a sampling pass deadlocks or captures nothing. The baseline
            # chain needs no model files, and one short pass per mode keeps it to seconds
            # even in Debug; the timeout turns a hang back into a failure.
            add_test(NAME ${test_name} COMMAND ${test_name}
                --profile baseline --seconds 0.5 --repeats 1 --diagnostics both --top 5)
            set_tests_properties(${test_name} PROPERTIES TIMEOUT 120)
        else()
            add_test(NAME ${test_name} COMMAND ${test_name})
        endif()

        # Label the slow opt-in runs so `ctest -LE benchmark` can skip them once registered. Not
        # DSPPerformanceTests, whose five checks (stats, limiter ceiling) are real and take 0.1 s,
        # nor SteadyStateProfiler, whose registered form is a quick smoke check.
        if(test_name IN_LIST GUITARFX_TEST_BENCHMARK_NAMES OR test_name STREQUAL "SignalChainMutationStressTest")
            set_tests_properties(${test_name} PROPERTIES LABELS "benchmark")
        endif()
    endif()
endforeach()

# The committed Custom Effect samples, so the host test catches a sample that no longer loads.
if(TARGET WasmEffectHostTests)
    target_compile_definitions(WasmEffectHostTests PRIVATE
        GUITARFX_WASM_SAMPLES_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../../tools/wasm-samples")
endif()

# Shared harness for the riff/audio-lock regression without growing the main test past its size budget.
target_sources(MixerInstanceLockTests PRIVATE MixerInstanceLockSupport.cpp MixerInstanceLockSupport.h)

# Soundshed Nano Q's client library (core/src/uiclient) against a real headless controller.
target_link_libraries(UiClientTests PRIVATE SoundshedUiClient)
target_link_libraries(OtherInputDetectorTests PRIVATE SoundshedUiClient)
target_link_libraries(CompositeEditWorkflowTests PRIVATE SoundshedUiClient)
# The native UIs' half of the resource browser's thumbnails (uiclient/ResourceThumbnails.h).
target_link_libraries(ResourceThumbnailClientTests PRIVATE SoundshedUiClient)
# A loaded preset's lost Tone3000 models, found and fetched again (uiclient ToneService).
target_link_libraries(MissingModelsClientTests PRIVATE SoundshedUiClient)
# The performance pads' Effects mode and the preset archive session (uiclient PresetBrowse.h).
target_link_libraries(PerformancePadsClientTests PRIVATE SoundshedUiClient)
# Small rules the native UIs' pages share, such as when a line says why nothing is heard.
target_link_libraries(NativePageRulesTests PRIVATE SoundshedUiClient)
# The global Pickup Match's tab and indicator as the native UIs read them (uiclient/PickupMatch.h).
target_link_libraries(PickupMatchClientTests PRIVATE SoundshedUiClient)
# Custom effect layouts as the native UIs read them, checked against the web UI's own fixtures.
target_link_libraries(UiClientLayoutTests PRIVATE SoundshedUiClient)
target_compile_definitions(UiClientLayoutTests PRIVATE GUITARFX_UI_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui")
# The native UIs' text lookup (i18n/Strings.h), against the cases the web UI's is checked with.
target_link_libraries(UiStringsTests PRIVATE SoundshedUiClient)
target_compile_definitions(UiStringsTests PRIVATE GUITARFX_UI_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui")
# The answers all three UIs must agree on (core/ui/data/logic-cases.json), as Nano Q gives them.
target_link_libraries(LogicCasesTests PRIVATE SoundshedUiClient)
target_compile_definitions(LogicCasesTests PRIVATE GUITARFX_UI_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui")
# The layout designer's edits on a layout's JSON (uiclient/LayoutEditing.h), as the web designer's.
target_link_libraries(LayoutEditingClientTests PRIVATE SoundshedUiClient)
# The splitter's routing line as Nano Q words it (uiclient/SplitRouting.h), against splitBranches.ts.
target_link_libraries(SplitterRoutingTests PRIVATE SoundshedUiClient)
# The tone sharing links and installed-item lookups the native UIs share (uiclient/ToneSharing.h).
target_link_libraries(ToneSharingLinkTests PRIVATE SoundshedUiClient)
# The Tones page's Your Presets and Tone 3000 tabs (uiclient/TonesBrowse.h), against the web UI's.
target_link_libraries(TonesBrowseTests PRIVATE SoundshedUiClient)
# The Jam tab's backing tracks and Practice Tool (uiclient/Jam.h, uiclient/PracticeTool.h).
target_link_libraries(JamPracticeToolTests PRIVATE SoundshedUiClient)
target_link_libraries(PracticeToolStemsAndBeatGridTests PRIVATE SoundshedUiClient)
# The Scale Guide's engine half, and the native UIs' half (uiclient/ScaleGuide.h).
target_link_libraries(ScaleGuideTests PRIVATE SoundshedUiClient)
target_link_libraries(ScaleGuideUiClientTests PRIVATE SoundshedUiClient)
# The tuner's intonation check (uiclient/Intonation.h), against tunerIntonation.ts.
target_link_libraries(TunerIntonationTests PRIVATE SoundshedUiClient)
# The Folder tab's tone groups (uiclient/FolderToneLookup.h), against folderGroups.ts.
target_link_libraries(FolderToneGroupTests PRIVATE SoundshedUiClient)
# A library entry's Find on Tone3000 and a tone's models of one architecture (FolderToneLookup.h, ToneService).
target_link_libraries(Tone3000EntryLookupTests PRIVATE SoundshedUiClient)
target_link_libraries(Tone3000OAuthTests PRIVATE SoundshedUiClient)
target_link_libraries(Tone3000AudioSearchTests PRIVATE SoundshedUiClient)
# Settings > Library's tag chips (uiclient/LibraryManager.h), against libraryData.ts.
target_link_libraries(LibraryManagerTagTests PRIVATE SoundshedUiClient)
# What Tones > Models & IRs works out before it draws (uiclient/ModelsIrs.h).
target_link_libraries(ModelsIrsTests PRIVATE SoundshedUiClient)
# The save dialog's preset inspector (uiclient/PresetInspect.h), against the web UI's validate.ts.
target_link_libraries(PresetInspectTests PRIVATE SoundshedUiClient)
# The settings flyouts' parameter rows (uiclient/ParamFormat.h), against flyoutParamControls.ts.
target_link_libraries(ParamFormatTests PRIVATE SoundshedUiClient)
# A control's travel in its parameter's units, and a plot handle's key steps (uiclient/ParamUnits.h).
target_link_libraries(ParamUnitsTests PRIVATE SoundshedUiClient)

# Builds real (deflated) zips to preview, as Tone3000 serves them; the core links miniz privately.
target_link_libraries(Tone3000ResourceWorkflowTests PRIVATE guitarfx_miniz)
target_link_libraries(PresetArchiveInstallTests PRIVATE guitarfx_miniz)
target_link_libraries(PresetArchiveExportTests PRIVATE guitarfx_miniz)
target_link_libraries(ResourceFilePathTests PRIVATE guitarfx_miniz)
target_link_libraries(EffectPresetWorkflowTests PRIVATE guitarfx_miniz)

# The default-settings audio snapshot tools/audio-ab compares between versions. Built, not registered.
include(AudioSnapshot.cmake)
