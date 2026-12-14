#pragma once

#include "host.h"

namespace nanoq::ui::ssui_rt {

struct FeaturesVm {
    bool jam = true, looper = true, riffLibrary = true, factoryPacks = true;
    bool debugSnap = false, effectsPads = true, toneSharing = true, tone3000 = true;
    bool pickupMatch = false, effectLayouts = true;
};

struct OverlaysVm {
    bool presetChooser = false, newPresetMenu = false, presetExtraMenu = false;
    bool savePresetModal = false, presetDetails = false, inputModeFlyout = false;
    bool otherInputHint = false, inputLevellingFlyout = false, inputLevellingModal = false;
    bool gateSettingsFlyout = false, outputStatusFlyout = false, bpmPopover = false;
    bool demoClipMenu = false, themeFlyout = false, controlsSheet = false;
    bool optionsSheet = false, globalEq = false, tunerModal = false;
    bool metronomeModal = false, midiModal = false, riffCapture = false, riffEdit = false;
    bool effectPicker = false, resourcePicker = false, effectPresets = false;
    bool contextMenu = false, midiLearnMenu = false, layoutPicker = false;
    bool unsavedChanges = false, updateModal = false, tsAuthModal = false;
    bool tsPublishModal = false, practiceEqModal = false, blendEditor = false;
    bool compositeEditor = false, layoutDesigner = false, wasmDesigner = false;
    bool commandPalette = false, confirmModal = false, scaleSetup = false, dropdown = false;
};

struct ConfirmVm { std::string title, message, confirmLabel; };
struct CommandItemVm { std::string key, badge, label, hint, actionId, actionArg; };
struct ThemeTileVm { std::string id, label; bool active = false; };
struct SimpleItemVm { std::string id, name, detail; bool active = false; std::string badge; };
struct ModeOptionVm { std::string id, icon, label, description; bool active = false; };
struct EqBandVm {
    std::int64_t idx = 0; std::string label;
    bool hasShape = false; std::string shapeLabel = "Shelf";
    std::string freqText, gainText, qText = "0.70";
    double gainNorm = 0.5, freqNorm = 0.5, qNorm = 0.3;
};
struct FolderRowVm { std::string id, name; std::int64_t count = 0, depth = 0; bool active = false; };
struct PresetRowVm { std::string id, name, category; bool isFactory = false, isActive = false, isFavorite = false; std::int64_t rating = 0; std::string ratingText; };
struct SceneTabVm { std::string id, name; bool active = false, renaming = false; };
struct MixerSlotVm { std::string id, name; double levelNorm = 0.8; std::string levelText; double panNorm = 0.5; std::string panText; bool muted = false, solo = false, active = false; };
struct PickerEffectVm { std::string id, name, category, icon; bool favorite = false; };
struct ParamVm { std::string key, name, valueText, rawValue; double norm = 0.5, defaultNorm = 0.5; bool isSwitch = false, isEnum = false; std::string enumOptionsId; bool boolVal = false; };
struct MetricTileVm { std::string label, value; };
struct IrCabVm {
    bool duplicateCabWarning = false;
    std::string irAName, irBName; double blendNorm = 0.0; std::string blendText;
    bool phaseInvert = false; std::string delayMsText, alignMode;
    std::int64_t alignModeIndex = 0; bool micsEnabled = false;
    double radialNorm = 0.5, proximityNorm = 0.5;
};
struct SpatialVm { std::string modeTitle, coordsText, itdIldText; };
struct ToneCardVm { std::string id, title, author, subtitle, badge; bool installed = false, previewing = false; };
struct LibraryRowVm { std::string id, name, group, kind, arch; bool favorite = false, selected = false; };
struct StemVm { std::string key, name; double gainNorm = 0.5; std::string gainText; bool muted = false, solo = false; };
struct PadVm { std::int64_t idx = 0; std::string number, title, subtitle; bool active = false, assigned = false; };
struct DspNodeRowVm { std::string name, cpuText, latencyText, levelText; };
struct FeatureFlagVm { std::string key, name, description; bool enabled = false; };
struct BeatCellVm { std::int64_t idx = 0; std::string label, level; double dotSize = 18.0; bool active = false, groupStart = false; };
struct LooperLayerVm { std::string id, name; double volumeNorm = 0.8; bool muted = false, reversed = false, reamp = false; };

struct ControlBarVm {
    bool collapsed = false, labelled = true;
    double inputPeakDb = -24.0; bool inputClipped = false;
    double outputPeakDb = -18.0; bool outputClipped = false;
    double inputGainNorm = 0.5; std::string inputGainText = "+0.0 dB", inputGainRaw = "0.0";
    bool hasActiveLevelling = false; std::int64_t levellingTab = 0;
    bool trainActive = false; std::string trainPeakText = "-- dBFS";
    std::string inputModeIcon = "ui-im-mono", inputModeLabel = "AUTO";
    bool inputModeWarn = false; std::string otherInputHintText;
    bool gateEnabled = false; std::int64_t gateModeIndex = 0;
    double gateThresholdNorm = 0.25; std::string gateThresholdText = "-60 dB", gateThresholdRaw = "-60";
    double gateAttackNorm = 0.1; std::string gateAttackText = "5.0 ms";
    double gateHoldNorm = 0.2; std::string gateHoldText = "100 ms";
    double gateReleaseNorm = 0.3; std::string gateReleaseText = "300 ms";
    double gateSwellNorm = 0.4; std::string gateSwellText = "120 ms";
    bool gateLearning = false; std::string gateLearnStatus;
    bool transposeEnabled = false; std::int64_t transposeSemitones = 0;
    std::string transposeText = "+0 st"; double transposeNorm = 0.5;
    double masterGainNorm = 0.667; std::string masterGainText = "+0.0 dB", masterGainRaw = "0.0";
    bool globalEqEnabled = false, outputMuted = false;
    double dspLoadPct = 8.4; std::string dspLoadText = "8.4%", latencyMsText = "2.7 ms";
    std::string sampleRateText = "48.0 kHz", bufferSizeText = "64 smp";
    bool tileShowCpu = true, tileShowLatency = true, tileShowSr = true;
    std::string presetName = "Crunch Rig", presetCategory = "Rock";
    bool presetDirty = false, presetFavorite = false, presetIsFactory = true;
    bool canModifyPreset = true, canBack = false, canFwd = false, saveModalIsSaveAs = false;
    std::int64_t saveModalTab = 0; std::string saveFolderLabel = "Root", designedPeakText = "Auto (-12.0 dBFS)";
    std::string presetDetailsName, presetDetailsAuthor, presetDetailsCategory, presetDetailsDesc, presetDetailsTags;
    std::int64_t presetDetailsMissingCount = 0, presetDetailsBlockCount = 0;
    std::vector<SimpleItemVm> presetDetailsBlocks;
    std::vector<SimpleItemVm> levellingProfiles;
    std::vector<ModeOptionVm> inputModeOptions;
    std::vector<EqBandVm> globalEqBands;
};

struct FooterVm {
    bool canUndo = true, canRedo = false, slotB = false;
    std::string clipName = "Guitar Riff 01";
    bool demoPlaying = false, demoRepeat = true;
    std::string demoSampleRateLabel = "Auto";
    double bpm = 120.0; std::string bpmText = "120.0 BPM", bpmShort = "120";
    bool metronomeOn = false, looperOpen = false, chainWrap = true;
    std::vector<SimpleItemVm> demoClips;
};

struct PresetChooserVm {
    std::int64_t activeTab = 0; std::string sortLabel = "Name A–Z";
    std::string filter = "all"; std::int64_t totalCount = 0;
    std::vector<FolderRowVm> folders;
    std::vector<PresetRowVm> items;
};


} // namespace nanoq::ui::ssui_rt