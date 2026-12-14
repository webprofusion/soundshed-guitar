#pragma once

#include "vm_play.h"

namespace nanoq::ui::ssui_rt {

struct TonesVm {
    std::int64_t activeTab = 1; std::string accountLabel = "Sign In";
    std::int64_t communitySection = 0;
    std::string communityFilter = "presets", communityTagLabel = "All tags", communitySortLabel = "Most Popular", communityStatus;
    std::vector<ToneCardVm> communityItems;
    std::vector<FolderRowVm> presetFolders;
    std::string localSortLabel = "Name A–Z"; bool setlistOpen = false;
    std::vector<PresetRowVm> userPresets;
    std::int64_t t3kMode = 0;
    std::string t3kTab = "featured", t3kGearLabel = "All Gear", t3kSortLabel = "Most Popular", t3kStatus; bool t3kHasKey = false;
    std::vector<ToneCardVm> t3kItems;
    std::string libSource = "all", libKind = "all", libKindLabel = "All kinds";
    bool libFavsOnly = false; std::string libArchLabel = "Any Arch", libSortLabel = "Name";
    std::int64_t libSelectedCount = 0;
    std::vector<LibraryRowVm> libItems;
};

struct JamVm {
    std::int64_t activeSection = 2;
    std::string tracksStatus; std::vector<SimpleItemVm> tracks;
    std::string sgMode = "scale", sgKey = "E", sgScaleName = "Minor Pentatonic";
    std::string sgProgLabel = "None", sgChordLabel = "Major", sgTuningLabel = "E Standard ▾", sgCapoText = "None";
    bool sgLeftHanded = false, sgListenWholeNeck = false;
    std::int64_t sgArpStyleIndex = 0, sgDotsIndex = 0;
    std::string sgPositionLabel = "All", sgDotsMode = "notes";
    bool sgPlaying = false, sgListening = false; double sgVolumeNorm = 0.7;
    std::string sgRootBadge = "E", sgKindLabel = "Scale", sgTonesText = "E G A B D";
    std::string sgReferenceText, sgHeardText; bool sgHasChordBox = false;
    std::int64_t riffFilter = 0;
    std::vector<SimpleItemVm> riffs;
    std::string practiceProjectLabel = "Saved Projects"; bool practiceHasFile = false;
    std::string practiceTrackName, practiceTimeText = "0:00 / 3:12";
    bool practicePlaying = false;
    std::string practiceSpeedText = "100%"; double practiceSpeedNorm = 0.5;
    std::string practicePitchText = "+0 st"; std::int64_t practiceTab = 0;
    std::string practiceStemsStatus;
    bool practiceSmartMetroOn = false; std::string practiceSmartMetroText;
    std::vector<StemVm> practiceStems;
    std::vector<SimpleItemVm> practiceLoops;
    std::vector<SimpleItemVm> practiceLinks;
};

struct SetlistVm {
    bool effectsMode = false; std::int64_t padCount = 8; std::string padCountLabel = "8 Pads";
    bool editingBank = false, editMode = false;
    std::vector<SimpleItemVm> banks;
    std::vector<PadVm> pads;
};

struct SettingsVm {
    std::int64_t activeTab = 0, dspSubTab = 0;
    std::string appVersion = "1.0.0", profilePath; bool checkUpdatesOnStart = true;
    std::string updateStatusText = "Up to date"; bool t3kConnected = false;
    bool hasAudioAlert = false; std::string audioAlertMessage, audioAlertActionLabel;
    bool isStandaloneAudio = true, muteDirectInput = false, hasDriverControlPanel = true;
    std::vector<SimpleItemVm> midiDevices;
    std::string audioBackendLabel = "ASIO", audioOutputLabel = "Interface Out", audioInputLabel = "Interface In";
    std::string sampleRateLabel = "48000 Hz", bufferSizeLabel = "64 samples";
    bool signalTestRunning = false;
    std::string dspLoadPctText = "8.4%", dspBudgetText = "0.11 / 1.33 ms";
    std::vector<DspNodeRowVm> dspNodes;
    bool outputLimiter = true, presetSpillover = true; std::string namOversampling = "auto", namQuality = "full";
    std::int64_t presetTailBars = 2; bool touchControls = false, useRuneEditor = false;
    std::vector<FeatureFlagVm> featureFlags;
};

struct TunerVm {
    bool detected = true, inTune = true, intonationMode = false, liveMode = false, showHz = false;
    std::string refHzText = "A4 = 440.0 Hz", readout = "-1.2 cents";
    std::string prevLabel = "D#", mainLabel = "E", octaveLabel = "2", nextLabel = "F";
    bool flatArrow = false, sharpArrow = false;
    std::string intonationHint, intonationActionLabel; bool intonationHasString = false;
    std::vector<SimpleItemVm> intonationFrets;
    std::vector<std::string> intonationAdvice;
};

struct MetronomeVm {
    bool enabled = false, editingBpm = false; double bpm = 120.0;
    std::string bpmText = "120.0", timeSigText = "4/4", groupingText, soundLabel = "Woodblock", subdivLabel = "1/4";
    double volumeNorm = 0.7; std::string volumeText = "-12.0 dB";
    double panNorm = 0.5; std::string panText = "C";
    std::vector<BeatCellVm> beats;
};

struct MidiVm {
    std::int64_t activeTab = 0; std::string pcChannelLabel = "Omni"; bool bankSelectEnabled = true;
    std::vector<SimpleItemVm> slots, keyBindings;
    std::vector<std::string> logLines;
    std::string learnTargetLabel; double learnX = 0.0, learnY = 0.0;
};

struct LooperVm {
    std::string stateLabel = "STOPPED";
    bool recording = false, playing = false, overdubbing = false;
    bool layersOpen = true, optionsOpen = false, projectsOpen = false;
    std::string startModeLabel = "Press", lengthModeLabel = "Free", afterRecLabel = "Play";
    bool clickWhileRec = true;
    std::string barProgressText = "Bar 1 / 4";
    std::vector<SimpleItemVm> projects;
    std::vector<LooperLayerVm> layers;
};

struct DesignersVm { std::string blendName, compositeName, layoutName; bool layoutSnapGrid = true; std::string wasmName; };

struct UiViewModel {
    std::string locale = "en";
    bool isWide = true, isSplit = true;
    double viewportW = 1280.0, viewportH = 820.0;
    std::string activePage = "chain";
    bool playActive = true, engineConnected = true;
    std::string updateVersion, themeId = "dark", themeLabel = "Dark", zoomLabel = "100%";
    std::int64_t densityIndex = 0;
    bool showAppUiSwitch = true, nativeEditorEnabled = true;
    std::string toastText; bool hasToast = false, hasAnyOverlay = false; double toastBottomOffset = 48.0;
    std::string learnHudMessage; bool hasLearnHud = false;
    bool hasAudition = false; std::string auditionNode, auditionName;
    FeaturesVm features;
    OverlaysVm overlays;
    ConfirmVm confirm;
    std::vector<CommandItemVm> commandPalette;
    ControlBarVm controlBar;
    FooterVm footer;
    PresetChooserVm presetChooser;
    ChainVm chain;
    EffectVm effect;
    TonesVm tones;
    JamVm jam;
    SetlistVm setlist;
    SettingsVm settings;
    TunerVm tuner;
    MetronomeVm metronome;
    MidiVm midi;
    LooperVm looper;
    DesignersVm designers;
    std::vector<ThemeTileVm> themes;
};


} // namespace nanoq::ui::ssui_rt