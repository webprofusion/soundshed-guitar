/**
 * AutomationSlotTable.cpp — Manages all automation slots and the apply dispatch.
 *
 * Loading and saving the slots as JSON is in AutomationSlotTableJson.cpp.
 */

#include "automation/AutomationSlotTable.h"
#include "dsp/EffectProcessor.h"
#include "dsp/MultiPresetMixer.h"
#include "dsp/EffectRegistry.h"
#include "dsp/ParamTaper.h"
#include "dsp/SignalGraphExecutor.h"
#include "presets/PresetTypes.h"

#include <algorithm>
#include <cmath>

namespace guitarfx
{
namespace
{
bool IsBypassParam(const std::string& paramId)
{
    return paramId == "bypassed" || paramId == "bypass" || paramId == "enabled";
}

/// Whether `node.input.gainDb` / `node.output.gainDb` — the chain's Input and Output nodes.
/// They are routing, not effects, so the EffectRegistry declares nothing for them and the
/// range for their one parameter comes from PresetTypes.h instead.
bool IsBoundaryGainNodeParam(const std::string& effectType, const std::string& paramId)
{
    return paramId == kBoundaryGainParam && (effectType == kNodeTypeInput || effectType == kNodeTypeOutput);
}

/// Maps a slot's 0..1 value onto a parameter's range along its taper, snapped to the range's
/// step, or to a whole index for an enum. A log taper sweeps a frequency by octaves, so an
/// expression pedal spends its travel evenly across the range as it is heard.
double DenormalizeNodeParam(const ParamRange& range, bool isEnum, double normalized,
                            ParamTaper taper = ParamTaper::Linear)
{
    double native = TaperPositionToValue(taper, range.minValue, range.maxValue, normalized);

    if (range.step > 0.0)
    {
        native = range.minValue + std::round((native - range.minValue) / range.step) * range.step;
    }
    else if (isEnum)
    {
        native = std::round(native);
    }

    return std::clamp(native, std::min(range.minValue, range.maxValue), std::max(range.minValue, range.maxValue));
}

/// Whether a mapping listens to this MIDI control. A NoteOn mapping also hears its key's
/// release, which arrives as NoteOff.
/// How far a value the plugin stores must move from a slot's own to be news to the host: a
/// host's value that comes back through a native unit and out again lands within rounding of it.
constexpr float kPluginEditTolerance = 1.0e-5f;

bool ListensTo(const MidiControlMap& map, MidiControlMap::EventType eventType, int channel, int controller)
{
    const bool typeMatches = map.eventType == eventType || (map.eventType == MidiControlMap::EventType::NoteOn &&
                                                            eventType == MidiControlMap::EventType::NoteOff);
    return typeMatches && map.controller == controller && (map.channel == -1 || map.channel == channel);
}
} // namespace

// ── AutomationSlot copy helpers ──────────────────────────────────────────
//
// A copy is not in the table, so it does not take dawValue: the constructor leaves it unset and
// assignment keeps the target's. A move does take it, which is what keeps a slot joined to its
// DAW parameter as the vector reallocates or erases around it. The moves are written out below:
// defaulted ones are deleted (std::atomic cannot move), and the vector then used the copies.

AutomationSlot::AutomationSlot(const AutomationSlot& other)
    : slotId(other.slotId), label(other.label), address(other.address), nodeSelector(other.nodeSelector),
      isDefault(other.isDefault), presetId(other.presetId), midiMap(other.midiMap), keyMaps(other.keyMaps),
      nodeBinding(other.nodeBinding), value(other.value.load()), hostValue(other.hostValue.load()),
      lastSource(other.lastSource.load()), lastNormalized(other.lastNormalized.load()),
      lastToggleGate(other.lastToggleGate.load()), pendingApply(other.pendingApply.load())
{
}

AutomationSlot& AutomationSlot::operator=(const AutomationSlot& other)
{
    if (this != &other)
    {
        slotId = other.slotId;
        label = other.label;
        address = other.address;
        nodeSelector = other.nodeSelector;
        isDefault = other.isDefault;
        presetId = other.presetId;
        midiMap = other.midiMap;
        keyMaps = other.keyMaps;
        nodeBinding = other.nodeBinding;
        value.store(other.value.load());
        StoreHostValue(other.hostValue.load());
        lastSource.store(other.lastSource.load());
        lastNormalized.store(other.lastNormalized.load());
        lastToggleGate.store(other.lastToggleGate.load());
        pendingApply.store(other.pendingApply.load());
    }

    return *this;
}

AutomationSlot::AutomationSlot(AutomationSlot&& other) noexcept
    : slotId(std::move(other.slotId)), label(std::move(other.label)), address(std::move(other.address)),
      nodeSelector(std::move(other.nodeSelector)), isDefault(other.isDefault), presetId(std::move(other.presetId)),
      midiMap(std::move(other.midiMap)), keyMaps(std::move(other.keyMaps)), nodeBinding(std::move(other.nodeBinding)),
      value(other.value.load()), hostValue(other.hostValue.load()), lastSource(other.lastSource.load()),
      lastNormalized(other.lastNormalized.load()), lastToggleGate(other.lastToggleGate.load()),
      pendingApply(other.pendingApply.load()), dawValue(other.dawValue)
{
    other.dawValue = nullptr;
}

AutomationSlot& AutomationSlot::operator=(AutomationSlot&& other) noexcept
{
    if (this != &other)
    {
        slotId = std::move(other.slotId);
        label = std::move(other.label);
        address = std::move(other.address);
        nodeSelector = std::move(other.nodeSelector);
        isDefault = other.isDefault;
        presetId = std::move(other.presetId);
        midiMap = std::move(other.midiMap);
        keyMaps = std::move(other.keyMaps);
        nodeBinding = std::move(other.nodeBinding);
        value.store(other.value.load());
        hostValue.store(other.hostValue.load());
        lastSource.store(other.lastSource.load());
        lastNormalized.store(other.lastNormalized.load());
        lastToggleGate.store(other.lastToggleGate.load());
        pendingApply.store(other.pendingApply.load());
        // The slot moves, and its parameter with it; the cell this one had is no longer its own.
        dawValue = other.dawValue;
        other.dawValue = nullptr;
    }

    return *this;
}

void AutomationSlot::SetValue(float normalized, AutomationSource src)
{
    StoreValue(normalized);
    lastSource.store(static_cast<int>(src));
    pendingApply.store(true);
}

void AutomationSlot::StoreValue(float normalized)
{
    value.store(normalized);
    StoreHostValue(normalized);
}

void AutomationSlot::StoreHostValue(float normalized)
{
    hostValue.store(normalized);

    if (dawValue)
    {
        dawValue->store(normalized, std::memory_order_relaxed);
    }
}

// ── AutomationSlotTable ───────────────────────────────────────────────────

std::vector<AutomationSlot> AutomationSlotTable::MakeDefaultSlots()
{
    std::vector<AutomationSlot> slots;
    slots.reserve(std::size(kDefaultSlots));

    for (const auto& def : kDefaultSlots)
    {
        AutomationSlot slot;
        slot.slotId = def.slotId;
        slot.address = def.address;
        slot.label = def.label;
        slot.isDefault = true;
        slots.push_back(std::move(slot));
    }

    return slots;
}

AutomationSlotTable::AutomationSlotTable() : mSlots(MakeDefaultSlots())
{
}

AutomationSlotTable::~AutomationSlotTable() = default;

void AutomationSlotTable::InitializeRegistry(
    MultiPresetMixer& mixer, const std::function<double()>& getSetlistCursor,
    const std::function<void(int)>& applySetlistPresetByIndex, const std::function<void(int)>& bankUp,
    const std::function<void(int)>& bankDown, const std::function<int()>& getSetlistLength,
    const std::function<int()>& getSetlistBankBase, const std::function<void(int)>& selectSetlistBank,
    const std::function<int()>& getSetlistBankNumber, const std::function<void(int)>& selectSceneByIndex,
    const std::function<int()>& getActiveSceneIndex, const std::function<void(int)>& stepPreset,
    const std::function<void(bool)>& setTunerActive, const std::function<bool()>& getTunerActive,
    const std::function<void()>& keepAutoRecord)
{
    mMixer = &mixer;
    mGetSetlistCursor = getSetlistCursor;
    mApplySetlistPresetByIndex = applySetlistPresetByIndex;
    mBankUp = bankUp;
    mBankDown = bankDown;
    mGetSetlistLength = getSetlistLength;
    mGetSetlistBankBase = getSetlistBankBase;
    mSelectSetlistBank = selectSetlistBank;
    mGetSetlistBankNumber = getSetlistBankNumber;
    mSelectSceneByIndex = selectSceneByIndex;
    mGetActiveSceneIndex = getActiveSceneIndex;
    mStepPreset = stepPreset;
    mSetTunerActive = setTunerActive;
    mGetTunerActive = getTunerActive;
    mKeepAutoRecord = keepAutoRecord;

    // global.inputTrim
    {
        ParamRegistryEntry e;
        e.address = "global.inputTrim";
        e.label = "Input Trim";
        e.unit = "dB";
        e.minValue = -40.0;
        e.maxValue = 20.0;
        e.get = [this]() { return mMixer ? mMixer->GetGlobalChainConfig().inputGain : 0.0; };
        e.apply = [this](double v, bool) {
            if (mMixer)
            {
                mMixer->SetGlobalInputGain(v);
            }
        };
        mRegistry.Register(e);
    }

    // global.outputTrim
    {
        ParamRegistryEntry e;
        e.address = "global.outputTrim";
        e.label = "Output Trim";
        e.unit = "dB";
        e.minValue = -40.0;
        e.maxValue = 20.0;
        e.get = [this]() { return mMixer ? mMixer->GetGlobalChainConfig().outputGain : 0.0; };
        e.apply = [this](double v, bool) {
            if (mMixer)
            {
                mMixer->SetGlobalOutputGain(v);
            }
        };
        mRegistry.Register(e);
    }

    // looper.* — the looper's transport as triggers, for a footswitch or a key. Apply runs holding
    // the DSP lock (the audio thread for MIDI and the DAW), where the engine takes a press directly.
    // Not in kDefaultSlots, which fixes the VST3 parameter order.
    {
        static constexpr std::pair<const char*, looper::LooperAction> kLooperTriggers[] = {
            {"recPlayDub", looper::LooperAction::RecPlayDub},
            {"stop", looper::LooperAction::Stop},
            {"undo", looper::LooperAction::Undo},
            {"redo", looper::LooperAction::Redo},
            {"clear", looper::LooperAction::Clear},
        };
        static constexpr const char* kLooperLabels[] = {"Looper Rec/Play/Dub", "Looper Stop", "Looper Undo",
                                                        "Looper Redo", "Looper Clear"};

        for (std::size_t i = 0; i < std::size(kLooperTriggers); ++i)
        {
            ParamRegistryEntry e;
            e.address = std::string("looper.") + kLooperTriggers[i].first;
            e.label = kLooperLabels[i];
            e.minValue = 0.0;
            e.maxValue = 1.0;
            e.isTrigger = true;
            e.get = []() { return 0.0; };
            e.apply = [this, action = kLooperTriggers[i].second](double, bool) {
                if (mMixer)
                {
                    mMixer->Looper().Press(action);
                }
            };
            mRegistry.Register(e);
        }
    }

    // riffs.keepAutoRecord — Keep and Continue: the last performance, in whole bars, into the Riff
    // Library. Parked for the message thread, which writes the file. Not in kDefaultSlots either.
    {
        ParamRegistryEntry e;
        e.address = "riffs.keepAutoRecord";
        e.label = "Keep and Continue";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        e.get = []() { return 0.0; };
        e.apply = [this](double, bool) {
            if (mKeepAutoRecord)
            {
                mKeepAutoRecord();
            }
        };
        mRegistry.Register(e);
    }

    // looper.level — every layer's level together
    {
        ParamRegistryEntry e;
        e.address = "looper.level";
        e.label = "Looper Level";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.get = [this]() { return mMixer ? static_cast<double>(mMixer->Looper().Settings().level.load()) : 1.0; };
        e.apply = [this](double v, bool) {
            if (mMixer)
            {
                mMixer->Looper().Settings().level.store(static_cast<float>(v));
            }
        };
        mRegistry.Register(e);
    }

    // setlist.preset1..N — one trigger parameter per preset slot in the current bank
    for (int i = 1; i <= kSetlistPresetsPerBank; ++i)
    {
        ParamRegistryEntry e;
        e.address = "setlist.preset" + std::to_string(i);
        e.label = "Pad " + std::to_string(i);
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        const int slotOffset = i; // captured by value
        e.get = [this, slotOffset]() -> double {
            if (!mGetSetlistBankBase || !mGetSetlistCursor)
            {
                return 0.0;
            }

            const int base = mGetSetlistBankBase();
            const int cursor = static_cast<int>(std::round(mGetSetlistCursor()));
            return (cursor == base + (slotOffset - 1)) ? 1.0 : 0.0;
        };
        e.apply = [this, slotOffset](double, bool) {
            if (!mGetSetlistBankBase || !mApplySetlistPresetByIndex)
            {
                return;
            }

            const int base = mGetSetlistBankBase();
            mApplySetlistPresetByIndex(base + (slotOffset - 1));
        };
        mRegistry.Register(e);
    }

    // setlist.bankUp
    {
        ParamRegistryEntry e;
        e.address = "setlist.bankUp";
        e.label = "Next Setlist";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        e.get = []() { return 0.0; };
        e.apply = [this](double, bool) {
            if (mBankUp)
            {
                mBankUp(1);
            }
        };
        mRegistry.Register(e);
    }

    // setlist.bankDown
    {
        ParamRegistryEntry e;
        e.address = "setlist.bankDown";
        e.label = "Previous Setlist";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        e.get = []() { return 0.0; };
        e.apply = [this](double, bool) {
            if (mBankDown)
            {
                mBankDown(1);
            }
        };
        mRegistry.Register(e);
    }

    // setlist.bankSelect — select a specific bank number (0..127) directly.
    // The value maps onto the bank number, selecting the setlist whose `bank`
    // field matches. A MIDI CC (0..127) therefore picks the bank directly.
    {
        ParamRegistryEntry e;
        e.address = "setlist.bankSelect";
        e.label = "Choose Setlist";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 127.0;
        e.isStepped = true;
        e.get = [this]() -> double {
            return mGetSetlistBankNumber ? static_cast<double>(mGetSetlistBankNumber()) : 0.0;
        };
        e.apply = [this](double v, bool) {
            if (mSelectSetlistBank)
            {
                mSelectSetlistBank(static_cast<int>(std::round(v)));
            }
        };
        mRegistry.Register(e);
    }

    // scene.select1..N — one trigger parameter per scene of the *active* preset.
    // Selection is handled entirely in the controller so a footswitch still
    // switches scenes when the plugin editor is closed and no UI exists.
    for (int i = 1; i <= kSceneSelectSlots; ++i)
    {
        ParamRegistryEntry e;
        e.address = "scene.select" + std::to_string(i);
        e.label = "Scene " + std::to_string(i);
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        const int sceneOffset = i; // captured by value
        e.get = [this, sceneOffset]() -> double {
            if (!mGetActiveSceneIndex)
            {
                return 0.0;
            }

            return mGetActiveSceneIndex() == (sceneOffset - 1) ? 1.0 : 0.0;
        };
        e.apply = [this, sceneOffset](double, bool) {
            if (mSelectSceneByIndex)
            {
                mSelectSceneByIndex(sceneOffset - 1);
            }
        };
        mRegistry.Register(e);
    }

    // scene.select — one stepped parameter whose value is the scene, for a DAW lane. The
    // triggers above switch only on a rising edge, so a lane of them does nothing when the
    // host jumps to a point between its edges. This one switches whenever its value changes,
    // and a host sends the lane's value on a jump. A step with no scene in the active preset
    // does nothing, as a trigger for one does. The slot's value follows the scene playing
    // (StoreSceneSelectValue), so a lane's value is not dropped as unchanged after a scene
    // was chosen from anywhere else.
    {
        ParamRegistryEntry e;
        e.address = kSceneSelectAddress;
        e.label = "Scene";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = static_cast<double>(kSceneSelectSteps - 1);
        e.isStepped = true;
        e.get = [this]() -> double { return mGetActiveSceneIndex ? std::max(0, mGetActiveSceneIndex()) : 0.0; };
        e.apply = [this](double v, bool) {
            if (mSelectSceneByIndex)
            {
                mSelectSceneByIndex(static_cast<int>(std::round(v)));
            }
        };
        mRegistry.Register(e);
    }

    // preset.previous / preset.next — step through the preset library by one.
    // Parked for the message thread in the controller so a footswitch works
    // even when the plugin editor is closed and no UI exists.
    {
        ParamRegistryEntry e;
        e.address = "preset.previous";
        e.label = "Previous Preset";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        e.get = []() { return 0.0; };
        e.apply = [this](double, bool) {
            if (mStepPreset)
            {
                mStepPreset(-1);
            }
        };
        mRegistry.Register(e);
    }

    {
        ParamRegistryEntry e;
        e.address = "preset.next";
        e.label = "Next Preset";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isTrigger = true;
        e.get = []() { return 0.0; };
        e.apply = [this](double, bool) {
            if (mStepPreset)
            {
                mStepPreset(1);
            }
        };
        mRegistry.Register(e);
    }

    // global.tuner — tuner on/off (0 = off, 1 = on). Parked for the message thread in the
    // controller so turning it on/off under mDSPMutex can toggle the mixer and notify the UI.
    {
        ParamRegistryEntry e;
        e.address = kTunerAddress;
        e.label = "Tuner";
        e.unit = "";
        e.minValue = 0.0;
        e.maxValue = 1.0;
        e.isStepped = true;
        e.get = [this]() -> double { return (mGetTunerActive && mGetTunerActive()) ? 1.0 : 0.0; };
        e.apply = [this](double v, bool) {
            if (mSetTunerActive)
            {
                mSetTunerActive(v >= 0.5);
            }
        };
        mRegistry.Register(e);
    }
}

void AutomationSlotTable::RegisterStomps(const std::vector<StompTarget>& stomps, const std::function<bool(int)>& isOn,
                                         const std::function<void(int, bool)>& setOn)
{
    for (std::size_t i = 0; i < stomps.size(); ++i)
    {
        const int index = static_cast<int>(i);
        ParamRegistryEntry e;
        e.address = kStompAddressPrefix + stomps[i].id;
        e.label = stomps[i].label;
        e.isStepped = true;
        e.get = [isOn, index]() -> double { return isOn(index) ? 1.0 : 0.0; };
        e.apply = [setOn, index](double v, bool) { setOn(index, v >= 0.5); };
        mRegistry.Register(e);
    }
}

bool AutomationSlotTable::HasStompSlots() const
{
    return std::any_of(mSlots.begin(), mSlots.end(), IsStompSlot);
}

void AutomationSlotTable::StoreStompValues()
{
    for (auto& slot : mSlots)
    {
        const auto* entry = IsStompSlot(slot) ? mRegistry.Find(slot.address) : nullptr;

        if (!entry)
        {
            continue;
        }

        const auto normalized = static_cast<float>(entry->get());

        if (slot.value.load() != normalized)
        {
            MarkChangedByPlugin(slot);
        }

        slot.StoreValue(normalized);
        slot.lastNormalized.store(normalized);
    }
}

void AutomationSlotTable::StoreTunerValue(bool active)
{
    const float normalized = active ? 1.0f : 0.0f;

    for (auto& slot : mSlots)
    {
        if (slot.address == kTunerAddress)
        {
            if (slot.value.load() != normalized)
            {
                MarkChangedByPlugin(slot);
            }

            slot.StoreValue(normalized);
            slot.lastNormalized.store(normalized);
        }
    }
}

void AutomationSlotTable::StoreSceneSelectValue(int sceneIndex)
{
    const float normalized = static_cast<float>(std::clamp(sceneIndex, 0, kSceneSelectSteps - 1)) /
                             static_cast<float>(kSceneSelectSteps - 1);

    for (auto& slot : mSlots)
    {
        if (slot.address == kSceneSelectAddress)
        {
            // A scene the host's own lane asked for already reads as its value; any other
            // (picked in the UI, by a footswitch, by a preset load) is news to the host.
            if (slot.value.load() != normalized)
            {
                MarkChangedByPlugin(slot);
            }

            slot.StoreValue(normalized);
            slot.lastNormalized.store(normalized);
        }
    }
}

void AutomationSlotTable::CommitSlots(std::vector<AutomationSlot>& slots)
{
    mSlots.swap(slots);

    // Each new slot publishes its value, then a parameter whose slot has gone reads 0. In that
    // order, and one store per cell, so a host reading meanwhile never sees a value in between.
    for (auto& slot : mSlots)
    {
        AttachDawValue(slot);
    }

    for (auto& replaced : slots)
    {
        const bool claimed = std::any_of(mSlots.begin(), mSlots.end(), [&replaced](const AutomationSlot& slot) {
            return slot.dawValue == replaced.dawValue;
        });

        if (!claimed)
        {
            DetachDawValue(replaced);
        }

        // No longer in the table, though only freed later.
        replaced.dawValue = nullptr;
    }
}

// ── DAW parameters ───────────────────────────────────────────────────────

void AutomationSlotTable::BindDawParameters(const std::vector<std::string>& slotIds)
{
    if (mDawValues)
    {
        return;
    }

    mDawValueCount = slotIds.size();
    mDawValues = std::make_unique<std::atomic<float>[]>(mDawValueCount);
    mDawChangedByPlugin = std::make_unique<std::atomic<bool>[]>(mDawValueCount);

    for (std::size_t i = 0; i < mDawValueCount; ++i)
    {
        mDawValueBySlotId.emplace(slotIds[i], &mDawValues[i]);
    }

    for (auto& slot : mSlots)
    {
        AttachDawValue(slot);
    }

    SyncGlobalSlotValues();
}

float AutomationSlotTable::GetDawParameterValue(int parameterIndex) const
{
    if (parameterIndex < 0 || static_cast<std::size_t>(parameterIndex) >= mDawValueCount)
    {
        return 0.0f;
    }

    return mDawValues[static_cast<std::size_t>(parameterIndex)].load(std::memory_order_relaxed);
}

void AutomationSlotTable::SyncGlobalSlotValues(bool changedByPlugin)
{
    for (auto& slot : mSlots)
    {
        const auto* entry = mRegistry.Find(slot.address);

        if (entry == nullptr || !entry->get || entry->isTrigger || entry->isStepped ||
            entry->maxValue <= entry->minValue)
        {
            continue;
        }

        const double normalized = (entry->get() - entry->minValue) / (entry->maxValue - entry->minValue);
        const auto stored = static_cast<float>(std::clamp(normalized, 0.0, 1.0));

        // Within rounding of the value it holds is no change: a host's own value comes back this
        // way when the UI echoes the trim it moved.
        if (changedByPlugin && std::abs(slot.value.load() - stored) > kPluginEditTolerance)
        {
            MarkChangedByPlugin(slot);
        }

        slot.StoreValue(stored);
    }
}

void AutomationSlotTable::MarkChangedByPlugin(const AutomationSlot& slot)
{
    if (!slot.dawValue || !mDawChangedByPlugin)
    {
        return;
    }

    const auto index = static_cast<std::size_t>(slot.dawValue - mDawValues.get());

    if (index < mDawValueCount)
    {
        mDawChangedByPlugin[index].store(true, std::memory_order_release);
        mAnyDawChangedByPlugin.store(true, std::memory_order_release);
    }
}

void AutomationSlotTable::StoreEditFromPlugin(AutomationSlot& slot, float normalized)
{
    if (std::abs(slot.value.load() - normalized) <= kPluginEditTolerance)
    {
        return;
    }

    slot.StoreValue(normalized);
    slot.lastSource.store(static_cast<int>(AutomationSource::UI));
    MarkChangedByPlugin(slot);
}

void AutomationSlotTable::ReflectNodeParamEditLocked(const std::string& presetId, const std::string& nodeId,
                                                     const std::string& canonicalType, const std::string& paramId,
                                                     double nativeValue)
{
    if (!mDawChangedByPlugin)
    {
        return; // No DAW parameters: nothing to tell a host
    }

    for (auto& slot : mSlots)
    {
        const auto* binding = slot.dawValue ? slot.nodeBinding.get() : nullptr;

        if (!binding || binding->isBypass || binding->paramId != paramId || binding->effectType != canonicalType ||
            (!slot.presetId.empty() && slot.presetId != presetId))
        {
            continue;
        }

        if (binding->nodeId.empty())
        {
            // By type, the slot drives the node automation would find: the first enabled one.
            const auto target =
                mMixer ? mMixer->FindAutomationTarget(canonicalType) : SignalGraphExecutor::AutomationTarget{};

            if (!target || !*target.id || **target.id != nodeId)
            {
                continue;
            }
        }
        else if (binding->nodeId != nodeId)
        {
            continue;
        }

        // The declared range: a node that narrows it (a pitch shift's) is not asked, which at
        // worst puts the host's copy a little off until the lane next writes it.
        const double normalized =
            binding->hasRange ? TaperValueToPosition(binding->taper, binding->minValue, binding->maxValue, nativeValue)
                              : std::clamp(nativeValue, 0.0, 1.0);
        StoreEditFromPlugin(slot, static_cast<float>(std::clamp(normalized, 0.0, 1.0)));
    }
}

void AutomationSlotTable::ReflectNodeBypassEditLocked(const std::string& presetId, const std::string& nodeId,
                                                      const std::string& canonicalType, bool enabled)
{
    if (!mDawChangedByPlugin)
    {
        return;
    }

    for (auto& slot : mSlots)
    {
        const auto* binding = slot.dawValue ? slot.nodeBinding.get() : nullptr;

        // By type, a bypass slot switches every node of the type, so any of them answers to it.
        if (!binding || !binding->isBypass || binding->effectType != canonicalType ||
            (!binding->nodeId.empty() && binding->nodeId != nodeId) ||
            (!slot.presetId.empty() && slot.presetId != presetId))
        {
            continue;
        }

        StoreEditFromPlugin(slot, binding->highMeansEnabled == enabled ? 1.0f : 0.0f);
    }
}

void AutomationSlotTable::AttachDawValue(AutomationSlot& slot)
{
    const auto it = mDawValueBySlotId.find(slot.slotId);
    slot.dawValue = it != mDawValueBySlotId.end() ? it->second : nullptr;
    slot.StoreHostValue(slot.hostValue.load());
}

void AutomationSlotTable::DetachDawValue(AutomationSlot& slot)
{
    if (slot.dawValue)
    {
        slot.dawValue->store(0.0f, std::memory_order_relaxed);
        slot.dawValue = nullptr;
    }
}

// ── Slot queries ─────────────────────────────────────────────────────────

AutomationSlot* AutomationSlotTable::FindSlot(const std::string& slotId)
{
    for (auto& s : mSlots)
    {
        if (s.slotId == slotId)
        {
            return &s;
        }
    }

    return nullptr;
}

const AutomationSlot* AutomationSlotTable::FindSlot(const std::string& slotId) const
{
    for (const auto& s : mSlots)
    {
        if (s.slotId == slotId)
        {
            return &s;
        }
    }

    return nullptr;
}

std::vector<std::string> AutomationSlotTable::GetSlotIds() const
{
    std::vector<std::string> ids;
    ids.reserve(mSlots.size());

    for (const auto& s : mSlots)
    {
        if (s.presetId.empty())
        {
            ids.push_back(s.slotId);
        }
    }

    return ids;
}

std::vector<ParamRegistryInfo> AutomationSlotTable::GetRegistryInfo() const
{
    return mRegistry.GetAllInfo();
}

// ── Slot management ──────────────────────────────────────────────────────

bool AutomationSlotTable::SetCustomSlot(const std::string& slotId, const std::optional<std::string>& label,
                                        const std::optional<std::string>& address,
                                        const std::optional<std::string>& nodeSelector,
                                        const std::optional<MidiControlMap>& midiMap,
                                        const std::optional<std::vector<KeyboardMap>>& keyMaps)
{
    auto* slot = FindSlot(slotId);

    if (slot && (slot->isDefault || !slot->presetId.empty()))
    {
        return false; // Defaults keep their address; per-preset slots go through SetPresetSlot
    }

    if (!slot)
    {
        // Check max custom slots
        int customCount = 0;

        for (const auto& s : mSlots)
        {
            if (!s.isDefault && s.presetId.empty())
            {
                ++customCount;
            }
        }

        if (customCount >= kMaxCustomSlots)
        {
            return false;
        }

        AutomationSlot newSlot;
        newSlot.slotId = slotId;
        newSlot.isDefault = false;

        if (label)
        {
            newSlot.label = *label;
        }

        if (address)
        {
            newSlot.address = *address;
        }

        if (nodeSelector)
        {
            newSlot.nodeSelector = *nodeSelector;
        }

        newSlot.nodeBinding = BindNodeAddress(newSlot.address, newSlot.nodeSelector);

        if (midiMap)
        {
            newSlot.midiMap = *midiMap;
        }

        if (keyMaps)
        {
            newSlot.keyMaps = *keyMaps;
        }

        mSlots.push_back(std::move(newSlot));
        AttachDawValue(mSlots.back());
        return true;
    }

    if (label)
    {
        slot->label = *label;
    }

    if (address)
    {
        slot->address = *address;
    }

    if (nodeSelector)
    {
        slot->nodeSelector = *nodeSelector;
    }

    if (address || nodeSelector)
    {
        slot->nodeBinding = BindNodeAddress(slot->address, slot->nodeSelector);
    }

    if (midiMap)
    {
        slot->midiMap = *midiMap;
    }

    if (keyMaps)
    {
        slot->keyMaps = *keyMaps;
    }

    return true;
}

bool AutomationSlotTable::SetDefaultSlotOverrides(const std::string& slotId, const std::optional<std::string>& label,
                                                  const std::optional<MidiControlMap>& midiMap,
                                                  const std::optional<std::vector<KeyboardMap>>& keyMaps)
{
    auto* slot = FindSlot(slotId);

    if (!slot || !slot->isDefault)
    {
        return false;
    }

    if (label)
    {
        slot->label = *label;
    }

    if (midiMap)
    {
        slot->midiMap = *midiMap;
    }

    if (keyMaps)
    {
        slot->keyMaps = *keyMaps;
    }

    return true;
}

bool AutomationSlotTable::RemoveCustomSlot(const std::string& slotId)
{
    for (auto it = mSlots.begin(); it != mSlots.end(); ++it)
    {
        if (it->slotId == slotId && !it->isDefault)
        {
            DetachDawValue(*it);
            mSlots.erase(it);
            return true;
        }
    }

    return false;
}

bool AutomationSlotTable::SetPresetSlot(const std::string& slotId, const std::string& presetId,
                                        const std::optional<std::string>& label,
                                        const std::optional<std::string>& address,
                                        const std::optional<std::string>& nodeSelector,
                                        const std::optional<MidiControlMap>& midiMap)
{
    auto* slot = FindSlot(slotId);

    if (!slot)
    {
        if (slotId.empty() || presetId.empty() || CountPresetSlots(presetId) >= kMaxPresetSlotsPerPreset)
        {
            return false;
        }

        AutomationSlot newSlot;
        newSlot.slotId = slotId;
        newSlot.presetId = presetId;
        mSlots.push_back(std::move(newSlot));
        slot = &mSlots.back();
        AttachDawValue(*slot);
    }
    else if (slot->presetId.empty())
    {
        return false; // A default or custom slot does not become a per-preset one
    }

    if (label)
    {
        slot->label = *label;
    }

    if (address)
    {
        slot->address = *address;
    }

    if (nodeSelector)
    {
        slot->nodeSelector = *nodeSelector;
    }

    if (address || nodeSelector)
    {
        slot->nodeBinding = BindNodeAddress(slot->address, slot->nodeSelector);
    }

    if (midiMap)
    {
        slot->midiMap = *midiMap;
    }

    return true;
}

int AutomationSlotTable::RemovePresetSlots(const std::string& presetId)
{
    if (presetId.empty())
    {
        return 0;
    }

    for (auto& slot : mSlots)
    {
        if (slot.presetId == presetId)
        {
            DetachDawValue(slot);
        }
    }

    return static_cast<int>(
        std::erase_if(mSlots, [&presetId](const AutomationSlot& slot) { return slot.presetId == presetId; }));
}

int AutomationSlotTable::CountPresetSlots(const std::string& presetId) const
{
    return static_cast<int>(std::count_if(mSlots.begin(), mSlots.end(), [&presetId](const AutomationSlot& slot) {
        return !presetId.empty() && slot.presetId == presetId;
    }));
}

// ── Apply path ────────────────────────────────────────────────────────────

bool AutomationSlotTable::ApplyAutomationLocked(const std::string& slotId, float normalized, AutomationSource src)
{
    auto* slot = FindSlot(slotId);

    if (!slot)
    {
        return false;
    }

    slot->SetValue(normalized, src);

    // The host is told of a value it did not send. A trigger is not: it fires and falls back to
    // 0, and a lane has nothing to record from that.
    if (src != AutomationSource::DAW && !IsTriggerSlot(*slot))
    {
        MarkChangedByPlugin(*slot);
    }

    return ApplySlotLocked(*slot);
}

bool AutomationSlotTable::ApplySlotLocked(AutomationSlot& slot)
{
    if (slot.address.empty())
    {
        return false; // Unmapped slot
    }

    if (slot.nodeBinding)
    {
        return ApplyNodeSlotLocked(slot);
    }

    // Static registry entry (global.* / setlist.*). A node.* address with no binding did not
    // parse, and the registry holds none.
    const auto* entry = mRegistry.Find(slot.address);

    if (!entry)
    {
        return false;
    }

    const float normalized = slot.value.load();

    const double maxVal = entry->maxValue;

    const double native = entry->isStepped ? std::round(entry->minValue + normalized * (maxVal - entry->minValue))
                                           : entry->minValue + normalized * (maxVal - entry->minValue);

    // Trigger edge detection
    if (entry->isTrigger)
    {
        const float prev = slot.lastNormalized.load();
        slot.lastNormalized.store(normalized);
        const bool fromHost = static_cast<AutomationSource>(slot.lastSource.load()) == AutomationSource::DAW;

        // Only a host's value has to rise to fire. A project restores a trigger's parameter at the
        // value the host left in it (LoadValuesInto), and the host sending that again is no edge.
        // A press from anywhere else (a footswitch, a key, the Test button) says "go" each time,
        // whatever a lane left behind.
        const bool fire = normalized >= 0.5f && (prev < 0.5f || !fromHost);

        if (!fire)
        {
            return false;
        }

        // Reset both value and lastNormalized so the trigger can fire again
        // on the next rising edge. Without this, a sustained/high MIDI value
        // or repeated Test button presses would prevent retriggering.
        //
        // A host's value stays in its parameter's cell, though. A plugin wrapper drops a host
        // value equal to the parameter's own, and with the cell back at 0 a lane resting at 1
        // fired again on every playback start and every jump, each one loading the preset or
        // scene anew. Its next real rising edge (a point back to 0, then 1) still fires. The
        // value kept is hostValue, which is also what the project saves: a state that restored
        // the parameter at 0 would not match what the host read when it saved.
        if (fromHost)
        {
            slot.value.store(0.0f);
        }
        else
        {
            slot.StoreValue(0.0f);
        }

        slot.lastNormalized.store(0.0f);
    }
    else
    {
        slot.lastNormalized.store(normalized);
    }

    if (entry->apply)
    {
        entry->apply(native, true);
        return true;
    }

    return false;
}

bool AutomationSlotTable::ApplyNodeSlotLocked(AutomationSlot& slot)
{
    if (!mMixer)
    {
        return false;
    }

    const NodeAddressBinding& binding = *slot.nodeBinding;
    const float normalized = slot.value.load();

    if (binding.isBypass)
    {
        const bool enabled = binding.highMeansEnabled ? normalized >= 0.5f : normalized < 0.5f;

        if (!binding.nodeId.empty())
        {
            const auto* nodeId =
                mMixer->SetAutomatedNodeEnabledById(binding.effectType, binding.nodeId, slot.presetId, enabled);

            if (!nodeId)
            {
                return false;
            }

            mNodeChanges.Post(slot.nodeBinding, nodeId, enabled ? 1.0 : 0.0);
            return true;
        }

        if (!mMixer->SetAutomatedNodesEnabled(binding.effectType, enabled))
        {
            return false;
        }

        mNodeChanges.Post(slot.nodeBinding, nullptr, enabled ? 1.0 : 0.0);
        return true;
    }

    const auto target = binding.nodeId.empty()
                            ? mMixer->FindAutomationTarget(binding.effectType)
                            : mMixer->FindAutomationTargetById(binding.effectType, binding.nodeId, slot.presetId);

    if (!target)
    {
        return false;
    }

    // Every source hands a slot a 0..1 value, but an effect takes its parameters in native
    // units. A parameter the effect does not declare has no range to map onto, so it keeps the
    // 0..1 value. The node may narrow the declared range with its own settings, as a pitch shift
    // does to bound an expression pedal's sweep; the declared taper then applies across the
    // narrowed range.
    double native = static_cast<double>(normalized);

    if (binding.hasRange)
    {
        ParamRange range{binding.minValue, binding.maxValue, binding.step};

        if (binding.nodeMayNarrowRange && target.processor)
        {
            (void)target.processor->GetAutomationRange(binding.paramId, range); // Leaves it alone if not
        }

        native = DenormalizeNodeParam(range, binding.isEnum, native, binding.taper);
    }

    SignalGraphExecutor::SetAutomationTargetParam(target, binding.paramId, native);
    mNodeChanges.Post(slot.nodeBinding, target.id, native);
    return true;
}

bool AutomationSlotTable::IsBypassSlot(const AutomationSlot& slot)
{
    return slot.nodeBinding && slot.nodeBinding->isBypass;
}

bool AutomationSlotTable::IsTunerSlot(const AutomationSlot& slot)
{
    return slot.address == kTunerAddress;
}

bool AutomationSlotTable::IsStompSlot(const AutomationSlot& slot)
{
    return slot.address.starts_with(kStompAddressPrefix);
}

bool AutomationSlotTable::IsLiveToggleSlot(const AutomationSlot& slot)
{
    return IsBypassSlot(slot) || IsStompSlot(slot) || IsTunerSlot(slot);
}

float AutomationSlotTable::ToggledBypassValue(AutomationSlot& slot)
{
    if (IsTunerSlot(slot))
    {
        if (mGetTunerActive)
        {
            return mGetTunerActive() ? 0.0f : 1.0f;
        }

        return (slot.value.load() < 0.5f) ? 1.0f : 0.0f;
    }

    if (IsStompSlot(slot))
    {
        const auto* entry = mRegistry.Find(slot.address);
        const bool on = entry ? entry->get() >= 0.5 : slot.value.load() >= 0.5f;
        return on ? 0.0f : 1.0f;
    }

    // From the node as it is, not from the value the slot last set: a preset loads with its own
    // bypass states, and the editor switches effects too, so the slot's value can say "on" for
    // an effect that is off, and the first press would then set the state it is already in.
    if (mMixer)
    {
        const NodeAddressBinding& binding = *slot.nodeBinding;

        if (const auto enabled = mMixer->IsAutomatedNodeEnabled(binding.effectType, binding.nodeId, slot.presetId))
        {
            const bool high = binding.highMeansEnabled ? *enabled : !*enabled;
            return high ? 0.0f : 1.0f;
        }
    }

    return (slot.value.load() < 0.5f) ? 1.0f : 0.0f;
}

bool AutomationSlotTable::ToggleBypassLocked(const std::string& slotId, AutomationSource src)
{
    auto* slot = FindSlot(slotId);

    if (!slot || !IsLiveToggleSlot(*slot))
    {
        return false;
    }

    slot->SetValue(ToggledBypassValue(*slot), src);
    MarkChangedByPlugin(*slot);
    return ApplySlotLocked(*slot);
}

// ── node.* address binding ───────────────────────────────────────────────

const EffectRegistry& AutomationSlotTable::TypeRegistry() const
{
    // Without one of its own, the table resolves types as the executor matches them.
    return mEffectRegistry ? *mEffectRegistry : EffectRegistry::Instance();
}

void AutomationSlotTable::SetEffectRegistry(const EffectRegistry* registry)
{
    mEffectRegistry = registry;
    // Read first: a type another instance registers meanwhile then leaves the bindings stale.
    mNodeBindingsGeneration = TypeRegistry().GetGeneration();

    for (auto& slot : mSlots)
    {
        slot.nodeBinding = BindNodeAddress(slot.address, slot.nodeSelector);
    }
}

std::shared_ptr<const NodeAddressBinding> AutomationSlotTable::BindNodeAddress(const std::string& address,
                                                                               const std::string& nodeSelector) const
{
    std::string effectType;
    std::string paramId;

    if (!ParamRegistry::ParseNodeAddress(address, effectType, paramId))
    {
        return nullptr;
    }

    auto binding = std::make_shared<NodeAddressBinding>();
    binding->effectType = TypeRegistry().Resolve(effectType);
    binding->paramId = paramId;
    binding->nodeId = NodeIdFromSelector(nodeSelector);

    if (IsBypassParam(paramId))
    {
        binding->isBypass = true;
        binding->highMeansEnabled = paramId == "enabled";
        return binding;
    }

    if (const auto def = mEffectRegistry ? mEffectRegistry->FindParameter(binding->effectType, paramId) : nullptr)
    {
        binding->hasRange = true;
        binding->minValue = def->minValue;
        binding->maxValue = def->maxValue;
        binding->step = def->step;
        binding->isEnum = !def->labels.empty();
        binding->taper = def->taper;
        binding->nodeMayNarrowRange = true;
    }
    else if (IsBoundaryGainNodeParam(binding->effectType, paramId))
    {
        binding->hasRange = true;
        binding->minValue = kBoundaryGainMinDb;
        binding->maxValue = kBoundaryGainMaxDb;
    }

    return binding;
}

bool AutomationSlotTable::NodeBindingsStale() const
{
    return TypeRegistry().GetGeneration() != mNodeBindingsGeneration;
}

AutomationSlotTable::NodeBindings AutomationSlotTable::ResolveNodeBindings() const
{
    NodeBindings bindings;
    bindings.registryGeneration = TypeRegistry().GetGeneration();
    bindings.bySlot.reserve(mSlots.size());

    for (const auto& slot : mSlots)
    {
        bindings.bySlot.push_back(BindNodeAddress(slot.address, slot.nodeSelector));
    }

    return bindings;
}

void AutomationSlotTable::CommitNodeBindings(NodeBindings& bindings)
{
    // The message thread is the only one that changes the slots, so this only guards against
    // a caller that changed them in between.
    if (bindings.bySlot.size() != mSlots.size())
    {
        return;
    }

    for (std::size_t i = 0; i < mSlots.size(); ++i)
    {
        mSlots[i].nodeBinding.swap(bindings.bySlot[i]);
    }

    mNodeBindingsGeneration = bindings.registryGeneration;
}

std::string AutomationSlotTable::ResolveNodeAddress(const std::string& address, const std::string& nodeSelector) const
{
    if (!mMixer)
    {
        return {};
    }

    std::string effectType, paramId;

    if (!ParamRegistry::ParseNodeAddress(address, effectType, paramId))
    {
        return {};
    }

    if (mEffectRegistry)
    {
        effectType = mEffectRegistry->Resolve(effectType);
    }

    const auto found = mMixer->FindFirstEnabledNodeOfType(effectType);

    if (!found)
    {
        return {};
    }

    // v1: nodeSelector is ignored — always returns first. Future: interpret selector.
    return found->second;
}

// ── MIDI handling ─────────────────────────────────────────────────────────

void AutomationSlotTable::HandleMidi(const MidiEvent& ev)
{
    const int channel = ev.status & 0x0F;
    const int statusType = (ev.status >> 4) & 0x0F;

    MidiControlMap::EventType eventType;
    int controller = 0;
    int dataValue = 0;
    // For a Program Change: the bank the controller selected ahead of it, if it did.
    std::optional<int> programBank;

    switch (statusType)
    {
    case 0x0B: // CC
        eventType = MidiControlMap::EventType::CC;
        controller = ev.data1;
        dataValue = ev.data2;
        mBankSelect.Note(channel, controller, dataValue);
        break;
    case 0x0C: // Program Change
        eventType = MidiControlMap::EventType::ProgramChange;
        controller = ev.data1;
        // It has one data byte; ev.data2 is whatever followed it in the host's buffer.
        dataValue = 0;
        programBank = mBankSelect.Take(channel);
        break;
    case 0x09: // Note On
        // MIDI spec: Note On with velocity 0 is equivalent to Note Off.
        eventType = (ev.data2 == 0) ? MidiControlMap::EventType::NoteOff : MidiControlMap::EventType::NoteOn;
        controller = ev.data1;
        dataValue = ev.data2; // velocity
        break;
    case 0x08: // Note Off
        eventType = MidiControlMap::EventType::NoteOff;
        controller = ev.data1;
        dataValue = ev.data2;
        break;
    case 0x0E: // Pitch Bend
        eventType = MidiControlMap::EventType::PitchBend;
        controller = 0;
        dataValue = (ev.data2 << 7) | ev.data1;
        break;
    default:
        return;
    }

    // MIDI learn: capture the next incoming event for the armed slot
    if (mMidiLearnSlotId.has_value() && !mMidiLearnCapture.has_value())
    {
        // Only capture CC, ProgramChange, NoteOn, and PitchBend for learning
        // (NoteOff is not useful as a controller). Nor a Bank Select, unless for Select Bank: a
        // controller sends one ahead of each Program Change, and learning a preset or scene from
        // its footswitch would catch the bank select instead of the program change.
        if (eventType == MidiControlMap::EventType::NoteOff ||
            (eventType == MidiControlMap::EventType::CC && BankSelectLatch::IsBankSelect(controller) &&
             !IsLearningSelectBank()))
        {
            return;
        }

        MidiControlMap captured;
        captured.eventType = eventType;
        captured.channel = channel;
        captured.controller = controller;
        captured.mode = mMidiLearnMode;
        captured.sensitivity = 0.1f;
        captured.pickupRange = 0.1f;
        mMidiLearnCapture = captured;
        return;
    }

    // A mapping made for the active preset takes its MIDI control over from any global mapping
    // on the same control, so one pedal can do a different job in each preset.
    const auto isLivePresetSlot = [this](const AutomationSlot& slot) {
        return !slot.presetId.empty() && slot.presetId == mActivePresetId;
    };
    const bool presetOwnsControl = std::any_of(mSlots.begin(), mSlots.end(), [&](const AutomationSlot& slot) {
        return isLivePresetSlot(slot) && slot.midiMap && ListensTo(*slot.midiMap, eventType, channel, controller);
    });

    // Match against all slot MIDI maps
    for (auto& slot : mSlots)
    {
        if (!slot.midiMap.has_value())
        {
            continue;
        }

        const auto& mm = slot.midiMap.value();

        if (slot.presetId.empty() ? presetOwnsControl && ListensTo(mm, eventType, channel, controller)
                                  : !isLivePresetSlot(slot))
        {
            continue;
        }

        if (mm.channel != -1 && mm.channel != channel)
        {
            continue;
        }

        if (mm.controller != controller)
        {
            continue;
        }

        const bool isNoteOnToggleRelease = (mm.mode == MidiControlMap::Mode::Toggle) &&
                                           (mm.eventType == MidiControlMap::EventType::NoteOn) &&
                                           (eventType == MidiControlMap::EventType::NoteOff);

        if (isNoteOnToggleRelease)
        {
            // NoteOn mappings receive releases as NoteOff/NoteOn(vel=0):
            // reset the gate so the next key press can fire, but do not toggle on release.
            slot.lastToggleGate.store(false);
            continue;
        }

        if (mm.eventType != eventType)
        {
            continue;
        }

        // A press, a Program Change or a Note On, says "go", not how far, so on a trigger it
        // fires whatever the mode. Read as a value, programs 0-63 and soft notes never crossed
        // the trigger's halfway edge.
        const bool isPress =
            eventType == MidiControlMap::EventType::ProgramChange || eventType == MidiControlMap::EventType::NoteOn;

        if (isPress && IsTriggerSlot(slot))
        {
            // A setlist preset loads from the bank its program change was sent with. Parked
            // ahead of the preset, so the message thread applies it first.
            if (programBank && mSelectSetlistBank && slot.address.starts_with("setlist.preset"))
            {
                mSelectSetlistBank(*programBank);
            }

            slot.SetValue(1.0f, AutomationSource::MIDI);
            ApplySlotLocked(slot);
            continue;
        }

        float normalized = 0.0f;
        const bool isLiveToggle = IsLiveToggleSlot(slot);

        switch (mm.mode)
        {
        case MidiControlMap::Mode::Absolute:

            if (isLiveToggle && (eventType == MidiControlMap::EventType::NoteOn ||
                                 eventType == MidiControlMap::EventType::ProgramChange))
            {
                // Discrete events commonly carry only "on" values. For bypass and tuner
                // targets, flip state so both directions work from a single press.
                normalized = ToggledBypassValue(slot);
            }
            else if (eventType == MidiControlMap::EventType::PitchBend)
            {
                normalized = static_cast<float>(dataValue) / 16383.0f;
            }
            else if (eventType == MidiControlMap::EventType::ProgramChange)
            {
                // Program Change carries the program number in data1 (controller).
                normalized = static_cast<float>(controller) / 127.0f;
            }
            else
            {
                normalized = static_cast<float>(dataValue) / 127.0f;
            }

            break;
        case MidiControlMap::Mode::Relative: {
            const float current = slot.value.load();
            const float delta = (static_cast<float>(dataValue) - 64.0f) / 64.0f * mm.sensitivity;
            normalized = std::clamp(current + delta, 0.0f, 1.0f);
            break;
        }
        case MidiControlMap::Mode::Toggle: {
            bool gateHigh = false;

            if (eventType == MidiControlMap::EventType::ProgramChange)
            {
                // Program change events are already discrete, so every match toggles once.
                gateHigh = true;
            }
            else if (eventType == MidiControlMap::EventType::NoteOff)
            {
                // Releasing a key must not fire a second toggle.
                slot.lastToggleGate.store(false);
                continue;
            }
            else if (eventType == MidiControlMap::EventType::NoteOn)
            {
                // For NoteOn mappings, treat each NoteOn press as a discrete toggle
                // so re-activation works even when release events are not delivered.
                gateHigh = dataValue > 0;

                if (!gateHigh)
                {
                    slot.lastToggleGate.store(false);
                    continue;
                }

                slot.lastToggleGate.store(true);
                normalized = isLiveToggle ? ToggledBypassValue(slot) : ((slot.value.load() < 0.5f) ? 1.0f : 0.0f);
                break;
            }
            else if (eventType == MidiControlMap::EventType::PitchBend)
            {
                gateHigh = dataValue >= 8192;
            }
            else
            {
                gateHigh = dataValue >= 64;
            }

            const bool fire = (eventType == MidiControlMap::EventType::ProgramChange)
                                  ? true
                                  : (!slot.lastToggleGate.load() && gateHigh);
            slot.lastToggleGate.store(gateHigh);

            if (!fire)
            {
                continue;
            }

            normalized = isLiveToggle ? ToggledBypassValue(slot) : ((slot.value.load() < 0.5f) ? 1.0f : 0.0f);
            break;
        }
        case MidiControlMap::Mode::Pickup: {
            const float target = static_cast<float>(dataValue) / 127.0f;

            if (std::abs(slot.value.load() - target) > mm.pickupRange)
            {
                continue; // Too far away, don't jump
            }

            normalized = target;
            break;
        }
        }

        slot.SetValue(normalized, AutomationSource::MIDI);
        MarkChangedByPlugin(slot); // lock-free: this is the audio thread
        ApplySlotLocked(slot);
    }
}

bool AutomationSlotTable::IsTriggerSlot(const AutomationSlot& slot) const
{
    if (slot.nodeBinding || slot.address.empty())
    {
        return false;
    }

    const auto* entry = mRegistry.Find(slot.address);
    return entry && entry->isTrigger;
}

bool AutomationSlotTable::IsLearningSelectBank() const
{
    const auto* armed = mMidiLearnSlotId ? FindSlot(*mMidiLearnSlotId) : nullptr;
    return armed && armed->address == "setlist.bankSelect";
}

std::optional<MidiControlMap> AutomationSlotTable::PollMidiLearnCapture()
{
    if (!mMidiLearnCapture.has_value())
    {
        return std::nullopt;
    }

    auto result = std::move(mMidiLearnCapture);
    mMidiLearnCapture.reset();
    mMidiLearnSlotId.reset();
    return result;
}
} // namespace guitarfx
