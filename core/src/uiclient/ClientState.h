#pragma once

/**
 * ClientState.h - What the native UI knows about the engine.
 *
 * Soundshed Nano Q's views never ask the controller directly: they read this mirror,
 * which UiClient keeps up to date from the same JSON messages the WebView UI receives, and
 * they change things by sending the same messages the WebView UI sends (UiCommands). The
 * engine stays the only writer of anything persisted (docs/plans/native-ui.md, rule C3).
 *
 * Presets and the global chain are held in the core's own types, parsed by the core's own
 * serialisers, so the two UIs cannot read a preset differently.
 */

#include "controller/InputModePresentation.h"
#include "presets/PresetTypes.h"
#include "uiclient/EffectLayoutTypes.h"
#include "uiclient/ScaleGuide.h"

#include <nlohmann/json.hpp>

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

namespace guitarfx::uiclient
{
struct PresetSummary
{
    std::string id;
    std::string name;
    std::string category;
    std::string source; // "factory", "user" or "session"
    std::string description;
    std::vector<std::string> tags;
    std::string contents; // the names of its effects and of the models and IRs they play, one a line
};

struct PresetFolder
{
    std::string id;
    std::string name;
    std::vector<PresetFolder> children;
    std::vector<std::string> presetIds;
};

struct Setlist
{
    std::string id;
    std::string name;
    std::optional<int> bank;
    std::vector<std::string> presetIds;
};

struct EffectParamInfo
{
    std::string key;
    std::string name;
    std::string unit;
    std::string group;
    double minValue = 0.0;
    double maxValue = 1.0;
    double defaultValue = 0.0;
    double step = 0.0;
    bool advanced = false;
    bool logTaper = false;
    std::vector<std::string> labels;
    // From the engine's labelInfo, for an enum with many labels: each label's group and
    // subgroup, so a menu can nest them. Empty, or one entry per label.
    std::vector<std::string> labelGroups;
    std::vector<std::string> labelSubgroups;
    // And each label's picture (a picker icon name, "pickup-humbucker") and line of detail.
    std::vector<std::string> labelIcons;
    std::vector<std::string> labelDetails;
    // "picker" for an enum chosen in a flyout by its labels' pictures, "dropdown" for one chosen from
    // a plain list; empty for the default control.
    std::string control;
    // Shown only while the parameter `visibleWhenKey` holds one of `visibleWhenValues` (rounded):
    // one reverb machine's knobs under Verbal's Machine. Empty key: always shown.
    std::string visibleWhenKey;
    std::vector<int> visibleWhenValues;
};

struct EffectPresetInfo
{
    std::string id;
    std::string name;
    std::string source; // "factory", "factoryPack" (from a factory archive) or "custom"
    std::map<std::string, double> parameters;
    std::vector<std::string> parameterOrder; // a registry factory preset's apply order, if it has one
};

/// A resource slot an effect surfaces (the catalog's exposedResources): a composite's inner amp or
/// cab, the IR Cabinet's A and B, a Custom Effect's guest files.
struct ExposedResourceInfo
{
    std::string resourceId; // the slot's id, sent back as exposedResourceId
    std::string displayName;
    std::string resourceType; // "nam", "ir", "wasm", "blob"...
    int resourceIndex = 0;    // where the node keeps its file
    bool allowBrowseFile = true;
    std::string parameterId;
    std::optional<double> parameterValue;
};

struct EffectTypeInfo
{
    std::string type;
    std::string name;
    std::string category;
    bool requiresResource = false;
    std::string resourceType;
    std::vector<EffectParamInfo> parameters;
    std::vector<EffectPresetInfo> presets;
    std::vector<ExposedResourceInfo> exposedResources;

    [[nodiscard]] const EffectParamInfo* FindParam(const std::string& key) const;
};

/// A blend of NAM models (the blend library, state.blendLibrary): what a blend node plays.
/// One model of a blend and the settings it was captured at (blendUtils.ts BlendModelMapping).
/// `parameters` holds the values 0..1; a definition from before them has only parameterId and
/// parameterValue, or neither.
struct BlendModelMapping
{
    std::string modelId;
    std::string parameterId;
    std::optional<double> parameterValue;
    std::map<std::string, double> parameters;
};

struct BlendSummary
{
    std::string id;
    std::string name;
    std::string category;                  // its gear: "amp", "pedal", "preamp", "full-rig", "cab" (or empty)
    std::string blendMode = "interpolate"; // "interpolate" or "snap"
    bool factory = false;
    std::string toneGroupTitle;
    std::size_t modelCount = 0;
    /// The models, in the definition's order: its mappings, else its plain model list.
    std::vector<BlendModelMapping> mappings;
    /// The parameters the definition lists, in its order (BlendMix.h MappedBlendParamIds).
    std::vector<std::string> parameters;
};

/// A saved Composite Effect definition (compositeLibrary): an inner graph surfaced as one effect.
struct CompositeSummary
{
    std::string id;
    std::string name;
    std::string category;
    std::string description;
    std::size_t effectCount = 0;
    std::size_t paramCount = 0;
    std::vector<std::string> innerEffectTypes;
    std::vector<std::string> innerBlendIds;
    CompositeEffectDefinition definition;
};

/// A Custom Effect saved to the library (customEffectLibrary): a WebAssembly module with its
/// name, settings and picture, added to a chain as a Custom Effect node that loads it.
struct CustomEffectEntry
{
    std::string id;
    std::string name;
    std::string category;
    std::string description;
    std::string moduleResourceType;
    std::string moduleResourceId;
    std::string thumbnailDataUrl;
    std::map<std::string, double> defaultParams;
};

struct ResourceUseItem
{
    std::string kind; // "preset", "blend", "composite", "effectPreset", "customEffect", "globalChain"
    std::string id;
    std::string name;
    std::string effectType;
};

struct LibraryResource
{
    std::string id;
    std::string type; // "nam", "ir", ...
    std::string name;
    std::string category;
    std::string description;
    std::string filePath;
    std::string hash;
    bool fileMissing = false;
    std::uint64_t fileSizeBytes = 0;
    bool inAppData = false;
    bool inAppDataKnown = false;
    bool inUse = false;
    std::vector<std::string> usedBy;
    std::vector<ResourceUseItem> usedByItems;
    int usedByCount = 0;
    std::vector<std::string> tags;
    nlohmann::json metadata = nlohmann::json::object();
};

struct ResourceStorageStats
{
    std::uint64_t appDataTotalBytes = 0;
    std::uint64_t appDataNamBytes = 0;
    std::uint64_t appDataIrBytes = 0;
    std::uint64_t appDataUnusedBytes = 0;
    std::uint64_t appDataUnusedNamBytes = 0;
    std::uint64_t appDataUnusedIrBytes = 0;
    int appDataUnusedCount = 0;
};

/// One level tuple from the signal diagnostics feed ("sld").
struct LevelReading
{
    double peakDb = -120.0;
    double rmsDb = -120.0;
    int clipCount = 0;
    bool clipped = false;
    int channelCount = 0; // 0: did not run last block
};

/// One node the signal diagnostics feed reports, from its roster ("sldRoster").
struct TelemetryNode
{
    std::string key;   // "<scope>::<nodeId>", as `TelemetryState::nodes` is keyed
    std::string scope; // "pre", "post", or the preset id
    std::string nodeId;
    std::string nodeType; // its effect type
};

struct TelemetryState
{
    LevelReading rawInput;
    LevelReading input;
    LevelReading output;

    /// Per node, keyed "<scope>::<nodeId>" as the engine keys dspPerformance: scope is
    /// "pre", "post", or the preset id.
    std::map<std::string, LevelReading> nodes;
    /// The roster those levels follow, in the engine's order.
    std::vector<TelemetryNode> roster;

    double dspLoadPercent = 0.0;
    int totalLatencySamples = 0;
    std::map<std::string, double> nodeProcessingUs;
    std::map<std::string, double> nodeLatencySamples; // keyed as nodeProcessingUs
    double totalProcessingUs = 0.0;
    std::optional<double> peakDspLoadPercent; // the worst block since the frame before
    double sampleRate = 0.0;
    unsigned frameCounter = 0;            // counts "sld" frames
    unsigned performanceFrameCounter = 0; // counts "dspPerformance" frames
};

/// One band of a multi-band effect, metered with its spectrum (sldS `b`): its range (0 for an
/// open end), how hard it is working (gain reduction, or drive past the clipper's knee; held at
/// its peak since the last frame), its level, and where its curve starts to act when the engine
/// sends it.
struct NodeSpectrumBand
{
    double lowHz = 0.0;
    double highHz = 0.0;
    double gainReductionDb = 0.0;
    double levelDb = -120.0;
    std::optional<double> thresholdDb;
};

/// One node's input spectrum behind an EQ curve (sldS): `binsDb` log-spaced from minHz to
/// maxHz, both ends included, tilted +3 dB/octave about 1 kHz so pink noise reads flat.
struct NodeSpectrum
{
    double minHz = 20.0;
    double maxHz = 20000.0;
    double floorDb = -96.0;
    double ceilingDb = 0.0;
    std::vector<double> binsDb;
    /// A node with band meters (the multi-band effects) sends its output's spectrum, on the same
    /// bins, and its bands, low band first (sldS `o` and `b`); both empty for any other node.
    std::vector<double> outputBinsDb;
    std::vector<NodeSpectrumBand> bands;
    double receivedAt = 0.0; // UiClient's clock; a spectrum that stops arriving is cleared
};

/// BS.1770 loudness of a node's output or the app's output (sldL); each empty until its window
/// has filled, for silence, or (integrated) until anything has passed the gates.
struct LoudnessReading
{
    std::optional<double> momentaryLufs;
    std::optional<double> shortTermLufs;
    std::optional<double> integratedLufs;
    double integratedSeconds = 0.0;
    double receivedAt = 0.0;
};

/// A Signal Analyzer node's frame (sldA), with the display ranges its roster gave.
struct AnalyzerFrame
{
    double peakPercent = 0.0;
    double rmsPercent = 0.0;
    double rmsDbu = 0.0;
    double rmsDbv = 0.0;
    double rmsVolts = 0.0;
    std::optional<double> momentaryLufs;
    std::optional<double> shortTermLufs;
    std::optional<double> integratedLufs;
    int activeChannelCount = 0;
    bool stereo = false;
    bool loudnessValid = false;
    std::vector<double> spectrogramDb;
    std::vector<double> barkDb;
    double timeMs = 0.0;
};

/// The ranges every analyzer frame is drawn against: [minDb, maxDb, minHz, maxHz].
struct AnalyzerRanges
{
    std::array<double, 4> spectrogram{-96.0, 0.0, 20.0, 20000.0};
    std::array<double, 4> bark{-96.0, 0.0, 20.0, 20000.0};
};

/// Where a 3D Spatial node's source is right now (spatialPosition), for its panner's puck.
struct SpatialPosition
{
    double azimuth = 0.0;
    double elevation = 0.0;
    double distance = 1.5;
    double itdUs = 0.0;
    double ildDb = 0.0;
    double rateHz = 0.0;
    bool moving = false;
    /// Counts the spatialPosition messages, so a view adds one point to its trail per message
    /// however often it is synced.
    std::uint64_t serial = 0;
};

/// One band of a Multi-band Gate's listen.
struct GateLearnBandStatus
{
    std::optional<double> levelDb;
    std::optional<double> noiseFloorDb;
    std::optional<double> spreadDb;
    std::optional<double> thresholdDb;
};

/// A noise gate Learn's progress (gateLearnStatus).
struct GateLearnStatus
{
    std::string state; // listening, done, failed, cancelled
    double progress = 0.0;
    std::optional<double> levelDb;
    std::optional<double> noiseFloorDb;
    std::optional<double> spreadDb;
    std::optional<double> thresholdDb;
    std::string reason;
    // A Multi-band Gate's listen, low band first, in place of the single figures above; empty for
    // the noise gate. The bands' last learned noise floors are kept under the live levels.
    std::vector<GateLearnBandStatus> bands;
};

// ── MIDI and automation (Topic::Automation) ─────────────────────────────────────────────
// The engine's automation slots: each drives one address ("global.inputTrim",
// "node.<effectType>.<param>", "setlist.bankUp") from the DAW, a MIDI mapping or keys.

/// A slot's MIDI mapping. eventType: 0 CC, 1 Program Change, 2 Note On, 3 Note Off, 4 Pitch
/// Bend; channel 0-15, or -1 for any; mode: 0 Absolute, 1 Relative, 2 Toggle, 3 Pickup.
struct AutomationMidiMap
{
    int eventType = 0;
    int channel = 0;
    int controller = 0;
    int mode = 0;
    double sensitivity = 0.1;
    double pickupRange = 0.1;
};

/// A key that fires a slot: mode 0 Trigger, 1 Set Value (to `value`, 0..1).
struct AutomationKeyMap
{
    std::string key; // as a DOM KeyboardEvent.key names it, lower case for one character
    int mode = 0;
    double value = 0.0;
};

struct AutomationSlotInfo
{
    std::string slotId; // "default.inputLevel", "custom.3", "preset.2"
    std::string label;
    std::string address;
    std::string nodeSelector;
    bool isDefault = false;
    std::string presetId; // set for a per-preset MIDI mapping, live only while that preset is active
    double value = 0.0;
    std::optional<AutomationMidiMap> midiMap;
    std::vector<AutomationKeyMap> keyMap;
};

/// An address the engine's registry offers (the global and setlist ones; node addresses are
/// built from the effect catalog).
struct AutomationRegistryEntry
{
    std::string address;
    std::string label;
    std::string unit;
    double min = 0.0;
    double max = 1.0;
    bool isStepped = false;
    bool isTrigger = false;
};

/// One incoming MIDI event, as the MIDI Log shows it.
struct MidiLogEntry
{
    double receivedAt = 0.0; // UiClient's clock (Tick), seconds
    std::string clock;       // the wall clock then, "HH:MM:SS.mmm", as the log shows it
    std::string type;        // "CC", "NoteOn", ...
    int channel = 0;         // 0-15
    int data1 = 0;
    int data2 = 0;
};

/// What a MIDI learn captured (midiLearnCapture).
struct MidiLearnCaptureInfo
{
    std::string slotId;
    int eventType = 0;
    int channel = 0;
    int controller = 0;
};

struct AutomationState
{
    bool loaded = false; // the engine has sent its slots and registry
    std::vector<AutomationSlotInfo> slots;
    std::vector<AutomationRegistryEntry> registry;
    int maxCustomSlots = 16;
    int maxPresetSlots = 16;
    /// The slot the engine's key learn waits on (armKeyLearn), empty when none.
    std::string keyLearnSlotId;
    /// The slot this UI armed for MIDI learn, until a capture or a cancel. One listens at a time.
    std::string midiLearnSlotId;
    /// The learn that completed last; a UI announces it once and clears it.
    std::optional<MidiLearnCaptureInfo> capture;
    /// Whether this UI asked the engine for the MIDI Log, and what it has sent, oldest first
    /// (the last kMidiLogLimit kept).
    bool midiLogEnabled = false;
    std::vector<MidiLogEntry> midiLog;
    static constexpr std::size_t kMidiLogLimit = 500;

    [[nodiscard]] const AutomationSlotInfo* FindSlot(const std::string& slotId) const;
    [[nodiscard]] const AutomationRegistryEntry* FindRegistryEntry(const std::string& address) const;
};

/// The analysis feeds, keyed as the meters key nodes (NodeFeedKey: "pre::id", "post::id",
/// "<presetId>::id"). Topic::Analysis.
struct AnalysisState
{
    std::map<std::string, NodeSpectrum> spectra;
    std::map<std::string, LoudnessReading> loudness;
    LoudnessReading outputLoudness;
    std::map<std::string, AnalyzerFrame> analyzers; // by node id
    AnalyzerRanges analyzerRanges;
    std::map<std::string, SpatialPosition> spatial;
    std::map<std::string, GateLearnStatus> gateLearn; // "global::global_gate" for the global gate
};

struct TunerState
{
    bool active = false;
    bool liveMode = true;
    double referenceFrequency = 440.0;
    bool detected = false;
    std::string noteName;
    int octave = 0;
    double frequency = 0.0;
    double centOffset = 0.0;
    double confidence = 0.0;
    /// The input level over the reading, and, while the Scale Guide listens for chords, the
    /// input's energy per pitch class (C first). `readings` counts every update, so a view can
    /// tell a new reading from the same one.
    double levelDb = -120.0;
    bool hasChroma = false;
    std::array<float, 12> chroma{};
    /// While the Scale Guide listens: what it heard, whatever it shows (the key, in Chords the chord).
    scaleguide::Heard heard;
    std::uint64_t readings = 0;
};

struct MetronomeState
{
    double bpm = 120.0;
    bool enabled = false;
    bool editable = true;
    std::string source = "app";
    double volumeDb = -12.0;
    double pan = 0.0;
    std::string clickType;
    std::string beatPattern;
    int timeSigNum = 4;
    int timeSigDen = 4;
    std::string grouping;
    std::string subdivision;
    std::vector<std::pair<std::string, std::string>> clickTypes; // id, label
    std::vector<std::pair<std::string, int>> subdivisions;       // id, ticks per beat

    // The last beat the engine reported, for the beat display.
    int beatIndex = -1;
    int beatsPerBar = 4;
    std::string beatLevel;
    unsigned beatCounter = 0;
};

/// One preset in the Multi-Rig mix.
struct MixerSlot
{
    std::string name;
    double mix = 1.0; // 0..1
    double pan = 0.0; // -1..1
    bool mute = false;
    bool solo = false;
    std::string inputSource = "all"; // "all", "input1", "input2"
    bool unsaved = false;            // the rig has changes its preset does not
};

/// A saved Multi-Rig (compositePresetList).
struct CompositePreset
{
    std::string id;
    std::string name;
    std::string description;
    std::vector<std::string> tags;
    std::vector<std::string> presetIds; // its slots, in order
    double mixGainDb = 0.0;
};

struct MixerState
{
    double masterGain = 1.0;
    double mixGainDb = 0.0; // the Multi-Rig's own level
    bool limiterEnabled = false;
    /// What this instance runs for Full Level on Mono Outputs; a plugin instance keeps its own
    /// from when it was added. Unknown until a full state says.
    std::optional<bool> monoOutputUnity;
    std::vector<std::string> activePresetIds;
    std::map<std::string, std::string> presetNames;
    std::map<std::string, MixerSlot> slots; // by preset id

    std::vector<CompositePreset> compositePresets;
    bool compositePresetsKnown = false;
    /// The Multi-Rig last saved or loaded; it stands while the mix holds the same presets.
    std::string loadedCompositeId;
};

/// The saved Multi-Rig the mix is, while its membership is unchanged since it was saved or
/// loaded; empty otherwise (the web UI then offers Save rather than Update and Delete).
[[nodiscard]] const CompositePreset* LoadedComposite(const MixerState& mixer);

// ── Input levelling (Topic::InputLevelling) ─────────────────────────────────────────────

/// One trained guitar: the peak it produced and the trim that brings it to the target.
struct InputLevellingProfile
{
    std::string id;
    std::string name;
    std::string description;
    std::optional<double> capturedPeakDbfs;
    double targetPeakDbfs = -12.0;
    double gainDb = 0.0;
    std::string createdAt;
    std::string updatedAt;
};

/// "inputLevellingTraining": the raw input as the engine hears it while a profile is trained.
struct InputLevellingTraining
{
    bool active = false;
    std::optional<double> livePeakDbfs;
    std::optional<double> capturedPeakDbfs;
    std::optional<double> recommendedTrimDb;
    bool clipped = false;
};

struct InputLevellingState
{
    bool known = false; // an "inputLevelling" has arrived
    std::vector<InputLevellingProfile> profiles;
    std::string activeId; // empty: no levelling
    bool trainingActive = false;
    double targetPeakDbfs = -12.0;
    double maxTrimDb = 24.0;
    InputLevellingTraining training;
    /// The last "inputLevellingSaved"; `serial` counts them, so a dialog can tell a new one.
    int saveSerial = 0;
    bool saveOk = false;
    std::string saveMessage;

    [[nodiscard]] const InputLevellingProfile* Find(const std::string& id) const;

    [[nodiscard]] const InputLevellingProfile* Active() const
    {
        return Find(activeId);
    }
};

struct DeviceState
{
    bool known = false;     // an audioDeviceState has arrived
    bool available = false; // false in a plugin: the host owns the devices
    std::string error;
    nlohmann::json state = nlohmann::json::object();
    double inputLevelDb = -100.0;
    int xruns = -1;
};

struct DemoClip
{
    std::string id; // a built-in clip's id, or "riff:<takeId>"
    std::string title;
    std::string takeId; // set for a favourite riff, played through previewRiffTake
};

struct DemoState
{
    std::vector<DemoClip> clips;     // the built-in clips (ui/demo/clips.json)
    std::vector<DemoClip> riffClips; // favourite riffs from the riff library, as the web UI lists them
    bool playing = false;
    std::string title;
    std::string previewId; // what is playing: a clip's id, a riff take's id, or the captured take's
    std::string lastRenderPath;
    // The Scale Guide's Play (`scaleGuidePlayback`): when each note falls, and the client's clock
    // when that was told. Empty until the playing position's notes arrive.
    scaleguide::Playback scaleGuide;
    double scaleGuideAt = 0.0;
};

// ── Riffs (Topic::Riffs) ────────────────────────────────────────────────────────
// The riff library and the take being captured, as the engine reports them
// (PluginControllerRiffs.cpp; the web UI's riffLibrary.ts).

struct RiffTake
{
    std::string id;
    std::string filePath;
    double durationSec = 0.0;
    double fullDurationSec = 0.0;
    double trimStartRatio = 0.0;
    double trimEndRatio = 1.0;
    int bars = 0;
    double tempoBpm = 0.0;
    int timeSigNum = 4;
    int timeSigDen = 4;
    bool metronomeClickEnabled = true;
    std::string beatPattern;
    std::string presetId;
    std::string presetName;
    std::string createdAt;
};

struct Riff
{
    std::string id;
    std::string title;
    std::vector<std::string> categories;
    std::vector<std::string> tags;
    std::string notes;
    bool favorite = false;
    bool used = false;
    std::string usedSongTitle;
    std::string preferredTakeId;
    std::vector<RiffTake> takes;

    /// The preferred take, else the first; null when the riff has none.
    [[nodiscard]] const RiffTake* PreferredTake() const;
};

/// The take being captured, or the one captured and not yet saved (the "pending" take).
struct RiffCapture
{
    enum class Phase
    {
        Idle,  // nothing pending
        Armed, // counting in, or waiting for the first note
        Recording,
        Complete // a take waits to be trimmed, previewed and saved
    };
    Phase phase = Phase::Idle;
    std::string takeId;
    double tempoBpm = 0.0;
    int timeSigNum = 4;
    int timeSigDen = 4;
    int bars = 0; // armed: the most it can hold; complete: its length in bars
    std::int64_t capturedSamples = 0;
    double sampleRate = 0.0;
    bool hasAudio = false;
    std::vector<float> peaks;               // 0..1; while recording, over the whole buffer the take can fill
    std::int64_t barAlignOffsetSamples = 0; // where the first bar starts, from an armed capture
    std::string source;                     // "", "import", "trim", "editLoad", "looper" or "autoRecord"
    double trimStartRatio = 0.0;            // where an "autoRecord" take's last performance is
    double trimEndRatio = 1.0;
    std::string originalTakeId; // editLoad: the library take it came from
    int serial = 0;             // counts takes made complete, so a view can reset its markers
};

/// Waveform & duration loaded on demand when Edit Riff -> Advanced opens, kept separate from
/// RiffCapture so editing a library riff never leaks into New Riff.
struct RiffEditAudio
{
    std::string takeId;
    double fullDurationSec = 0.0;
    double sampleRate = 0.0;
    double trimStartRatio = 0.0;
    double trimEndRatio = 1.0;
    std::vector<float> peaks;
    int serial = 0;
};

struct RiffState
{
    bool known = false; // a riff library has arrived
    std::string path;
    std::vector<Riff> riffs;
    RiffCapture capture;
    RiffEditAudio editAudio;
    int savedSerial = 0;   // counts "riffSaved", so a dialog can close on its own save
    int updatedSerial = 0; // counts "riffUpdated", so the edit dialog can close on its own save
    int exportSerial = 0;  // counts "riffExported" / "riffExportFailed"
    std::string lastSavedRiffId;

    [[nodiscard]] const Riff* Find(const std::string& riffId) const;
};

// ── Auto Record (Topic::AutoRecord) ─────────────────────────────────────────────

/// The last minutes of dry guitar, held by the engine to be kept after they were played.
struct AutoRecord
{
    bool available = false; // the standalone app, with the Riff Library on
    bool enabled = false;
    int seconds = 0;            // the length chosen
    int filledSeconds = 0;      // how much is held
    int performanceSeconds = 0; // and how much of it is the last thing played
    int performanceBars = 0;    // the whole bars Keep and Continue would save of that

    [[nodiscard]] bool On() const
    {
        return available && enabled;
    }

    [[nodiscard]] bool CanKeep() const
    {
        return On() && filledSeconds >= 1;
    }

    [[nodiscard]] bool CanSaveBars() const
    {
        return On() && performanceBars >= 1;
    }
};

// ── Looper (Topic::Looper) ──────────────────────────────────────────────────────
// As the engine reports it (LooperServiceMessages.cpp BuildState and BuildLayers,
// LooperService.cpp's feeds); docs/user-interface.md has the fields.

struct LooperLayer
{
    std::string id;
    std::string title;
    int order = 0;
    bool recording = false;
    double level = 1.0;   // 0..2
    double balance = 0.0; // -1..1
    bool muted = false;
    bool solo = false;
    std::string presetName;
    bool toneChanged = false;
    std::string wetSource = "live"; // "live" or "reamp"
    bool canRevert = false;
    double retoneProgress = -1.0; // 0..1 while it is re-amped, else -1
    std::vector<float> peaksL;    // 256 buckets across the loop, once the layer is finished
    std::vector<float> peaksR;
};

struct LooperSettings
{
    bool enabled = false;
    int maxSeconds = 60;
    int memoryBudgetMb = 512;
    double level = 1.0;
    std::string start = "press"; // "press" or "armed"
    std::string length = "free"; // "free" or "bars"
    int bars = 4;
    int countInBars = 1;
    bool clickWhileRecording = true;
    std::string afterRecord = "play"; // "play" or "overdub"
    double armThresholdDb = -50.0;
    double alignOffsetMs = 0.0;
};

struct LooperProject
{
    std::string id;
    std::string title;
    std::string modified;
    double lengthSec = 0.0;
    int layerCount = 0;
    double tempoBpm = 0.0;
    int bars = 0;
};

struct LooperState
{
    bool known = false;     // a looperState has arrived
    bool available = false; // the standalone app only
    std::string state = "empty";
    bool playing = false;
    double positionSec = 0.0;
    double positionAt = 0.0; // when positionSec was reported (LooperClockNow)
    double lengthSec = 0.0;
    bool canUndo = false;
    bool canRedo = false;
    int layerCount = 0;
    double memoryMb = 0.0;
    bool tempoLocked = false;
    bool click = false;
    double clickBar = 0.0;
    int bars = 0;     // a Bars loop's length, else 0
    int barIndex = 0; // 1-based
    double tempoBpm = 0.0;
    int countInBeatsLeft = 0;
    double armWaitingSec = -1.0;
    double recordedSec = 0.0;
    LooperSettings settings;
    std::string projectId;
    std::string projectTitle;
    bool dirty = false;
    bool recoverable = false;
    std::vector<LooperLayer> layers; // newest first
    std::vector<float> livePeaks;    // the take being recorded, 256 buckets
    std::vector<LooperProject> projects;
    /// Riffs on their way in as layers, rendered one at a time, and how far the first has come (0..1).
    int addingRiffs = 0;
    double addingRiffProgress = 0.0;
};

// ── Practice Tool (Topic::PracticeTool) ────────────────────────────────────────
// The backing track as the engine reports it (PracticeToolService.cpp:
// practiceToolFileLoaded, practiceToolTransportState, practiceToolPlaybackEnded). Loops,
// faders and projects are the UI's (uiclient/PracticeTool.h), as in the web UI.

struct PracticeToolStemChannel
{
    std::string id;
    std::string label;
    double gain = 1.0;
    bool muted = false;
    bool solo = false;
    std::vector<float> waveformPeaks;
};

struct PracticeToolStemsState
{
    bool engineAvailable = false;
    bool modelDownloaded = false;
    bool cachedAvailable = false;
    std::string status = "idle"; // "idle" | "downloading" | "separating" | "ready" | "error"
    double progress = 0.0;
    std::string stage;
    std::string error;
    std::vector<PracticeToolStemChannel> stems;
};

struct PracticeToolSmartMetronomeState
{
    bool enabled = false;
    bool valid = false;
    double bpm = 120.0;
    double effectiveBpm = 120.0;
    int timeSigNum = 4;
    int timeSigDen = 4;
    double offsetSec = 0.0;
    double confidence = 0.0;
    bool fromDrums = false;
};

struct PracticeToolTabState
{
    std::string id;
    std::string fileName;
    std::string dataBase64;
    std::string error;
    int generation = 0;
};

struct PracticeToolTrack
{
    std::string filePath; // a real path, or a bare file name for one loaded from bytes
    std::string title;
    double durationSec = 0.0;
    std::vector<float> peaksL, peaksR;
    int loads = 0; // counts practiceToolFileLoaded: a change is a new track
    bool playing = false;
    double positionSec = 0.0;
    double positionAt = 0.0; // when positionSec was reported (LooperClockNow)
    int endings = 0;         // counts practiceToolPlaybackEnded
    PracticeToolStemsState stems;
    PracticeToolSmartMetronomeState smartMetronome;
    PracticeToolTabState tab;
};

struct Language
{
    std::string code;
    std::string name;
};

struct Environment
{
    bool standalone = true;
    bool audioDeviceSettings = false;
    /// The app has MIDI ports of its own to choose, which it can without audio devices to choose.
    bool midiDeviceSettings = false;
    /// The host can build either editor and picks one by guitarfx::kNativeEditorSettingKey.
    bool nativeEditor = false;
    /// It builds only the native UI (IPluginHost::NativeEditorOnly): no way back to the web UI.
    bool nativeEditorOnly = false;
    /// The host can show its editors in tabs (guitarfx::kCompareEditorsSettingKey, a debug setting).
    bool compareEditors = false;
    std::string language = "en";     // what the engine chose when it started
    std::vector<Language> languages; // to offer in Settings
    std::string version;
    std::string os;
    std::string cpu;
};

struct Notification
{
    enum class Kind
    {
        Info,
        Error,
        Alert, // too long to read before a toast goes: a notice with OK (the web's showAlert)
    };

    Kind kind = Kind::Info;
    std::string title;
    std::string detail;
};

/// A tone being installed from tone sharing ("installPresetArchives"), by the installedPacks
/// entry id it is recorded under. What is installed already is the setting itself.
struct ToneInstall
{
    enum class Status
    {
        Installing,
        Installed,
        Failed
    };

    Status status = Status::Installing;
    std::string detail;                 // why it failed
    std::vector<std::string> presetIds; // what it installed
};

/// The engine's answer to an importRemoteResource, by the request id it was sent with.
struct ResourceImport
{
    enum class Status
    {
        Importing,
        Imported,
        Failed
    };

    Status status = Status::Importing;
    std::string resourceType;
    std::string resourceId; // the library id it was stored under
    std::string detail;     // why it failed
};

/// One folder of model and IR files, as the engine lists it for the resource browser's Folder
/// tab (listResourceFolder, ResourceFolderScanner).
struct ResourceFolderListing
{
    struct Dir
    {
        std::string name, path;
    };

    struct File
    {
        std::string name, path, resourceType;
        std::string displayName, category;
        std::int64_t sizeBytes = 0;
        std::int64_t mtimeNs = 0;
        bool inLibrary = false;
        std::string libraryId;
        bool libraryCrossRef = false;
        std::string indexEntryId;
        std::string contentHash;
        std::string indexStatus; // "present" | "offline" | "missing" | ""
        int duplicateCount = 0;
        bool movedOrHasOtherCopy = false;
        std::vector<std::string> otherLocations;
        nlohmann::json externalMetadata = nlohmann::json::object();
        std::vector<std::string> tags;
        nlohmann::json metadata = nlohmann::json::object(); // filled in by resourceFolderMetadata
    };

    std::string path, parent, name;
    std::vector<Dir> dirs;
    std::vector<File> files;
    bool truncated = false;
    std::string error; // resourceFolderListingFailed
};

/// Result of a content-aware recursive query against local-index.db ("localIndexResults").
struct LocalIndexResults
{
    std::string requestId;
    std::string scope; // "subfolders" | "all"
    std::string folderPath;
    std::string status; // "" | "present" | "missing" | "offline"
    bool duplicatesOnly = false;
    std::vector<ResourceFolderListing::File> files;
    std::vector<std::pair<std::string, int>> tagCounts;
    /// Paging (the engine's extended queryLocalIndex): how many entries match before the page was
    /// cut, where this page starts, and whether more follow. `total` is -1 from an engine that
    /// does not page, whose reply is then everything there is.
    int total = -1;
    int offset = 0;
    bool hasMore = false;
};

/// What a delete, a bulk delete or "Remove unused" did ("resourceCleanupResult"). `serial` counts
/// the results received, so a page can tell a new one from the one it has shown.
struct ResourceCleanupResult
{
    int requested = 0;
    int removed = 0;
    int skipped = 0;
    int skippedUsed = 0;
    int serial = 0;
};

/// What the engine's input and output can carry ("inputModeChanged"), for the input mode control
/// (InputModePresentation.h): a mode they cannot deliver is greyed, and a fallback is said.
struct LocalIndexCategoryCount
{
    std::string resourceType; // "nam" | "ir"
    std::string category;
    int count = 0;
};

struct LocalIndexFacets
{
    bool known = false;
    std::vector<LocalIndexCategoryCount> categories;
    std::vector<std::pair<std::string, int>> tagCounts;
    std::vector<std::pair<std::string, int>> namTagCounts;
    std::vector<std::pair<std::string, int>> irTagCounts;
};

struct LocalIndexStatus
{
    bool known = false;
    bool maintenanceAvailable = false;
    bool running = false;
    std::int64_t scanned = 0;
    std::int64_t hashed = 0;
    std::int64_t skipped = 0;
    std::int64_t totalEntries = 0;
    std::int64_t presentLocations = 0;
    std::int64_t offlineLocations = 0;
    std::int64_t missingLocations = 0;
    std::int64_t duplicateEntries = 0;
    LocalIndexFacets facets;
};

using InputCapabilities = input_mode::Capabilities;

/// Sustained audio noticed on the unselected mono input channel ("otherInputSignalDetected").
struct OtherInputHint
{
    int activeChannel = -1;    // 0 = Input 1, 1 = Input 2, -1 = none
    int selectedChannel = -1;  // 0 = Input 1, 1 = Input 2
    std::string suggestedMode; // "mono1" or "mono2"
    std::uint64_t serial = 0;  // bumped on every otherInputSignalDetected message
};

struct ClientState
{
    bool haveState = false;
    Environment environment;
    nlohmann::json appSettings = nlohmann::json::object();
    nlohmann::json uiSettings = nlohmann::json::object();
    nlohmann::json uiViewState = nlohmann::json::object();
    std::string theme = "dark";

    /// Nodes whose third-party plugin is loading: from the request until the engine answers
    /// (hostedPluginResourceLoadCompleted or Failed) or the file dialog is cancelled.
    std::set<std::string> pluginLoadsPending;

    /// Why a node's plugin did not load (hostedPluginResourceLoadFailed), by node, until the node
    /// loads one or asks for another.
    struct PluginLoadFailure
    {
        std::string resourceId;
        std::string filePath;
        std::string message;
        std::string errorCode;
    };

    std::map<std::string, PluginLoadFailure> pluginLoadFailures;

    // The active preset (the engine's working copy) and where it came from.
    std::optional<Preset> activePreset;
    std::string activePresetId;

    /// A preset archive opened as a session-only library (startPresetArchiveSession): while it
    /// lasts the library holds only the archive's presets. Every state carries it; none is null.
    struct PresetArchiveSession
    {
        std::string archiveName;
        std::string archiveKey;
        int presetCount = 0;
    };

    std::optional<PresetArchiveSession> presetArchiveSession;
    std::string activeSceneId;
    bool activePresetDirty = false;
    std::vector<std::string> missingNodeResources;

    // The preset library, in the engine's order (preset stepping follows it).
    std::vector<PresetSummary> presetList;
    std::vector<PresetFolder> presetFolders;
    std::string activePresetFolderId = "__all__";
    std::vector<std::string> presetFavorites;
    nlohmann::json presetRatings = nlohmann::json::object();
    std::vector<std::string> presetRecents;

    std::vector<Setlist> setlists;
    std::string activeSetlistId;
    int setlistCursor = 0;

    std::vector<EffectTypeInfo> catalog;
    std::map<std::string, std::vector<EffectPresetInfo>> customEffectPresets; // by effect type
    /// Factory presets a factory archive ships, choosing its models, IRs and blends; by effect type.
    std::map<std::string, std::vector<EffectPresetInfo>> factoryPackEffectPresets;

    std::map<std::string, std::vector<LibraryResource>> resources; // by resource type
    /// The engine has sent the library at least once (an empty one has no types in `resources`).
    bool resourcesKnown = false;
    ResourceStorageStats resourceStorage;
    std::vector<BlendSummary> blends;
    std::vector<CompositeSummary> composites;
    std::vector<CustomEffectEntry> customEffects; // the saved Custom Effects (Topic::Catalog)

    /// What uses each library resource, by "type:id", as queryResourceUsage answered.
    struct ResourceUsage
    {
        bool inUse = false;
        std::string detail; // e.g. "Used by preset Clean Bass"
    };

    std::map<std::string, ResourceUsage> resourceUsage;

    GlobalSignalChainConfig globalChain;
    InputCapabilities inputCapabilities;
    OtherInputHint otherInputHint;
    bool outputMuted = false;
    MixerState mixer;

    TelemetryState telemetry;
    AnalysisState analysis;
    AutomationState automation;
    TunerState tuner;
    MetronomeState metronome;
    DeviceState device;
    DemoState demo;
    InputLevellingState inputLevelling;
    RiffState riffs;
    LooperState looper;
    AutoRecord autoRecord;
    PracticeToolTrack practiceTool;
    LayoutState layouts; // custom effect layouts and their images (Topic::EffectLayouts)

    std::map<std::string, ToneInstall> toneInstalls;
    std::map<std::string, ResourceImport> resourceImports; // by request id (Topic::Resources)
    ResourceFolderListing resourceFolder;                  // the folder last listed (Topic::ResourceFolders)
    LocalIndexStatus localIndex;                           // local-index.db status (Topic::ResourceFolders)
    LocalIndexResults localIndexResults;                   // last recursive/health index query (Topic::ResourceFolders)
    ResourceCleanupResult resourceCleanup;                 // the last delete or cleanup's outcome (Topic::Resources)
    std::string pickedResourceFolder;                      // a folder the user just picked to add, until taken
    /// Folder files' content hashes the engine worked out (resourceFileContentHash), by
    /// FolderPathKey; "" when the file could not be read (Topic::ResourceFolders).
    std::map<std::string, std::string> resourceFileHashes;

    [[nodiscard]] const EffectTypeInfo* FindEffectType(const std::string& type) const;
    [[nodiscard]] const PresetSummary* FindPresetSummary(const std::string& id) const;
    // Not "FindResource": <windows.h> defines that as a macro in the JUCE translation units.
    [[nodiscard]] const LibraryResource* FindLibraryResource(const std::string& type, const std::string& id) const;

    /// The active scene's title, or empty when the preset has one unnamed scene.
    [[nodiscard]] const PresetScene* ActiveScene() const;

    /// Makes the active preset's working graph the active scene's, as the web UI's
    /// selectPresetScene does. The engine sends a preset with scenes and no working graph of its
    /// own, so parsing it leaves the first scene's chain in `graph`; without this every scene past
    /// the first showed (and edited, as far as the user could see) the first scene's chain.
    void UseActiveSceneGraph();
};
} // namespace guitarfx::uiclient
