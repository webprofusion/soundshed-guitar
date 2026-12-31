/**
 * UiClientTests.cpp - Soundshed Nano Q's client library, against a real engine.
 *
 * The client talks to a headless PluginController over the same JSON messages the WebView UI
 * uses, in process (the controller's outbound messages are queued into the client, the
 * client's requests go to HandleUIMessage), so these exercise the protocol end to end with no
 * JUCE involved. The presentation logic the views lean on - chain layout, preset filtering,
 * value formatting, tuner smoothing, tap tempo, the effect presentation table - is checked
 * against the web UI's behaviour it ports.
 */

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdlib>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <functional>
#include <iostream>
#include <optional>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "IPluginHost.h"
#include "PluginController.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "dsp/effects/GraphicEQEffect.h"
#include "presets/PresetStorage.h"
#include "net/Http.h"
#include "uiclient/EqBands.h"
#include "uiclient/Looper.h"
#include "uiclient/Riffs.h"
#include "uiclient/Analysis.h"
#include "uiclient/Automation.h"
#include "uiclient/DspDiagnostics.h"
#include "uiclient/DspStatus.h"
#include "uiclient/Metronome.h"
#include "uiclient/UpdateCheck.h"
#include "uiclient/VisualizerBackground.h"
#include "uiclient/SignalFlow.h"
#include "uiclient/BlendMix.h"
#include "uiclient/ChainDropRules.h"
#include "uiclient/ChainHistory.h"
#include "uiclient/ChainLayout.h"
#include "uiclient/EffectPresentation.h"
#include "uiclient/ExposedResources.h"
#include "uiclient/FeatureFlags.h"
#include "uiclient/FxLibrary.h"
#include "uiclient/FxMarks.h"
#include "uiclient/InputLevelling.h"
#include "controller/InputModePresentation.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/Instruments.h"
#include "uiclient/LayoutMode.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/Tone3000.h"
#include "uiclient/ToneSharing.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiClientParsing.h"
#include "uiclient/UiClientParsing.h"
#include "uiclient/UiCommands.h"
#include "util/PathEncoding.h"
#include "util/Wav.h"

namespace fs = std::filesystem;
using namespace guitarfx;
using namespace guitarfx::uiclient;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

class LoopbackHost final : public IPluginHost
{
  public:
    explicit LoopbackHost(fs::path root) : mRoot(std::move(root))
    {
    }

    void SendMessageToUI(const std::string& json) override
    {
        if (client != nullptr)
        {
            client->Enqueue(json);
        }
    }

    void BrowseFileAsync(BrowseFileType, const std::string&, std::function<void(const BrowseFileResult&)> cb) override
    {
        cb(BrowseFileResult{});
    }

    void SaveFileAsync(BrowseFileType, const std::string&, const std::string&,
                       std::function<void(const BrowseFileResult&)> cb) override
    {
        cb(BrowseFileResult{});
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

    UiClient* client = nullptr;

  private:
    fs::path mRoot;
};

fs::path Sandbox(const std::string& name)
{
    static const auto run = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count() % 100000000);
    const auto root = fs::temp_directory_path() / ("guitarfx-uiclient-tests-" + run) / name;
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

GraphNode Node(const std::string& id, const std::string& type, bool enabled = true)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.enabled = enabled;
    return node;
}

Preset BuildPreset(const std::string& id, const std::string& name, int scenes = 1)
{
    Preset preset;
    preset.id = id;
    preset.name = name;
    preset.category = "Test";
    preset.graph.nodes = {Node("__input__", kNodeTypeInput), Node("gain_1", EffectGuids::kGain),
                          Node("__output__", kNodeTypeOutput)};
    preset.graph.nodes[1].params["gain"] = 2.0;
    preset.graph.edges = {GraphEdge{"__input__", "gain_1", 0, 0, 1.0}, GraphEdge{"gain_1", "__output__", 0, 0, 1.0}};

    for (int i = 0; i < scenes; ++i)
    {
        preset.scenes.push_back({"scene-" + std::to_string(i + 1), "Scene " + std::to_string(i + 1), preset.graph});
    }

    return preset;
}

/// Runs the engine's idle pass and applies whatever it sent, as the editor's tick does.
void Pump(PluginController& controller, UiClient& client)
{
    for (int i = 0; i < 3; ++i)
    {
        controller.OnIdle();
        client.DrainPending();
    }
}

void TestClientMirrorsTheEngine()
{
    LoopbackHost host(Sandbox("mirror"));
    PluginController controller(host);
    controller.Initialize();

    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);

    for (const auto& preset : {BuildPreset("pa", "Alpha", 2), BuildPreset("pb", "Beta")})
    {
        client.Send("savePreset", {{"saveMode", "overwrite"},
                                   {"presetId", preset.id},
                                   {"name", preset.name},
                                   {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    }

    int sessionCalls = 0;
    auto subscription = client.Subscribe(Topic::Session, [&sessionCalls] { ++sessionCalls; });

    client.Start();
    Pump(controller, client);
    const auto& state = client.State();

    Expect(state.haveState, "Start() brings the full state");
    Expect(sessionCalls == 1, "a topic's listeners run once per drain, however many messages touched it");
    Expect(!state.catalog.empty() && state.FindEffectType(EffectGuids::kGain) != nullptr, "the effect catalog arrives");
    Expect(state.FindPresetSummary("pa") && state.FindPresetSummary("pb"), "the preset list arrives");

    commands.LoadPreset("pa");
    Pump(controller, client);
    Expect(state.activePresetId == "pa" && state.activePreset && state.activePreset->name == "Alpha",
           "LoadPreset loads by id and the client mirrors it");

    commands.SelectScene("scene-2");
    Pump(controller, client);
    Expect(state.activeSceneId == "scene-2", "SelectScene switches scene");

    commands.SetNodeParam("gain_1", "gain", 4.5);
    Expect(state.activePreset->graph.FindNode("gain_1")->params.at("gain") == 4.5,
           "a param change is mirrored at once");
    Expect(controller.GetActivePreset()->graph.FindNode("gain_1")->params.at("gain") == 4.5, "and reaches the engine");

    // Stepping follows the list as it is shown and wraps, as the web UI's previous/next.
    const PresetQuery all;
    const auto list = FilterPresets(state, all);
    const auto index = [&list](const std::string& id) {
        return static_cast<int>(
            std::find_if(list.begin(), list.end(), [&id](const PresetSummary& p) { return p.id == id; }) -
            list.begin());
    };
    commands.StepPreset(+1, all);
    Pump(controller, client);
    const auto expectedNext = list[static_cast<std::size_t>((index("pa") + 1) % static_cast<int>(list.size()))].id;
    Expect(state.activePresetId == expectedNext, "StepPreset(+1) loads the next preset in the list");

    commands.StepPreset(+1, PresetQuery{.folderId = kPresetFolderRecents});
    Pump(controller, client);
    Expect(state.activePresetId ==
               list[static_cast<std::size_t>((index(expectedNext) + 1) % static_cast<int>(list.size()))].id,
           "from Recents, which each load reorders, it goes through the whole library");
    commands.LoadPreset(expectedNext);
    Pump(controller, client);

    commands.StepPreset(+1, PresetQuery{.text = "no preset has this name"});
    Pump(controller, client);
    Expect(state.activePresetId ==
               list[static_cast<std::size_t>((index(expectedNext) + 1) % static_cast<int>(list.size()))].id,
           "with nothing in the list, it goes through every preset");

    commands.StepPreset(-1, PresetQuery{.text = "alpha"});
    Pump(controller, client);
    Expect(state.activePresetId == "pa", "a search is stepped through, and from outside it Previous goes to its last");

    subscription.Reset();
    client.Send("requestState");
    Pump(controller, client);
    Expect(sessionCalls == 1, "an unsubscribed listener is not called");
}

// A UI opened later marks the pad the player was on, before anything moves the cursor.
void TestSetlistMarkWhenOpened()
{
    LoopbackHost host(Sandbox("setlist-mark"));
    PluginController controller(host);
    controller.Initialize();
    const auto send = [&controller](const std::string& json) { controller.HandleUIMessage(json); };

    UiClient first(send);
    host.client = &first;
    const auto preset = BuildPreset("pa", "Alpha");
    first.Send("savePreset", {{"saveMode", "overwrite"},
                              {"presetId", preset.id},
                              {"name", preset.name},
                              {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    first.Send("setSetlistSlot", {{"index", 2}, {"presetId", "pa"}});
    first.Send("setSetlistCursor", {{"cursorIndex", 2}});

    UiClient second(send);
    host.client = &second;
    second.Start();
    Pump(controller, second);
    Expect(second.State().setlistCursor == 2, "the setlists a UI starts with say which pad is current");
}

// A scene past the first with a chain of its own: the client shows that scene's chain, and an
// edit made there is seen. The engine sends a preset's scenes and no working graph, so the
// parsed preset used to keep the first scene's chain whatever scene was active.
void TestSecondSceneShowsItsOwnChain()
{
    LoopbackHost host(Sandbox("scenes"));
    PluginController controller(host);
    controller.Initialize();

    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);

    auto preset = BuildPreset("ps", "Scenes", 2);
    auto& solo = preset.scenes[1].graph;
    solo.nodes.insert(solo.nodes.begin() + 2, Node("gain_2", EffectGuids::kGain));
    solo.edges = {GraphEdge{"__input__", "gain_1", 0, 0, 1.0}, GraphEdge{"gain_1", "gain_2", 0, 0, 1.0},
                  GraphEdge{"gain_2", "__output__", 0, 0, 1.0}};
    client.Send("savePreset", {{"saveMode", "overwrite"},
                               {"presetId", preset.id},
                               {"name", preset.name},
                               {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    client.Start();
    Pump(controller, client);
    const auto& state = client.State();

    commands.LoadPreset("ps");
    Pump(controller, client);
    commands.SelectScene("scene-2");
    Pump(controller, client);
    Expect(state.activeSceneId == "scene-2" && state.activePreset &&
               state.activePreset->graph.FindNode("gain_2") != nullptr,
           "the second scene shows its own chain");

    commands.RemoveNode("gain_2");
    Pump(controller, client);
    Expect(state.activePreset && state.activePreset->graph.FindNode("gain_2") == nullptr,
           "removing an effect in the second scene is seen");

    commands.SelectScene("scene-1");
    Pump(controller, client);
    Expect(state.activePreset && state.activePreset->graph.FindNode("gain_2") == nullptr &&
               state.activePreset->graph.FindNode("gain_1") != nullptr,
           "the first scene shows its own chain again");
}

/// A factory archive's effect presets can choose its models, IRs and blends, which only the
/// engine holds, so the client lists them and leaves applying them to the engine.
void TestFactoryPackEffectPresetsApplyInTheEngine()
{
    LoopbackHost host(Sandbox("factory-pack-presets"));
    PluginController controller(host);
    controller.Initialize();

    std::vector<std::string> sentTypes;
    UiClient client([&controller, &sentTypes](const std::string& json) {
        sentTypes.push_back(nlohmann::json::parse(json).value("type", ""));
        controller.HandleUIMessage(json);
    });
    host.client = &client;
    UiCommands commands(client);

    const auto preset = BuildPreset("pa", "Alpha");
    client.Send("savePreset", {{"saveMode", "overwrite"},
                               {"presetId", preset.id},
                               {"name", preset.name},
                               {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    client.Start();
    Pump(controller, client);
    commands.LoadPreset("pa");
    Pump(controller, client);

    // As the engine sends them when a factory archive ships effect presets.
    const nlohmann::json pack =
        nlohmann::json::array({{{"id", "bundle__boost"}, {"name", "Pack Boost"}, {"parameters", {{"gain", 6.0}}}}});
    client.Enqueue(nlohmann::json{{"type", "effectPresets"},
                                  {"byEffectType", nlohmann::json::object()},
                                  {"factoryByEffectType", {{EffectGuids::kGain, pack}}}}
                       .dump());
    client.DrainPending();

    const auto& listed = client.State().factoryPackEffectPresets;
    const auto entries = listed.find(EffectGuids::kGain);
    Expect(entries != listed.end() && entries->second.size() == 1 && entries->second[0].source == "factoryPack",
           "a factory archive's effect presets are listed apart from the user's");

    if (entries == listed.end() || entries->second.empty())
    {
        return;
    }

    sentTypes.clear();
    commands.ApplyEffectPreset("gain_1", entries->second[0]);
    Expect(sentTypes == std::vector<std::string>{"applyEffectPreset"},
           "one is applied by the engine, not as parameter changes from the client");
}

/// The keys a registry factory preset is applied in: its parameterOrder first, then the rest,
/// as the web UI's applyEffectPresetParams (core/ui/ts/signalPath/effectPresets.ts) sends them.
std::vector<std::string> FactoryPresetApplyOrder(const EffectPresetDefinition& preset)
{
    std::vector<std::string> keys;

    for (const auto& key : preset.parameterOrder)
    {
        if (preset.parameters.count(key) != 0 && std::find(keys.begin(), keys.end(), key) == keys.end())
        {
            keys.push_back(key);
        }
    }

    for (const auto& [key, value] : preset.parameters)
    {
        (void)value;

        if (std::find(keys.begin(), keys.end(), key) == keys.end())
        {
            keys.push_back(key);
        }
    }

    return keys;
}

/// Every Graphic EQ profile, applied from the catalog the way a native UI's presets menu does, leaves
/// the node - the engine's graph, the live DSP and the client's mirror - holding exactly that
/// profile's band count and band values, whichever layout it switched from.
void TestGraphicEqFactoryProfilesApplyExactly()
{
    LoopbackHost host(Sandbox("graphic-eq-profiles"));
    PluginController controller(host);
    controller.Initialize();

    std::vector<std::string> sentParamKeys;
    UiClient client([&controller, &sentParamKeys](const std::string& json) {
        const auto message = nlohmann::json::parse(json);

        if (message.value("type", "") == "updateSignalPathNodeParam")
        {
            sentParamKeys.push_back(message.value("paramKey", ""));
        }

        controller.HandleUIMessage(json);
    });
    host.client = &client;
    UiCommands commands(client);

    // Start from an edited 10-band curve, so a profile has band count and values to undo.
    auto preset = BuildPreset("pa", "Alpha");
    auto eq = Node("eq_1", EffectGuids::kEqGraphic);
    eq.params["bandCount"] = 10.0;

    for (int band = 1; band <= GraphicEQEffect::kMaxBands; ++band)
    {
        const std::string prefix = "band" + std::to_string(band);
        eq.params[prefix + "Enabled"] = 1.0;
        eq.params[prefix + "Gain"] = band % 2 == 0 ? 6.0 : -4.5;
        eq.params[prefix + "Freq"] = 100.0 * band;
        eq.params[prefix + "Q"] = 3.0;
    }

    preset.graph.nodes.insert(preset.graph.nodes.begin() + 2, eq);
    preset.graph.edges = {GraphEdge{"__input__", "gain_1", 0, 0, 1.0}, GraphEdge{"gain_1", "eq_1", 0, 0, 1.0},
                          GraphEdge{"eq_1", "__output__", 0, 0, 1.0}};
    preset.scenes[0].graph = preset.graph;
    client.Send("savePreset", {{"saveMode", "overwrite"},
                               {"presetId", preset.id},
                               {"name", preset.name},
                               {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    client.Start();
    Pump(controller, client);
    commands.LoadPreset("pa");
    Pump(controller, client);

    const auto registered = EffectRegistry::Instance().GetTypeInfo(EffectGuids::kEqGraphic);
    const auto* catalogued = client.State().FindEffectType(EffectGuids::kEqGraphic);
    Expect(registered.has_value() && registered->presets.size() == 6, "the Graphic EQ registers six profiles");
    Expect(catalogued != nullptr && catalogued->presets.size() == 6, "and the client's catalog lists all six");

    if (!registered || catalogued == nullptr || !controller.GetActivePreset())
    {
        return;
    }

    // Registry order alternates 5 and 10 bands, so each step changes the layout.
    for (const auto& definition : registered->presets)
    {
        const auto entry = std::find_if(catalogued->presets.begin(), catalogued->presets.end(),
                                        [&definition](const EffectPresetInfo& p) { return p.id == definition.id; });
        Expect(entry != catalogued->presets.end() && entry->source == "factory",
               definition.id + " is in the client's catalog as a factory preset");

        if (entry == catalogued->presets.end())
        {
            continue;
        }

        sentParamKeys.clear();
        commands.ApplyEffectPreset("eq_1", *entry);
        Pump(controller, client);

        const auto* engineNode = controller.GetActivePreset()->graph.FindNode("eq_1");
        const auto* liveEq = controller.GetMixer().GetNodeProcessor("pa", "eq_1");
        const auto* mirrored =
            client.State().activePreset ? client.State().activePreset->graph.FindNode("eq_1") : nullptr;
        Expect(engineNode != nullptr && liveEq != nullptr && mirrored != nullptr,
               definition.id + ": the node is found");

        if (engineNode == nullptr || liveEq == nullptr || mirrored == nullptr)
        {
            continue;
        }

        std::vector<std::string> wrong;

        for (const auto& [key, value] : definition.parameters)
        {
            const auto stored = engineNode->params.find(key);
            const auto shown = mirrored->params.find(key);

            if (stored == engineNode->params.end() || stored->second != value || liveEq->GetParam(key) != value ||
                shown == mirrored->params.end() || shown->second != value)
            {
                wrong.push_back(key);
            }
        }

        Expect(wrong.empty(),
               definition.id + ": the engine, live DSP and client all hold the profile" +
                   (wrong.empty() ? std::string{}
                                  : " (wrong: " + wrong.front() + ", " + std::to_string(wrong.size()) + " keys)"));
        Expect(liveEq->GetParam("bandCount") == definition.parameters.at("bandCount"),
               definition.id + ": the live EQ runs the profile's band count");
        Expect(sentParamKeys == FactoryPresetApplyOrder(definition),
               definition.id + ": keys are sent in the preset's parameterOrder, then the rest");
    }
}

/// A factory preset's parameterOrder is read from the catalog and leads the apply; keys it
/// does not name follow, and names it lists that the preset does not carry are skipped.
void TestFactoryPresetParameterOrder()
{
    const auto parsed = parse::EffectPreset(nlohmann::json::parse(R"({
        "id": "p", "name": "P", "source": "factory",
        "parameters": {"alpha": 1, "bandCount": 10, "band1Gain": 3, "zeta": 2},
        "parameterOrder": ["bandCount", "missing", "zeta", 7, "bandCount"]})"),
                                            "factory");
    Expect(parsed.parameterOrder == std::vector<std::string>{"bandCount", "missing", "zeta", "bandCount"},
           "parameterOrder is read from the catalog, skipping non-strings");
    Expect(parse::EffectPreset(nlohmann::json::parse(R"({"id": "q", "parameters": {"a": 1}})"), "factory")
               .parameterOrder.empty(),
           "a preset without parameterOrder parses with none");

    std::vector<std::string> sentParamKeys;
    UiClient client([&sentParamKeys](const std::string& json) {
        sentParamKeys.push_back(nlohmann::json::parse(json).value("paramKey", ""));
    });
    UiCommands commands(client);

    commands.ApplyEffectPreset("gain_1", parsed);
    Expect(sentParamKeys == std::vector<std::string>{"bandCount", "zeta", "alpha", "band1Gain"},
           "ordered keys go first, once each, then the rest in key order");
}

/// The tone sharing service as the web UI reads it (core/ui/ts/toneSharingPanel/).
// The chain's undo/redo and A/B (ChainHistory), as the web UI's historyModel.ts.
void TestChainHistory()
{
    SignalGraph graph;
    graph.nodes.push_back(GraphNode{"in", kNodeTypeInput});
    GraphNode gate{"gate", "noise_gate"};
    gate.params["threshold"] = -60.0;
    graph.nodes.push_back(gate);
    graph.nodes.push_back(GraphNode{"out", kNodeTypeOutput});
    graph.edges = {GraphEdge{"in", "gate"}, GraphEdge{"gate", "out"}};

    // A turned knob and a bypass are node messages; a node added is a reload.
    auto turned = graph;
    turned.FindNode("gate")->params["threshold"] = -40.0;
    turned.FindNode("gate")->enabled = false;
    const auto diff = DiffNodeStates(graph, turned);
    Expect(diff && diff->size() == 1 && diff->front().params.size() == 1 && diff->front().bypassed == true,
           "history: a knob and a bypass replay as node messages");
    auto grown = graph;
    grown.nodes.insert(grown.nodes.begin() + 2, GraphNode{"comp", "compressor"});
    Expect(!DiffNodeStates(graph, grown), "history: an added node needs the whole chain");
    Expect(DescribeGraphChange(&graph, grown, {}) == "Add compressor", "history: an addition is described");

    // Key order and engine-owned config do not count as edits.
    auto blob = graph;
    blob.FindNode("gate")->config["pluginStateBase64"] = "xyz";
    Expect(GraphSignature(blob) == GraphSignature(graph), "history: a plugin's own state is not an edit");

    ChainHistory history;
    Expect(!history.IsSeeded() && !history.CanUndo(), "history: nothing before it is seeded");
    history.Reset(MakeSnapshot(graph, "p", "", "Loaded"));
    history.Push(MakeSnapshot(graph, "p", "", "same")); // unchanged: no step
    Expect(!history.CanUndo(), "history: an unchanged graph records nothing");
    history.Push(MakeSnapshot(turned, "p", "", "Noise gate off"));
    Expect(history.CanUndo() && history.UndoLabel() == "Noise gate off", "history: an edit is a step");
    const auto* back = history.Undo();
    Expect(back != nullptr && back->signature == GraphSignature(graph) && history.CanRedo(),
           "history: undo returns the state before");

    // A branch from a past position drops the redo; B keeps its own stack.
    history.Push(MakeSnapshot(grown, "p", "", "Add compressor"));
    Expect(!history.CanRedo(), "history: a new edit after undo drops the redo");
    const auto* b = history.SetActiveSlot(ChainHistory::Slot::B);
    Expect(b != nullptr && b->signature == GraphSignature(graph) && !history.CanUndo(), "history: B starts as loaded");
    history.SetActiveSlot(ChainHistory::Slot::A);
    Expect(history.CopyActiveToOther() && history.EditCount(ChainHistory::Slot::B) == 1,
           "history: copying A over B is a step in B");
}

// Tone3000 through Soundshed's relay (Tone3000.h), and the HTTP workers' cancelling (net/Http.h).
void TestTone3000AndHttp()
{
    namespace t3 = tone3000;
    Expect(
        t3::Url(t3::TonesSearchPath("Super Reverb", "full-rig", "newest", "2", 3)) ==
            "https://api-guitar.soundshed.com/v1/resourcesearch/tones/search?page=3&page_size=20&query=Super%20Reverb&gear=full-rig&sort=newest&architecture=2",
        "tone3000: a search path");
    Expect(t3::ModelsPath("87866", 1, "2") == "/models?tone_id=87866&page=1&page_size=100&architecture=2",
           "tone3000: a models path");
    Expect(t3::FavoritesPath(2) == "/tones/favorited?page=2&page_size=20", "tone3000: the favourites path");
    Expect(t3::FormatCount(0) == "0" && t3::FormatCount(999) == "999" && t3::FormatCount(1234) == "1,234" &&
               t3::FormatCount(1234567) == "1,234,567",
           "tone3000: counts as the web writes them");
    {
        const std::string dot = " \xC2\xB7 ";
        t3::Tone tone;
        tone.id = "7";
        tone.gear = "amp";
        tone.creatorUsername = "mad";
        tone.creatorName = "Mad Hatter";
        tone.modelsCount = 3;
        tone.downloads = 1234;
        tone.platform = "nam";
        Expect(t3::ToneMetaLine(tone, "nam", -1, false) ==
                   "by mad" + dot + "3 models" + dot + "1,234 downloads" + dot + "nam",
               "tone3000: a tone's line");
        Expect(t3::ToneMetaLine(tone, "nam", 1, true) ==
                   "amp" + dot + "by mad" + dot + "1 model" + dot + "1,234 downloads" + dot + "nam",
               "tone3000: a favourite's line names its gear; a fetched count wins");
        t3::Tone unknown = tone;
        unknown.downloads = -1;
        Expect(t3::ToneMetaLine(unknown, "nam", -1, false) == "by mad" + dot + "3 models" + dot + "nam",
               "tone3000: downloads not known are left out");
        Expect(t3::ParseTone(nlohmann::json{{"id", 1}}).downloads == -1 &&
                   t3::ParseTone(nlohmann::json{{"id", 1}, {"downloads_count", 0}}).downloads == 0,
               "tone3000: a missing downloads count is not known");

        guitarfx::uiclient::ClientState state;
        guitarfx::uiclient::LibraryResource a;
        a.id = "tone3000:m1";
        a.metadata = {{"provider", "tone3000"}, {"toneId", "7"}, {"modelId", "m1"}};
        state.resources["nam"] = {a};
        t3::Model m1, m2;
        m1.id = "m1";
        m2.id = "m2";
        const std::vector<t3::Model> both{m1, m2}, one{m1};
        Expect(t3::ToneImportedBadge(state, "nam", tone, &both) == "1/2 imported" &&
                   t3::ToneImportedBadge(state, "nam", tone, &one) == "Imported" &&
                   t3::ToneImportedBadge(state, "nam", tone, nullptr) == "1 imported" &&
                   t3::ToneImportedBadge(state, "ir", tone, nullptr).empty(),
               "tone3000: a tone's imported badge");
    }
    Expect(t3::ThroughRelay("https://www.tone3000.com/api/v1/models/742072/download/x.nam") ==
               "https://api-guitar.soundshed.com/v1/resourcesearch/models/742072/download/x.nam",
           "tone3000: a model download goes through the relay");
    Expect(t3::ThroughRelay("https://cdn.example.com/x.nam") == "https://cdn.example.com/x.nam",
           "tone3000: other URLs stay");

    const auto tones = t3::ParseTones(nlohmann::json::parse(
        R"({"data":[{"id":87866,"title":"Mesa","gear":"amp-cab","models_count":2,"images":["https://img/x.png"],
            "user":{"id":"u1","username":"mad","display_name":"Mad Hatter"}}],"page":2,"page_size":20,"total":41,"total_pages":3})"));
    Expect(tones.items.size() == 1 && tones.items[0].id == "87866" && tones.items[0].creatorName == "Mad Hatter" &&
               tones.items[0].imageUrl == "https://img/x.png" && tones.page == 2 && tones.totalPages == 3,
           "tone3000: tones parse, ids as text");
    const auto models = t3::ParseModels(nlohmann::json::parse(
        R"({"data":[{"id":742072,"name":"Red Modern","model_url":"https://www.tone3000.com/api/v1/models/742072/download/a.nam","tone_id":87866,"architecture_version":"2"}],"total_pages":0})"));
    Expect(models.items.size() == 1 && models.items[0].architecture == "2" && models.totalPages == 1,
           "tone3000: models parse");

    const auto payload = t3::ImportPayload(tones.items[0], models.items[0], "nam", "", "AAAA");
    Expect(payload.value("resourceId", "") == "tone3000:742072" &&
               payload["metadata"].value("modelId", "") == "742072" &&
               payload["metadata"].value("captureScope", "") == "amp+cab" && payload.value("category", "") == "amp-cab",
           "tone3000: an import is named as the web UI names it");

    ClientState state;
    guitarfx::uiclient::LibraryResource imported;
    imported.id = "elsewhere";
    imported.type = "nam";
    imported.metadata = {{"provider", "tone3000"}, {"modelId", "742072"}};
    state.resources["nam"].push_back(imported);
    Expect(t3::FindImported(state, "nam", models.items[0]) != nullptr,
           "tone3000: an import is found by the model id it records");

    // A transport that blocks until cancelled: destroying the workers cuts it short at once.
    struct Blocking final : net::HttpTransport
    {
        std::atomic<bool> started{false};

        net::HttpResponse Perform(const net::HttpRequest&, net::CancelToken& cancel) override
        {
            std::atomic<bool> aborted{false};

            if (!cancel.SetAbort([&aborted] { aborted = true; }))
            {
                return {};
            }

            started = true;

            while (!aborted.load())
            {
                std::this_thread::sleep_for(std::chrono::milliseconds(1));
            }

            cancel.ClearAbort();
            return {};
        }
    };

    auto transport = std::make_shared<Blocking>();
    std::atomic<bool> cut{false};
    const auto began = std::chrono::steady_clock::now();
    {
        net::HttpWorkers workers(transport, 2);
        workers.Run([&workers, &cut] { cut = workers.Perform(net::HttpRequest{}).cancelled; });

        while (!transport->started.load())
        {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
    }
    Expect(cut.load() && std::chrono::steady_clock::now() - began < std::chrono::seconds(5),
           "http: destroying the workers cancels a request in flight");
}

void TestToneSharing()
{
    using namespace guitarfx::uiclient::tones;

    // The envelope, and a session handed out by sign-in.
    const auto signedIn = ParseResponse(
        200, R"({"ok":true,"data":{"sessionId":"s-1","user":{"id":"u1","email":"a@b.c","displayName":"Ann"}}})");
    Expect(signedIn.ok && signedIn.sessionId == "s-1", "a sign-in answer's session is found in its data");
    Expect(ParseUser(signedIn.data) && ParseUser(signedIn.data)->Label() == "Ann", "the user reads by display name");
    Expect(ParseResponse(200, "{}", "s-2").sessionId == "s-2", "the x-session-id header wins");

    const auto refused =
        ParseResponse(401, R"({"ok":false,"error":{"code":"INVALID_TOKEN","message":"Invalid code"}})");
    Expect(!refused.ok && refused.error == "Invalid code", "an error reads as the service's message");
    Expect(ParseResponse(409, "").error == "Request failed (409)", "a bodiless error reads as its status");
    Expect(!ParseResponse(200, R"({"ok":false})").ok, "ok:false is a failure whatever the status");
    Expect(ParseResponse(0, "").error.find("connection") != std::string::npos, "no answer at all says so");

    // The featured page: presets and packs mixed.
    const auto home = ParseHome(nlohmann::json::parse(R"({"rows":[
        {"id":"r1","title":"Featured","items":[
            {"id":"i1","kind":"item","title":" Crunch ","type":"preset","downloadCount":1250,
             "creatorDisplayName":"Ann","creatorProfileHandle":"ann_b","creatorAvatarUrl":"/v1/auth/avatar/a1",
             "tags":["preset","crunch"]},
            {"id":"p1","kind":"pack","title":"Pack","thumbnailUrl":"/v1/packs/p1/thumbnail"}]},
        {"id":"r2","title":"Empty","items":[]}]})"));
    Expect(home.size() == 1, "an empty row is left out");

    if (!home.empty() && home[0].tones.size() == 2)
    {
        const auto& preset = home[0].tones[0];
        Expect(preset.title == "Crunch" && !preset.IsPack(), "a preset card, title trimmed");
        Expect(preset.downloads == 1250 && FormatCount(preset.downloads) == "1.3K", "downloads, compact");
        Expect(preset.creatorHandle == "@ann_b", "the creator's handle gets its @");
        Expect(preset.creatorAvatarUrl == "https://api-guitar.soundshed.com/v1/auth/avatar/a1",
               "and the avatar a full URL");
        Expect(preset.tags == std::vector<std::string>{"crunch"}, "\"preset\" is not shown as a tag");

        const auto& pack = home[0].tones[1];
        Expect(pack.IsPack() && pack.thumbnailUrl == "https://api-guitar.soundshed.com/v1/packs/p1/thumbnail",
               "a pack card, its thumbnail without a doubled /v1");
    }
    else
    {
        Expect(false, "the featured row has its two cards");
    }

    // A pack list: a thumbnail only where the pack has one.
    const auto packs = ParsePacks(nlohmann::json::parse(
        R"({"packs":[{"id":"p2","title":"With","thumbnailAssetId":"legacy_available"},{"id":"p3","title":"Without","thumbnailAssetId":null}]})"));
    Expect(packs.size() == 2 && !packs[0].thumbnailUrl.empty() && packs[1].thumbnailUrl.empty(),
           "a pack without a picture is not asked for one");

    const auto detail = ParsePackDetail(nlohmann::json::parse(
        R"({"pack":{"id":"p1","title":"Pack"},"items":[{"itemId":"b","title":"Second","sortOrder":2},{"itemId":"a","title":"First","sortOrder":1}]})"));
    Expect(detail && detail->items.size() == 2 && detail->items[0].itemId == "a", "a pack's presets come in its order");

    Expect(ItemsPath(2, " high gain ", "high-gain") == "/items?page=2&pageSize=36&q=high%20gain&tag=high-gain",
           "the preset search path, encoded");
    Expect(ShareLink(packs[0]) == "https://api-guitar.soundshed.com/share/pack/p2", "a pack's share link");
    Expect(NormalizeHandle("@@x") == "", "a handle is at least two characters");
    Expect(FormatCount(999) == "999" && FormatCount(12'400) == "12K" && FormatCount(2'000'000) == "2M",
           "counts read as the web UI writes them");

    // What is installed: the setting both UIs keep.
    nlohmann::json settings = {
        {kInstalledSettingKey,
         {{{"id", "tone-sharing-api:item:i1"},
           {"title", "Crunch"},
           {"presetIds", {"user-1"}},
           {"resources", {{{"type", "nam"}, {"id", "r1"}}}}},
          {{"id", "tone-sharing-api:p1"}, {"packId", "p1"}, {"presetIds", {"user-2", "user-3"}}}}}};
    Expect(InstalledEntries(settings).size() == 2, "installed entries are read from the setting");
    Expect(FindInstalled(settings, EntryIdFor(home.empty() ? Tone{} : home[0].tones[0])).has_value(),
           "a preset is installed under its item entry id");
    Expect(FindInstalled(settings, PackEntryId("p1")) && FindInstalled(settings, PackEntryId("p1"))->IsPack(),
           "a pack under its pack entry id");

    // The install replies.
    UiClient client([](const std::string&) {});
    guitarfx::uiclient::UiCommands commands(client);
    std::vector<std::string> sent;
    UiClient sending([&sent](const std::string& json) { sent.push_back(json); });
    guitarfx::uiclient::UiCommands sendingCommands(sending);
    sendingCommands.InstallPresetArchives({{"id", "tone-sharing-api:item:i1"}, {"title", "Crunch"}}, {},
                                          nlohmann::json::array({{{"title", "Crunch"}, {"data", "UEsFBg=="}}}));
    const auto request = sent.empty() ? nlohmann::json() : nlohmann::json::parse(sent.back());
    Expect(request.value("type", "") == "installPresetArchives" &&
               request.value("requestId", "") == "tone-sharing-api:item:i1",
           "an install is sent with its entry id as the request id");
    Expect(sending.State().toneInstalls.count("tone-sharing-api:item:i1") == 1 &&
               sending.State().toneInstalls.at("tone-sharing-api:item:i1").status ==
                   guitarfx::uiclient::ToneInstall::Status::Installing,
           "and is shown installing until it is answered");

    client.Enqueue(R"({"type":"presetArchivesInstalled","entryId":"e1","presetIds":["user-9"]})");
    client.Enqueue(
        R"({"type":"presetArchivesInstallFailed","entryId":"e2","message":"Install failed","detail":"Needs TONE3000 models"})");
    client.DrainPending();
    const auto& installs = client.State().toneInstalls;
    Expect(installs.count("e1") && installs.at("e1").status == guitarfx::uiclient::ToneInstall::Status::Installed &&
               installs.at("e1").presetIds == std::vector<std::string>{"user-9"},
           "an install that succeeded knows its presets");
    Expect(installs.count("e2") && installs.at("e2").detail == "Needs TONE3000 models", "one that failed knows why");

    // Models that could not be downloaded are named in a notice with OK, once each.
    (void)client.TakeNotifications();
    client.Enqueue(
        R"({"type":"presetArchivesInstalled","entryId":"e3","presetIds":["a","b"],"missingRemote":["Crunch","Crunch","Lead"]})");
    client.DrainPending();
    const auto notices = client.TakeNotifications();
    Expect(notices.size() == 1 && notices[0].kind == guitarfx::uiclient::Notification::Kind::Alert &&
               notices[0].detail.find("2 presets imported, but these models could not be downloaded and their slots "
                                      "are left empty: Crunch, Lead.") == 0,
           "missing models are an alert naming each once");
    Expect(tones::MissingModelsNotice(1, {"Crunch"}).find("The preset was imported, but this model") == 0 &&
               tones::MissingModelsNotice(1, {"Crunch"}).find("its slot is left empty: Crunch.") != std::string::npos,
           "and one reads in the singular");

    // The feed's wording, as the web's feed.ts and format.ts.
    tones::Tone card;
    card.creatorName = "Sam";
    card.creatorHandle = "@sam_plays";
    Expect(tones::CreatorLine(card) == "Sam (@sam_plays)", "a card names its creator and handle");
    card.creatorName.clear();
    Expect(tones::CreatorLine(card) == "@sam_plays", "or the handle alone");
    Expect(tones::ModerationLabel("approved").empty() && tones::ModerationLabel("").empty(),
           "approved content has no badge");
    Expect(tones::ModerationLabel(" Pending_Review ") == "pending review", "other states read in lower case");
    Expect(tones::NoMatchText("clean", "Blues") == "No community presets match \"clean\" with the tag \"Blues\".",
           "a search with no results names the words and the tag");
    Expect(tones::NoMatchText("", "") == "No community presets match.", "and neither when there are none");
    Expect(tones::LoadedText(36, true) == "36 loaded" && tones::LoadedText(40, false) == "40 loaded, end of results" &&
               tones::LoadedText(0, false).empty(),
           "the feed counts what it has loaded");

    client.Enqueue(R"({"type":"installedPresetArchiveDeleted","id":"e1","presetIds":["user-9"]})");
    client.DrainPending();
    Expect(client.State().toneInstalls.count("e1") == 0, "a removed install is forgotten");
    (void)commands;
}

void TestTelemetryDecoding()
{
    UiClient client([](const std::string&) {});
    client.Enqueue(
        R"({"type":"sldRoster","seq":7,"nodes":[["preset","p1","amp","x",0],["post","","global_eq","y",0]]})");
    client.Enqueue(R"({"type":"sld","seq":7,"r":[-12.5,-20,0,0],"i":[-10,-18,0,0],"o":[-0.1,-6,2,1],)"
                   R"("d":[-3,-9,0,0,2,-40,-50,0,0,1]})");
    client.DrainPending();
    const auto& telemetry = client.State().telemetry;
    Expect(telemetry.rawInput.peakDb == -12.5, "raw input level decoded");
    Expect(telemetry.output.clipped && telemetry.output.clipCount == 2, "output clip decoded");
    Expect(telemetry.nodes.count("p1::amp") == 1 && telemetry.nodes.at("p1::amp").channelCount == 2,
           "a preset node is keyed <presetId>::<nodeId>");
    Expect(telemetry.nodes.count("post::global_eq") == 1 && telemetry.nodes.at("post::global_eq").peakDb == -40,
           "a global node is keyed <scope>::<nodeId>");
}

void TestChainLayoutWalksParallelLanes()
{
    SignalGraph graph;
    graph.nodes = {Node("__input__", kNodeTypeInput),     Node("drive", EffectGuids::kOverdrive),
                   Node("split", EffectGuids::kSplitter), Node("a", EffectGuids::kDelayDigital),
                   Node("b1", EffectGuids::kChorus),      Node("b2", EffectGuids::kPhaser),
                   Node("mix", EffectGuids::kMixer),      Node("rev", EffectGuids::kReverbRoom),
                   Node("__output__", kNodeTypeOutput)};
    graph.edges = {{"__input__", "drive", 0, 0, 1.0}, {"drive", "split", 0, 0, 1.0}, {"split", "b1", 1, 0, 1.0},
                   {"split", "a", 0, 0, 1.0},         {"a", "mix", 0, 0, 1.0},       {"b1", "b2", 0, 0, 1.0},
                   {"b2", "mix", 0, 1, 1.0},          {"mix", "rev", 0, 0, 1.0},     {"rev", "__output__", 0, 0, 1.0}};

    const auto layout = BuildChainLayout(graph);
    Expect(layout.items.size() == 4, "drive, the parallel block, its join and the reverb");
    Expect(layout.items[1].kind == ChainItem::Kind::Parallel && layout.items[1].collapsible,
           "a splitter/mixer pair is a collapsible parallel block");
    Expect(layout.items[1].branches.size() == 2 &&
               layout.items[1].branches[0].nodeIds == std::vector<std::string>{"a"} &&
               layout.items[1].branches[1].nodeIds == std::vector<std::string>{"b1", "b2"},
           "branches in port order, each walked to the join");
    Expect(layout.items[2].nodeId == "mix" && layout.items[3].nodeId == "rev",
           "the join is drawn, then the chain goes on");
    Expect(layout.NodeBefore("b2") == "b1" && layout.NodeBefore("a") == "split" &&
               layout.NodeBefore("drive") == kInputNodeId,
           "NodeBefore follows the branch a node is on");
}

void TestChainLayoutWalksNestedSplits()
{
    // drive → split → [ a → inner → [ c | (empty) ] → innerMix → d | b ] → mix → output
    SignalGraph graph;
    graph.nodes = {Node("__input__", kNodeTypeInput),     Node("drive", EffectGuids::kOverdrive),
                   Node("split", EffectGuids::kSplitter), Node("a", EffectGuids::kDelayDigital),
                   Node("inner", EffectGuids::kSplitter), Node("c", EffectGuids::kChorus),
                   Node("innerMix", EffectGuids::kMixer), Node("d", EffectGuids::kPhaser),
                   Node("b", EffectGuids::kReverbRoom),   Node("mix", EffectGuids::kMixer),
                   Node("__output__", kNodeTypeOutput)};
    graph.edges = {{"__input__", "drive", 0, 0, 1.0}, {"drive", "split", 0, 0, 1.0}, {"split", "a", 0, 0, 1.0},
                   {"split", "b", 1, 0, 1.0},         {"a", "inner", 0, 0, 1.0},     {"inner", "c", 0, 0, 1.0},
                   {"inner", "innerMix", 1, 1, 1.0},  {"c", "innerMix", 0, 0, 1.0},  {"innerMix", "d", 0, 0, 1.0},
                   {"d", "mix", 0, 0, 1.0},           {"b", "mix", 0, 1, 1.0},       {"mix", "__output__", 0, 0, 1.0}};

    const auto layout = BuildChainLayout(graph);
    Expect(layout.items.size() == 3 && layout.items[1].joinNodeId == "mix", "the outer split joins at its own mixer");
    const auto& first = layout.items[1].branches[0];
    Expect(first.items.size() == 4 && first.items[0].nodeId == "a" &&
               first.items[1].kind == ChainItem::Kind::Parallel && first.items[1].splitNodeId == "inner" &&
               first.items[1].joinNodeId == "innerMix" && first.items[2].nodeId == "innerMix" &&
               first.items[3].nodeId == "d",
           "the inner split is a parallel block in the branch, and the branch goes on past its mixer");
    Expect(first.items[1].collapsible && first.items[1].branches.size() == 2 &&
               first.items[1].branches[0].nodeIds == std::vector<std::string>{"c"} &&
               first.items[1].branches[1].nodeIds.empty(),
           "the inner split's own branches");
    Expect(first.nodeIds == std::vector<std::string>{"a", "inner", "c", "innerMix", "d"},
           "the branch's nodes, the inner split's included, in drawing order");
    Expect(layout.FindParallel("innerMix") == &first.items[1] && layout.FindParallel("inner") == &first.items[1] &&
               layout.FindParallel("mix") == &layout.items[1] && layout.FindParallel("c") == nullptr,
           "FindParallel finds a block by its split or join at any depth");
    Expect(layout.NodeBefore("c") == "inner" && layout.NodeBefore("d") == "innerMix" &&
               layout.NodeBefore("a") == "split",
           "NodeBefore follows nested branches");
}

// A NAM Blend's knobs as the web UI draws and plays them (blendUtils.ts, signalPathBlend.ts).
void TestBlendMix()
{
    ClientState state;
    BlendSummary blend;
    blend.id = "b1";
    blend.name = "Crunch";
    blend.parameters = {"drive", "gain"};
    blend.mappings = {{"m1", "gain", std::nullopt, {{"gain", 0.2}, {"drive", 0.5}}},
                      {"m2", "gain", std::nullopt, {{"gain", 0.6}, {"drive", 0.5}}},
                      {"m3", "gain", std::nullopt, {{"gain", 0.6}, {"drive", 0.9}}}};
    state.blends.push_back(blend);

    GraphNode node;
    node.id = "n1";
    node.type = EffectGuids::kAmpNamBlend;
    node.config["blendId"] = "b1";

    Expect(FindNodeBlend(state, node) != nullptr, "a blend node finds its blend by id");
    Expect((MappedBlendParamIds(blend) == std::vector<std::string>{"drive", "gain"}),
           "knobs follow the definition's order");

    const auto range = ComputeBlendParamRange("gain", blend, std::nullopt);
    Expect(std::abs(range.min - 2.0) < 1e-9 && std::abs(range.max - 6.0) < 1e-9 &&
               std::abs(range.defaultValue - 6.0) < 1e-9,
           "a knob spans the captured values on its own scale, its default their median");

    // Unset, each knob starts at the median: gain 0.6, drive 0.5, which is m2 exactly.
    Expect(BlendMatchLine(state, node, blend) == "Playing: m2", "at a capture, that model plays alone");

    node.params["gain"] = 0.3;
    Expect(BlendMatchLine(state, node, blend) == "Mix: m1 90% / m2 10%", "between two, both are named with shares");
    node.config["blendModeOverride"] = "snap";
    Expect(BlendMatchLine(state, node, blend) == "Playing: m1", "snap plays the nearest alone");

    const auto target = BlendTarget(node, blend);
    const auto gainPoints = BlendMappedPoints("gain", blend, target);
    Expect(gainPoints.size() == 2 && std::abs(gainPoints[0].display - 2.0) < 1e-9 && gainPoints[0].selectable &&
               gainPoints[1].selectable && !gainPoints[0].selected,
           "gain marks both captures at drive 5, neither selected at 3");
    const auto drivePoints = BlendMappedPoints("drive", blend, target);
    Expect(drivePoints.size() == 2 && drivePoints[0].selected && !drivePoints[1].selectable,
           "drive marks 5 as where it is; 9 is out of reach at gain 3");

    auto moved = target;
    moved["drive"] = 0.85;
    const auto* closest = ClosestBlendMapping("drive", 0.85, blend, moved);
    Expect(closest != nullptr && closest->modelId == "m3", "a snap turn lands on the nearest capture of that knob");
    Expect(std::abs(NormalizeBlendValue(7.5, FindBlendParamSpec("gain")) - 0.75) < 1e-9 &&
               std::abs(DenormalizeBlendValue(0.75, FindBlendParamSpec("gain")) - 7.5) < 1e-9,
           "knob values are sent 0..1");

    // No knob set and none captured: the Blend sweep.
    BlendSummary sweep;
    sweep.mappings = {{"a", "", std::nullopt, {}}, {"b", "", std::nullopt, {}}, {"c", "", std::nullopt, {}}};
    const auto mix = SelectBlendMix(sweep.mappings, {}, 0.75, false);
    Expect(mix && mix->primary == 1 && mix->secondary == 2 && std::abs(mix->secondaryWeight - 0.5) < 1e-9,
           "the sweep places plain models evenly and mixes the two around it");
}

// A composite's slots and a Custom Effect's: what the effect editor draws a picker for and
// what UiCommands names to the engine (exposedResourceSlots.ts, presetV2.ts).
void TestExposedResourceSlots()
{
    const auto catalog = nlohmann::json::parse(R"([
        {"type": "composite:amp-and-cab", "name": "Amp and Cab", "exposedResources": [
            {"resourceId": "amp", "displayName": "Amp Model", "resourceType": "nam", "resourceIndex": 0},
            {"resourceId": "cab", "displayName": "Cab IR", "resourceType": "ir", "resourceIndex": 0}]},
        {"type": ")" + std::string(EffectGuids::kWasmHost) +
                                               R"(", "name": "Custom Effect", "resourceType": "wasm",
         "exposedResources": [{"resourceId": "module", "displayName": "Module", "resourceType": "wasm",
                               "resourceIndex": 0}]}
    ])");

    ClientState state;
    state.catalog = parse::EffectCatalog(catalog);

    GraphNode composite;
    composite.id = "c1";
    composite.type = "composite:amp-and-cab";
    const auto compositeSlots = NodeExposedResources(state, composite);
    Expect(compositeSlots.size() == 2 && compositeSlots[0].resourceIndex == 0 && compositeSlots[1].resourceIndex == 1,
           "a composite's slots are numbered in declaration order, whatever inner slot they forward to");
    Expect(compositeSlots[1].displayName == "Cab IR" && compositeSlots[1].resourceType == "ir",
           "a composite slot keeps its name and kind");

    GraphNode wasm;
    wasm.id = "w1";
    wasm.type = EffectGuids::kWasmHost;
    wasm.config["wasmGuestDescriptor"] =
        nlohmann::json::array({
                                  {{"key", "name"}, {"value", "Sampler"}},
                                  {{"key", "resource.samples.title"}, {"value", "Samples"}},
                                  {{"key", "resource.samples.type"}, {"value", "wav"}},
                                  {{"key", "resource.samples.allowBrowseFile"}, {"value", "false"}},
                                  {{"key", "resource.table.name"}, {"value", "Table"}},
                                  {{"key", "resource.module.title"}, {"value", "Shadowed"}},
                                  {{"key", "resource.bad-id.title"}, {"value", "Ignored"}},
                              })
            .dump();
    const auto wasmSlots = NodeExposedResources(state, wasm);
    Expect(wasmSlots.size() == 3 && wasmSlots[0].resourceId == "module" && wasmSlots[0].resourceIndex == 0,
           "a Custom Effect keeps its module slot first, and an id the host uses is not declared again");
    Expect(wasmSlots[1].resourceId == "samples" && wasmSlots[1].resourceIndex == 1 &&
               wasmSlots[1].displayName == "Samples" && wasmSlots[1].resourceType == "wav" &&
               !wasmSlots[1].allowBrowseFile,
           "a declared slot takes the next index, its title, type and browse flag");
    Expect(wasmSlots[2].resourceId == "table" && wasmSlots[2].resourceIndex == 2 &&
               wasmSlots[2].displayName == "Table" && wasmSlots[2].resourceType == "blob" &&
               wasmSlots[2].allowBrowseFile,
           "a slot with only a name is a blob that can be browsed for");

    // The chain card's avatar: the descriptor's picture, built from base64 when that is all it has.
    Expect(NodeCustomEffectThumbnail(state, composite).empty() && NodeAvatarDataUrl(state, composite).empty(),
           "a node with no layout and no module has no avatar of its own");
    Expect(NodeCustomEffectThumbnail(state, wasm).empty(), "a module that names no picture has none");
    wasm.config["wasmGuestDescriptor"] =
        nlohmann::json::array({
                                  {{"key", "effect.thumbnailBase64"}, {"value", "AAEC"}},
                                  {{"key", "effect.thumbnailMimeType"}, {"value", "image/webp"}},
                              })
            .dump();
    Expect(NodeCustomEffectThumbnail(state, wasm) == "data:image/webp;base64,AAEC" &&
               NodeAvatarDataUrl(state, wasm) == "data:image/webp;base64,AAEC",
           "a module's base64 picture becomes a data URL");
    wasm.config["wasmGuestDescriptor"] =
        nlohmann::json::array({{{"key", "effect.thumbnailDataUrl"}, {"value", "https://example.com/a.png"}}}).dump();
    Expect(NodeCustomEffectThumbnail(state, wasm).empty(), "a remote picture is never fetched");
    uiclient::CustomEffectEntry entry;
    entry.id = "fx1";
    entry.thumbnailDataUrl = "data:image/png;base64,AAEC";
    state.customEffects.push_back(entry);
    wasm.config["customEffectId"] = "fx1";
    Expect(NodeCustomEffectThumbnail(state, wasm) == "data:image/png;base64,AAEC",
           "without its own, the library entry's picture");
    // The effect page's artwork: a composite's cab slot is tried even when its ref names no kind.
    const auto resource = [](const std::string& type, const std::string& id, const std::string& imageUrl) {
        uiclient::LibraryResource r;
        r.id = id;
        r.type = type;
        r.metadata = {{"imageUrl", imageUrl}};
        return r;
    };
    state.resources["nam"] = {resource("nam", "plain", ""), resource("nam", "local", "file:///C:/amp.png")};
    state.resources["ir"] = {resource("ir", "cab", "  https://example.com/cab.jpg ")};
    ResourceRef amp;
    amp.resourceType = "nam";
    amp.resourceId = "plain";
    ResourceRef cab;
    cab.resourceId = "cab";
    composite.resources = {amp, cab};
    Expect(NodeResourceArtworkUrl(state, composite) == "https://example.com/cab.jpg",
           "a composite's artwork comes from its cab slot when the amp has none, trimmed");
    composite.resources[0].resourceId = "local";
    Expect(NodeResourceArtworkUrl(state, composite) == "https://example.com/cab.jpg", "a file URL is never artwork");
    Expect(NodeResourceSlotArtworkUrl(state, composite, "wasm", 1).empty(), "only models and IRs have artwork");
    Expect(ResourceArtworkUrl("data:image/png;base64,AAAA") == "data:image/png;base64,AAAA" &&
               ResourceArtworkUrl("javascript:alert(1)").empty() &&
               ResourceArtworkUrl("http://a/b.png") == "http://a/b.png",
           "http(s) and image data URLs only");
}

void TestNodeArchitectureBadge()
{
    ClientState state;
    const auto model = [](const std::string& id, nlohmann::json metadata) {
        uiclient::LibraryResource resource;
        resource.id = id;
        resource.type = "nam";
        resource.metadata = std::move(metadata);
        return resource;
    };
    state.resources["nam"] = {
        model("slimmable", {{"architecture", "SlimmableContainer"}, {"architectureVersion", "A2"}}),
        model("unwrapped-a2", {{"architecture", "WaveNet"}, {"architectureVersion", "A2"}}),
        model("a1", {{"architecture", "WaveNet"}, {"architectureVersion", "A1"}}),
        model("tone3000", {{"architecture", "WaveNet"}, {"architectureVersion", "2"}}),
        model("unread", {{"architecture", "WaveNet"}}),
    };
    const auto badge = [&](const std::string& id) {
        GraphNode node = Node("amp", EffectGuids::kAmpNam);
        ResourceRef ref;
        ref.resourceType = "nam";
        ref.resourceId = id;
        node.resources = {ref};
        return NodeArchitectureBadge(state, node);
    };

    Expect(badge("slimmable") == "A2", "a SlimmableContainer shows A2");
    Expect(badge("unwrapped-a2") == "A2", "an unwrapped A2 WaveNet shows A2, not its file's WaveNet");
    Expect(badge("a1") == "A1", "an A1 WaveNet shows A1");
    Expect(badge("tone3000") == "A2", "the Tone3000 API's 2 shows A2");
    Expect(badge("unread").empty(), "WaveNet alone says nothing about A1 or A2");
}

void TestPresetBrowse()
{
    ClientState state;
    state.presetList = {{"t10", "Tone 10", "Lead", "user"},
                        {"t2", "tone 2", "Clean", "user"},
                        {"f1", "Factory Crunch", "Crunch", "factory"},
                        {"x", "", "Misc", "user"}};
    state.presetFavorites = {"t10", "x"};
    state.presetRecents = {"f1", "t10"};
    state.presetFolders = {{"live", "Live", {{"sub", "Sub", {}, {"t2"}}}, {"t10"}}};

    const auto ids = [](const std::vector<PresetSummary>& list) {
        std::vector<std::string> out;

        for (const auto& p : list)
        {
            out.push_back(p.id);
        }

        return out;
    };

    Expect(ids(FilterPresets(state, {})) == std::vector<std::string>{"f1", "t2", "t10", "x"},
           "names compare case-insensitively with numbers as numbers; an unnamed preset sorts by id");
    Expect(ids(FilterPresets(state, {kPresetFolderFavorites, ""})) == std::vector<std::string>{"t10", "x"},
           "favourites");
    Expect(ids(FilterPresets(state, {kPresetFolderRecents, ""})) == std::vector<std::string>{"f1", "t10"},
           "recents keep their order");
    Expect(ids(FilterPresets(state, {"live", ""})) == std::vector<std::string>{"t2", "t10"},
           "a folder includes its subfolders");
    Expect(ids(FilterPresets(state, {kPresetFolderAll, "CRUNCH"})) == std::vector<std::string>{"f1"},
           "search matches the name, ignoring case");
    Expect(ids(FilterPresets(state, {kPresetFolderAll, "sub live"})) == std::vector<std::string>{"t2"} &&
               ids(FilterPresets(state, {kPresetFolderAll, "misc"})).empty(),
           "search finds a preset by its folders, and no longer by its category");
    state.presetList[3].contents = "Overdrive\nMarshall JCM 800";
    state.presetList[3].tags = {"rhythm"};
    Expect(ids(FilterPresets(state, {kPresetFolderAll, "marshall rhythm"})) == std::vector<std::string>{"x"} &&
               ids(FilterPresets(state, {"live", "marshall"})).empty(),
           "search finds a preset by the models and effects in it, within the folder on show");

    state.presetList[0].source = "user";
    state.presetList[1].source = "user";
    state.presetList[2].source = "factory";
    state.presetList[3].source = "session";
    Expect(ids(FilterPresets(state, {kPresetFolderAll, "", {}, PresetSourceFilter::User})) ==
               std::vector<std::string>{"t2", "t10", "x"},
           "User source filter excludes factory presets");
    Expect(ids(FilterPresets(state, {kPresetFolderAll, "", {}, PresetSourceFilter::Factory})) ==
               std::vector<std::string>{"f1"},
           "Factory source filter keeps only factory presets");
    Expect(ActivePresetSourceFilter(state) == PresetSourceFilter::All, "source filter defaults to All");
    state.appSettings[kPresetSourceFilterSetting] = "user";
    Expect(ActivePresetSourceFilter(state) == PresetSourceFilter::User, "source filter reads user from appSettings");
    state.appSettings[kPresetSourceFilterSetting] = "factory";
    Expect(ActivePresetSourceFilter(state) == PresetSourceFilter::Factory,
           "source filter reads factory from appSettings");
}

void TestParamFormatting()
{
    EffectParamInfo enumParam{"model", "Model", "enum", "", 0, 2, 0, 1, false, false, {"TS", "Rat", "Muff"}};
    EffectParamInfo pan{"pan", "Pan", "pan", "", -1, 1, 0};
    EffectParamInfo freq{"freq", "Freq", "Hz", "", 20, 20000, 1000, 0, false, true};
    EffectParamInfo db{"gain", "Gain", "dB", "", -24, 24, 0};
    EffectParamInfo amount{"mix", "Mix", "amount", "", 0, 1, 0.5};
    EffectParamInfo toggle{"on", "On", "toggle", "", 0, 1, 0};

    Expect(FormatParamValue(enumParam, 1.2) == "Rat", "an enum shows its label");
    // Labels run from the minimum: the arp's Steps (2 to 8) used to show "6" at 4, and its menu
    // committed a label's index, so "2", "3" and "4" all chose 2.
    EffectParamInfo steps{
        "numSteps", "Steps", "enum", "", 2, 8, 4, 1, false, false, {"2", "3", "4", "5", "6", "7", "8"}};
    Expect(FormatParamValue(steps, 4) == "4" && FormatParamValue(steps, 2) == "2" && FormatParamValue(steps, 8) == "8",
           "an enum's labels are counted from its minimum");
    Expect(EnumLabelValue(steps, 0) == 2 && EnumLabelValue(steps, 6) == 8 && EnumLabelIndex(steps, 5) == 3 &&
               EnumLabelIndex(steps, 1) == -1 && EnumLabelIndex(enumParam, 2) == 2,
           "a label stands for the minimum plus its index");
    Expect(FormatParamValue(pan, 0.004) == "C" && FormatParamValue(pan, -0.25) == "L25" &&
               FormatParamValue(pan, 0.5) == "R50",
           "pan shows L/C/R");
    Expect(FormatParamValue(freq, 999.6) == "1.00kHz" && FormatParamValue(freq, 12500) == "12.5kHz" &&
               FormatParamValue(freq, 440) == "440Hz" && FormatParamValue(freq, 55.5) == "55.5Hz",
           "a log-taper value shows about three figures, kHz from 1 kHz");
    Expect(FormatParamValue(db, -3.456) == "-3.46dB", "otherwise two decimals and the unit");
    Expect(FormatParamValue(amount, 0.5) == "0.50", "an amount has no unit");
    Expect(FormatParamValue(db, -0.001) == "0.00dB", "never negative zero");
    Expect(FormatParamValue(toggle, 1) == "On", "a toggle is On or Off");
    // Guitar to MIDI's MIDI Channel showed "1.00", and its Transpose "-12.00st".
    EffectParamInfo channel{"channel", "MIDI Channel", "", "", 1, 16, 1, 1};
    EffectParamInfo transpose{"transpose", "Transpose", "st", "", -24, 24, 0, 1};
    EffectParamInfo halves{"h", "H", "", "", 0, 10, 0, 2.5};
    Expect(FormatParamValue(channel, 1) == "1" && FormatParamValue(transpose, -12) == "-12st" &&
               FormatParamValue(transpose, -1.0e-9) == "0st",
           "a parameter in whole steps shows a whole number");
    Expect(FormatParamValue(halves, 5) == "5.00" && FormatParamValue(transpose, 0.5) == "0.50st",
           "but not one with a fractional step, or a value between steps");

    Expect(std::abs(ParamPositionToValue(freq, 0.5) - std::sqrt(20.0 * 20000.0)) < 1e-6,
           "a log taper's middle is the geometric mean");
    Expect(std::abs(ParamValueToPosition(db, 12) - 0.75) < 1e-9, "a linear taper is linear");
    EffectParamInfo stepped{"s", "S", "", "", 0, 10, 0, 2.5};
    Expect(SnapParamValue(stepped, 6.4) == 7.5 && SnapParamValue(stepped, 42) == 10,
           "values snap to the step and clamp");
}

/// A parameter shown only under some values of another (Verbal's machine controls), and the
/// "picker" an enum asks for, as the engine describes them.
void TestParamVisibility()
{
    const auto json =
        nlohmann::json::parse(R"({"key": "diffusion", "name": "Diffusion", "unit": "amount", "min": 0, "max": 1,
        "default": 0.6, "control": "picker", "visibleWhen": {"key": "machine", "values": [0, 6, 9]}})");
    const auto param = parse::EffectParam(json);
    Expect(param.control == "picker", "an enum's control is read");
    Expect(param.visibleWhenKey == "machine" && param.visibleWhenValues == std::vector<int>{0, 6, 9},
           "visibleWhen is read");

    uiclient::EffectTypeInfo type;
    type.parameters = {parse::EffectParam(nlohmann::json::parse(
                           R"({"key": "machine", "unit": "enum", "min": 0, "max": 11, "default": 1})")),
                       param};

    GraphNode node = Node("verbal_1", "verbal");
    Expect(!IsParamVisible(param, node, &type),
           "without a value the controlling parameter's default decides (1: hidden)");
    node.params["machine"] = 6.2;
    Expect(IsParamVisible(param, node, &type), "a value it lists shows it, rounded as the web UI rounds it");
    node.params["machine"] = 2.0;
    Expect(!IsParamVisible(param, node, &type), "any other value hides it");
    Expect(IsParamVisible(type.parameters[0], node, &type), "a parameter with no condition always shows");

    // A control that follows a hidden one is hidden with it.
    const auto follower = parse::EffectParam(
        nlohmann::json::parse(R"({"key": "tail", "visibleWhen": {"key": "diffusion", "values": [1]}})"));
    type.parameters.push_back(follower);
    node.params["diffusion"] = 1.0;
    Expect(!IsParamVisible(follower, node, &type), "a control is hidden while the one it follows is hidden");
    node.params["machine"] = 6.0;
    Expect(IsParamVisible(follower, node, &type), "and shows once both conditions hold");

    const auto empty =
        parse::EffectParam(nlohmann::json::parse(R"({"key": "x", "visibleWhen": {"key": "machine", "values": []}})"));
    Expect(empty.visibleWhenKey.empty(), "a condition with no values is no condition");
}

/// The parametric EQ's bands as its settings leave them.
void TestEqBands()
{
    EqParams params;
    Expect(EqBandCount(params) == 4 && EqBandChoices() == std::vector<std::string>{"4", "6", "8"},
           "the EQ has four bands unless it is told otherwise");
    params["bands"] = 2.0;
    Expect(EqBandCount(params) == 8, "the Bands setting's last choice is eight");

    const auto low = DescribeEqBand(params, 0);
    Expect(low.gainKey == "lowGain" && low.typeKey == "lowShape" && low.hasGain, "the low band is a shelf at first");
    Expect(DescribeEqBand(params, 1).typeKey.empty(), "a middle band has no choice of type");
    const auto last = DescribeEqBand(params, 7);
    Expect(last.freqKey == "band8Freq" && last.typeKey == "band8Type" && last.hasGain, "the extra bands have a type");
    Expect(EqBandTypeLabels(0).size() == 3 && EqBandTypeLabels(7).size() == 6 && EqBandTypeLabels(1).size() == 1,
           "each band lists its own types");
    Expect(EqBandTypeIcons(0) == std::vector<std::string>{"eq-low-shelf", "eq-bell", "eq-low-cut"} &&
               EqBandTypeIcons(7).size() == EqBandTypeLabels(7).size(),
           "every type a band can be has its curve's picture");
    Expect(EqBandOfParam("highMidQ") == 2 && EqBandOfParam("band5Type") == 4 && EqBandOfParam("bands") == -1 &&
               EqBandOfParam("nothing") == -1,
           "a parameter knows its band");

    Expect(!IsEqShaping(params), "flat bands leave the sound alone");
    params["band8Type"] = 5.0;
    Expect(!DescribeEqBand(params, 7).hasGain && IsEqShaping(params), "a notch has no gain, and shapes the sound");
    params["bands"] = 0.0;
    Expect(!IsEqShaping(params), "a band that does not play shapes nothing");
    params["lowShape"] = 2.0;
    Expect(!DescribeEqBand(params, 0).hasGain && IsEqShaping(params), "nor has a low cut");
}

/// The chain edits Nano Q's chain strip makes: replace, rename, and the parallel block's
/// branch count and per-branch insert, each answered by the engine's rebuilt chain.
void TestChainEditCommands()
{
    LoopbackHost host(Sandbox("chain-edits"));
    PluginController controller(host);
    controller.Initialize();

    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);

    const auto preset = BuildPreset("pe", "Edits");
    client.Send("savePreset", {{"saveMode", "overwrite"},
                               {"presetId", preset.id},
                               {"name", preset.name},
                               {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}});
    client.Start();
    Pump(controller, client);
    commands.LoadPreset("pe");
    Pump(controller, client);

    const auto& state = client.State();
    auto graph = [&state]() -> const SignalGraph& { return state.activePreset->graph; };
    auto firstOfType = [&graph](const std::string& type) -> const GraphNode* {
        for (const auto& node : graph().nodes)
        {
            if (EffectRegistry::Instance().Resolve(node.type) == type)
            {
                return &node;
            }
        }

        return nullptr;
    };

    commands.ReplaceNode("gain_1", EffectGuids::kOverdrive);
    Pump(controller, client);
    const auto* drive = firstOfType(EffectGuids::kOverdrive);
    // The engine replaces in place: the node keeps its id, and so its place in the chain.
    Expect(drive != nullptr && drive->id == "gain_1" && firstOfType(EffectGuids::kGain) == nullptr,
           "ReplaceNode puts the new effect in the node's place");
    const std::string driveId = drive != nullptr ? drive->id : std::string();

    commands.RenameNode(driveId, "Lead boost");
    Pump(controller, client);
    Expect(graph().FindNode(driveId) && graph().FindNode(driveId)->title == "Lead boost", "RenameNode names the node");
    Expect(NodeDisplayName(state, *graph().FindNode(driveId)) == "Lead boost", "and the name is what the chain shows");

    commands.AddNode(EffectGuids::kSplitter, driveId);
    Pump(controller, client);
    const auto* splitter = firstOfType(EffectGuids::kSplitter);
    Expect(splitter != nullptr, "a splitter is added");
    const std::string splitterId = splitter != nullptr ? splitter->id : std::string();

    auto branchEdges = [&graph, &splitterId] {
        std::vector<GraphEdge> out;

        for (const auto& edge : graph().edges)
        {
            if (edge.from == splitterId)
            {
                out.push_back(edge);
            }
        }

        return out;
    };

    commands.SetSplitBranchCount(splitterId, 3);
    Pump(controller, client);
    Expect(branchEdges().size() == 3, "SetSplitBranchCount gives the split three branches");

    // The second branch is empty: its one edge runs from the splitter straight to the mixer.
    std::optional<GraphEdge> second;

    for (const auto& edge : branchEdges())
    {
        if (edge.fromPort == 1)
        {
            second = edge;
        }
    }

    Expect(second.has_value(), "the split has a branch on port 1");

    if (second)
    {
        commands.AddNodeOnEdge(EffectGuids::kGain, *second);
        Pump(controller, client);
        const auto* added = firstOfType(EffectGuids::kGain);
        bool onBranch = false;

        for (const auto& edge : branchEdges())
        {
            onBranch = onBranch || (added != nullptr && edge.fromPort == 1 && edge.to == added->id);
        }

        Expect(onBranch, "AddNodeOnEdge inserts into that branch, which an add after a node cannot name");
    }
}

void TestInstruments()
{
    TunerModel tuner;
    TunerModel::Reading reading;

    for (double cents : {10.0, 10.0, 10.0, 10.0, 10.0, 10.0, -8.0})
    {
        reading = tuner.Push(true, "C#/Db", 3, cents, 138.6);
    }

    Expect(std::abs(reading.cents - 7.0) < 1e-9, "the tuner averages the last six readings");
    Expect(reading.note == "C#" && reading.noteLeft == "C" && reading.noteRight == "D", "notes and neighbours");
    Expect(!reading.inTune && reading.needle > 0.5, "7 cents sharp is not in tune");
    Expect(tuner.Push(false, "", 0, 0, 0).detected == false, "no signal clears the reading");
    Expect(std::abs(tuner.Push(true, "A", 4, 2.0, 440).cents - 2.0) < 1e-9 && tuner.Push(true, "A", 4, 2.0, 440).inTune,
           "and the history, so a new note does not average with the last");

    TapTempo tap;
    Expect(!tap.Tap(0.0) && !tap.Tap(0.5), "two taps are not a tempo");
    Expect(tap.Tap(1.0).value_or(0) == 120.0, "three taps half a second apart are 120 BPM");
    Expect(!tap.Tap(4.0), "a pause over 2.5 s starts again");
    Expect(ClampBpm(12.345) == 30.0 && ClampBpm(154.3) == 154.0 && ClampBpm(99.6) == 100.0,
           "tempo rounds to whole numbers and clamps to 30..300 BPM");
}

void TestEffectPresentationTable()
{
    const auto table =
        EffectPresentation::Load(fs::path(GUITARFX_DEMO_AUDIO_DIR) / ".." / "data" / "effect-presentation.json");
    Expect(table.IsLoaded(), "core/ui/data/effect-presentation.json loads");
    Expect(table.IconFor(EffectGuids::kDynamicsGate, "dynamics") == "door", "an effect's own icon");
    Expect(table.IconFor("unknown-type", "delay") == "delay", "else its category's");
    Expect(table.IconFor("unknown-type", "nope") == "gear", "else the default");
    Expect(table.CategoryColour("amp") == 0xffe07848 && table.CategoryColour("pedal") == 0xffe07848,
           "category colours, with pedal folded into amp");
    Expect(table.NodeClass("channel") == "amp" && table.NodeClass("drive") == "utility",
           "node classes as the web UI's");
    Expect(table.BlendCategory("pedal") == "blend" && table.BlendCategory("cab") == "blend" &&
               table.BlendCategory("full-rig") == "blend" && table.BlendCategory("") == "blend",
           "all blends fall in the Blends FX Library category");

    // The FX Library's blends and saved Custom Effects, and the nodes they add (catalog.ts).
    ClientState state;
    state.blends.push_back({"b1", "Edge Blend", "pedal"});
    state.customEffects = parse::CustomEffectLibrary(nlohmann::json::parse(R"([
        {"id":"ce1","name":"Fuzz Lab","category":"drive","description":"a fuzz","moduleResourceType":"wasm",
         "moduleResourceId":"m1","defaultParams":{"gain":0.5,"bad":"x"}},
        {"id":"ce2","name":"No module"}])"));
    const auto blends = BlendFxItems(state, table);
    Expect(blends.size() == 1 && blends[0].type == EffectGuids::kAmpNamBlend && blends[0].category == "blend" &&
               blends[0].Key() == std::string(EffectGuids::kAmpNamBlend) + "|b1|" &&
               blends[0].options.config.at("blendId") == "b1" && blends[0].options.label == "Edge Blend" &&
               blends[0].options.category == "pedal",
           "a blend adds a blend node naming it");
    const auto custom = CustomEffectFxItems(state);
    Expect(custom.size() == 1 && custom[0].type == EffectGuids::kWasmHost && custom[0].category == "drive" &&
               custom[0].description == "a fuzz" && custom[0].Key() == std::string(EffectGuids::kWasmHost) + "||ce1" &&
               custom[0].options.params == std::map<std::string, double>{{"gain", 0.5}} &&
               custom[0].options.resources.size() == 1 && custom[0].options.resources[0].id == "m1",
           "a saved Custom Effect adds its module with its settings; one without a module is left out");
    Expect(table.EquipmentImage(EffectGuids::kDelayTape, "delay") == "images/equipment/fx/studio-rack-delay.png" &&
               table.EquipmentImage("fx_nam", "amp") == "images/equipment/pedals/colourful-pedal2.png",
           "stock artwork by effect, legacy id and category");
    Expect(ParseCssColour("rgba(255, 0, 0, 0.5)").value_or(0) == 0x80ff0000 &&
               ParseCssColour("#abc").value_or(0) == 0xffaabbcc,
           "css colours parse");

    // FX chooser categories sort alphabetically by display name (including custom/unlisted categories).
    std::vector<FxLibraryItem> sampleItems;

    for (const char* cat :
         {"utility", "reverb", "delay", "cab", "eq", "eqa", "blend", "amp", "composite", "filter", ""})
    {
        FxLibraryItem item;
        item.category = cat;
        sampleItems.push_back(std::move(item));
    }

    const std::vector<std::string> expectedCategories = {"amp", "blend", "cab",    "composite", "delay",
                                                         "eqa", "eq",    "filter", "reverb",    "utility"};
    Expect(OrderedFxCategories(sampleItems, table) == expectedCategories,
           "FX categories sort alphabetically by display name");
}

void TestLayoutDecisions()
{
    Expect(DecideLayout(800, 480, true).shell == ShellLayout::Rail, "landscape gets the rail");
    Expect(DecideLayout(360, 640, true).shell == ShellLayout::Stack && DecideLayout(360, 640, true).sliderList,
           "portrait stacks and uses sliders");
    Expect(DecideLayout(640, 360, false).splitEffectView && !DecideLayout(1024, 600, false).splitEffectView,
           "a narrow landscape splits the effect view");
}
} // namespace

// Where a dragged chain card lands, as the web UI's signalPathDropTargets.test.ts has it.
void TestChainDropRules()
{
    const auto edge = [](const char* from, const char* to) { return GraphEdge{from, to, 0, 0, 1.0}; };
    const auto node = [](const char* id, bool left, std::vector<GraphEdge> incoming) {
        NodeDropTarget t;
        t.kind = NodeDropTarget::Kind::Node;
        t.nodeId = id;
        t.isLeftOfDragged = left;
        t.incoming = std::move(incoming);
        return t;
    };
    const auto onEdge = [](GraphEdge e) {
        NodeDropTarget t;
        t.kind = NodeDropTarget::Kind::Edge;
        t.edge = std::move(e);
        return t;
    };
    using K = NodeDropAction::Kind;

    auto a = ResolveNodeDrop("drive", node("delay", false, {edge("amp", "delay")}), 0, 0);
    Expect(a.kind == K::ReorderAfterNode && a.targetNodeId == "delay", "dragged rightwards: after the target");
    a = ResolveNodeDrop("delay", node("drive", true, {edge("__input__", "drive")}), 0, 0);
    Expect(a.kind == K::ReorderToEdge && a.edge.from == "__input__" && a.edge.to == "drive",
           "dragged leftwards: the target's slot");
    a = ResolveNodeDrop("delay", node("mix", true, {edge("branchA", "mix"), edge("branchB", "mix")}), 0, 0);
    Expect(a.kind == K::ReorderAfterNode && a.targetNodeId == "mix", "a leftward join target: after it");
    a = ResolveNodeDrop("drive", onEdge(edge("amp", "delay")), 0, 0);
    Expect(a.kind == K::ReorderToEdge && a.edge.to == "delay", "onto a cable");
    Expect(ResolveNodeDrop("drive", onEdge(edge("drive", "amp")), 0, 0).kind == K::None, "onto its own cable: nothing");
    Expect(ResolveNodeDrop("drive", node("drive", false, {}), 0, 0).kind == K::None, "onto itself: nothing");
    Expect(ResolveNodeDrop("drive", {}, 4, 50).kind == K::ToggleBypass, "a vertical flick on nothing toggles bypass");
    Expect(ResolveNodeDrop("drive", {}, 4, 50, true).kind == K::None, "not when it lands on another line");
    Expect(ResolveNodeDrop("drive", {}, 80, 10).kind == K::None, "released away from a target, no flick: nothing");
    Expect(!IsBypassFlick(0, 20) && !IsBypassFlick(40, 40) && IsBypassFlick(0, -40),
           "enough, mostly vertical, either way");
}

// The shared feature switches and the effect chooser's lists, as the web UI reads them.
void TestFeatureFlagsAndFxMarks()
{
    ClientState state;
    Expect(IsFeatureEnabled(state, Feature::OnlineTones) && !IsFeatureEnabled(state, Feature::PickupMatch),
           "unset, a feature reads as the web UI's default");
    state.appSettings["features.onlineTones.enabled"] = false;
    state.appSettings["features.pickupMatch.enabled"] = true;
    Expect(!IsFeatureEnabled(state, Feature::OnlineTones) && IsFeatureEnabled(state, Feature::PickupMatch),
           "set, it reads as set");

    state.appSettings[settings::kUiAdvancedOptionsEnabled] = true;
    Expect(IsFeatureEnabled(state, Feature::CompositeEffects) && !IsFeatureEnabled(state, Feature::ToneBuilder),
           "unset, a feature from the old advanced options reads as that switch, and a newer one as its default");
    state.appSettings["features.compositeEffects.enabled"] = false;
    Expect(!IsFeatureEnabled(state, Feature::CompositeEffects), "its own setting wins over the old switch");
    state.appSettings.erase(settings::kUiAdvancedOptionsEnabled);

    Expect(FxItemKey("amp_nam") == "amp_nam||", "a plain effect's key, as fxItemKey makes it");
    state.uiSettings["fxFavorites"] = nlohmann::json::array({"a||", 3, "a||", "", "b||"});
    Expect(FxFavoriteKeys(state) == std::vector<std::string>{"a||", "b||"}, "strings only, each once, in order");
    nlohmann::json recents = nlohmann::json::array();

    for (int i = 0; i < 20; ++i)
    {
        recents.push_back("r" + std::to_string(i) + "||");
    }

    state.uiSettings["fxRecents"] = recents;
    Expect(FxRecentKeys(state).size() == kFxRecentsLimit && FxRecentKeys(state).front() == "r0||",
           "recents keep the newest 12");
    Expect(IsFxFavorite(state, "b||") && !IsFxFavorite(state, "r0||"), "IsFxFavorite reads the favourites");
}

// The preset bar's back and forward, as presets/history.ts keeps it.
void TestFolderFileRows()
{
    using guitarfx::uiclient::ResourceFolderListing;
    ResourceFolderListing::File model;
    model.name = "Plexi Crunch.nam";
    model.resourceType = "nam";
    model.metadata = {{"architectureVersion", "2"}, {"gearMake", "Marshall"}, {"gearModel", "Marshall Plexi"},
                      {"toneType", "hi_gain"},      {"sampleRate", 48000},    {"tags", "bright; crunch,bright"}};
    const std::string dot = " \xC2\xB7 ";
    Expect(FolderFileMetaLine(model, "nam", nullptr) ==
               "A2" + dot + "Marshall Plexi" + dot + "hi gain" + dot + "48000 Hz" + dot + "bright, crunch",
           "a folder model's line: architecture, gear, tone type, rate, tags");
    Expect(FolderFileMetaLine(model, "ir", nullptr).rfind("Model" + dot, 0) == 0,
           "a folder file of the other type says what it is");

    ResourceFolderListing::File ir;
    ir.name = "4x12.wav";
    ir.resourceType = "ir";
    ir.metadata = {{"channels", 2}, {"durationSec", "0.5"}, {"sampleRate", 44100}, {"toneTags", "v30"}};
    Expect(FolderFileMetaLine(ir, "ir", nullptr) == "2 ch" + dot + "0.5 s" + dot + "44100 Hz" + dot + "v30",
           "a folder IR's line: channels, length, rate, tags");

    guitarfx::uiclient::LibraryResource entry;
    entry.tags = {"mine"};
    Expect(FolderFileTags(ir, &entry) == std::vector<std::string>{"mine"}, "a library file shows its entry's tags");

    Expect(FormatBytes(0) == "0 B" && FormatBytes(512) == "512 B" && FormatBytes(1536) == "1.5 KB" &&
               FormatBytes(5 * 1024 * 1024) == "5.0 MB",
           "sizes as the web writes them");
    Expect(FolderFileDisplayName(ir) == "4x12", "a file's name without its extension");
    model.metadata["namName"] = "Plexi (recorded)";
    Expect(FolderFileDisplayName(model) == "Plexi (recorded)", "a model's recorded name first");

    const nlohmann::json tone = {{"toneId", "7"}, {"imageUrl", "https://x/y.png"}};
    const auto saved = BuildFolderImport(model, &tone, "amp", "D:/Models");
    Expect(saved.name == "Plexi (recorded)" && saved.category == "amp" &&
               saved.tags == std::vector<std::string>{"bright", "crunch"} &&
               saved.metadata.value("toneId", "") == "7" && saved.metadata.value("origin", "") == "folder-browser" &&
               saved.metadata.value("sourceFileName", "") == "Plexi Crunch.nam" &&
               saved.metadata.value("sourceFolder", "") == "D:/Models",
           "a folder file saves with its name, the slot's category, its tags and the tone it matched");
    const auto edited = BuildFolderImport(model, nullptr, "amp", "D:/Models", std::string(" Mine "),
                                          std::string("Amps"), std::vector<std::string>{"a"});
    Expect(edited.name == "Mine" && edited.category == "Amps" && edited.tags == std::vector<std::string>{"a"} &&
               !edited.metadata.contains("toneId"),
           "an edit's name, category and tags win");
}

void TestResourceBrowserSlotHints()
{
    const std::vector<std::string> categories{"Amps", "Cabinet IRs", "Full Rig", "Pedals", "Reverb Rooms"};
    Expect(ResolveLibraryCategoryFromHint("reverb", categories) == std::optional<std::string>("Reverb Rooms"),
           "a slot's hint: the reverb picker opens on the reverbs");
    Expect(ResolveLibraryCategoryFromHint("ir", categories) == std::optional<std::string>("Cabinet IRs"),
           "a slot's hint: ir is a cab");
    Expect(ResolveLibraryCategoryFromHint("full-rig", categories) == std::optional<std::string>("Full Rig"),
           "a slot's hint: a full rig by keyword");
    Expect(ResolveLibraryCategoryFromHint("amp", {"Full Amp", "Amps"}) == std::optional<std::string>("Amps"),
           "a slot's hint: amp is not a full one");
    Expect(ResolveLibraryCategoryFromHint("Pedals", categories) == std::optional<std::string>("Pedals"),
           "a slot's hint: the same name, any case");
    Expect(!ResolveLibraryCategoryFromHint("reverb", {"Amps"}) && !ResolveLibraryCategoryFromHint(" ", categories),
           "a slot's hint: none when the library has no such category");

    guitarfx::uiclient::LibraryResource model;
    model.description = "Bright";
    model.metadata = {{"provider", "tone3000"},
                      {"toneId", 42},
                      {"toneTitle", " Plexi "},
                      {"gear", "amp"},
                      {"sourceUrl", "https://www.tone3000.com/tones/plexi-42?ref=x"},
                      {"creatorName", "Ann"}};
    const auto tone = tone3000::SourceToneOf(model);
    Expect(tone && tone->id == "42" && tone->title == "Plexi" && tone->gear == "amp" && tone->slug == "plexi-42" &&
               tone->creatorName == "Ann" && tone->description == "Bright",
           "a library model's source tone, from its import metadata");
    model.metadata = {{"provider", "tone3000"}, {"groupId", "7"}};
    Expect(tone3000::SourceToneOf(model) && tone3000::SourceToneOf(model)->title == "TONE3000 pack 7",
           "a source tone by its group id, named for it");
    model.metadata = {{"provider", "local"}, {"toneId", "7"}};
    Expect(!tone3000::SourceToneOf(model), "no source tone for an entry not from Tone3000");
}

void TestCompositeEditMode()
{
    // Composite effects are edited as presets with CompositeSpec metadata.
    std::vector<std::string> sent;
    UiClient client([&sent](const std::string& m) { sent.push_back(m); });
    UiCommands cmds(client);
    cmds.OpenCompositeForEdit("c1");
    Expect(!sent.empty() && nlohmann::json::parse(sent.back()).value("type", "") == "openCompositeForEdit" &&
               nlohmann::json::parse(sent.back()).value("compositeId", "") == "c1",
           "openCompositeForEdit sent");
    cmds.NewComposite("Stack", "amp");
    Expect(nlohmann::json::parse(sent.back()).value("type", "") == "newComposite" &&
               nlohmann::json::parse(sent.back()).value("name", "") == "Stack",
           "newComposite sent");
    client.Enqueue(
        R"({"type":"compositeDefinitionAdded","definition":{"id":"c1","name":"Stack","category":"amp","innerGraph":{"nodes":[],"edges":[]},"exposedParams":[]}})");
    client.DrainPending();
    Expect(client.State().composites.size() == 1 && client.State().composites[0].name == "Stack",
           "compositeDefinitionAdded updates state.composites");
}

void TestCompositePresetSearch()
{
    ClientState state;
    state.presetList = {{"a", "Clean Chime", "Clean", "user"}, {"b", "Crunch Box", "Crunch", "user"}};
    state.mixer.compositePresets = {{"r1", "Live Pair", "For the gig", {" Live ", "stage"}, {"a", "b"}},
                                    {"r2", "Studio", "", {"live"}, {"a", "gone"}}};

    const auto ids = [](const std::vector<const CompositePreset*>& list) {
        std::vector<std::string> out;

        for (const auto* rig : list)
        {
            out.push_back(rig->id);
        }

        return out;
    };

    Expect(CompositeSlotNames(state, state.mixer.compositePresets[1]) ==
               std::vector<std::string>{"Clean Chime", "gone"},
           "a Multi-Rig's presets by name, an unknown id as it is");
    Expect(ids(FilterCompositePresets(state, "  ")) == std::vector<std::string>{"r1", "r2"}, "no text keeps all");
    Expect(ids(FilterCompositePresets(state, "GIG")) == std::vector<std::string>{"r1"}, "the description, any case");
    Expect(ids(FilterCompositePresets(state, "stage")) == std::vector<std::string>{"r1"}, "a tag");
    Expect(ids(FilterCompositePresets(state, "crunch")) == std::vector<std::string>{"r1"}, "a preset's name");
    Expect(ids(FilterCompositePresets(state, "nothing")).empty(), "no match");
    Expect(CompositePresetTags(state.mixer.compositePresets) == std::vector<std::string>{"live", "stage"},
           "tags trimmed, lower case, once each, sorted");
}

// Details saved alone (updatePresetDetails): the preset playing takes them and keeps its unsaved sound.
void TestPresetDetailsAlone()
{
    std::vector<nlohmann::json> sent;
    UiClient client([&sent](const std::string& json) { sent.push_back(nlohmann::json::parse(json)); });
    UiCommands commands(client);
    commands.UpdatePresetDetails("p1", {.name = "Bright", .description = "For the bridge", .tags = {"clean"}});
    Expect(sent.size() == 1 && sent.back() == nlohmann::json({{"type", "updatePresetDetails"},
                                                              {"presetId", "p1"},
                                                              {"name", "Bright"},
                                                              {"description", "For the bridge"},
                                                              {"tags", {"clean"}}}),
           "the details are sent, and the folder only when one was chosen");
    commands.UpdatePresetDetails("p1", {.name = "Bright", .folderId = ""});
    Expect(sent.back().value("folderId", "-").empty(), "no folder is a choice too");
    commands.UpdatePresetDetails("p1", {});
    commands.UpdatePresetDetails("", {.name = "Bright"});
    Expect(sent.size() == 2, "nothing is sent without a preset or a name");

    auto& state = client.MutableState();
    state.activePresetId = "p1";
    state.activePreset.emplace();
    state.activePreset->name = "Old";
    state.activePresetDirty = true;
    (void)client.TakeNotifications();
    client.Enqueue(
        R"({"type":"presetDetailsUpdated","presetId":"p1","name":"Bright","description":"D","tags":["a","b"]})");
    client.DrainPending();
    Expect(state.activePreset->name == "Bright" && state.activePreset->description == "D" &&
               state.activePreset->tags == std::vector<std::string>{"a", "b"} && state.activePresetDirty,
           "the preset playing has the new details, and its unsaved changes");
    const auto notes = client.TakeNotifications();
    Expect(notes.size() == 1 && notes[0].kind == Notification::Kind::Info, "and it is said once");
    client.Enqueue(R"({"type":"presetDetailsUpdated","presetId":"p2","name":"Other","description":"","tags":[]})");
    client.DrainPending();
    Expect(state.activePreset->name == "Bright", "another preset's details are not this one's");
}

// The resource chooser's list, as resourceDedup.ts, renderLibraryList and libraryPacks.ts make it.
void TestResourceIndex()
{
    const auto res = [](const char* id, const char* name, const char* hash,
                        nlohmann::json meta = nlohmann::json::object()) {
        uiclient::LibraryResource r;
        r.id = id;
        r.type = "nam";
        r.name = name;
        r.hash = hash;
        r.category = "Amps";
        r.filePath = std::string("C:/m/") + id + ".nam";
        r.metadata = std::move(meta);
        return r;
    };
    ClientState state;
    auto& list = state.resources["nam"];
    list.push_back(res("a1", "Crunch", "H1", {{"architectureVersion", "1"}}));
    list.push_back(res("a2", "Crunch", "h1", {{"architectureVersion", "2"}}));
    list.push_back(res("b", "Clean Bass", "H2",
                       {{"creatorName", "Ann"}, {"tags", "clean; vintage"}, {"toneId", "7"}, {"toneTitle", "Tweed"}}));
    list.push_back(res("c", "Tweed Deluxe", "H3", {{"toneId", "7"}, {"toneTitle", "Tweed"}}));
    list.push_back(res("z", "Zed", "H4"));

    const auto dedup = DeduplicateResources(list);
    Expect(dedup.deduped.size() == 4 && dedup.aliasById.at("a1") == "a2",
           "one entry per hash, ignoring case; A2 over A1 of the same name");
    Expect(DeduplicateResources(list, {"a1"}).aliasById.at("a2") == "a1", "a preferred id is kept over its duplicate");
    Expect(ResourceTags(list[2]) == std::vector<std::string>{"clean", "vintage"} && ResourceCreator(list[2]) == "Ann",
           "tags from metadata, and the creator");
    Expect(FormatGearDescription("Diezel", "Diezel Herbert") == "Diezel Herbert" &&
               FormatGearDescription("Mesa", "Rectifier") == "Mesa Rectifier" && FormatGearDescription("", "") == "",
           "the gear, its make said once");
    auto meta = res("m", "Lead", "H9",
                    {{"creatorName", "csobrinos"},
                     {"architectureVersion", "2"},
                     {"gearMake", "Diezel"},
                     {"gearModel", "Diezel Herbert"},
                     {"toneType", "hi_gain"}});
    Expect(ResourceMetaLine(meta, "nam", true) ==
               "Amps \xC2\xB7 by csobrinos \xC2\xB7 A2 \xC2\xB7 Diezel Herbert \xC2\xB7 hi gain",
           "a row's line: category, creator, architecture, gear, tone type");
    meta.category.clear();
    Expect(ResourceMetaLine(meta, "ir", false) == "by csobrinos \xC2\xB7 Diezel Herbert \xC2\xB7 hi gain",
           "no category while filtered to one, and no architecture for an IR");

    ResourceFilter filter;
    filter.tags = {"CLEAN"};
    Expect(FilterLibrary(state, "nam", filter).size() == 1, "a tag filter ignores case");
    filter = {};
    filter.architecture = "A2";
    Expect(FilterLibrary(state, "nam", filter).size() == 1, "the architecture filter");
    filter = {};
    filter.query = "ann";
    Expect(FilterLibrary(state, "nam", filter).size() == 1, "the search covers the creator");

    state.appSettings["resources.favorites"] = nlohmann::json::array({"z"});
    const auto ordered = FilterLibrary(state, "nam", ResourceFilter{});
    Expect(!ordered.empty() && ordered.front()->id == "z", "favourites first, then by name");

    const auto groups = GroupLibraryByPack(state, ordered);
    Expect(groups.size() == 3 && groups[0].items.front()->id == "z" &&
               std::count_if(groups.begin(), groups.end(),
                             [](const LibraryEntry& g) { return g.pack && g.items.size() == 2; }) == 1,
           "a pack groups its tone's models; a favourite's entry first");
    Expect(NameWithinPack("Tweed Deluxe", *LibraryPackOf(list[3])) == "Deluxe",
           "the pack's title comes off the model's name");
    state.appSettings["resources.library.groupPacks"] = false;
    Expect(NavigationOrder(state, ordered).size() == ordered.size() && NavigationOrder(state, ordered)[1] == ordered[1],
           "ungrouped, previous/next follows the list as it is");
}

// The editors' analysis: EQ curves from the engine, coalesced per plot, and the live feeds.
void TestAnalysis()
{
    {
        LoopbackHost host(Sandbox("analysis"));
        PluginController controller(host);
        controller.Initialize();
        UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
        host.client = &client;

        std::optional<ResponseCurve> curve;
        int answers = 0;
        client.GetAnalysis().RequestResponse("eq", "eq_parametric",
                                             {{"lowGain", 9.0}, {"lowFreq", 100.0}, {"highGain", -6.0}}, true,
                                             [&](const std::optional<ResponseCurve>& c) {
                                                 curve = c;
                                                 ++answers;
                                             });
        Pump(controller, client);
        Expect(answers == 1 && curve &&
                   curve->frequencies.size() == static_cast<std::size_t>(Analysis::kResponsePoints),
               "an EQ's curve comes from the engine");
        Expect(curve && curve->bandsDb.size() == 4, "with each band's own curve");
        Expect(curve && std::abs(ResponseDbAt(*curve, 25.0) - 9.0) < 0.5 &&
                   std::abs(ResponseDbAt(*curve, 19000.0) + 6.0) < 0.5,
               "the low shelf lifts the lows and the high shelf cuts the highs");

        std::optional<ResponseCurve> unsupported = ResponseCurve{};
        client.GetAnalysis().RequestResponse("x", "reverb_hall", nlohmann::json::object(), false,
                                             [&](const std::optional<ResponseCurve>& c) { unsupported = c; });
        Pump(controller, client);
        Expect(!unsupported, "an effect with no fixed response has no curve");
    }

    {
        std::vector<nlohmann::json> sent;
        UiClient client([&sent](const std::string& json) { sent.push_back(nlohmann::json::parse(json)); });
        auto& analysis = client.GetAnalysis();
        const auto sentOf = [&sent](const char* type) {
            std::vector<nlohmann::json> out;

            for (const auto& m : sent)
            {
                if (m.value("type", "") == type)
                {
                    out.push_back(m);
                }
            }

            return out;
        };
        std::vector<std::string> answered;
        const auto answer = [&](const nlohmann::json& request, bool supported) {
            client.Enqueue(nlohmann::json{
                {"type", "effectResponse"},
                {"requestId", request["requestId"]},
                {"supported", supported},
                {"frequencies", {20, 20000}},
                {"magnitudesDb",
                 {1, 2}}}.dump());
            client.DrainPending();
        };

        analysis.RequestResponse("a", "eq_parametric", {{"lowGain", 1}}, false,
                                 [&](auto&) { answered.push_back("a1"); });
        analysis.RequestResponse("a", "eq_parametric", {{"lowGain", 2}}, false,
                                 [&](auto&) { answered.push_back("a2"); });
        analysis.RequestResponse("a", "eq_parametric", {{"lowGain", 3}}, false,
                                 [&](auto&) { answered.push_back("a3"); });
        analysis.RequestResponse("b", "eq_graphic", {{"bandCount", 5}}, true, [&](auto&) { answered.push_back("b1"); });
        auto requests = sentOf("getEffectResponse");
        Expect(requests.size() == 2 && requests[1].value("bands", false),
               "one request in flight per lane, bands asked for");

        answer(requests[0], true);
        requests = sentOf("getEffectResponse");
        Expect(requests.size() == 3 && requests[2]["params"]["lowGain"] == 3,
               "the newest parameters follow, the middle ones folded away");
        answer(requests[1], true);
        answer(requests[2], false);
        Expect((answered == std::vector<std::string>{"a1", "b1", "a3"}),
               "each lane answers its own, a replaced request never");

        analysis.RequestResponse("c", "eq_parametric", {}, false, [&](auto&) { answered.push_back("c1"); });
        analysis.RequestResponse("c", "eq_parametric", {{"lowGain", 4}}, false,
                                 [&](auto&) { answered.push_back("c2"); });
        client.Tick(10.0);
        Expect(sentOf("getEffectResponse").size() == 5, "an unanswered request is given up on, so the next one goes");

        analysis.WatchSpectrum({"preset", "eq1", "p1"});
        analysis.WatchSpectrum({"preset", "eq1", "p1"});
        client.Tick(13.0);
        Expect(sentOf("setSpectrumWatch").size() == 2 && sentOf("setSpectrumWatch")[1]["nodeId"] == "eq1",
               "a spectrum watch is sent once and renewed on the tick");
        analysis.StopSpectrum();
        client.Tick(16.0);
        Expect(sentOf("setSpectrumWatch").size() == 3 && sentOf("setSpectrumWatch")[2].size() == 1,
               "stopping sends {} and renews nothing");
        analysis.WatchOutputLoudness(true);
        Expect(sentOf("setLoudnessWatch").back()["slot"] == 1, "the output's loudness is slot 1");
    }

    UiClient client([](const std::string&) {});
    client.Enqueue(
        R"({"type":"sldS","scope":"preset","presetId":"p1","id":"eq1","r":[20,20000,-96,0],"s":[-50,-40,-30]})");
    client.Enqueue(R"({"type":"sldL","scope":"post","id":"global_eq","l":[-18.2,-19,null,0]})");
    client.Enqueue(R"({"type":"sldL","slot":1,"scope":"output","l":[-14,-15,-16,12]})");
    client.Enqueue(
        R"({"type":"sldRoster","seq":3,"nodes":[],"spectrogramRange":[-90,-6,30,18000],"barkRange":[-80,0,40,16000]})");
    client.Enqueue(
        R"({"type":"sldA","seq":3,"id":"an1","t":5,"l":[50,20,-10,-12,0.2,-20,-21,null,2,1,1],"s":[-40,-50],"b":[-30]})");
    client.Enqueue(
        R"({"type":"spatialPosition","nodes":[{"scope":"preset","presetId":"p1","nodeId":"sp","azimuth":30,"moving":true}]})");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"done","noiseFloorDb":-70,"thresholdDb":-64})");
    client.DrainPending();
    const auto& a = client.State().analysis;
    Expect(a.spectra.count("p1::eq1") && a.spectra.at("p1::eq1").binsDb.size() == 3,
           "a node's spectrum is kept by its feed key");
    Expect(a.spectra.at("p1::eq1").outputBinsDb.empty() && a.spectra.at("p1::eq1").bands.empty(),
           "a node without band meters has no output bins or bands");
    Expect(a.loudness.count("post::global_eq") && a.loudness.at("post::global_eq").momentaryLufs == -18.2 &&
               !a.loudness.at("post::global_eq").integratedLufs,
           "a node's loudness, an unfilled window empty");
    Expect(a.outputLoudness.integratedLufs == -16.0 && a.outputLoudness.integratedSeconds == 12.0,
           "the output's loudness");
    Expect(a.analyzers.count("an1") && a.analyzers.at("an1").stereo &&
               a.analyzers.at("an1").spectrogramDb.size() == 2 && a.analyzerRanges.spectrogram[3] == 18000.0,
           "an analyzer frame, drawn against the roster's ranges");
    Expect(a.spatial.count("p1::sp") && a.spatial.at("p1::sp").azimuth == 30.0 && a.spatial.at("p1::sp").moving,
           "a spatial position");
    Expect(a.gateLearn.count("global::global_gate") && a.gateLearn.at("global::global_gate").thresholdDb == -64.0,
           "the global gate's Learn result");

    // A multi-band effect's frame: its output on the same bins and its band meters, a threshold
    // only where the engine sent one; a malformed band drops the lot, as the web UI reads them.
    client.Enqueue(
        R"({"type":"sldS","scope":"preset","presetId":"p1","id":"mb","r":[20,20000,-96,0],"s":[-50,-40,-30],"o":[-52,null,-33],"b":[[0,200,3.5,-20],[200,0,-1,-30,-6]]})");
    client.Enqueue(
        R"({"type":"sldS","scope":"preset","presetId":"p1","id":"mb2","r":[20,20000,-96,0],"s":[-50,-40,-30],"o":[-52,-41,-33],"b":[[0,200,null,-20]]})");
    client.DrainPending();
    const auto& mb = client.State().analysis.spectra.at("p1::mb");
    Expect(mb.outputBinsDb.size() == 3 && mb.outputBinsDb[1] == -96.0 && mb.bands.size() == 2,
           "a multi-band frame keeps its output bins (a gap at the floor) and its bands");
    Expect(mb.bands[0].gainReductionDb == 3.5 && !mb.bands[0].thresholdDb && mb.bands[1].gainReductionDb == 0.0 &&
               mb.bands[1].thresholdDb == -6.0 && mb.bands[1].highHz == 0.0,
           "a band's reduction is never negative, its threshold only when sent");
    Expect(client.State().analysis.spectra.at("p1::mb2").bands.empty() &&
               client.State().analysis.spectra.at("p1::mb2").outputBinsDb.empty(),
           "a malformed band drops the band meters");

    // A Multi-band Gate's listen: one entry per band, its noise floors kept through a listen
    // that heard playing.
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"preset","presetId":"p1","nodeId":"mbg","state":"done","bands":[)"
        R"({"noiseFloorDb":-90,"thresholdDb":-84},{"noiseFloorDb":-80,"thresholdDb":-74},{},)"
        R"({"thresholdDb":-70},{"thresholdDb":-70},{"thresholdDb":-70}]})");
    client.DrainPending();
    const auto& bands = client.State().analysis.gateLearn.at("p1::mbg").bands;
    Expect(bands.size() == 6 && bands[1].thresholdDb == -74.0 && !bands[2].thresholdDb && !bands[0].levelDb,
           "a Multi-band Gate's Learn result, band by band");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"preset","presetId":"p1","nodeId":"mbg","state":"listening","progress":0.5,)"
        R"("bands":[{"levelDb":-60},{"levelDb":-61},{"levelDb":-62},{"levelDb":-63},{"levelDb":-64},{"levelDb":-65}]})");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"preset","presetId":"p1","nodeId":"mbg","state":"failed","reason":"playing",)"
        R"("bands":[{"noiseFloorDb":-20},{"noiseFloorDb":-20},{},{},{},{}]})");
    client.DrainPending();
    const auto& kept = client.State().analysis.gateLearn.at("p1::mbg").bands;
    Expect(kept.size() == 6 && kept[0].noiseFloorDb == -90.0 && kept[1].noiseFloorDb == -80.0 && !kept[0].levelDb &&
               !kept[0].thresholdDb,
           "a band's learned noise floor stays drawn; one that heard playing is not taken as noise");

    // The noise gate's floor stays drawn through statuses that bring none, a cancel, and a
    // listen that heard playing; progress carries on when a status leaves it out.
    const auto& gate = client.State().analysis.gateLearn.at("global::global_gate");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"listening","progress":0.4,"levelDb":-50})");
    client.Enqueue(R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"listening"})");
    client.DrainPending();
    Expect(gate.noiseFloorDb == -70.0 && gate.progress == 0.4 && !gate.levelDb,
           "a listen keeps the last noise floor, and its progress when a status has none");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"failed","reason":"playing","noiseFloorDb":-20})");
    client.DrainPending();
    Expect(gate.noiseFloorDb == -70.0, "a listen that heard playing does not take it as the noise floor");
    client.Enqueue(R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"cancelled"})");
    client.DrainPending();
    Expect(gate.noiseFloorDb == -70.0 && gate.state == "cancelled", "a cancelled listen keeps the noise floor");
    client.Enqueue(
        R"({"type":"gateLearnStatus","scope":"global","nodeId":"global_gate","state":"done","noiseFloorDb":-75,"thresholdDb":-69})");
    client.DrainPending();
    Expect(gate.noiseFloorDb == -75.0 && gate.progress == 1.0, "a finished listen brings its own noise floor");
    Expect(DecodeFloat32Base64("AACAPwAAAMA=") == std::vector<float>{1.0f, -2.0f}, "float32 samples from base64");
}

// The IR Cabinet's Alignment section: where IR B lines up, and the two summed, from a real engine;
// then the summed response's coalescing on its own.
void TestIrAlignmentResponse()
{
    {
        const auto dir = Sandbox("ir-alignment");
        // A decaying cabinet-ish IR, and the same one 20 samples later as IR B.
        const auto writeIr = [&dir](const char* name, int onset) {
            std::vector<float> samples(2400, 0.0f);

            for (std::size_t n = static_cast<std::size_t>(onset); n < samples.size(); ++n)
            {
                const double t = static_cast<double>(n - static_cast<std::size_t>(onset)) / 48000.0;
                samples[n] = static_cast<float>(0.5 * std::exp(-t / 0.004) *
                                                (std::sin(2.0 * 3.14159265358979 * 900.0 * t) +
                                                 0.5 * std::sin(2.0 * 3.14159265358979 * 2700.0 * t)));
            }

            const std::vector<const std::vector<float>*> channels{&samples};
            const auto bytes = util::Encode16BitWav(channels, 48000);
            const auto path = dir / name;
            std::ofstream(path, std::ios::binary)
                .write(reinterpret_cast<const char*>(bytes.data()), static_cast<std::streamsize>(bytes.size()));
            return nlohmann::json{{"resourceType", "ir"}, {"filePath", util::PathToUtf8(path)}};
        };
        const auto irA = writeIr("a.wav", 10);
        const auto irB = writeIr("b.wav", 30);

        LoopbackHost host(dir);
        PluginController controller(host);
        controller.Initialize();
        UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
        host.client = &client;
        auto& analysis = client.GetAnalysis();

        std::optional<IrAlignment> alignment;
        analysis.AnalyzeIrAlignment(irA, irB,
                                    [&](const std::optional<IrAlignment>& a, const std::string&) { alignment = a; });
        Pump(controller, client);
        Expect(alignment && std::abs(alignment->alignedOffsetMs + 20.0 / 48.0) < 0.01 && !alignment->invertB,
               "B 20 samples late lines up 0.42 ms earlier, not inverted");

        std::optional<IrAlignmentResponse> lined;
        analysis.RequestIrAlignmentResponse(
            irA, irB, {{"irBlend", 0.5}}, alignment ? alignment->alignedOffsetMs : 0.0,
            [&](const std::optional<IrAlignmentResponse>& r, const std::string&) { lined = r; });
        Pump(controller, client);
        Expect(lined && lined->slots == "both" &&
                   lined->frequencies.size() == static_cast<std::size_t>(Analysis::kResponsePoints) &&
                   lined->unrelatedDb.size() == lined->frequencies.size(),
               "a pair's summed response comes with the curve to compare it with");
        // Lined up, one IR with itself sums 3 dB over the two added without interfering.
        const auto gainAt = [](const IrAlignmentResponse& r, double hz) {
            return ResponseDbAt(r.frequencies, r.summedDb, hz) - ResponseDbAt(r.frequencies, r.unrelatedDb, hz);
        };
        Expect(lined && std::abs(gainAt(*lined, 900.0) - 3.0) < 0.3 && std::abs(gainAt(*lined, 2700.0) - 3.0) < 0.3,
               "lined up, the pair reinforces");

        std::optional<IrAlignmentResponse> combed;
        analysis.RequestIrAlignmentResponse(
            irA, irB, {{"irBlend", 0.5}, {"slotBOffset", 0.0}}, 0.0,
            [&](const std::optional<IrAlignmentResponse>& r, const std::string&) { combed = r; });
        Pump(controller, client);
        // 20 samples apart, they cancel at 1.2 kHz (half a period of 20 samples).
        Expect(combed && gainAt(*combed, 1200.0) < -10.0, "left 0.42 ms apart, they comb-filter");

        std::optional<IrAlignment> lone;
        analysis.AnalyzeIrAlignment(irA, nullptr,
                                    [&](const std::optional<IrAlignment>& a, const std::string&) { lone = a; });
        Pump(controller, client);
        Expect(lone && !lone->waveformA.empty() && lone->waveformB.empty() && lone->matchByOffset.size() == 1,
               "one IR is analysed alone: its waveform, nothing to align");

        std::optional<IrAlignmentResponse> single;
        analysis.RequestIrAlignmentResponse(
            irA, nullptr, {}, 0.0,
            [&](const std::optional<IrAlignmentResponse>& r, const std::string&) { single = r; });
        Pump(controller, client);
        Expect(single && single->slots == "a" && single->unrelatedDb.empty(), "one IR alone has nothing to compare");

        std::string error;
        analysis.RequestIrAlignmentResponse(
            irA, nlohmann::json{{"resourceType", "ir"}, {"filePath", util::PathToUtf8(dir / "none.wav")}}, {}, 0.0,
            [&](const std::optional<IrAlignmentResponse>&, const std::string& e) { error = e; });
        Pump(controller, client);
        Expect(error == "IR B could not be read", "a missing IR is reported");
    }

    std::vector<nlohmann::json> sent;
    UiClient client([&sent](const std::string& json) { sent.push_back(nlohmann::json::parse(json)); });
    auto& analysis = client.GetAnalysis();
    const auto requests = [&sent] {
        std::vector<nlohmann::json> out;

        for (const auto& m : sent)
        {
            if (m.value("type", "") == "getIrAlignmentResponse")
            {
                out.push_back(m);
            }
        }

        return out;
    };
    std::vector<std::string> answered;
    const nlohmann::json ir = {{"resourceId", "a"}};
    analysis.RequestIrAlignmentResponse(ir, ir, {}, 0.1, [&](auto&, auto&) { answered.push_back("first"); });
    analysis.RequestIrAlignmentResponse(ir, ir, {}, 0.2, [&](auto&, auto&) { answered.push_back("skipped"); });
    analysis.RequestIrAlignmentResponse(ir, ir, {}, 0.3, [&](auto&, auto&) { answered.push_back("newest"); });
    Expect(requests().size() == 1 && requests()[0]["offsetMs"] == 0.1 &&
               requests()[0]["points"] == Analysis::kResponsePoints,
           "one response request out at a time");
    client.Enqueue(nlohmann::json{
        {"type", "irAlignmentResponse"},
        {"requestId", requests()[0]["requestId"]},
        {"slots", "both"},
        {"frequencies", {20, 20000}},
        {"summedDb", {1, 2}},
        {"unrelatedDb",
         {0, 1}}}.dump());
    client.DrainPending();
    Expect(requests().size() == 2 && requests()[1]["offsetMs"] == 0.3,
           "the newest follows, the middle one folded away");
    client.Tick(10.0);
    Expect((answered == std::vector<std::string>{"first", "newest"}),
           "an unanswered request is given up on, its callback told");
    Expect(!ParseIrAlignmentResponse({{"frequencies", {20, 20000}}, {"summedDb", {1, 2}}}),
           "a pair's reply without the curve to compare it with is malformed");
}

// What the effect editors' live sections print: Gate Learn's line, the Signal Analyzer's
// readouts, Pickup Match's custom design, and the DSP status tiles.
void TestAnalysisPresentation()
{
    Expect(GateLearnStatusText(nullptr, -80.0) == "Mute the strings, then Learn.", "Learn before any listen");
    GateLearnStatus done{"done"};
    done.noiseFloorDb = -92.0;
    done.thresholdDb = -76.0;
    Expect(GateLearnStatusText(&done, -80.0) == "Noise under \xE2\x88\x92"
                                                "80 dB \xC2\xB7 threshold set to \xE2\x88\x92"
                                                "76 dB",
           "noise below the meter reads as under its floor");
    GateLearnStatus failed{"failed"};
    failed.reason = "playing";
    Expect(GateLearnStatusText(&failed, -80.0) == "Heard playing. Mute the strings and try again.",
           "a refused listen says why");
    GateLearnStatus bands{"done"};
    bands.bands.resize(6);
    Expect(GateLearnStatusText(&bands, -96.0) == "Thresholds set", "a Multi-band Gate's listen with no floors");
    bands.bands[1].noiseFloorDb = -88.4;
    bands.bands[4].noiseFloorDb = -71.6;
    Expect(GateLearnStatusText(&bands, -96.0) == "Noise up to \xE2\x88\x92"
                                                 "72 dB \xC2\xB7 each band's threshold set just above it",
           "a Multi-band Gate's listen reads as its loudest band");
    bands.bands[1].noiseFloorDb = -99.0;
    bands.bands[4].noiseFloorDb = -97.0;
    Expect(GateLearnStatusText(&bands, -96.0) == "Noise under \xE2\x88\x92"
                                                 "96 dB \xC2\xB7 each band's threshold set just above it",
           "a Multi-band Gate's quiet bands read as under the meter");

    AnalyzerFrame frame;
    frame.peakPercent = 50.0;
    frame.rmsPercent = 10.0;
    frame.momentaryLufs = -18.25;
    frame.loudnessValid = true;
    frame.activeChannelCount = 1;
    auto readouts = AnalyzerReadouts(&frame, 2);
    Expect(readouts.size() == 11 && readouts[0].value == "-6.0 dBFS" && readouts[2].value == "50.0 %",
           "peak in dBFS and %FS");
    Expect(readouts[7].value == "-18.2 LUFS" || readouts[7].value == "-18.3 LUFS", "momentary loudness");
    Expect(readouts[8].value == "\xE2\x80\x94", "a window not yet filled reads as a dash");
    Expect(readouts[10].value == "Stereo" && readouts[10].hint == "one side silent",
           "the layout, with what is measured as a hint");
    Expect(AnalyzerReadouts(nullptr, 0)[0].value == "\xE2\x80\x94", "no frame: dashes");

    const std::map<std::string, double> summary = {{"targetWireLengthM", 1191.4}, {"targetInductanceH", 2.66},
                                                   {"targetResistanceKohm", 6.5}, {"targetCapacitancePf", 118.0},
                                                   {"targetPeakHz", 3400.0},      {"targetQ", 1.42},
                                                   {"targetLevelDb", -0.4}};
    Expect(
        PickupDesignSummary(summary, "target") ==
            "1,191 m of wire \xC2\xB7 2.66 H \xC2\xB7 6.50 k\xCE\xA9 \xC2\xB7 118 pF \xE2\x86\x92 peak 3.40 kHz, Q 1.42, output \xE2\x88\x92"
            "0.4 dB",
        "a custom design's build, as the web UI words it");
    Expect(PickupDesignSummary(summary, "source").empty(), "a side with no design figures says nothing");

    ClientState state;
    Expect(ShownDspStatusItems(state, EffectDspStatus()).size() == 4, "an effect's readout starts with its defaults");
    state.appSettings["ui.dspStatus.items"] = nlohmann::json::array({"latency", "dspLoad", "momentary", "latency"});
    const auto shown = ShownDspStatusItems(state, EffectDspStatus());
    Expect((shown == std::vector<DspStatusItem>{DspStatusItem::Latency, DspStatusItem::Momentary}) &&
               ShowsLoudness(shown),
           "the stored choice, kept to what this readout can show, each once");
    Expect(DspStatusSettingValue(shown) == nlohmann::json::array({"latency", "momentary"}),
           "the choice as the setting stores it");

    state.telemetry.nodes["p1::amp"] = LevelReading{-6.0, -12.0, 0, false, 2};
    state.telemetry.nodeProcessingUs["p1::amp"] = 25.0;
    state.telemetry.totalProcessingUs = 100.0;
    state.telemetry.nodeLatencySamples["p1::amp"] = 48.0;
    state.telemetry.sampleRate = 48000.0;
    state.telemetry.frameCounter = 1;
    DspStatusMeter meter("p1::amp");
    meter.Update(state, 0.0);
    Expect(meter.Value(DspStatusItem::Peak) == "-6.0 dBFS" && meter.Value(DspStatusItem::Headroom) == "6.0 dB",
           "a node's levels");
    Expect(meter.Value(DspStatusItem::Processing) == "25.0 \xCE\xBCs (25.0%)", "its time and share of all processing");
    Expect(meter.Value(DspStatusItem::Latency) == "48 smp (1.00 ms)", "its latency");
    Expect(meter.TakeRenderTurn(0.0) && !meter.TakeRenderTurn(0.2) && meter.TakeRenderTurn(0.6),
           "redrawn twice a second");
    Expect(FormatDspStatusDb(-120.0) == "-\xE2\x88\x9E dBFS" && FormatDspStatusDb(-119.0) == "-119.0 dBFS" &&
               FormatInputLevelDbfs(-150.0) == "-\xE2\x88\x9E dBFS",
           "silence is minus infinity, as the meters have it");

    state.telemetry.peakDspLoadPercent = 40.0;
    DspStatusMeter output;
    output.Update(state, 0.0);
    state.telemetry.peakDspLoadPercent = 10.0;
    state.telemetry.frameCounter = 2;
    output.Update(state, 5.0);
    Expect(output.Value(DspStatusItem::DspPeak) == "40.0%", "the load peak holds the worst block of the window");
    output.Update(state, 11.0);
    Expect(output.Value(DspStatusItem::DspPeak) == "10.0%", "and lets it go after ten seconds");
    Expect(output.Value(DspStatusItem::Latency) == "0 smp (0.00 ms)", "a whole chain's zero latency is a figure");
}

// The DSP Performance page's table (dspNodeTable.ts): grouped by chain, active preset first, in
// signal order, peaks held, latency in milliseconds.
void TestDspDiagnostics()
{
    ClientState state;
    Preset preset;
    preset.id = "p1";
    preset.name = "Lead";
    preset.graph.nodes = {Node("__input__", kNodeTypeInput), Node("b", EffectGuids::kGain),
                          Node("a", EffectGuids::kGain), Node("__output__", kNodeTypeOutput)};
    preset.graph.edges = {GraphEdge{"__input__", "b", 0, 0, 1.0}, GraphEdge{"b", "a", 0, 0, 1.0},
                          GraphEdge{"a", "__output__", 0, 0, 1.0}};
    state.activePreset = preset;
    state.activePresetId = "p1";

    auto& t = state.telemetry;
    t.roster = {{"post::eq", "post", "eq", "eqType"}, {"p1::a", "p1", "a", ""}, {"p1::b", "p1", "b", ""}};
    t.nodes["post::eq"] = LevelReading{-6.0, -12.0, 0, false, 2};
    t.nodes["p1::a"] = LevelReading{-3.0, -9.0, 2, true, 1};
    t.nodes["p1::b"] = LevelReading{-10.0, -16.0, 0, false, 2};
    t.nodeProcessingUs["p1::a"] = 30.0;
    t.totalProcessingUs = 120.0;
    t.nodeLatencySamples["p1::a"] = 48.0;
    t.sampleRate = 48000.0;
    t.dspLoadPercent = 12.5;
    t.frameCounter = 1;
    t.performanceFrameCounter = 1;

    DspDiagnostics diagnostics;
    diagnostics.Update(state, 0.0);
    auto table = diagnostics.Table(state);
    Expect(table.size() == 3 && table[0].rows[0].label == "Chain input", "the chain's input first, on its own");
    Expect(table[1].title == "Lead" && table[2].title == "Global post chain", "the active preset, then post");
    Expect(table[1].rows.size() == 2 && table[1].rows[0].peak == "-10.0", "in signal order: b feeds a");
    const auto& a = table[1].rows[1];
    Expect(a.time == "30.0" && a.share == "25.0" && a.latency == "1.00 ms", "time, share and latency");
    Expect(a.clipped && a.clipCount == 2 && a.channels == "1" && !a.stereo, "clipping and channels");
    Expect(table[2].rows[0].latency == "\xE2\x80\x94" && table[2].rows[0].stereo, "no latency reads as a dash");
    Expect(diagnostics.Load() == "12.5%" && diagnostics.PeakLoad() == "12.5%", "the load");

    t.nodes["p1::a"].peakDb = -20.0;
    t.frameCounter = 2;
    diagnostics.Update(state, 5.0);
    Expect(diagnostics.Table(state)[1].rows[1].peak == "-3.0", "a peak is held");
    t.frameCounter = 3;
    diagnostics.Update(state, 11.0);
    Expect(diagnostics.Table(state)[1].rows[1].peak == "-20.0", "for ten seconds");
}

// Which cables light with the signal (signalFlow.ts): a node without its own reading hears what
// feeds it, and a node stays lit a moment through quiet.
void TestSignalFlow()
{
    ClientState state;
    Preset preset;
    preset.id = "p1";
    preset.graph.nodes = {Node("__input__", kNodeTypeInput), Node("split", "splitter"), Node("amp", EffectGuids::kGain),
                          Node("__output__", kNodeTypeOutput)};
    preset.graph.edges = {GraphEdge{"__input__", "split", 0, 0, 1.0}, GraphEdge{"split", "amp", 0, 0, 1.0},
                          GraphEdge{"amp", "__output__", 0, 0, 1.0}};
    state.activePreset = preset;
    state.activePresetId = "p1";
    state.telemetry.input.rmsDb = -30.0;
    state.telemetry.output.rmsDb = -80.0;
    state.telemetry.nodes["p1::amp"] = LevelReading{-20.0, -70.0, 0, false, 1};

    SignalFlow flow;
    Expect(flow.Update(state, 0.0), "the first frame changes what is lit");
    Expect(flow.IsLive("__input__") && flow.IsLive("split") && !flow.IsLive("amp") && !flow.IsLive("__output__"),
           "a node with no reading hears its source; a quiet one is dark");
    state.telemetry.input.rmsDb = -120.0;
    flow.Update(state, 0.2);
    Expect(flow.IsLive("__input__"), "held through a short quiet");
    flow.Update(state, 0.5);
    Expect(!flow.AnyLive(), "and let go after it");
}

// MIDI and automation against a real engine: the slots and registry, a control's MIDI Learn menu
// (learn, capture, clear, per preset), keyboard mappings run by the engine (key learn, firing,
// chords left alone), and the MIDI Log; then midiMapping.ts's pure helpers.
/// The MIDI & Automation lists show the player's own mappings, and say what each is for in words.
void TestListedMappings(ClientState state)
{
    const auto slot = [](const char* id, const char* label, const char* address, bool isDefault = false) {
        AutomationSlotInfo s;
        s.slotId = id;
        s.label = label;
        s.address = address;
        s.isDefault = isDefault;
        return s;
    };
    Expect(ListedMidiMappings({}, "").empty() && ListedKeyMappings({}, "").empty(), "no slots, no mappings");

    std::vector<AutomationSlotInfo> slots{
        slot("preset.1", "Drive", "node.x.gain"), slot("custom.1", "Wah", "node.y.mix"),
        slot("default.a", "Input Level", "global.inputTrim", true), slot("default.b", "Next", "setlist.next", true)};
    slots[0].presetId = "p-1";
    slots[0].midiMap = AutomationMidiMap{0, 0, 7};
    slots[0].keyMap = {{"q", 0, 0.0}}; // never the engine's doing: keys are global
    slots[3].midiMap = AutomationMidiMap{0, 0, 20};
    slots[3].keyMap = {{"n", 0, 0.0}, {" ", 1, 0.5}};

    const auto ids = [](const std::vector<const AutomationSlotInfo*>& listed) {
        std::string text;

        for (const auto* s : listed)
        {
            text += s->slotId + " ";
        }

        return text;
    };
    Expect(ids(ListedMidiMappings(slots, "")) == "default.b custom.1 preset.1 ",
           "a default slot with no control is left to Add mapping; a custom one stays");
    Expect(ids(ListedMidiMappings(slots, "default.a")) == "default.a default.b custom.1 preset.1 ",
           "the slot learning shows while it does");
    Expect(ids(ListedKeyMappings(slots, "")) == "default.b " &&
               ids(ListedKeyMappings(slots, "custom.1")) == "custom.1 default.b ",
           "the keys' list shows slots with a key, or learning one");
    Expect(DescribeKeyMaps(slots[3]) == "n, Space = 0.50" && DescribeKeyMaps(slots[2]).empty(), "keys read plainly");

    Expect(KeepsSlotWithoutMidi(slots[2]) && !KeepsSlotWithoutMidi(slots[1]) && !KeepsSlotWithoutMidi(slots[0]),
           "removing a mapping leaves a default slot and takes a custom or preset one");
    slots[1].midiMap = AutomationMidiMap{0, 0, 9};
    slots[1].keyMap = {{"w", 0, 0.0}};
    Expect(KeepsSlotWithoutMidi(slots[1]), "a custom slot a key drives too keeps the key");

    state.presetList.push_back({"p-1", "Lead", "", "user", "", {}});
    Expect(DescribeMappingScope(state, slots[0]) == "Only in Lead", "a preset's mapping names its preset");
    slots[0].nodeSelector = NodeSelectorFor("gone");
    Expect(DescribeMappingScope(state, slots[0]) == "Only in Lead \xC2\xB7 effect gone",
           "and its effect, by id when the preset is not the one playing");
    slots[0].presetId = "deleted";
    slots[0].nodeSelector.clear();
    Expect(DescribeMappingScope(state, slots[0]) == "Only in deleted", "a preset that has gone reads as its id");
    Expect(DescribeMappingScope(state, slots[2]).empty(), "a default slot's label says it all");
    Expect(DescribeMappingScope(state, slot("custom.2", "Pedal", "")).empty(),
           "a slot with no target has none to name");
    const auto target = DeriveSlotLabel(state, "global.outputTrim");
    Expect(DescribeMappingScope(state, slot("custom.3", "Pedal", "global.outputTrim")) == target &&
               DescribeMappingScope(state, slot("custom.4", target.c_str(), "global.outputTrim")).empty(),
           "a renamed slot names its target; one named after it does not repeat it");
}

void TestAutomation()
{
    LoopbackHost host(Sandbox("automation"));
    PluginController controller(host);
    controller.Initialize();
    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);
    client.Start();
    client.Send("getEffectCatalog");
    Pump(controller, client);

    const auto& state = client.State();
    const auto& automation = state.automation;
    Expect(automation.loaded && automation.FindRegistryEntry("global.inputTrim") != nullptr &&
               FindSlotForAddress(automation.slots, "global.inputTrim") != nullptr,
           "the slots and registry come with Start");

    // ── MIDI Learn from a control's menu ──
    const auto target = NodeParamLearnTarget(state.FindEffectType(EffectGuids::kGain), "gainDb");
    Expect(target && target->address == std::string("node.") + EffectGuids::kGain + ".gainDb" &&
               target->label == "Gain: Gain",
           "an effect parameter drives node.<type>.<key>");
    Expect(!NodeParamLearnTarget(state.FindEffectType(EffectGuids::kGain), "noSuchParam"),
           "an undeclared parameter drives nothing");

    if (!target)
    {
        return;
    }

    auto items = BuildMidiLearnMenuItems(automation, *target, state.activePresetId);
    Expect(!items.empty() && items[0].action == MidiLearnMenuAction::Learn && !items[0].disabled &&
               (state.activePresetId.empty() ||
                (items.size() == 2 && items[1].action == MidiLearnMenuAction::LearnPreset)),
           "a control nothing maps offers MIDI Learn, and for this preset");
    const auto firstLabel = [&](const char* presetId) {
        return BuildMidiLearnMenuItems(automation, *target, presetId)[0].label;
    };
    Expect(firstLabel("").find("all presets") == std::string::npos &&
               firstLabel("p1").find("all presets") != std::string::npos,
           "and says which kind it is only where there are two");

    Expect(RunMidiLearnMenuAction(commands, state, MidiLearnMenuAction::Learn, *target).empty(), "a learn starts");
    Pump(controller, client);
    const auto* learning = FindSlotForAddress(automation.slots, target->address);
    Expect(learning != nullptr && learning->slotId == "custom.1" && automation.midiLearnSlotId == "custom.1",
           "a custom slot is made for it and armed");
    items = BuildMidiLearnMenuItems(automation, *target, state.activePresetId);
    Expect(!items.empty() && items[0].action == MidiLearnMenuAction::Cancel, "while it listens the menu offers Cancel");

    controller.EnqueueMidi(MidiEvent{0xB0, 21, 64, 0});
    controller.ProcessQueuedMidi();
    Pump(controller, client);
    const auto* mapped = automation.FindSlot("custom.1");
    Expect(automation.capture && automation.capture->slotId == "custom.1" && automation.midiLearnSlotId.empty(),
           "the capture is reported and the learn ends");
    Expect(mapped != nullptr && mapped->midiMap && DescribeMidiMap(*mapped->midiMap) == "CC 21 ch1 Abs",
           "the slot is mapped to CC 21");

    const auto cleared = RunMidiLearnMenuAction(commands, state, MidiLearnMenuAction::Clear, *target);
    Pump(controller, client);
    Expect(cleared.rfind("Cleared MIDI mapping for ", 0) == 0 && automation.FindSlot("custom.1") != nullptr &&
               !automation.FindSlot("custom.1")->midiMap,
           "Clear drops the mapping and keeps the slot");

    if (!state.activePresetId.empty())
    {
        RunMidiLearnMenuAction(commands, state, MidiLearnMenuAction::LearnPreset, *target);
        Pump(controller, client);
        const auto* own = FindPresetSlotForAddress(automation.slots, state.activePresetId, target->address);
        Expect(own != nullptr && own->slotId == "preset.1" && automation.midiLearnSlotId == "preset.1",
               "MIDI Learn for this preset learns into the preset's own slot");
        RunMidiLearnMenuAction(commands, state, MidiLearnMenuAction::Cancel, *target);
        Expect(automation.midiLearnSlotId.empty(), "Cancel stops listening");

        // An effect's on/off, learned on one node as a toggle: the slot names the node, and the
        // captured mapping toggles.
        GraphNode gain;
        gain.id = "gain-node-1";
        gain.type = EffectGuids::kGain;
        const auto power = NodeBypassLearnTarget(state, gain);
        Expect(power && power->address == std::string("node.") + EffectGuids::kGain + ".enabled" &&
                   power->label == "Gain: On/Off" && power->nodeId == gain.id,
               "an effect's on/off drives node.<type>.enabled, for its node");

        if (power)
        {
            items = BuildMidiLearnMenuItems(automation, *power, state.activePresetId);
            Expect(items.size() == 4 && items[0].action == MidiLearnMenuAction::LearnToggle &&
                       items[1].action == MidiLearnMenuAction::Learn &&
                       items[2].action == MidiLearnMenuAction::LearnPresetToggle &&
                       items[3].action == MidiLearnMenuAction::LearnPreset && items[3].hint == "127 on, 0 off",
                   "an on/off offers a toggle and a latch, for every preset and for this one");
            RunMidiLearnMenuAction(commands, state, MidiLearnMenuAction::LearnPresetToggle, *power);
            Pump(controller, client);
            const auto* tied =
                FindPresetSlotForAddress(automation.slots, state.activePresetId, power->address, gain.id);
            Expect(tied != nullptr && tied->nodeSelector == NodeSelectorFor(gain.id) &&
                       automation.midiLearnSlotId == tied->slotId,
                   "the per-preset slot is tied to the node and armed");
            controller.EnqueueMidi(MidiEvent{0xB0, 64, 127, 0});
            controller.ProcessQueuedMidi();
            Pump(controller, client);
            tied = FindPresetSlotForAddress(automation.slots, state.activePresetId, power->address, gain.id);
            Expect(tied != nullptr && tied->midiMap && tied->midiMap->mode == kMidiModeToggle,
                   "the toggle learn captures a Toggle mapping");
            Expect(FindPresetSlotForAddress(automation.slots, state.activePresetId, power->address, "other-node") ==
                       nullptr,
                   "another node of the type has no mapping of its own");

            if (tied != nullptr && tied->midiMap)
            {
                auto changed = *tied->midiMap;
                changed.mode = kMidiModeAbsolute;
                commands.SetAutomationMidiMap(tied->slotId, changed);
                Pump(controller, client);
                tied = FindPresetSlotForAddress(automation.slots, state.activePresetId, power->address, gain.id);
                Expect(tied != nullptr && tied->midiMap && tied->midiMap->mode == kMidiModeAbsolute &&
                           tied->midiMap->controller == 64,
                       "the mode picker changes the mode and keeps the control");
            }
        }
    }

    // The node selector, and a mapping from before selectors, which any node of its type may take.
    Expect(NodeSelectorFor("abc") == "id:abc" && NodeIdFromSelector("id:abc") == "abc" &&
               NodeIdFromSelector("first").empty(),
           "a node selector names its node");
    {
        std::vector<AutomationSlotInfo> slots(3);
        slots[0].slotId = "preset.1";
        slots[0].presetId = "p";
        slots[0].address = "node.x.enabled";
        slots[0].nodeSelector = "id:a";
        slots[1].slotId = "preset.2";
        slots[1].presetId = "p";
        slots[1].address = "node.x.enabled";
        slots[2].slotId = "preset.3";
        slots[2].presetId = "q";
        slots[2].address = "node.x.enabled";
        const auto* a = FindPresetSlotForAddress(slots, "p", "node.x.enabled", "a");
        const auto* b = FindPresetSlotForAddress(slots, "p", "node.x.enabled", "b");
        const auto* any = FindPresetSlotForAddress(slots, "p", "node.x.enabled");
        Expect(a != nullptr && a->slotId == "preset.1" && b != nullptr && b->slotId == "preset.2" && any != nullptr &&
                   any->slotId == "preset.1",
               "a node finds its own mapping, else an untied one; no node takes the first");
    }

    // ── Keyboard mappings, run by the engine ──
    const auto* input = FindSlotForAddress(automation.slots, "global.inputTrim");
    const std::string inputSlot = input != nullptr ? input->slotId : std::string();
    commands.ArmKeyLearn(inputSlot);
    Pump(controller, client);
    Expect(automation.keyLearnSlotId == inputSlot, "the engine says which slot its key learn waits on");
    commands.AutomationKey("Shift", false);
    commands.AutomationKey(" ", false);
    commands.AutomationKey("W", false);
    Pump(controller, client);
    input = automation.FindSlot(inputSlot);
    Expect(automation.keyLearnSlotId.empty() && input != nullptr && input->keyMap.size() == 1 &&
               input->keyMap[0].key == "w" && input->keyMap[0].mode == 1 &&
               std::abs(input->keyMap[0].value - 0.5) < 1e-6,
           "a modifier and Space are waited through; the next key is stored in lower case, setting the level half way");
    Expect(KeyIsMapped(automation, "w") && KeyIsMapped(automation, "W") && !KeyIsMapped(automation, " ") &&
               !KeyIsMapped(automation, "x"),
           "a UI can tell which keys to hold back");

    commands.AutomationKey("w", false, true);
    commands.GetAutomation();
    Pump(controller, client);
    input = automation.FindSlot(inputSlot);
    Expect(input != nullptr && std::abs(input->value - 0.5) > 1e-3,
           "a chord leaves the mapping alone (Ctrl+W is a shortcut)");
    commands.AutomationKey("W", false);
    commands.GetAutomation();
    Pump(controller, client);
    input = automation.FindSlot(inputSlot);
    Expect(input != nullptr && std::abs(input->value - 0.5) < 1e-3, "the bare key fires the slot");

    commands.ArmKeyLearn(inputSlot);
    commands.AutomationKey("Escape", false);
    Pump(controller, client);
    Expect(automation.keyLearnSlotId.empty() && automation.FindSlot(inputSlot)->keyMap.size() == 1,
           "Escape backs out of a key learn");

    // ── The MIDI Log ──
    controller.EnqueueMidi(MidiEvent{0xB0, 7, 99, 0});
    controller.ProcessQueuedMidi();
    Pump(controller, client);
    Expect(automation.midiLog.empty(), "nothing is logged until the log is on");
    commands.SetMidiLogEnabled(true);
    Pump(controller, client);
    controller.EnqueueMidi(MidiEvent{0x91, 7, 100, 0});
    controller.ProcessQueuedMidi();
    Pump(controller, client);
    Expect(!automation.midiLog.empty() && automation.midiLog.back().channel == 1 &&
               automation.midiLog.back().data1 == 7 && automation.midiLog.back().data2 == 100,
           "an incoming event is logged");
    commands.SetMidiLogEnabled(false);

    // ── The pure helpers ──
    std::vector<AutomationSlotInfo> slots(2);
    slots[0].slotId = "custom.1";
    slots[1].slotId = "custom.4";
    Expect(NextCustomSlotId(slots) == "custom.5" && NextPresetSlotId(slots) == "preset.1", "the next free slot ids");
    Expect(DescribeMidiMap(1, -1, 5, std::nullopt) == "PC 5 chany" && FormatMidiChannel(15) == "16",
           "mappings read as musicians count");
    Expect(IsBypassAddress("node.x.bypassed") && !IsBypassAddress("node.x.mix") &&
               !AllowsPresetMapping("setlist.bankUp") && AllowsPresetMapping("global.outputTrim"),
           "bypass addresses, and which controls take per-preset mappings");
    TestListedMappings(state);
    const auto options = BuildTargetOptions(state);
    Expect(
        std::any_of(options.begin(), options.end(), [](const auto& o) { return o.address == "node.input.gainDb"; }) &&
            WithCurrentTargetOption(options, "node.unknown.x", "X").front().group == "Current",
        "the target picker offers the chain's gains, and a slot's own address");

    // The effects of the chain playing first, each type once; the app's controls; then every effect.
    ClientState picked = state;
    picked.activePreset.emplace();
    picked.activePreset->graph.nodes.clear();

    for (const char* id : {"g1", "g2"})
    {
        GraphNode node;
        node.id = id;
        node.type = EffectGuids::kGain;
        picked.activePreset->graph.nodes.push_back(node);
    }

    picked.activePreset->graph.edges = {GraphEdge{"__input__", "g1", 0, 0, 1.0}, GraphEdge{"g1", "g2", 0, 0, 1.0},
                                        GraphEdge{"g2", "__output__", 0, 0, 1.0}};

    const auto sections = BuildTargetOptions(picked);
    const std::string gainAddress = std::string("node.") + EffectGuids::kGain + ".gainDb";
    const auto count = [&](AutomationTargetSection section, const std::string& address) {
        return std::count_if(sections.begin(), sections.end(),
                             [&](const auto& o) { return o.section == section && o.address == address; });
    };
    Expect(count(AutomationTargetSection::Preset, gainAddress) == 1 &&
               count(AutomationTargetSection::Effects, gainAddress) == 1 &&
               count(AutomationTargetSection::App, "global.inputTrim") == 1 &&
               count(AutomationTargetSection::App, "node.input.gainDb") == 1,
           "a target is under this preset, the app or all effects");
    Expect(std::is_sorted(sections.begin(), sections.end(),
                          [](const auto& a, const auto& b) { return a.section < b.section; }),
           "the sections in that order");
    const auto found = SearchTargetOptions(sections, "gain ON");
    Expect(!found.empty() && std::count_if(found.begin(), found.end(),
                                           [&](const auto& o) {
                                               return o.address ==
                                                      std::string("node.") + EffectGuids::kGain + ".enabled";
                                           }) == 1,
           "a search needs every word, and lists an address once");
    Expect(SearchTargetOptions(sections, "no such control").empty(), "and may find nothing");
}

// The metronome's meter picker and where a bar's groups start (metronomeMeters.ts).
void TestInputLevelling()
{
    LoopbackHost host(Sandbox("input-levelling"));
    PluginController controller(host);
    controller.Initialize();
    controller.Prepare(48000.0, 256);
    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);
    client.Start();
    commands.GetInputLevelling();
    Pump(controller, client);

    const auto& levelling = client.State().inputLevelling;
    Expect(levelling.known && levelling.profiles.empty() && levelling.activeId.empty() && !levelling.trainingActive,
           "a new install has no levelling profiles");
    Expect(std::abs(levelling.targetPeakDbfs + 12.0) < 1e-9 && std::abs(levelling.maxTrimDb - 24.0) < 1e-9,
           "the engine names the target and the trim limit");

    // The raw input, as the audio thread hands it over.
    std::vector<float> left(256), right(256), outL(256), outR(256);
    const auto play = [&](float amplitude, int blocks) {
        for (int b = 0; b < blocks; ++b)
        {
            for (int i = 0; i < 256; ++i)
            {
                left[static_cast<std::size_t>(i)] = amplitude * static_cast<float>(std::sin(0.05 * (b * 256 + i)));
                right[static_cast<std::size_t>(i)] = left[static_cast<std::size_t>(i)];
            }

            float* ins[2] = {left.data(), right.data()};
            float* outs[2] = {outL.data(), outR.data()};
            controller.ProcessAudio(ins, outs, 256);
        }

        // The training status goes at ~15 Hz; let the next one be due.
        std::this_thread::sleep_for(std::chrono::milliseconds(80));
    };
    const auto closeTo = [](std::optional<double> value, double expected, double tolerance) {
        return value && std::abs(*value - expected) < tolerance;
    };

    // ── Training follows the raw input's peak ──
    commands.StartInputLevellingTraining();
    Pump(controller, client);
    Expect(levelling.trainingActive && levelling.training.active && !levelling.training.capturedPeakDbfs,
           "training starts from silence");
    Expect(InputLevellingTrainingStatus(levelling).find("No signal yet") == 0, "and asks for a peak");

    play(0.1f, 20); // -20 dBFS
    Pump(controller, client);
    Expect(closeTo(levelling.training.capturedPeakDbfs, -20.0, 0.1), "the captured peak is the raw input's");
    Expect(closeTo(levelling.training.recommendedTrimDb, 8.0, 0.1), "the trim is target - captured");
    Expect(!levelling.training.clipped && CanSaveInputLevellingTraining(levelling), "an unclipped peak can be saved");
    Expect(InputLevellingTrainingStatus(levelling) ==
               "Loudest peak -20.0 dBFS. Saving changes the input by +8.0 dB, to reach -12.0 dBFS.",
           "the status says what saving applies");

    play(0.02f, 10); // quieter playing does not lower the captured peak
    Pump(controller, client);
    Expect(closeTo(levelling.training.capturedPeakDbfs, -20.0, 0.1), "the captured peak holds the loudest");

    // ── Saving ──
    commands.SaveInputLevellingProfile("  ", "");
    Pump(controller, client);
    Expect(levelling.saveSerial == 1 && !levelling.saveOk && levelling.profiles.empty(), "a profile needs a name");

    commands.SaveInputLevellingProfile("Strat", "Bridge pickup");
    Pump(controller, client);
    Expect(levelling.saveSerial == 2 && levelling.saveOk && levelling.profiles.size() == 1, "a named profile saves");
    const auto* saved = levelling.Active();
    Expect(saved && saved->name == "Strat" && saved->description == "Bridge pickup" &&
               std::abs(saved->gainDb - 8.0) < 0.1 && closeTo(saved->capturedPeakDbfs, -20.0, 0.1) &&
               !saved->createdAt.empty(),
           "and becomes the active profile");
    Expect(!levelling.trainingActive && !levelling.training.active, "saving ends the training");
    Expect(std::abs(controller.GetMixer().GetUserInputCalibrationGainDb() - 8.0) < 0.1,
           "the new trim reaches the mixer");
    const auto& settings = client.State().appSettings;
    Expect(settings.contains("audio.userInputCalibration.profiles") &&
               settings["audio.userInputCalibration.profiles"].size() == 1 &&
               settings.value("audio.userInputCalibration.activeProfileId", std::string{}) == (saved ? saved->id : "x"),
           "the settings keep the older keys");
    const std::string stratId = saved ? saved->id : std::string{};

    // ── A clip blocks the save; Reset starts the capture again ──
    commands.StartInputLevellingTraining();
    Pump(controller, client);
    Expect(std::abs(controller.GetMixer().GetUserInputCalibrationGainDb()) < 1e-9, "training bypasses the active trim");
    play(1.5f, 4);
    Pump(controller, client);
    Expect(levelling.training.clipped && !CanSaveInputLevellingTraining(levelling) &&
               InputLevellingTrainingStatus(levelling).find("The input clipped") == 0,
           "a clipped input is reported");
    commands.SaveInputLevellingProfile("Hot", "");
    Pump(controller, client);
    Expect(!levelling.saveOk && levelling.profiles.size() == 1, "a clipped training is not saved");
    commands.ResetInputLevellingTraining();
    Pump(controller, client);
    Expect(!levelling.training.clipped && !levelling.training.capturedPeakDbfs, "Reset forgets the peak and the clip");
    commands.StopInputLevellingTraining();
    Pump(controller, client);
    Expect(!levelling.trainingActive && std::abs(controller.GetMixer().GetUserInputCalibrationGainDb() - 8.0) < 0.1,
           "stopping restores the active trim");

    // ── Rename, select, delete ──
    commands.RenameInputLevellingProfile(stratId, "Strat bridge", "Neck off");
    Pump(controller, client);
    Expect(levelling.Active() && levelling.Active()->name == "Strat bridge" &&
               levelling.Active()->description == "Neck off",
           "a profile renames");

    commands.SelectInputLevellingProfile("");
    Pump(controller, client);
    Expect(levelling.activeId.empty() && std::abs(controller.GetMixer().GetUserInputCalibrationGainDb()) < 1e-9,
           "No levelling clears the trim");
    commands.SelectInputLevellingProfile(stratId);
    Pump(controller, client);
    Expect(levelling.activeId == stratId && std::abs(controller.GetMixer().GetUserInputCalibrationGainDb() - 8.0) < 0.1,
           "selecting a profile applies it");

    commands.DeleteInputLevellingProfile(stratId);
    Pump(controller, client);
    Expect(
        levelling.profiles.empty() && levelling.activeId.empty() &&
            std::abs(controller.GetMixer().GetUserInputCalibrationGainDb()) < 1e-9 &&
            controller.GetAppSettings().value("audio.userInputCalibration.activeProfileId", nlohmann::json()).is_null(),
        "deleting the active profile leaves no levelling");

    // ── Profiles saved by an older build carry over ──
    client.Send(
        "setSetting",
        {{"key", "audio.userInputCalibration.profiles"},
         {"value", nlohmann::json::array(
                       {{{"id", "old"}, {"name", " Tele "}, {"capturedPeakDbfs", -18.0}, {"targetPeakDbfs", -12.0}},
                        {{"id", "loud"}, {"name", "Loud"}, {"gainDb", 40.0}},
                        {{"id", ""}, {"name", "No id"}}})}});
    client.Send("setSetting", {{"key", "audio.userInputCalibration.activeProfileId"}, {"value", "old"}});
    Pump(controller, client);
    Expect(levelling.profiles.size() == 2 && levelling.Active() && levelling.Active()->name == "Tele" &&
               std::abs(levelling.Active()->gainDb - 6.0) < 1e-9,
           "an older profile's trim is target - captured");
    Expect(levelling.Find("loud") && std::abs(levelling.Find("loud")->gainDb - 24.0) < 1e-9,
           "and a trim is held to 24 dB");
    Expect(std::abs(controller.GetMixer().GetUserInputCalibrationGainDb() - 6.0) < 1e-9,
           "the older active profile applies");

    // The older training switch still bypasses.
    client.Send("setUserInputCalibrationTrainingActive", {{"active", true}});
    Pump(controller, client);
    Expect(levelling.trainingActive && std::abs(controller.GetMixer().GetUserInputCalibrationGainDb()) < 1e-9,
           "setUserInputCalibrationTrainingActive still starts training");
    client.Send("setUserInputCalibrationTrainingActive", {{"active", false}});
    Pump(controller, client);
    Expect(!levelling.trainingActive && std::abs(controller.GetMixer().GetUserInputCalibrationGainDb() - 6.0) < 1e-9,
           "and stops it");
}

void TestMetronomeMeters()
{
    const auto& meters = TimeSignatures();
    Expect(meters.size() == 21 && meters.front().id == "2/4" && meters.back().id == "7/8:2+2+3" &&
               meters.back().label == "7/8 (2+2+3)",
           "the web UI's meters, in its order");
    Expect((ParseGrouping("2+2+3", 7) == std::vector<int>{2, 2, 3}), "a grouping that adds up");
    Expect(ParseGrouping("2+2", 7).empty() && ParseGrouping("2+x+3", 7).empty(),
           "one that does not, or is malformed, is dropped");
    Expect((GroupHeads(7, 8, "2+2+3") == std::vector<bool>{true, false, true, false, true, false, false}),
           "odd meter group heads");
    Expect((GroupHeads(6, 8, "") == std::vector<bool>{true, false, false, true, false, false}),
           "a compound meter falls into threes");
    Expect((GroupHeads(4, 4, "") == std::vector<bool>{true, false, false, false}), "a simple meter has one head");
}

// The update check's version comparison (updateCheck.ts toNumericSemver / isVersionNewer).
void TestUpdateCheckVersions()
{
    Expect((ParseVersion("v1.7.2-beta") == std::array<int, 3>{1, 7, 2}), "a prefix and a pre-release suffix");
    Expect((ParseVersion("2") == std::array<int, 3>{2, 0, 0}) && (ParseVersion("1.8") == std::array<int, 3>{1, 8, 0}),
           "missing parts are 0");
    Expect(!ParseVersion("") && !ParseVersion("latest") && !ParseVersion("1.2.3 extra"), "text that is not a version");
    Expect(IsVersionNewer("1.10.0", "1.9.9") && !IsVersionNewer("1.6.0", "1.6.0") && !IsVersionNewer("1.5.9", "1.6.0"),
           "compared part by part, numerically");
    const nlohmann::json release = {{"latest_version", "2.0.1"}, {"release_notes", nullptr}};
    Expect(TextField(release, "latest_version") == "2.0.1" && TextField(release, "release_notes").empty() &&
               TextField(release, "download_url").empty(),
           "a release without notes is still an update");
    Expect(!IsVersionNewer("garbage", "1.0.0") && !IsVersionNewer("2.0.0", ""), "an unreadable side is never newer");

    // Release notes as the update dialog draws them.
    const auto notes = ReleaseNoteLines("\n## What's new\r\n\n\n- **Faster** NAM\n* See [the guide](https://x.y/z)\n> "
                                        "Note ![pic](http://a/b.png)\nPlain *text*\n\n");
    Expect(notes.size() == 6, "a leading and trailing blank go, and a run of blanks is one");
    Expect(notes[0].kind == ReleaseNoteLine::Kind::Heading && notes[0].level == 2 && notes[0].text == "What's new",
           "a heading, its level and text");
    Expect(notes[1].kind == ReleaseNoteLine::Kind::Blank, "the blank under the heading");
    Expect(notes[2].kind == ReleaseNoteLine::Kind::Bullet && notes[2].text == "Faster NAM", "a bullet, emphasis out");
    Expect(notes[3].kind == ReleaseNoteLine::Kind::Bullet && notes[3].text == "See the guide", "a link as its label");
    Expect(notes[4].kind == ReleaseNoteLine::Kind::Quote && notes[4].text == "Note pic",
           "a quote, an image as its label");
    Expect(notes[5].kind == ReleaseNoteLine::Kind::Text && notes[5].text == "Plain text", "text");
    Expect(ReleaseNotesFirstLine("\n\n# **v1.9** is out\nMore") == "v1.9 is out", "the banner's first line, plain");
}

// The input mode control's choices, as inputMode.ts: greyed with what they need, the track in a
// DAW, and what runs when it is not what was chosen.
// Settings > Library's Resource Library (libraryView.ts): where each entry came from, the filters,
// the tone groups and what Remove unused offers.
void TestLibraryManager()
{
    namespace lm = library_manager;
    ClientState state;
    const auto resource = [](std::string id, std::string name, std::string category, std::string path,
                             nlohmann::json metadata) {
        guitarfx::uiclient::LibraryResource r;
        r.id = std::move(id);
        r.name = std::move(name);
        r.category = std::move(category);
        r.filePath = std::move(path);
        r.metadata = std::move(metadata);
        return r;
    };
    state.resources["nam"] = {
        resource("a", "Crunch A", "Amp", "C:/Users/x/AppData/Soundshed/resources/content/tone3000/a.nam",
                 {{"toneId", "7"}, {"toneTitle", "Plexi Pack"}, {"authorUsername", "maker"}}),
        resource("b", "Crunch B", "Amp", "C:/Users/x/AppData/Soundshed/resources/content/tone3000/b.nam",
                 {{"provider", "tone3000"}, {"toneId", "7"}, {"toneTitle", "Plexi Pack"}}),
        resource("c", "Clean", "", "D:/Rigs/clean.nam", {{"provider", "built-in"}, {"creatorName", "Someone"}}),
        resource("d", "Lead", "Pedal", "C:/Users/x/Documents/lead.nam", nlohmann::json::object()),
    };
    state.resources["ir"] = {
        resource("e", "Cab 4x12", "Cab", "C:/x/resources/content/presetarchive/cab.wav",
                 {{"provider", "presetArchive"}}),
    };
    state.resources["nam"][3].fileMissing = true;

    Expect(lm::Origin(*lm::AllItems(state)[0].resource) == "tone3000" &&
               lm::Origin(state.resources["nam"][2]) == "built-in" &&
               lm::Origin(state.resources["nam"][3]) == "local" && lm::Origin(state.resources["ir"][0]) == "imported",
           "an entry's origin is its provider, else its file's place");

    const auto all = lm::AllItems(state);
    Expect(all.size() == 5 && all[0].type == "nam" && all[4].type == "ir", "models first, then IRs");
    Expect(
        lm::Categories(all) == std::vector<std::string>{"Amp", "Cab", "Pedal"} &&
            lm::Creators(all) == std::vector<std::string>{"maker", "presetArchive", "Someone"},
        "the category and creator choices come from the entries (a provider stands in for a creator, TONE3000 does not)");

    lm::Filter filter;
    filter.type = "nam";
    Expect(lm::Filtered(state, filter).size() == 4, "the type filter");
    filter.source = "local";
    Expect(lm::Filtered(state, filter).size() == 1, "the source filter");
    filter = {};
    filter.query = "SOMEONE";
    Expect(lm::Filtered(state, filter).size() == 1 && lm::Filtered(state, filter)[0].resource->id == "c",
           "the search reads the creator, in any case");
    filter = {};
    filter.creator = "maker";
    Expect(lm::Filtered(state, filter).size() == 1, "the creator filter");

    const auto groups = lm::GroupByTone(all);
    Expect(groups.size() == 1 && groups[0].title == "Plexi Pack" && groups[0].items.size() == 2 &&
               groups[0].typeLabel == "Model" && groups[0].originLabel == "TONE3000" &&
               lm::GroupMeta(groups[0]) == "Model \xC2\xB7 Amp \xC2\xB7 TONE3000 \xC2\xB7 2 models \xC2\xB7 by maker",
           "entries of one tone are grouped, and ones with none left out");
    Expect(lm::RowMeta(all[2]) == "Model \xC2\xB7 Uncategorized \xC2\xB7 Built-in \xC2\xB7 by Someone",
           "a row's meta line");
    Expect(lm::Summary(3, 5, false) == "Showing 3 of 5 models and IRs" &&
               lm::Summary(1, 5, true) == "Showing 1 of 5 models and IRs (grouped)",
           "the summary");
    Expect(lm::PathActionLabel(all[3]) == "Set Path" && lm::PathActionLabel(all[0]).empty() && !lm::CanEdit(all[2]) &&
               lm::CanEdit(all[0]),
           "a local file's path can be set; a built-in entry cannot be edited");
    auto factory =
        resource("f", "Factory Cab", "Cab", "C:/x/resources/content/f.wav", {{"provider", "factory-archives"}});
    Expect(!lm::CanEdit({&factory, "ir"}) && ResourceCreator(factory).empty(),
           "nor can what the factory archives brought, and the archive is nobody's name");

    // What the app stores itself and nothing uses: the Tone3000 downloads and the import, never
    // the built-in entry or the local file.
    const auto unused = lm::CleanupCandidates(state, "all");
    Expect(unused.size() == 3 && unused[0].resource->id == "a" && unused[1].resource->id == "b" &&
               unused[2].resource->id == "e" && lm::CleanupCandidates(state, "nam").size() == 2 &&
               lm::CleanupStats(state, "ir").count == 1,
           "Remove unused offers what the app stores, in its scope");
    state.resources["nam"][0].inUse = true;
    Expect(lm::CleanupCandidates(state, "nam").size() == 1, "one in use is never offered");
}

void TestInputModeChoices()
{
    using namespace guitarfx::input_mode;
    InputCapabilities caps;
    caps.known = true;
    Expect(Listed(caps).size() == 5 && !UnavailableReason(Mode::DualMono, caps),
           "standalone, two in and out: all five");
    Expect(FromSettings(true, 2, false) == Mode::MonoSum && ToSettings(Mode::DualMono).dualMono &&
               !ToSettings(Mode::DualMono).monoMode,
           "settings both ways");
    caps.inputChannels = 1;
    Expect(UnavailableReason(Mode::Stereo, caps) == std::optional<std::string>("Needs a second input") &&
               !UnavailableReason(Mode::Mono1, caps) &&
               UnavailableReason(Mode::DualMono, caps) ==
                   std::optional<std::string>("Needs two inputs and two outputs"),
           "one input");
    caps.effectiveMode = "mono";
    Expect(FallsBack(Mode::Stereo, caps) && !FallsBack(Mode::Mono1, caps), "Stereo on one input runs mono");
    Expect(StatusNote(Mode::Stereo, caps) == "The audio device has one input, so the chain runs in mono.",
           "the one-input note");
    Expect(Tooltip(Mode::Stereo, caps) == "Input: Stereo. Input 1 left, input 2 right. Running in mono. The audio "
                                          "device has one input, so the chain runs in mono.",
           "the trigger's tooltip");
    caps = {};
    caps.known = true;
    caps.hostControlled = true;
    caps.inputChannels = 1;
    Expect(Listed(caps).size() == 2 && Displayed(Mode::Mono2, caps) == Mode::Stereo, "a DAW: the track, and dual mono");
    Expect(Present(Mode::Stereo, caps).name == "Track" &&
               Present(Mode::Stereo, caps).description == "Mono, as the track is" &&
               Present(Mode::Stereo, caps).icon == "mono",
           "a mono track");
    Expect(UnavailableReason(Mode::DualMono, caps) == std::optional<std::string>("Needs a stereo track"),
           "dual mono needs a stereo track");
    caps.inputChannels = 2;
    caps.effectiveMode = "dualMono";
    caps.dualMonoShared = 2;
    Expect(StatusNote(Mode::DualMono, caps) ==
               "2 hosted plugins hear both inputs: a plugin cannot be doubled up for dual mono.",
           "shared hosted plugins");
    Expect(SharedPluginCount(caps) == 2, "the shared plugins mark the trigger");
    caps.effectiveMode = "stereo";
    Expect(SharedPluginCount(caps) == 0, "only dual mono shares plugins");

    // A signal on the input that is not selected: known until it stops or the mode is changed.
    UiClient client([](const std::string&) {});
    const auto receive = [&client](const nlohmann::json& message) {
        client.Enqueue(message.dump());
        client.DrainPending();
        return client.State().otherInputHint.activeChannel;
    };
    const nlohmann::json detected = {
        {"type", "otherInputSignalDetected"}, {"activeChannel", 1}, {"selectedChannel", 0}, {"suggestedMode", "mono2"}};
    Expect(receive(detected) == 1, "a signal on Input 2");
    Expect(receive({{"type", "otherInputSignalEnded"}}) == -1, "the player stopped");
    Expect(receive(detected) == 1, "and played again");
    Expect(receive({{"type", "inputModeChanged"}, {"mode", "mono2"}}) == -1, "the input was changed");
}

// The effect panel's own picture: only a route the engine hands out is drawn, and Fade reads as
// the web UI's visualizerBackgroundFade.
void TestVisualizerBackgroundSettings()
{
    namespace vb = guitarfx::uiclient::visualizer_background;
    Expect(vb::IsStoredUrl("ui-backgrounds/0123456789abcdef.png") &&
               vb::IsStoredUrl("ui-backgrounds/0123456789abcdef.webp"),
           "the engine's routes");
    Expect(!vb::IsStoredUrl("ui-backgrounds/0123456789ABCDEF.png") &&
               !vb::IsStoredUrl("ui-backgrounds/0123456789abcdef.svg") &&
               !vb::IsStoredUrl("../ui-backgrounds/0123456789abcdef.png") &&
               !vb::IsStoredUrl("ui-backgrounds/0123.png") && !vb::IsStoredUrl("ui-backgrounds/0123456789abcdef.png?x"),
           "nothing else");
    nlohmann::json settings = nlohmann::json::object();
    Expect(!vb::Url(settings) && vb::Fade(settings) == vb::kFadeDefault, "none, and the default fade");
    settings[vb::kImageSetting] = "https://example.com/x.png";
    Expect(!vb::Url(settings), "a stored value the engine did not give is ignored");
    settings[vb::kImageSetting] = "ui-backgrounds/fedcba9876543210.jpg";
    settings[vb::kFadeSetting] = 120;
    Expect(vb::Url(settings) == std::optional<std::string>("ui-backgrounds/fedcba9876543210.jpg") &&
               vb::Fade(settings) == vb::kFadeMax,
           "the route, and the fade held to its most");
    settings[vb::kFadeSetting] = "42.6";
    Expect(vb::Fade(settings) == 43, "a number kept as text, rounded");
}

// The engine applies a global chain edit without echoing it, so the client mirrors it: a switch
// that read the old state back would send the same state again, and a reset would not show.
void TestGlobalChainEditsMirror()
{
    LoopbackHost host(Sandbox("global-chain-mirror"));
    PluginController controller(host);
    controller.Initialize();
    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);
    client.Start();
    Pump(controller, client);

    int notified = 0;
    auto subscription = client.Subscribe(Topic::GlobalChain, [&notified] { ++notified; });
    const auto& chain = client.State().globalChain;
    const auto* gate = chain.preChainGraph.FindNode("global_gate");
    const auto* doubler = chain.postChainGraph.FindNode("global_doubler");
    Expect(gate != nullptr && doubler != nullptr, "the global chain arrives with its gate and doubler");

    if (gate == nullptr || doubler == nullptr)
    {
        return;
    }

    const bool gateWas = gate->enabled;
    commands.SetGlobalChainToggle("gate.enabled", !gateWas);
    commands.SetGlobalChainParam("gate.threshold", -44.0);
    commands.SetGlobalChainToggle("doubler.enabled", true);
    commands.SetGlobalChainParam("doubler.delay", 12.0);
    commands.SetGlobalChainParam("output.gain", -3.0);
    Expect(notified == 5, "each edit tells the controls");
    Expect(gate->enabled == !gateWas && gate->params.at("threshold") == -44.0,
           "the gate's switch and threshold are mirrored");
    Expect(doubler->enabled && doubler->params.at("time") == 12.0, "the doubler's delay is its node's time");
    Expect(chain.outputGain == -3.0, "the output level");

    // What the engine now holds agrees with the mirror.
    client.Send("getGlobalChain");
    Pump(controller, client);
    const auto* engineGate = client.State().globalChain.preChainGraph.FindNode("global_gate");
    const auto* engineDoubler = client.State().globalChain.postChainGraph.FindNode("global_doubler");
    Expect(engineGate != nullptr && engineGate->enabled == !gateWas && engineGate->params.at("threshold") == -44.0,
           "the engine's gate matches");
    Expect(engineDoubler != nullptr && engineDoubler->enabled && engineDoubler->params.at("time") == 12.0,
           "the engine's doubler matches");
    Expect(client.State().globalChain.outputGain == -3.0, "the engine's output level matches");
}

// Library export goes to the engine (exportLibraryArchive), and its answer comes back as a
// notification; this host's save dialog is always cancelled.
void TestLibraryExportAnswer()
{
    LoopbackHost host(Sandbox("library-export"));
    PluginController controller(host);
    controller.Initialize();
    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);
    client.Start();
    Pump(controller, client);
    (void)client.TakeNotifications();

    commands.ExportLibraryArchive(true);
    Pump(controller, client);
    const auto notes = client.TakeNotifications();
    const bool failed = std::any_of(notes.begin(), notes.end(), [](const Notification& n) {
        return n.kind == Notification::Kind::Error && n.title == "Library export failed" && !n.detail.empty();
    });
    Expect(failed, "a cancelled or refused library export is told as a notification");
}

// An import, export or save the engine refuses. It sends an `error` and then resourceImportFailed
// in the same words: a request that waits on the answer is told and shows the failure itself, and
// one that nobody waits on is a single notification.
void TestFailedImportIsToldOnce()
{
    LoopbackHost host(Sandbox("failed-import"));
    PluginController controller(host);
    controller.Initialize();
    UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
    host.client = &client;
    UiCommands commands(client);
    client.Start();
    Pump(controller, client);
    (void)client.TakeNotifications();

    int resourceCalls = 0;
    const auto subscription = client.Subscribe(Topic::Resources, [&resourceCalls] { ++resourceCalls; });
    const auto requestId = client.GetAnalysis().ExportEffectAsIr("no-such-effect", nlohmann::json::object(), "IR");
    Pump(controller, client);
    const auto& imports = client.State().resourceImports;
    Expect(imports.count(requestId) == 1 &&
               imports.at(requestId).status == guitarfx::uiclient::ResourceImport::Status::Failed &&
               imports.at(requestId).detail == "This effect has no fixed response to save as an IR",
           "a refused export is marked failed, with the engine's reason");
    Expect(resourceCalls > 0, "and whoever waits on it is told");
    Expect(client.TakeNotifications().empty(), "who shows it, so no notification does as well");

    commands.SaveLocalLibraryResource("nam", "", "Lost", nlohmann::json::object(), "", -1, "", {});
    Pump(controller, client);
    const auto saved = client.TakeNotifications();
    Expect(saved.size() == 1 && saved[0].kind == Notification::Kind::Error &&
               saved[0].title == "Could not save to the library" && !saved[0].detail.empty(),
           "a failure nobody waits on is one notification, with the reason");

    client.Enqueue(R"({"type":"resourceImportFailed","message":"Import failed","detail":"Disk full"})");
    client.DrainPending();
    const auto alone = client.TakeNotifications();
    Expect(alone.size() == 1 && alone[0].title == "Import failed" && alone[0].detail == "Disk full",
           "also when no error came before it");

    client.Enqueue(R"({"type":"error","message":"Import failed","detail":"Another failure"})");
    client.Enqueue(R"({"type":"resourceImportFailed","requestId":"not-ours","message":"Import failed"})");
    client.DrainPending();
    Expect(client.TakeNotifications().size() == 2, "an error in other words is kept, and so is a request never made");
}

// The riff library and a capture, as the engine reports them (PluginControllerRiffs.cpp).
void TestRiffMessages()
{
    std::vector<nlohmann::json> sent;
    UiClient client([&sent](const std::string& json) { sent.push_back(nlohmann::json::parse(json)); });
    UiCommands commands(client);
    const auto deliver = [&client](const nlohmann::json& m) {
        client.Enqueue(m.dump());
        client.DrainPending();
    };
    const auto& riffs = client.State().riffs;

    deliver({{"type", "riffLibraryState"},
             {"library",
              {{"path", "C:/riffs"},
               {"riffs",
                {{{"id", "r1"},
                  {"title", "Chug"},
                  {"favorite", true},
                  {"tags", {"metal", "drop d"}},
                  {"preferredTakeId", "t2"},
                  {"takes",
                   {{{"id", "t1"},
                     {"bars", 2},
                     {"tempoBpm", 120.0},
                     {"timeSigNum", 4},
                     {"timeSigDen", 4},
                     {"durationSec", 4.0}},
                    {{"id", "t2"},
                     {"bars", 4},
                     {"tempoBpm", 120.0},
                     {"timeSigNum", 4},
                     {"timeSigDen", 4},
                     {"durationSec", 8.0}}}}},
                 {{"id", "r2"},
                  {"title", "Lead"},
                  {"used", true},
                  {"usedSongTitle", "Song"},
                  {"takes", nlohmann::json::array()}}}}}}});
    Expect(riffs.known && riffs.path == "C:/riffs" && riffs.riffs.size() == 2, "the riff library is read");
    const auto* chug = riffs.Find("r1");
    Expect(chug != nullptr && chug->PreferredTake() != nullptr && chug->PreferredTake()->id == "t2",
           "a riff plays its preferred take");
    Expect(chug != nullptr &&
               RiffTakeSummary(*chug->PreferredTake()) == "4 bars \xC2\xB7 120 BPM \xC2\xB7 4/4 \xC2\xB7 0:08",
           "a take in one line");
    Expect(chug != nullptr && RiffMeta(*chug) == "Tags: metal, drop d \xC2\xB7 Unused \xC2\xB7 Takes: 2",
           "a riff's tags, use and takes");
    Expect(riffs.Find("r2") != nullptr && riffs.Find("r2")->PreferredTake() == nullptr &&
               RiffMeta(*riffs.Find("r2")).find("Used (Song)") != std::string::npos,
           "a riff with no takes, used in a song");
    Expect(client.State().demo.riffClips.size() == 1 && client.State().demo.riffClips[0].takeId == "t2",
           "favourites are still demo clips");

    // The web's Storage and drop import.
    commands.SetRiffLibraryPath("D:/riffs");
    Expect(!sent.empty() && sent.back().value("type", "") == "setRiffLibraryPath" &&
               sent.back().value("path", "") == "D:/riffs",
           "the library's folder is set");
    commands.ImportRiffWav({'R', 'I', 'F', 'F'}, "take.wav", 400.0, 3, 4);
    Expect(!sent.empty() && sent.back().value("type", "") == "importRiffWav" &&
               sent.back().value("data", "") == "UklGRg==" && sent.back().value("fileName", "") == "take.wav" &&
               sent.back().value("tempoBpm", 0.0) == 300.0 && sent.back().value("timeSigNum", 0) == 3 &&
               !sent.back().contains("bars"),
           "an audio file is sent as base64, its bars left to the engine");
    commands.BrowseRiffImportFile(120.0, 4, 4);
    Expect(!sent.empty() && sent.back().value("type", "") == "browseRiffImportFile" &&
               sent.back().value("tempoBpm", 0.0) == 120.0,
           "or the host is asked for the file");

    // Armed with 64 bars, as the web UI arms, so the live waveform's scale matches.
    commands.ArmRiffCapture(120.0, 4, 4, 1, true);
    Expect(!sent.empty() && sent.back().value("type", "") == "armRiffCapture" && sent.back().value("bars", 0) == 64,
           "a capture is armed for 64 bars");

    deliver({{"type", "riffCaptureArmed"},
             {"takeId", "k1"},
             {"tempoBpm", 120.0},
             {"timeSigNum", 4},
             {"timeSigDen", 4},
             {"bars", 64}});
    Expect(riffs.capture.phase == RiffCapture::Phase::Armed &&
               RiffCaptureStatus(riffs.capture, 48000.0, "Play to start.") == "Play to start.",
           "armed");

    deliver({{"type", "riffCaptureStarted"},
             {"takeId", "k1"},
             {"bars", 64},
             {"tempoBpm", 120.0},
             {"timeSigNum", 4},
             {"timeSigDen", 4},
             {"countInBars", 0},
             {"barAlignOffsetSamples", 4800}});
    Expect(riffs.capture.phase == RiffCapture::Phase::Recording && riffs.capture.barAlignOffsetSamples == 4800,
           "recording from the first note");

    // A bar at 120 BPM in 4/4 is 96000 samples at 48 kHz; the buffer is 64 of them.
    deliver({{"type", "riffCaptureProgress"},
             {"capturedSamples", 614400},
             {"waveformPeaks", std::vector<double>(256, 0.25)}});
    Expect(riffs.capture.peaks.size() == 256 && std::abs(RiffCaptureFill(riffs.capture, 48000.0) - 0.1) < 1e-9,
           "the live trace stops a tenth of the way through the buffer");
    Expect(RiffCaptureStatus(riffs.capture, 48000.0, "") == "Recording \xC2\xB7 ~7 bars @ 120 BPM",
           "and says how many bars so far");

    deliver({{"type", "riffCaptureStopped"},
             {"takeId", "k1"},
             {"bars", 4},
             {"capturedSamples", 384000},
             {"sampleRate", 48000.0},
             {"hasAudio", true},
             {"waveformPeaks", std::vector<double>(256, 0.5)}});
    Expect(riffs.capture.phase == RiffCapture::Phase::Complete && riffs.capture.serial == 1 &&
               riffs.capture.barAlignOffsetSamples == 4800,
           "a captured take keeps where its first bar starts");
    Expect(RiffCaptureStatus(riffs.capture, 0.0, "") == "Recorded \xC2\xB7 8.0 s, 4 bars", "and says how long it is");

    // Auto Record: its state, a take it kept, and a footswitch save that leaves the waiting take be.
    deliver({{"type", "autoRecordState"},
             {"available", true},
             {"enabled", true},
             {"seconds", 120},
             {"filledSeconds", 84},
             {"performanceSeconds", 43},
             {"performanceBars", 21}});
    Expect(client.State().autoRecord.CanSaveBars() && client.State().autoRecord.performanceBars == 21,
           "and how many bars Keep and Continue would save");
    Expect(client.State().autoRecord.CanKeep() && FormatClock(client.State().autoRecord.filledSeconds) == "1:24",
           "Auto Record says how much it holds");
    const int savedBefore = riffs.savedSerial;
    const std::string waiting = riffs.capture.takeId;
    deliver({{"type", "riffSaved"}, {"riffId", "riff-auto"}, {"takeId", "take-auto"}, {"source", "autoRecord"}});
    Expect(riffs.savedSerial == savedBefore && riffs.capture.takeId == waiting &&
               riffs.capture.phase == RiffCapture::Phase::Complete,
           "the footswitch's save is not the waiting take's");

    deliver({{"type", "riffCaptureStopped"},
             {"takeId", "k1"},
             {"bars", 2},
             {"capturedSamples", 192000},
             {"sampleRate", 48000.0},
             {"hasAudio", true},
             {"source", "trim"},
             {"tempoBpm", 120.0},
             {"timeSigNum", 4},
             {"timeSigDen", 4}});
    Expect(riffs.capture.serial == 2 && riffs.capture.barAlignOffsetSamples == 0 && riffs.capture.source == "trim",
           "a cropped take starts where it was cut");

    deliver({{"type", "riffSaved"}, {"riffId", "r3"}, {"takeId", "k1"}, {"path", "C:/riffs/takes/r3/x.wav"}});
    Expect(riffs.capture.phase == RiffCapture::Phase::Idle && riffs.savedSerial == 1 && riffs.lastSavedRiffId == "r3",
           "saving ends the take");

    // A refused capture never starts: the dialog must not wait on it.
    deliver(
        {{"type", "riffCaptureArmed"}, {"takeId", "k2"}, {"tempoBpm", 100.0}, {"timeSigNum", 3}, {"timeSigDen", 4}});
    deliver({{"type", "error"}, {"message", "Riff Recording"}, {"detail", "No audio device"}});
    Expect(riffs.capture.phase == RiffCapture::Phase::Idle, "a refused capture is dropped");

    deliver({{"type", "previewStarted"}, {"id", "t2"}, {"title", "Chug"}});
    Expect(client.State().demo.previewId == "t2", "what is playing is known by its id");
    deliver({{"type", "previewStopped"}});
    Expect(client.State().demo.previewId.empty(), "and forgotten when it stops");
    Expect(SplitRiffList(" a, b ,,c ") == std::vector<std::string>{"a", "b", "c"}, "the save form's lists");
}

// The looper's state, layers and waveforms (LooperService*.cpp), and the feature switch the
// engine's looper follows.
void TestLooperMessages()
{
    std::vector<nlohmann::json> sent;
    UiClient client([&sent](const std::string& json) { sent.push_back(nlohmann::json::parse(json)); });
    const auto deliver = [&client](const nlohmann::json& m) {
        client.Enqueue(m.dump());
        client.DrainPending();
    };
    const auto setLoopers = [&sent] {
        return std::count_if(sent.begin(), sent.end(),
                             [](const nlohmann::json& m) { return m.value("type", "") == "setLooper"; });
    };
    const auto& looper = client.State().looper;
    client.MutableState().appSettings["features.recording.enabled"] = true;

    const nlohmann::json playing = {{"type", "looperState"},
                                    {"available", true},
                                    {"state", "playing"},
                                    {"playing", true},
                                    {"positionSec", 1.0},
                                    {"lengthSec", 4.0},
                                    {"bars", 4},
                                    {"barIndex", 2},
                                    {"layerCount", 2},
                                    {"settings", {{"enabled", false}, {"length", "bars"}, {"bars", 4}}}};
    deliver(playing);
    Expect(looper.known && looper.state == "playing" && looper.settings.length == "bars", "the looper's state is read");
    Expect(setLoopers() == 1, "the engine's looper is turned on to follow the switch");
    deliver(playing);
    Expect(setLoopers() == 1, "once, until the engine agrees");
    Expect(LooperMainButtonLabel(looper.state) == "Dub" && LooperStatusLabel(looper.state) == "Playing",
           "the state button overdubs next");
    Expect(LooperBarText(looper) == "bar 2 of 4 \xC2\xB7 2 layers", "the bar readout");
    Expect(LooperTimeText(looper, 1.0) == "0:01.0 / 0:04.0", "the time readout");
    Expect(std::abs(LooperPositionNow(looper, looper.positionAt + 3.5) - 0.5) < 1e-9,
           "the playhead runs on and wraps by itself");

    deliver({{"type", "looperLayers"},
             {"layers",
              {{{"id", "L2"}, {"title", "Layer 2"}, {"order", 2}, {"muted", true}, {"level", 1.0}},
               {{"id", "L1"},
                {"title", "Layer 1"},
                {"order", 1},
                {"level", 0.5},
                {"tone", {{"presetName", "Clean"}}},
                {"retone", {{"progress", 0.25}}}}}}});
    Expect(looper.layers.size() == 2 && looper.layers[1].presetName == "Clean" &&
               looper.layers[1].retoneProgress == 0.25,
           "the layers are read");
    deliver({{"type", "looperWaveforms"},
             {"layers",
              {{"L1", {{"peaksL", std::vector<double>(256, 0.8)}, {"peaksR", std::vector<double>(256, 0.2)}}},
               {"L2", {{"peaksL", std::vector<double>(256, 1.0)}, {"peaksR", std::vector<double>(256, 1.0)}}}}}});
    const auto mix = LooperMixPeaks(looper);
    Expect(mix.size() == 256 && std::abs(mix[0] - 0.4f) < 1e-6f,
           "the waveform sums the audible layers (the muted one left out) at their level");
    deliver({{"type", "looperLayers"}, {"layers", {{{"id", "L1"}, {"order", 1}, {"level", 0.5}}}}});
    Expect(looper.layers.size() == 1 && looper.layers[0].peaksL.size() == 256,
           "a layer keeps its peaks when the list changes");

    auto withNotice = playing;
    withNotice["settings"]["enabled"] = true;
    withNotice["notice"] = "tooShort";
    (void)client.TakeNotifications();
    deliver(withNotice);
    const auto notes = client.TakeNotifications();
    Expect(notes.size() == 1 && notes[0].title == "Too short to loop.", "a notice is shown once, in words");

    auto adding = playing;
    adding["settings"]["enabled"] = true;
    adding["addingRiffs"] = {{{"takeId", "t1"}, {"progress", 0.45}}, {{"takeId", "t2"}, {"progress", 0.0}}};
    adding["notice"] = "projectExported";
    deliver(adding);
    Expect(LooperStatusText(looper) == "Adding riff 45%", "a riff being added says how far it has come");
    const auto exported = client.TakeNotifications();
    Expect(exported.size() == 1 && exported[0].kind == Notification::Kind::Info &&
               exported[0].title == "Loop saved as a WAV file.",
           "an export that worked is not an error");
    adding["state"] = "overdubbing";
    adding.erase("notice");
    deliver(adding);
    Expect(LooperStatusText(looper) == "Overdubbing", "a take in progress comes first");
    guitarfx::uiclient::UiCommands(client).ExportLooperProject("mix", 4);
    Expect(sent.back() == nlohmann::json({{"type", "exportLooperProject"}, {"as", "mix"}, {"repeats", 4}}),
           "the loop's export");

    client.MutableState().appSettings["features.recording.enabled"] = false;
    client.SyncLooperEnabled();
    Expect(setLoopers() == 2 && sent.back().value("enabled", true) == false,
           "switching the feature off turns the engine's looper off");
}

int main()
{
    TestClientMirrorsTheEngine();
    TestSetlistMarkWhenOpened();
    TestSecondSceneShowsItsOwnChain();
    TestFactoryPackEffectPresetsApplyInTheEngine();
    TestGraphicEqFactoryProfilesApplyExactly();
    TestFactoryPresetParameterOrder();
    TestTelemetryDecoding();
    TestChainLayoutWalksParallelLanes();
    TestChainLayoutWalksNestedSplits();
    TestChainDropRules();
    TestFeatureFlagsAndFxMarks();
    TestCompositeEditMode();
    TestCompositePresetSearch();
    TestPresetDetailsAlone();
    TestResourceBrowserSlotHints();
    TestFolderFileRows();
    TestResourceIndex();
    TestAnalysis();
    TestAnalysisPresentation();
    TestSignalFlow();
    TestDspDiagnostics();
    TestMetronomeMeters();
    TestUpdateCheckVersions();
    TestVisualizerBackgroundSettings();
    TestInputModeChoices();
    TestLibraryManager();
    TestGlobalChainEditsMirror();
    TestLibraryExportAnswer();
    TestFailedImportIsToldOnce();
    TestRiffMessages();
    TestLooperMessages();
    TestIrAlignmentResponse();
    TestAutomation();
    TestInputLevelling();
    TestNodeArchitectureBadge();
    TestExposedResourceSlots();
    TestBlendMix();
    TestPresetBrowse();
    TestParamFormatting();
    TestParamVisibility();
    TestEqBands();
    TestChainEditCommands();
    TestInstruments();
    TestEffectPresentationTable();
    TestLayoutDecisions();
    TestToneSharing();
    TestChainHistory();
    TestTone3000AndHttp();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "UiClientTests passed" << std::endl;
    return 0;
}
