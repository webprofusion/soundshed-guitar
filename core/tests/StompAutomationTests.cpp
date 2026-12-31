/**
 * @file StompAutomationTests.cpp
 * @brief The stomp targets: one pedal that switches every effect of a kind, whichever preset plays.
 *
 *  - A press switches every effect of the kind, and leaves the others.
 *  - A toggle goes by the chain as it is: after a preset change, or a press of a pad in the UI.
 *  - On brings back only the effects that played, remembered for each scene.
 *  - Two stomps pressed before the message thread gets to them are both switched.
 *  - A mapping made for one preset works only while that preset plays, and takes the pedal over.
 *  - A pedal's switch is not an unsaved change.
 */

#include <iostream>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "automation/AutomationTypes.h"
#include "dsp/EffectGuids.h"
#include "dsp/effects/BuiltinEffects.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypes.h"

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 128;
constexpr int kDelayPedal = 20;
constexpr int kReverbPedal = 21;
constexpr int kSharedPedal = 22;

bool Check(bool condition, const std::string& what)
{
    std::cout << (condition ? "[PASS] " : "[FAIL] ") << what << "\n";
    return condition;
}

/// Keeps whether the engine last told the UI that the preset has unsaved changes.
class ListeningHost : public test::PumpedTestHost
{
  public:
    using PumpedTestHost::PumpedTestHost;

    void SendMessageToUI(const std::string& text) override
    {
        const auto message = nlohmann::json::parse(text, nullptr, false);

        if (message.is_object() && message.contains("activePresetDirty"))
        {
            dirty = message["activePresetDirty"].get<bool>();
        }
    }

    bool dirty = false;
};

GraphNode Node(const std::string& id, const std::string& type, bool enabled = true)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.enabled = enabled;
    return node;
}

Preset BuildPreset(const std::string& id, const std::vector<GraphNode>& effects)
{
    Preset preset;
    preset.id = id;
    preset.name = id;
    preset.version = 2;
    preset.category = "Test";
    preset.graph.nodes.push_back(Node("in", kNodeTypeInput));

    for (const auto& effect : effects)
    {
        preset.graph.edges.push_back({preset.graph.nodes.back().id, effect.id, 0, 0, 1.0});
        preset.graph.nodes.push_back(effect);
    }

    preset.graph.edges.push_back({preset.graph.nodes.back().id, "out", 0, 0, 1.0});
    preset.graph.nodes.push_back(Node("out", kNodeTypeOutput));
    NormalizePresetScenes(preset);
    return preset;
}

void Send(PluginController& controller, const nlohmann::json& message)
{
    controller.HandleUIMessage(message.dump());
}

void Store(PluginController& controller, const Preset& preset)
{
    Send(controller, {{"type", "savePreset"},
                      {"saveMode", "import"},
                      {"presetId", preset.id},
                      {"name", preset.name},
                      {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
}

/// Maps a pedal to `address`: in every preset, or in `presetId` alone.
void Map(PluginController& controller, const std::string& slotId, const std::string& address, int cc,
         MidiControlMap::Mode mode, const std::string& presetId = {})
{
    nlohmann::json message = {
        {"type", "setAutomationSlot"},
        {"slotId", slotId},
        {"address", address},
        {"midiMap", {{"eventType", 0}, {"channel", 0}, {"controller", cc}, {"mode", static_cast<int>(mode)}}}};

    if (!presetId.empty())
    {
        message["presetId"] = presetId;
    }

    Send(controller, message);
}

/// A pedal's message as the audio thread takes it in.
void Pedal(PluginController& controller, int cc, int value)
{
    controller.EnqueueMidi(MidiEvent{0xB0, static_cast<uint8_t>(cc), static_cast<uint8_t>(value), 0});
    controller.ProcessQueuedMidi();
}

/// A momentary footswitch pressed and let go, then the plugin's timer, as with the editor closed.
void Press(PluginController& controller, int cc)
{
    Pedal(controller, cc, 127);
    Pedal(controller, cc, 0);
    controller.DrainControlSurfaceRequests();
}

std::string Playing(const PluginController& controller)
{
    std::string ids;

    for (const auto& node : controller.GetActivePreset()->graph.nodes)
    {
        if (node.enabled && node.type != kNodeTypeInput && node.type != kNodeTypeOutput)
        {
            ids += (ids.empty() ? "" : " ") + node.id;
        }
    }

    return ids;
}

bool Run(const fs::path& sandbox)
{
    ListeningHost host(sandbox, std::this_thread::get_id(), kSampleRate, kBlock);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, kBlock);
    host.Pump();

    const auto load = [&](const std::string& presetId) {
        Send(controller, {{"type", "loadPreset"}, {"presetId", presetId}});
        host.Pump();
        controller.OnIdle();
        controller.DrainControlSurfaceRequests();
    };
    bool passed = true;
    const auto expect = [&](const std::string& ids, const std::string& what) {
        const auto playing = Playing(controller);
        passed = Check(playing == ids, what + " (" + playing + ")") && passed;
    };

    Store(
        controller,
        BuildPreset("lead", {Node("echo", EffectGuids::kDelayDigital), Node("slap", EffectGuids::kDelayDigital, false),
                             Node("long", EffectGuids::kDelayDigital), Node("room", EffectGuids::kReverbRoom)}));
    Store(controller, BuildPreset("clean", {Node("room", EffectGuids::kReverbRoom, false),
                                            Node("echo", EffectGuids::kDelayDigital, false)}));
    Map(controller, "custom.1", "stomp.delay", kDelayPedal, MidiControlMap::Mode::Toggle);
    Map(controller, "custom.2", "stomp.reverb", kReverbPedal, MidiControlMap::Mode::Absolute);
    load("lead");
    expect("echo long room", "setup: two of the three delays play, and the reverb");

    Press(controller, kDelayPedal);
    expect("room", "a press switches off every delay, and only those");
    Press(controller, kDelayPedal);
    expect("echo long room", "the next brings back the two that played");
    Press(controller, kReverbPedal);
    controller.OnIdle();
    passed = Check(!host.dirty, "a pedal's switch is not an unsaved change") && passed;

    expect("echo long", "a latch let go is off");

    for (const char* id : {"echo", "long"})
    {
        Send(controller, {{"type", "updateSignalPathNodeBypass"}, {"nodeId", id}, {"bypassed", true}});
    }

    controller.DrainControlSurfaceRequests();
    Press(controller, kDelayPedal);
    expect("echo long", "switched off by their pads, the first press is on");
    Pedal(controller, kReverbPedal, 127);
    controller.DrainControlSurfaceRequests();
    expect("echo long room", "a latch at 127 is on");

    Pedal(controller, kReverbPedal, 0);
    Pedal(controller, kDelayPedal, 127);
    Pedal(controller, kDelayPedal, 0);
    controller.DrainControlSurfaceRequests();
    expect("", "two stomps pressed together are both switched, one as a latch");

    load("clean");
    expect("", "setup: the second preset plays neither");
    Press(controller, kDelayPedal);
    expect("echo", "its delay is off, so the first press is on");

    // For this preset alone, the shared pedal is its reverb; everywhere else it is the delays.
    Map(controller, "custom.3", "stomp.delay", kSharedPedal, MidiControlMap::Mode::Toggle);
    Map(controller, "preset.1", "stomp.reverb", kSharedPedal, MidiControlMap::Mode::Toggle, "clean");
    controller.DrainControlSurfaceRequests();
    Press(controller, kSharedPedal);
    expect("room echo", "the preset's own mapping switches its reverb, not the delays");
    load("lead");
    Press(controller, kSharedPedal);
    expect("room", "in another preset the same pedal switches the delays");

    // Another scene, with every delay off as here: what the first one remembers is not its own.
    Send(controller, {{"type", "addScene"}});
    controller.DrainControlSurfaceRequests();
    expect("room", "setup: a new scene starts as the one playing");
    Press(controller, kSharedPedal);
    expect("echo slap long room", "with nothing remembered, on is all of them");
    Press(controller, kSharedPedal);
    expect("room", "and off again");

    // A kind the chain has none of.
    Map(controller, "custom.4", "stomp.synth", kReverbPedal + 10, MidiControlMap::Mode::Toggle);
    Press(controller, kReverbPedal + 10);
    Press(controller, kReverbPedal + 10);
    expect("room", "a stomp with no effects does nothing");
    return passed;
}
} // namespace

int main()
{
    std::cout << std::unitbuf;

    const fs::path sandbox = fs::temp_directory_path() / "guitarfx-stomp-automation-tests";
    std::error_code ec;
    fs::remove_all(sandbox, ec);
    fs::create_directories(sandbox, ec);
    test::SetSettingsEnvRoot(sandbox);
    RegisterAllEffects();

    const bool passed = Run(sandbox);
    std::cout << (passed ? "StompAutomationTests PASSED\n" : "StompAutomationTests FAILED\n");
    return passed ? 0 : 1;
}
