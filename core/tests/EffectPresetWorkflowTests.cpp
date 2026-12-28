/**
 * EffectPresetWorkflowTests.cpp - A saved effect preset brings back everything the node was
 * set to, in another chain.
 *
 * `saveEffectPreset` with a nodeId snapshots the engine's own copy of the node: parameters,
 * resources (the NAM model, the IR) and config. `applyEffectPreset` puts all of it back on a
 * node of the same type (controller/PluginControllerEffectPresets.cpp). These run both against
 * a headless controller, loading the preset into a chain other than the one it was saved from.
 */

#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <iterator>
#include <optional>
#include <string>
#include <vector>

#include <miniz.h>
#include <nlohmann/json.hpp>

#include "IPluginHost.h"
#include "PluginController.h"
#include "presets/PresetStorage.h"
#include "util/PathEncoding.h"

namespace fs = std::filesystem;
using guitarfx::GraphEdge;
using guitarfx::GraphNode;
using guitarfx::Preset;
namespace EffectGuids = guitarfx::EffectGuids;

namespace
{
class TestHost final : public guitarfx::IPluginHost
{
  public:
    explicit TestHost(fs::path root) : mRoot(std::move(root))
    {
    }

    void SendMessageToUI(const std::string& json) override
    {
        sent.push_back(json);
    }

    void BrowseFileAsync(guitarfx::BrowseFileType, const std::string&,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        callback(guitarfx::BrowseFileResult{});
    }

    void SaveFileAsync(guitarfx::BrowseFileType, const std::string&, const std::string&,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        callback(guitarfx::BrowseFileResult{});
    }

    void RunOnMainThread(std::function<void()> fn) override
    {
        fn();
    }

    [[nodiscard]] fs::path GetUserDataPath() const override
    {
        return mRoot;
    }

    [[nodiscard]] fs::path GetBundledAssetsPath() const override
    {
        return mRoot;
    }

    [[nodiscard]] double GetSampleRate() const override
    {
        return 48000.0;
    }

    [[nodiscard]] int GetBlockSize() const override
    {
        return 256;
    }

    [[nodiscard]] bool IsStandalone() const override
    {
        return true;
    }

    std::vector<std::string> sent;

  private:
    fs::path mRoot;
};

int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

std::optional<nlohmann::json> Latest(const TestHost& host, const std::string& type)
{
    for (auto it = host.sent.rbegin(); it != host.sent.rend(); ++it)
    {
        auto parsed = nlohmann::json::parse(*it, nullptr, false);

        if (parsed.is_object() && parsed.value("type", std::string{}) == type)
        {
            return parsed;
        }
    }

    return std::nullopt;
}

void Send(guitarfx::PluginController& controller, const std::string& type, nlohmann::json payload = {})
{
    if (!payload.is_object())
    {
        payload = nlohmann::json::object();
    }

    payload["type"] = type;
    controller.HandleUIMessage(payload.dump());
}

/// A fresh profile per test, keyed on when this run started so concurrent runs never share one.
fs::path Sandbox(const std::string& name)
{
    static const auto run = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count() % 100000000);
    const auto root = fs::temp_directory_path() / ("guitarfx-effect-preset-tests-" + run) / name;
    std::error_code ec;
    fs::remove_all(root, ec);
    fs::create_directories(root, ec);
#ifdef _WIN32
    _putenv_s("APPDATA", root.string().c_str());
#else
    setenv("HOME", root.string().c_str(), 1);
#endif
    return root;
}

fs::path ModelPath()
{
    return fs::path(GUITARFX_TEST_RESOURCES_DIR) / "assets" / "amps" / "Guitar" / "A2" /
           "Boosted-6505+-A2-Chugs-FullRig.nam";
}

fs::path IrPath()
{
    return fs::path(GUITARFX_TEST_RESOURCES_DIR) / "assets" / "ir" / "421 1960.wav";
}

GraphNode Node(const std::string& id, const std::string& type, std::map<std::string, double> params)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.params = std::move(params);
    return node;
}

guitarfx::ResourceRef FileRef(const std::string& resourceType, const fs::path& path)
{
    guitarfx::ResourceRef ref;
    ref.resourceType = resourceType;
    ref.filePath = path;
    return ref;
}

/// input -> nodes... -> output, in order.
Preset Chain(const std::string& id, std::vector<GraphNode> nodes)
{
    Preset preset;
    preset.id = id;
    preset.name = id;
    preset.category = "Test";
    preset.version = 2;

    GraphNode input;
    input.id = "__input__";
    input.type = guitarfx::kNodeTypeInput;
    GraphNode output;
    output.id = "__output__";
    output.type = guitarfx::kNodeTypeOutput;

    nodes.insert(nodes.begin(), input);
    nodes.push_back(output);

    for (std::size_t i = 0; i + 1 < nodes.size(); ++i)
    {
        preset.graph.edges.push_back(GraphEdge{nodes[i].id, nodes[i + 1].id, 0, 0, 1.0});
    }

    preset.graph.nodes = std::move(nodes);
    return preset;
}

void Load(guitarfx::PluginController& controller, const Preset& preset)
{
    const auto body = nlohmann::json::parse(guitarfx::PresetStorage::SerializeToJson(preset));
    Send(controller, "loadPreset", {{"preset", body}, {"presetId", preset.id}});
}

const GraphNode* LiveNode(const guitarfx::PluginController& controller, const std::string& nodeId)
{
    const auto& preset = controller.GetActivePreset();
    return preset ? preset->graph.FindNode(nodeId) : nullptr;
}

/// The saved entry named `name` for `effectType`, from the latest broadcast.
std::optional<nlohmann::json> Saved(const TestHost& host, const std::string& effectType, const std::string& name)
{
    const auto message = Latest(host, "effectPresets");

    if (!message || !message->contains("byEffectType") || !(*message)["byEffectType"].contains(effectType))
    {
        return std::nullopt;
    }

    for (const auto& entry : (*message)["byEffectType"][effectType])
    {
        if (entry.value("name", std::string{}) == name)
        {
            return entry;
        }
    }

    return std::nullopt;
}

bool HasFile(const GraphNode& node, const fs::path& path)
{
    return !node.resources.empty() && fs::path(node.resources.front().filePath) == path;
}

void TestModelAndIrComeBackInAnotherChain()
{
    TestHost host(Sandbox("model-and-ir"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    auto amp = Node("amp_1", EffectGuids::kAmpNamOptimized,
                    {{"inputGain", 3.0}, {"outputGain", -2.0}, {"useCalibration", 0.0}});
    amp.resources = {FileRef("nam", ModelPath())};
    auto cab = Node("cab_1", EffectGuids::kCabIr, {{"mix", 0.8}, {"outputGain", -1.5}});
    cab.resources = {FileRef("ir", IrPath())};
    Load(controller, Chain("p-source", {amp, cab}));

    Send(controller, "saveEffectPreset",
         {{"effectType", EffectGuids::kAmpNamOptimized},
          {"nodeId", "amp_1"},
          {"name", "Chugs"},
          {"parameters", {{"inputGain", 99.0}}}});
    Send(controller, "saveEffectPreset", {{"effectType", EffectGuids::kCabIr}, {"nodeId", "cab_1"}, {"name", "421"}});

    const auto savedAmp = Saved(host, EffectGuids::kAmpNamOptimized, "Chugs");
    const auto savedCab = Saved(host, EffectGuids::kCabIr, "421");
    Expect(savedAmp.has_value() && savedCab.has_value(), "both presets are saved and broadcast");

    if (!savedAmp || !savedCab)
    {
        return;
    }

    Expect(savedAmp->value("parameters", nlohmann::json::object()).value("inputGain", 0.0) == 3.0,
           "a save with a nodeId takes the parameters from the engine's node, not the payload");
    Expect(savedAmp->contains("resources") && (*savedAmp)["resources"].size() == 1,
           "the model is saved with the preset");
    Expect(!savedAmp->value("parameters", nlohmann::json::object()).contains("calibrationInputLevel"),
           "the injected calibration level is not saved");

    // Another chain: the same effects with no model or IR chosen, and other settings.
    Load(controller, Chain("p-target", {Node("amp_x", EffectGuids::kAmpNamOptimized, {{"inputGain", 0.0}}),
                                        Node("cab_x", EffectGuids::kCabIr, {{"mix", 1.0}})}));

    Send(controller, "applyEffectPreset",
         {{"nodeId", "amp_x"}, {"effectType", EffectGuids::kAmpNamOptimized}, {"presetId", savedAmp->value("id", "")}});
    Send(controller, "applyEffectPreset",
         {{"nodeId", "cab_x"}, {"effectType", EffectGuids::kCabIr}, {"presetId", savedCab->value("id", "")}});

    const auto* ampNode = LiveNode(controller, "amp_x");
    const auto* cabNode = LiveNode(controller, "cab_x");
    Expect(ampNode && HasFile(*ampNode, ModelPath()), "the model is recalled into the other chain");
    Expect(ampNode && ampNode->params.at("inputGain") == 3.0 && ampNode->params.at("outputGain") == -2.0,
           "the amp's parameters are recalled with it");
    Expect(ampNode && ampNode->params.at("useCalibration") == 0.0, "a calibration toggle that was off stays off");
    Expect(cabNode && HasFile(*cabNode, IrPath()), "the IR is recalled into the other chain");
    Expect(cabNode && cabNode->params.at("mix") == 0.8 && cabNode->params.at("outputGain") == -1.5,
           "the cab's parameters are recalled with it");
    Expect(controller.GetActivePreset()->id == "p-target", "the preset being edited is still the target");
}

void TestOlderEntriesLeaveTheModelAlone()
{
    TestHost host(Sandbox("parameters-only"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    // No nodeId: what an older client sends, and all an older entry holds.
    Send(controller, "saveEffectPreset",
         {{"effectType", EffectGuids::kAmpNamOptimized}, {"name", "Hot"}, {"parameters", {{"inputGain", 5.0}}}});
    const auto saved = Saved(host, EffectGuids::kAmpNamOptimized, "Hot");
    Expect(saved && !saved->contains("resources") && !saved->contains("config"),
           "a save without a node stores parameters alone");

    auto amp = Node("amp_1", EffectGuids::kAmpNamOptimized, {{"inputGain", 0.0}});
    amp.resources = {FileRef("nam", ModelPath())};
    Load(controller, Chain("p-model", {amp}));

    Send(controller, "applyEffectPreset",
         {{"nodeId", "amp_1"},
          {"effectType", EffectGuids::kAmpNamOptimized},
          {"presetId", saved ? saved->value("id", "") : ""}});

    const auto* node = LiveNode(controller, "amp_1");
    Expect(node && node->params.at("inputGain") == 5.0, "the parameters are applied");
    Expect(node && HasFile(*node, ModelPath()), "the node keeps its own model");
}

void TestAnOlderEntryIsBroughtUpToDate()
{
    TestHost host(Sandbox("older-entry"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    // Saved before the parameters it lacks existed: the Octave's engine choice, and the EQ's extra bands.
    Send(controller, "saveEffectPreset", {{"effectType", "octave"}, {"name", "Sub"}, {"parameters", {{"mix", 0.5}}}});
    Send(controller, "saveEffectPreset",
         {{"effectType", "eq_parametric"}, {"name", "Flat"}, {"parameters", {{"outputGain", 0.0}}}});
    const auto octave = Saved(host, "octave", "Sub");
    const auto eq = Saved(host, "eq_parametric", "Flat");
    Load(controller, Chain("p-older", {Node("oct_1", "octave", {{"engine", 1.0}}),
                                       Node("eq_1", "eq_parametric", {{"bands", 1.0}, {"band5Gain", 9.0}})}));
    Send(controller, "applyEffectPreset",
         {{"nodeId", "oct_1"}, {"effectType", "octave"}, {"presetId", octave ? octave->value("id", "") : ""}});
    Send(controller, "applyEffectPreset",
         {{"nodeId", "eq_1"}, {"effectType", "eq_parametric"}, {"presetId", eq ? eq->value("id", "") : ""}});

    const auto* octaveNode = LiveNode(controller, "oct_1");
    Expect(octaveNode && octaveNode->params.at("engine") == 0.0, "an older entry keeps the engine it was saved with");
    const auto* eqNode = LiveNode(controller, "eq_1");
    Expect(eqNode && eqNode->params.at("band5Gain") == 0.0 && eqNode->params.at("bands") == 0.0,
           "a band the entry does not know is put back to its default");
}

void TestConfigIsSavedWithoutTransientKeysAndScrubbedForTheUi()
{
    TestHost host(Sandbox("config"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    auto source = Node("gain_1", EffectGuids::kGain, {{"gain", 4.0}, {"retiredKey", 1.0}});
    source.config = {{"pluginStateBase64", "c3RhdGU="}, {"showPluginEditor", "1"}, {"someSetting", "on"}};
    Load(controller, Chain("p-config", {source}));

    Send(controller, "saveEffectPreset", {{"effectType", EffectGuids::kGain}, {"nodeId", "gain_1"}, {"name", "Boost"}});
    const auto saved = Saved(host, EffectGuids::kGain, "Boost");
    Expect(saved.has_value(), "the preset is saved");

    if (!saved)
    {
        return;
    }

    const auto config = saved->value("config", nlohmann::json::object());
    Expect(!config.contains("showPluginEditor"), "a transient editor request is not saved");
    Expect(!config.contains("pluginStateBase64") && config.value("pluginStateBase64Length", "") == "8",
           "plugin state never reaches the UI, only its length");

    auto target = Node("gain_x", EffectGuids::kGain, {{"gain", 0.0}});
    target.config = {{"showPluginEditor", "0"}};
    Load(controller, Chain("p-config-target", {target}));

    Send(controller, "applyEffectPreset",
         {{"nodeId", "gain_x"}, {"effectType", EffectGuids::kGain}, {"presetId", saved->value("id", "")}});

    const auto* node = LiveNode(controller, "gain_x");
    Expect(node && node->params.at("gain") == 4.0, "the gain is applied");
    Expect(node && !node->params.contains("retiredKey"), "a key the effect does not declare is left out");
    Expect(node && node->config.contains("someSetting") && node->config.at("someSetting") == "on",
           "the node's config is restored");
    Expect(node && node->config.contains("pluginStateBase64") && node->config.at("pluginStateBase64") == "c3RhdGU=",
           "the stored state is restored in full, not the UI's scrubbed copy");
    Expect(node && node->config.contains("showPluginEditor") && node->config.at("showPluginEditor") == "0",
           "the target keeps its own transient keys");
}

void TestAPresetOnlyLoadsIntoItsOwnEffect()
{
    TestHost host(Sandbox("wrong-type"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    auto amp = Node("amp_1", EffectGuids::kAmpNamOptimized, {{"inputGain", 2.0}});
    amp.resources = {FileRef("nam", ModelPath())};
    Load(controller, Chain("p-types", {amp, Node("fx_1", EffectGuids::kFxNam, {{"inputGain", 0.0}})}));

    Send(controller, "saveEffectPreset",
         {{"effectType", EffectGuids::kAmpNamOptimized}, {"nodeId", "amp_1"}, {"name", "Amp"}});
    const auto saved = Saved(host, EffectGuids::kAmpNamOptimized, "Amp");
    Send(controller, "applyEffectPreset",
         {{"nodeId", "fx_1"},
          {"effectType", EffectGuids::kAmpNamOptimized},
          {"presetId", saved ? saved->value("id", "") : ""}});

    const auto* fx = LiveNode(controller, "fx_1");
    Expect(fx && fx->resources.empty() && fx->params.at("inputGain") == 0.0,
           "a Neural Amp preset is not applied to a Neural FX node");
}

std::vector<std::uint8_t> ReadBytes(const fs::path& path)
{
    std::ifstream input(path, std::ios::binary);
    return {std::istreambuf_iterator<char>(input), std::istreambuf_iterator<char>()};
}

std::vector<std::uint8_t> BuildZip(const std::vector<std::pair<std::string, std::vector<std::uint8_t>>>& entries)
{
    mz_zip_archive archive{};

    if (!mz_zip_writer_init_heap(&archive, 0, 0))
    {
        return {};
    }

    for (const auto& [name, data] : entries)
    {
        mz_zip_writer_add_mem(&archive, name.c_str(), data.empty() ? nullptr : data.data(), data.size(),
                              MZ_DEFAULT_COMPRESSION);
    }

    void* buffer = nullptr;
    std::size_t size = 0;
    std::vector<std::uint8_t> zip;

    if (mz_zip_writer_finalize_heap_archive(&archive, &buffer, &size))
    {
        zip.assign(static_cast<std::uint8_t*>(buffer), static_cast<std::uint8_t*>(buffer) + size);
    }

    mz_zip_writer_end(&archive);
    return zip;
}

/// A factory archive, bundle.soundshed.presets, whose effect presets choose the IR, the model
/// (through a blend) and, in one entry, an IR it does not carry. Its effect presets are keyed
/// as the archive's author might: the IR cab under a legacy alias.
void WriteFactoryArchiveWithEffectPresets(const fs::path& root)
{
    const auto entry = [](const char* id, const char* name, nlohmann::json parameters, nlohmann::json resources,
                          nlohmann::json config) {
        nlohmann::json preset = {{"id", id}, {"name", name}, {"parameters", std::move(parameters)}};

        if (!resources.is_null())
        {
            preset["resources"] = std::move(resources);
        }

        if (!config.is_null())
        {
            preset["config"] = std::move(config);
        }

        return preset;
    };

    nlohmann::json manifest;
    manifest["formatVersion"] = 1;
    manifest["presets"] =
        nlohmann::json::array({nlohmann::json::parse(guitarfx::PresetStorage::SerializeToJson(Chain("pack-rig", {})))});
    manifest["resources"] = nlohmann::json::array(
        {{{"id", "ir-1"}, {"name", "Pack 421"}, {"type", "ir"}, {"fileName", "421.wav"}},
         {{"id", "model-1"}, {"name", "Pack Chugs"}, {"type", "nam"}, {"fileName", "chugs.nam"}}});
    manifest["blends"] = nlohmann::json::array(
        {{{"id", "blend-1"}, {"name", "Pack Blend"}, {"models", nlohmann::json::array({"model-1"})}}});
    manifest["effectPresets"] = {
        {"cab_ir",
         nlohmann::json::array(
             {entry("efp-421", "Pack 421", {{"mix", 0.7}, {"outputGain", -3.0}},
                    nlohmann::json::array(
                        {{{"resourceType", "ir"}, {"resourceId", "ir-1"}, {"filePath", "C:/author/421.wav"}}}),
                    nullptr),
              entry("efp-missing", "Missing IR", {{"mix", 1.0}},
                    nlohmann::json::array({{{"resourceType", "ir"}, {"resourceId", "not-in-archive"}}}), nullptr)})},
        {EffectGuids::kAmpNamBlend, nlohmann::json::array({entry("efp-blend", "Pack Blend", nlohmann::json::object(),
                                                                 nullptr, {{"blendId", "blend-1"}})})},
    };

    const auto text = manifest.dump(2);
    const auto zip = BuildZip({{"presets.json", std::vector<std::uint8_t>(text.begin(), text.end())},
                               {"resources/421.wav", ReadBytes(IrPath())},
                               {"resources/chugs.nam", ReadBytes(ModelPath())}});

    const auto dir = root / "presets" / "factory";
    fs::create_directories(dir);
    std::ofstream output(dir / "bundle.soundshed.presets", std::ios::binary);
    output.write(reinterpret_cast<const char*>(zip.data()), static_cast<std::streamsize>(zip.size()));
}

/// The factory entry named `name` for `effectType`, from the latest broadcast.
std::optional<nlohmann::json> Factory(const TestHost& host, const std::string& effectType, const std::string& name)
{
    const auto message = Latest(host, "effectPresets");

    if (!message || !message->contains("factoryByEffectType") ||
        !(*message)["factoryByEffectType"].contains(effectType))
    {
        return std::nullopt;
    }

    for (const auto& entry : (*message)["factoryByEffectType"][effectType])
    {
        if (entry.value("name", std::string{}) == name)
        {
            return entry;
        }
    }

    return std::nullopt;
}

void TestAFactoryArchiveShipsPresetsThatChooseItsIrsAndBlends()
{
    const auto root = Sandbox("factory-archive");
    WriteFactoryArchiveWithEffectPresets(root);
    TestHost host(root);
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "getEffectPresets");

    const auto cab = Factory(host, EffectGuids::kCabIr, "Pack 421");
    const auto blend = Factory(host, EffectGuids::kAmpNamBlend, "Pack Blend");
    Expect(cab.has_value(), "an archive's effect preset is offered under the canonical type, whatever alias it used");
    Expect(blend.has_value(), "a blend node's effect preset is offered");
    Expect(!Factory(host, EffectGuids::kCabIr, "Missing IR"),
           "an entry naming an IR the archive does not carry is left out");
    Expect(Saved(host, EffectGuids::kCabIr, "Pack 421") == std::nullopt, "factory entries are not the user's own");

    if (!cab || !blend)
    {
        return;
    }

    Expect(cab->value("id", "") == "bundle__efp-421", "the entry's id is scoped by the archive");
    const auto resources = cab->value("resources", nlohmann::json::array());
    Expect(resources.size() == 1 && resources[0].value("resourceId", "") == "bundle__ir-1" &&
               !resources[0].contains("filePath"),
           "its IR is the archive's, on the scoped id, with no path from the author's machine");

    // The IR is in use while nothing else chooses it: cleaning up the library must keep it.
    Send(controller, "queryResourceUsage", {{"resourceType", "ir"}, {"resourceId", "bundle__ir-1"}});
    const auto usage = Latest(host, "resourceUsageInfo");
    Expect(usage && usage->value("inUse", false) && usage->value("usageKind", "") == "effectPreset" &&
               usage->value("usageName", "") == "Pack 421",
           "an IR only a factory effect preset chooses counts as in use");

    Load(controller, Chain("p-target", {Node("cab_x", EffectGuids::kCabIr, {{"mix", 1.0}, {"outputGain", 0.0}}),
                                        Node("blend_x", EffectGuids::kAmpNamBlend, {})}));
    Send(controller, "applyEffectPreset",
         {{"nodeId", "cab_x"}, {"effectType", EffectGuids::kCabIr}, {"presetId", cab->value("id", "")}});
    Send(controller, "applyEffectPreset",
         {{"nodeId", "blend_x"}, {"effectType", EffectGuids::kAmpNamBlend}, {"presetId", blend->value("id", "")}});

    const auto* cabNode = LiveNode(controller, "cab_x");
    Expect(cabNode && !cabNode->resources.empty() && cabNode->resources.front().resourceId == "bundle__ir-1",
           "applying it chooses the archive's IR");
    Expect(cabNode && cabNode->params.at("mix") == 0.7 && cabNode->params.at("outputGain") == -3.0,
           "and sets its parameters");
    const auto* blendNode = LiveNode(controller, "blend_x");
    Expect(blendNode && blendNode->config.contains("blendId") && blendNode->config.at("blendId") == "bundle__blend-1",
           "a blend preset chooses the archive's blend");

    // Switched off, factory archives offer nothing, and their presets no longer apply.
    Send(controller, "setSetting", {{"key", "factoryPresets.archiveLoadingEnabled"}, {"value", false}});
    Send(controller, "getEffectPresets");
    Expect(!Factory(host, EffectGuids::kCabIr, "Pack 421"),
           "with factory archives off, none of their presets is offered");

    Load(controller, Chain("p-off", {Node("cab_y", EffectGuids::kCabIr, {{"mix", 1.0}})}));
    Send(controller, "applyEffectPreset",
         {{"nodeId", "cab_y"}, {"effectType", EffectGuids::kCabIr}, {"presetId", cab->value("id", "")}});
    const auto* offNode = LiveNode(controller, "cab_y");
    Expect(offNode && offNode->resources.empty() && offNode->params.at("mix") == 1.0,
           "with factory archives off, their presets no longer apply");
}
} // namespace

int main()
{
    TestModelAndIrComeBackInAnotherChain();
    TestOlderEntriesLeaveTheModelAlone();
    TestAnOlderEntryIsBroughtUpToDate();
    TestConfigIsSavedWithoutTransientKeysAndScrubbedForTheUi();
    TestAPresetOnlyLoadsIntoItsOwnEffect();
    TestAFactoryArchiveShipsPresetsThatChooseItsIrsAndBlends();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "EffectPresetWorkflowTests passed" << std::endl;
    return 0;
}
