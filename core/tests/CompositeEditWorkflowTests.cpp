// End-to-end preset-backed composite effect workflow tests:
// - Creating a new composite as the active preset, editing like any other preset with live audio
// - Saving a regular preset (including multi-scene presets: only the first scene is used) as a composite
// - Updating composite properties (effectCategory, exposedParams, exposedResources) on the active preset
// - Standard savePreset routing back to CompositeEffectLibrary when active preset is a composite
// - Rejecting self-nesting cycles and unsafe composite IDs
// - Live GetParam readback on CompositeEffectProcessor
// - uiclient state parsing and UiCommands round-trip for Nano Q

#include <cmath>
#include <filesystem>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "MessageThreadTestHost.h"
#include "PluginController.h"
#include "dsp/EffectRegistry.h"
#include "dsp/effects/CompositeEffectProcessor.h"
#include "presets/PresetStorage.h"
#include "presets/PresetTypesJson.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 128;

int gFailures = 0;

void Check(bool condition, const std::string& label)
{
    std::cout << "  " << label << ": " << (condition ? "PASS" : "FAIL") << "\n";

    if (!condition)
    {
        ++gFailures;
    }
}

class RecordingTestHost final : public test::PumpedTestHost
{
  public:
    explicit RecordingTestHost(fs::path userDataPath)
        : PumpedTestHost(std::move(userDataPath), std::this_thread::get_id(), kSampleRate, kBlock)
    {
    }

    void SendMessageToUI(const std::string& jsonStr) override
    {
        auto parsed = nlohmann::json::parse(jsonStr, nullptr, false);

        if (parsed.is_object())
        {
            messages.push_back(std::move(parsed));
        }
    }

    [[nodiscard]] const nlohmann::json* FindLastMessage(const std::string& type) const
    {
        for (auto it = messages.rbegin(); it != messages.rend(); ++it)
        {
            if (it->value("type", "") == type)
            {
                return &(*it);
            }
        }

        return nullptr;
    }

    void ClearMessages()
    {
        messages.clear();
    }

    std::vector<nlohmann::json> messages;
};

void TestPresetBackedCompositeWorkflow(const fs::path& root)
{
    std::cout << "\n--- New composite -> edit as preset -> save -> open -> cycle guard ---\n";
    RecordingTestHost host(root);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, kBlock);
    controller.HandleUIMessage(R"({"type":"uiReady"})");
    host.Pump();

    // 1. Create a new composite effect — loads directly as the active preset with preset.composite!
    host.ClearMessages();
    controller.HandleUIMessage(
        nlohmann::json{{"type", "newComposite"}, {"name", "Drive Strip"}, {"category", "drive"}}.dump());
    host.Pump();

    const auto* stateMsg = host.FindLastMessage("state");
    Check(stateMsg != nullptr && stateMsg->contains("preset"), "newComposite broadcasts preset in state");
    std::string draftId;

    if (stateMsg && stateMsg->contains("preset") && (*stateMsg)["preset"].is_object())
    {
        const auto presetOpt = PresetStorage::DeserializeFromJson((*stateMsg)["preset"].dump());
        Check(presetOpt.has_value() && presetOpt->composite.has_value(), "activePreset carries CompositeSpec");

        if (presetOpt)
        {
            draftId = presetOpt->id;
            Check(presetOpt->composite->effectCategory == "drive", "CompositeSpec carries effectCategory");
        }
    }

    // 2. Edit it like any other preset: add overdrive, adjust drive param, process live audio!
    host.ClearMessages();
    controller.HandleUIMessage(
        nlohmann::json{{"type", "addSignalPathNode"}, {"effectType", "overdrive"}, {"insertAfter", "__input__"}}
            .dump());
    host.Pump();

    stateMsg = host.FindLastMessage("state");
    std::string driveNodeId;

    if (stateMsg && stateMsg->contains("preset") && (*stateMsg)["preset"].is_object())
    {
        Check(stateMsg->value("activePresetId", "") == (*stateMsg)["preset"].value("id", ""),
              "activePresetId matches composite preset id so live edits hit the active mixer slot");

        if (const auto presetOpt = PresetStorage::DeserializeFromJson((*stateMsg)["preset"].dump()))
        {
            for (const auto& n : presetOpt->graph.nodes)
            {
                if (n.type != kNodeTypeInput && n.type != kNodeTypeOutput)
                {
                    driveNodeId = n.id;
                    break;
                }
            }
        }
    }

    Check(!driveNodeId.empty(), "inner overdrive node added to composite preset");

    auto measurePeak = [&]() {
        std::vector<float> inL(kBlock), inR(kBlock), outL(kBlock, 0.0f), outR(kBlock, 0.0f);

        for (int i = 0; i < kBlock; ++i)
        {
            const float s =
                0.25f * std::sin(2.0f * 3.14159265f * 440.0f * static_cast<float>(i) / static_cast<float>(kSampleRate));
            inL[i] = s;
            inR[i] = s;
        }

        float* ins[2] = {inL.data(), inR.data()};
        float* outs[2] = {outL.data(), outR.data()};

        for (int b = 0; b < 12; ++b)
        {
            controller.ProcessAudio(ins, outs, kBlock);
        }

        float peak = 0.0f;

        for (float s : outL)
        {
            peak = std::max(peak, std::abs(s));
        }

        return peak;
    };

    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateSignalPathNodeParam"}, {"nodeId", driveNodeId}, {"paramKey", "drive"}, {"value", 0.8}}
                                   .dump());
    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateSignalPathNodeParam"}, {"nodeId", driveNodeId}, {"paramKey", "level"}, {"value", 12.0}}
                                   .dump());
    host.Pump();
    const float peakHigh = measurePeak();
    Check(peakHigh > 0.05f, "active composite preset processes live audio natively");

    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateSignalPathNodeParam"}, {"nodeId", driveNodeId}, {"paramKey", "level"}, {"value", -24.0}}
                                   .dump());
    host.Pump();
    const float peakLow = measurePeak();
    Check(peakLow < peakHigh * 0.25f, "live node param edit immediately changes composite audio before saving");

    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateSignalPathNodeParam"}, {"nodeId", driveNodeId}, {"paramKey", "level"}, {"value", 0.0}}
                                   .dump());
    host.Pump();

    // 3. Update composite spec (exposedParams & exposedResources) and save via standard savePreset!
    controller.HandleUIMessage(nlohmann::json{
        {"type", "updateActiveCompositeSpec"},
        {"effectCategory", "drive"},
        {"name", "My Drive Strip"},
        {"description", "Custom drive channel"},
        {"author", "Tester"},
        {"tags", nlohmann::json::array({"drive", "custom"})},
        {"exposedParams", nlohmann::json::array({{{"paramId", "gain"},
                                                  {"displayName", "Gain"},
                                                  {"nodeId", driveNodeId},
                                                  {"nodeParamKey", "drive"},
                                                  {"minValue", 0.0},
                                                  {"maxValue", 1.0},
                                                  {"defaultValue", 0.5},
                                                  {"unit", ""},
                                                  {"curve", "log"}}})},
        {"exposedResources", nlohmann::json::array({{{"resourceId", "mainModel"},
                                                     {"displayName", "Model"},
                                                     {"nodeId", driveNodeId},
                                                     {"resourceType", "nam"},
                                                     {"resourceIndex", 0},
                                                     {"allowBrowseFile", true}}})},
    }
                                   .dump());
    host.Pump();

    host.ClearMessages();
    controller.HandleUIMessage(nlohmann::json{{"type", "savePreset"}, {"name", "My Drive Strip"}}.dump());
    host.Pump();

    const auto* added = host.FindLastMessage("compositeDefinitionAdded");
    Check(added != nullptr, "standard savePreset on composite preset emits compositeDefinitionAdded");
    std::string savedId;

    if (added && added->contains("definition"))
    {
        const auto savedDef = DeserializeCompositeEffectDefinition((*added)["definition"]);
        savedId = savedDef.id;
        Check(savedDef.name == "My Drive Strip", "saved metadata.name persisted");
        Check(savedDef.category == "drive", "saved effectCategory persisted");
        Check(savedDef.description == "Custom drive channel", "saved description persisted");
        Check(savedDef.author == "Tester", "saved author persisted");
        Check(savedDef.tags.size() == 2, "saved tags persisted");
        Check(savedDef.exposedParams.size() == 1 && savedDef.exposedParams[0].paramId == "gain" &&
                  savedDef.exposedParams[0].curve == "log",
              "saved exposedParams persisted");
        Check(savedDef.exposedResources.size() == 1 && savedDef.exposedResources[0].resourceId == "mainModel",
              "saved exposedResources persisted");
    }

    // 4. Verify live GetParam on registered CompositeEffectProcessor.
    auto proc = EffectRegistry::Instance().Create("composite:" + savedId);
    Check(proc != nullptr, "saved composite is registered in EffectRegistry");

    if (proc)
    {
        proc->Prepare(kSampleRate, kBlock);
        proc->SetParam("gain", 0.77);
        Check(std::abs(proc->GetParam("gain") - 0.77) < 1e-4, "CompositeEffectProcessor::GetParam returns live value");
    }

    // 5. Self-nesting inside the active composite preset must be rejected.
    host.ClearMessages();
    controller.HandleUIMessage(nlohmann::json{
        {"type", "addSignalPathNode"}, {"effectType", "composite:" + savedId}, {"insertAfter", "__input__"}}
                                   .dump());
    host.Pump();
    Check(host.FindLastMessage("error") != nullptr, "self-nesting composite inside itself is rejected");

    // 6. Save As New composite creates a second registered composite.
    host.ClearMessages();
    controller.HandleUIMessage(
        nlohmann::json{{"type", "saveActiveAsComposite"}, {"name", "My Drive Strip V2"}, {"saveAsNew", true}}.dump());
    host.Pump();
    const auto* addedV2 = host.FindLastMessage("compositeDefinitionAdded");
    std::string v2Id = addedV2 && addedV2->contains("definition") ? (*addedV2)["definition"].value("id", "") : "";
    Check(!v2Id.empty() && v2Id != savedId, "saveActiveAsComposite with saveAsNew creates a distinct composite id");
    Check(EffectRegistry::Instance().HasType("composite:" + savedId), "original composite remains registered");
    Check(EffectRegistry::Instance().HasType("composite:" + v2Id), "new composite is registered");

    // 7. Unsafe ID must be rejected.
    host.ClearMessages();
    controller.HandleUIMessage(
        nlohmann::json{{"type", "saveActiveAsComposite"}, {"id", "../escape"}, {"name", "Bad"}}.dump());
    host.Pump();
    Check(host.FindLastMessage("error") != nullptr, "unsafe composite ID is rejected");

    // 8. Cancel composite edit reverts to the previous regular preset without modifying the saved composite.
    host.ClearMessages();
    controller.HandleUIMessage(
        nlohmann::json{{"type", "updateActiveCompositeSpec"}, {"name", "Unsaved Rename"}}.dump());
    host.Pump();
    host.ClearMessages();
    controller.HandleUIMessage(nlohmann::json{{"type", "cancelCompositeEdit"}}.dump());
    host.Pump();
    const auto* afterCancel = host.FindLastMessage("state");
    bool revertedToNonComposite = false;

    if (afterCancel && afterCancel->contains("preset") && (*afterCancel)["preset"].is_object())
    {
        if (const auto presetOpt = PresetStorage::DeserializeFromJson((*afterCancel)["preset"].dump()))
        {
            revertedToNonComposite = !presetOpt->composite.has_value();
        }
    }

    Check(revertedToNonComposite, "cancelCompositeEdit exits composite mode and restores a non-composite preset");
}

void TestUiClientRoundTrip(const fs::path& root)
{
    std::cout << "\n--- uiclient & UiCommands preset-backed composite round-trip ---\n";
    RecordingTestHost host(root);
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(kSampleRate, kBlock);
    host.Pump();

    uiclient::UiClient* clientPtr = nullptr;
    uiclient::UiClient client([&](const std::string& msg) {
        controller.HandleUIMessage(msg);
        host.Pump();

        auto pending = std::move(host.messages);
        host.messages.clear();

        if (clientPtr)
        {
            for (const auto& m : pending)
            {
                clientPtr->Enqueue(m.dump());
            }

            clientPtr->DrainPending();
        }
    });
    clientPtr = &client;
    client.Start();
    uiclient::UiCommands commands(client);

    commands.NewComposite("Nano Composite", "channel");
    Check(client.State().activePreset.has_value() && client.State().activePreset->composite.has_value(),
          "UiClient activePreset carries CompositeSpec after NewComposite");

    commands.AddNode("overdrive", "__input__");
    std::string innerNodeId;

    if (client.State().activePreset)
    {
        for (const auto& n : client.State().activePreset->graph.nodes)
        {
            if (n.type != kNodeTypeInput && n.type != kNodeTypeOutput)
            {
                innerNodeId = n.id;
            }
        }
    }

    Check(!innerNodeId.empty(), "UiCommands::AddNode adds effect directly into activePreset graph");

    CompositeEffectDefinition saveMeta;
    saveMeta.id = client.State().activePreset->id;
    saveMeta.name = "Nano Composite Saved";
    saveMeta.category = "drive";
    ExposedParameter ep;
    ep.paramId = "drive";
    ep.displayName = "Drive";
    ep.nodeId = innerNodeId;
    ep.nodeParamKey = "drive";
    ep.minValue = 0.0;
    ep.maxValue = 1.0;
    ep.defaultValue = 0.5;
    saveMeta.exposedParams.push_back(ep);

    commands.SaveActiveAsComposite(saveMeta, false);
    const auto& comps = client.State().composites;
    auto it = std::find_if(comps.begin(), comps.end(),
                           [&](const uiclient::CompositeSummary& c) { return c.id == saveMeta.id; });
    Check(it != comps.end() && it->name == "Nano Composite Saved" && it->definition.exposedParams.size() == 1,
          "UiClient stores full saved CompositeEffectDefinition in state.composites");
}
} // namespace

int main()
{
    std::cout << std::unitbuf << "\n--- Composite Edit Workflow Tests ---\n";

    const fs::path sandbox =
        fs::temp_directory_path() /
        ("guitarfx-composite-edit-tests-" + std::to_string(std::hash<std::thread::id>{}(std::this_thread::get_id())));
    std::error_code ec;
    fs::remove_all(sandbox, ec);
    fs::create_directories(sandbox, ec);
    test::SetSettingsEnvRoot(sandbox);

    TestPresetBackedCompositeWorkflow(sandbox);
    TestUiClientRoundTrip(sandbox);

    fs::remove_all(sandbox, ec);

    if (gFailures > 0)
    {
        std::cerr << "Composite edit workflow tests failed: " << gFailures << "\n";
        return 1;
    }

    std::cout << "All composite edit workflow tests passed.\n";
    return 0;
}
