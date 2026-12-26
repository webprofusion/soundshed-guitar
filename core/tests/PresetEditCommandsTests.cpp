/**
 * PresetEditCommandsTests.cpp - The engine-owned preset edits give the result the web UI's
 * own edits gave.
 *
 * Soundshed Guitar's web UI used to edit its copy of a preset and send it back whole; both
 * UIs now ask the engine instead (controller/PluginControllerPresetEdits.cpp). These run each
 * command against a headless controller and check the preset, document or setting it leaves
 * behind against what the old path, or the web UI's rules (core/ui/ts/presetScenes.ts,
 * presets/favorites.ts), produce: docs/plans/native-ui.md, rule C3.
 */

#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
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
#include "automation/AutomationTypes.h"
#include "presets/PresetStorage.h"

namespace fs = std::filesystem;
using guitarfx::GraphEdge;
using guitarfx::GraphNode;
using guitarfx::Preset;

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
        return standalone;
    }

    std::vector<std::string> sent;
    bool standalone = true; // false: a DAW plugin, which restores the project's state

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

/// Whether a message of `type` was sent after the first `from` messages.
bool SentSince(const TestHost& host, std::size_t from, const std::string& type)
{
    for (std::size_t i = from; i < host.sent.size(); ++i)
    {
        auto parsed = nlohmann::json::parse(host.sent[i], nullptr, false);

        if (parsed.is_object() && parsed.value("type", std::string{}) == type)
        {
            return true;
        }
    }

    return false;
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

/// A fresh profile per test, so none sees another's store (and none collides with a
/// concurrent run of the same exe: the folder is keyed on when this run started).
fs::path Sandbox(const std::string& name)
{
    static const auto run = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count() % 100000000);
    const auto root = fs::temp_directory_path() / ("guitarfx-preset-edit-tests-" + run) / name;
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

GraphNode Node(const std::string& id, const std::string& type, bool enabled, double gain)
{
    GraphNode node;
    node.id = id;
    node.type = type;
    node.enabled = enabled;
    node.params["gain"] = gain;
    return node;
}

/// Two scenes: the second bypasses the gain node and changes its level.
Preset BuildTwoScenePreset(const std::string& id)
{
    Preset preset;
    preset.id = id;
    preset.name = "Two Scenes";
    preset.category = "Test";
    preset.version = 2;

    guitarfx::SignalGraph graph;
    graph.nodes = {Node("__input__", guitarfx::kNodeTypeInput, true, 0.0),
                   Node("gain_1", guitarfx::EffectGuids::kGain, true, 3.0),
                   Node("__output__", guitarfx::kNodeTypeOutput, true, 0.0)};
    graph.edges = {GraphEdge{"__input__", "gain_1", 0, 0, 1.0}, GraphEdge{"gain_1", "__output__", 0, 0, 1.0}};

    auto second = graph;
    second.nodes[1].enabled = false;
    second.nodes[1].params["gain"] = -6.0;

    preset.graph = graph;
    preset.scenes = {{"scene-1", "Clean", graph}, {"scene-2", "Lead", second}};
    return preset;
}

nlohmann::json PresetJson(const Preset& preset)
{
    return nlohmann::json::parse(guitarfx::PresetStorage::SerializeToJson(preset));
}

void LoadBody(guitarfx::PluginController& controller, const Preset& preset, const std::string& sceneId = {})
{
    nlohmann::json payload = {{"preset", PresetJson(preset)}, {"presetId", preset.id}};

    if (!sceneId.empty())
    {
        payload["sceneId"] = sceneId;
    }

    Send(controller, "loadPreset", payload);
}

/// Saves a preset into the user store under its own id, as the web UI's save does.
void Store(guitarfx::PluginController& controller, const Preset& preset)
{
    Send(controller, "savePreset",
         {{"saveMode", "overwrite"},
          {"presetId", preset.id},
          {"name", preset.name},
          {"category", preset.category},
          {"preset", PresetJson(preset)}});
}

nlohmann::json Scenes(const guitarfx::PluginController& controller)
{
    return PresetJson(*controller.GetActivePreset())["scenes"];
}

/// OnIdle re-checks the unsaved-changes flag at most every 0.4 s.
void SettleDirty(guitarfx::PluginController& controller)
{
    std::this_thread::sleep_for(std::chrono::milliseconds(450));
    controller.OnIdle();
}

/// A custom automation slot driving the address from the given CC number on any channel.
void MapCc(guitarfx::PluginController& controller, const std::string& slotId, const std::string& address, int cc)
{
    guitarfx::MidiControlMap map;
    map.eventType = guitarfx::MidiControlMap::EventType::CC;
    map.channel = -1;
    map.controller = cc;
    (void)controller.GetAutomationSlots().SetCustomSlot(slotId, slotId, address, std::nullopt, map, std::nullopt);
}

/// A CC, handed over the way the plugin's processBlock does.
void SendCc(guitarfx::PluginController& controller, int cc, int value)
{
    controller.EnqueueMidi(
        guitarfx::MidiEvent{0xB0, static_cast<std::uint8_t>(cc), static_cast<std::uint8_t>(value), 0});
    controller.ProcessQueuedMidi();
}

void TestSelectSceneMatchesLoadWithSceneId()
{
    const auto preset = BuildTwoScenePreset("p-scenes");

    TestHost webHost(Sandbox("select-web"));
    guitarfx::PluginController web(webHost);
    web.Initialize();
    LoadBody(web, preset, "scene-2");

    TestHost nanoHost(Sandbox("select-nano"));
    guitarfx::PluginController nano(nanoHost);
    nano.Initialize();
    LoadBody(nano, preset);
    Send(nano, "selectScene", {{"sceneId", "scene-2"}});

    Expect(PresetJson(*web.GetActivePreset()) == PresetJson(*nano.GetActivePreset()),
           "selectScene leaves the working copy a load with sceneId leaves");
    const auto loaded = Latest(nanoHost, "presetLoaded");
    Expect(loaded && loaded->value("sceneId", std::string{}) == "scene-2", "selectScene reports the scene it chose");
    Expect(!nano.GetActivePreset()->graph.nodes[1].enabled, "the active graph is scene 2's");
}

void TestAddRenameRemoveSceneFollowWebRules()
{
    TestHost host(Sandbox("scene-edits"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    auto preset = BuildTwoScenePreset("p-edit");
    preset.scenes[1].id = "scene-3"; // a gap: the next free id is scene-4, not scene-3
    LoadBody(controller, preset, "scene-3");

    Send(controller, "addScene");
    auto scenes = Scenes(controller);
    Expect(scenes.size() == 3, "addScene appends a scene");
    Expect(scenes[2]["id"] == "scene-4", "a new scene takes the next free scene-N id");
    Expect(scenes[2]["title"] == "Scene 3", "a new scene is titled by its position");
    Expect(scenes[2]["graph"] == scenes[1]["graph"], "a new scene copies the scene that was playing");
    Expect(Latest(host, "presetLoaded")->value("sceneId", std::string{}) == "scene-4", "the new scene is selected");

    Send(controller, "renameScene", {{"sceneId", "scene-4"}, {"title", "  Solo  "}});
    Expect(Scenes(controller)[2]["title"] == "Solo", "renameScene trims the title");
    Send(controller, "renameScene", {{"sceneId", "scene-4"}, {"title", "   "}});
    Expect(Scenes(controller)[2]["title"] == "Scene", "an empty title becomes \"Scene\"");

    Send(controller, "removeScene", {{"sceneId", "scene-4"}});
    scenes = Scenes(controller);
    Expect(scenes.size() == 2, "removeScene removes the scene");
    Expect(Latest(host, "presetLoaded")->value("sceneId", std::string{}) == "scene-3",
           "removing the playing last scene selects the new last scene");

    Send(controller, "removeScene", {{"sceneId", "scene-1"}});
    Send(controller, "removeScene", {{"sceneId", "scene-3"}});
    Expect(Scenes(controller).size() == 1, "the last scene is never removed");
    Expect(Latest(host, "error").has_value(), "removing the last scene is refused with an error");
}

void TestMoveSceneReordersWithoutSwitching()
{
    TestHost host(Sandbox("scene-move"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    LoadBody(controller, BuildTwoScenePreset("p-move"), "scene-2");
    Send(controller, "addScene"); // scene-3, a copy of scene-2, now playing
    Send(controller, "selectScene", {{"sceneId", "scene-1"}});

    Send(controller, "moveScene", {{"sceneId", "scene-3"}, {"toIndex", 0}});
    auto scenes = Scenes(controller);
    Expect(scenes.size() == 3 && scenes[0]["id"] == "scene-3" && scenes[1]["id"] == "scene-1" &&
               scenes[2]["id"] == "scene-2",
           "moveScene puts the scene at the index asked for");
    Expect(Latest(host, "presetLoaded")->value("sceneId", std::string{}) == "scene-1",
           "the scene playing stays selected after a move");
    Expect(controller.GetActivePreset()->graph.nodes[1].enabled, "and stays the active graph");

    Send(controller, "moveScene", {{"sceneId", "scene-3"}, {"toIndex", 99}});
    scenes = Scenes(controller);
    Expect(scenes[2]["id"] == "scene-3", "an index past the end moves the scene to the end");

    Send(controller, "moveScene", {{"sceneId", "scene-9"}, {"toIndex", 0}});
    Send(controller, "moveScene", {{"sceneId", "scene-1"}});
    Expect(Scenes(controller) == scenes, "an unknown scene or a missing index changes nothing");
}

void TestRenameNodeNamesItInEveryScene()
{
    TestHost host(Sandbox("node-rename"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    LoadBody(controller, BuildTwoScenePreset("p-rename"), "scene-2");

    Send(controller, "renameSignalPathNode", {{"nodeId", "gain_1"}, {"title", "  Lead Boost  "}});
    auto scenes = Scenes(controller);
    Expect(scenes[0]["graph"]["nodes"][1].value("title", std::string{}) == "Lead Boost",
           "renameSignalPathNode names the node in a scene that is not playing");
    Expect(scenes[1]["graph"]["nodes"][1].value("title", std::string{}) == "Lead Boost",
           "and in the scene that is, trimmed");
    Expect(controller.GetActivePreset()->graph.nodes[1].title == "Lead Boost", "the working graph carries it too");
    Expect(controller.GetActivePreset()->graph.nodes[1].params.at("gain") == -6.0,
           "a rename leaves the scene's parameters alone");

    const auto reloaded =
        guitarfx::PresetStorage::DeserializeFromJson(PresetJson(*controller.GetActivePreset()).dump());
    Expect(reloaded && reloaded->graph.nodes[1].title == "Lead Boost", "the title survives a save and load");

    Send(controller, "renameSignalPathNode", {{"nodeId", "gain_1"}, {"title", std::string(200, 'x')}});
    Expect(controller.GetActivePreset()->graph.nodes[1].title.size() == 128, "a long title is capped");

    Send(controller, "renameSignalPathNode", {{"nodeId", "gain_1"}, {"title", "   "}});
    scenes = Scenes(controller);
    Expect(!scenes[0]["graph"]["nodes"][1].contains("title") && !scenes[1]["graph"]["nodes"][1].contains("title"),
           "an empty title gives the node back its automatic name in every scene");

    Send(controller, "renameSignalPathNode", {{"nodeId", "missing"}, {"title", "Nobody"}});
    Expect(controller.GetActivePreset()->graph.nodes[1].title.empty(), "an unknown node renames nothing");
}

void TestLoadByIdMatchesLoadWithBody()
{
    TestHost host(Sandbox("load-by-id"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    const auto stored = BuildTwoScenePreset("p-stored");
    Store(controller, stored);
    LoadBody(controller, BuildTwoScenePreset("p-other"));

    LoadBody(controller, stored);
    const auto viaBody = PresetJson(*controller.GetActivePreset());
    LoadBody(controller, BuildTwoScenePreset("p-other"));
    Send(controller, "loadPreset", {{"presetId", "p-stored"}});
    Expect(controller.GetActivePreset()->id == "p-stored", "loadPreset {presetId} loads the stored preset");
    Expect(PresetJson(*controller.GetActivePreset()) == viaBody,
           "a load by id gives the working copy a load with its body gives");

    Send(controller, "loadPreset", {{"presetId", "p-missing"}});
    Expect(controller.GetActivePreset()->id == "p-stored", "an unknown id leaves the preset alone");
    Expect(Latest(host, "error").has_value(), "an unknown id is reported");
}

void TestDirtyFlagFollowsTheWorkingCopy()
{
    TestHost host(Sandbox("dirty"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    Store(controller, BuildTwoScenePreset("p-dirty"));
    Send(controller, "loadPreset", {{"presetId", "p-dirty"}});
    SettleDirty(controller);
    Expect(!Latest(host, "presetLoaded")->value("activePresetDirty", true), "a loaded preset opens clean");

    Send(controller, "selectScene", {{"sceneId", "scene-2"}});
    SettleDirty(controller);
    auto dirty = Latest(host, "presetDirtyChanged");
    Expect(!dirty || !dirty->value("dirty", true), "switching scenes is not an edit");

    Send(controller, "updateSignalPathNodeParam", {{"nodeId", "gain_1"}, {"paramKey", "gain"}, {"value", 1.5}});
    SettleDirty(controller);
    dirty = Latest(host, "presetDirtyChanged");
    Expect(dirty && dirty->value("dirty", false), "a parameter change makes the preset dirty");

    Send(controller, "updateSignalPathNodeParam", {{"nodeId", "gain_1"}, {"paramKey", "gain"}, {"value", -6.0}});
    SettleDirty(controller);
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "putting it back makes it clean again");

    Send(controller, "updateSignalPathNodeBypass", {{"nodeId", "gain_1"}, {"bypassed", false}});
    SettleDirty(controller);
    Expect(Latest(host, "presetDirtyChanged")->value("dirty", false), "a bypass change makes it dirty");

    Send(controller, "savePreset", {{"saveMode", "overwrite"}, {"presetId", "p-dirty"}, {"name", "Two Scenes"}});
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "saving makes it clean");
}

/// A DAW project reopening into an instance that already loaded the same preset from the
/// library (the profile's last preset). The project's copy carries the model's source, which
/// saving a project stamps and the library copy lacks: that is no edit, so it opens clean.
void TestRestoredProjectOpensClean()
{
    const auto root = Sandbox("restore-dirty");
    auto preset = BuildTwoScenePreset("p-restore");
    guitarfx::ResourceRef model;
    model.resourceType = "nam";
    model.resourceId = "model-1";

    for (auto* graph : {&preset.graph, &preset.scenes[0].graph, &preset.scenes[1].graph})
    {
        graph->nodes[1].resources = {model};
    }

    nlohmann::json saved;

    {
        TestHost host(root);
        host.standalone = false;
        guitarfx::PluginController controller(host);
        controller.Initialize();
        Send(controller, "uiReady");
        Store(controller, preset);
        Send(controller, "loadPreset", {{"presetId", "p-restore"}});
        SettleDirty(controller);
        saved = nlohmann::json::parse(controller.SerializeState());
    }

    const nlohmann::json source = {{"name", "Model One"}, {"category", "amp"}};
    std::vector<nlohmann::json*> copies{&saved["preset"]}; // and the mixer slot's, when kept

    if (auto& data = saved["mixer"]["presetData"]; data.is_object() && data.contains("p-restore"))
    {
        copies.push_back(&data["p-restore"]);
    }

    for (auto* copy : copies)
    {
        for (auto& scene : (*copy)["scenes"])
        {
            scene["graph"]["nodes"][1]["resources"][0]["source"] = source;
        }
    }

    TestHost host(root);
    host.standalone = false;
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");
    Send(controller, "loadPreset", {{"presetId", "p-restore"}});
    SettleDirty(controller);
    Expect(controller.DeserializeState(saved.dump()), "the project restores");
    SettleDirty(controller);
    SettleDirty(controller);
    Expect(Scenes(controller)[0]["graph"]["nodes"][1]["resources"][0].contains("source"),
           "the project's copy, source and all, is the one playing");
    const auto dirty = Latest(host, "presetDirtyChanged");
    Expect(!dirty || !dirty->value("dirty", true), "a project with an unedited preset reopens clean");
}

void TestAutomationIsNotAnEdit()
{
    TestHost host(Sandbox("automation-dirty"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    Store(controller, BuildTwoScenePreset("p-auto"));
    Send(controller, "loadPreset", {{"presetId", "p-auto"}});
    SettleDirty(controller);
    Expect(!Latest(host, "presetLoaded")->value("activePresetDirty", true), "a loaded preset opens clean");

    // An expression pedal on the gain node's level and a footswitch bypassing it. OnIdle folds
    // what they moved into the working copy before it re-checks the flag.
    MapCc(controller, "custom.gain", "node.gain.gainDb", 20);
    MapCc(controller, "custom.gainBypass", "node.gain.bypassed", 21);
    const auto gainNode = [&controller]() { return controller.GetActivePreset()->graph.FindNode("gain_1"); };
    const auto gainDb = [&gainNode]() {
        const auto& params = gainNode()->params;
        const auto it = params.find("gainDb");
        return it == params.end() ? -999.0 : it->second;
    };

    SendCc(controller, 20, 127);
    SettleDirty(controller);
    Expect(gainDb() == 24.0, "the pedal reached the working copy");
    const auto dirty = Latest(host, "presetDirtyChanged");
    Expect(!dirty || !dirty->value("dirty", true), "a pedal move is not an edit");

    // A knob turned by hand is an edit, and the pedal moving the same knob afterwards neither
    // clears nor renews it.
    Send(controller, "updateSignalPathNodeParam", {{"nodeId", "gain_1"}, {"paramKey", "gainDb"}, {"value", 1.5}});
    SettleDirty(controller);
    Expect(Latest(host, "presetDirtyChanged")->value("dirty", false), "a knob turned by hand is an edit");

    SendCc(controller, 20, 0);
    SettleDirty(controller);
    Expect(gainDb() == -24.0, "the pedal moved the edited knob");
    Expect(Latest(host, "presetDirtyChanged")->value("dirty", false), "but does not clear the edit");

    Send(controller, "savePreset", {{"saveMode", "overwrite"}, {"presetId", "p-auto"}, {"name", "Two Scenes"}});
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "saving makes it clean");

    SendCc(controller, 20, 127);
    SettleDirty(controller);
    Expect(gainDb() == 24.0, "the pedal still reaches the saved preset's working copy");
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "and leaves it clean");

    // Nor is a footswitch bypass. Last, since automation drives the first enabled node of a type,
    // so the pedal would no longer reach the bypassed one.
    SendCc(controller, 21, 127);
    SettleDirty(controller);
    Expect(!gainNode()->enabled, "the footswitch reached the working copy");
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "a footswitch bypass is not an edit either");
}

void TestFavoriteAndRatingPatches()
{
    TestHost host(Sandbox("marks"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "setPresetFavorite", {{"presetId", "p1"}, {"favorite", true}});
    Send(controller, "setPresetFavorite", {{"presetId", "p2"}, {"favorite", true}});
    Send(controller, "setPresetFavorite", {{"presetId", "p1"}, {"favorite", true}});
    Send(controller, "setPresetFavorite", {{"presetId", "p1"}, {"favorite", false}});
    Expect(Latest(host, "presetFavorites")->at("favorites") == nlohmann::json::array({"p2"}),
           "setPresetFavorite adds and removes one id, once");

    Send(controller, "getPresetFavorites");
    Expect(Latest(host, "presetFavorites")->at("favorites") == nlohmann::json::array({"p2"}),
           "the favourites document holds what the patches left");

    Send(controller, "setPresetRating", {{"presetId", "p1"}, {"rating", 4}});
    Send(controller, "setPresetRating", {{"presetId", "p2"}, {"rating", 9}});
    Send(controller, "setPresetRating", {{"presetId", "p1"}, {"rating", 0}});
    Expect(Latest(host, "presetRatings")->at("ratings") == nlohmann::json({{"p2", 5}}),
           "setPresetRating sets, clamps to 5, and clears at 0");
}

// The folder commands edit the stored tree as the web UI's folderControls.ts did, and answer
// with presetFolders.
void TestPresetFolderCommands()
{
    TestHost host(Sandbox("folders"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    const auto folders = [&host] { return Latest(host, "presetFolders")->at("folders"); };
    const auto active = [&host] { return Latest(host, "presetFolders")->value("activeFolderId", std::string()); };

    Send(controller, "createPresetFolder", {{"name", "  Live  "}});
    const auto live = folders().at(0).at("id").get<std::string>();
    Expect(folders().size() == 1 && folders().at(0).at("name") == "Live" && active() == live,
           "a new folder is trimmed, stored, and becomes the folder shown");
    Send(controller, "createPresetFolder", {{"name", "Leads"}, {"parentId", live}});
    const auto leads = folders().at(0).at("children").at(0).at("id").get<std::string>();
    Send(controller, "createPresetFolder", {{"name", ""}});
    Expect(folders().size() == 1, "a folder needs a name");

    Send(controller, "renamePresetFolder", {{"folderId", leads}, {"name", "Solos"}});
    Expect(folders().at(0).at("children").at(0).at("name") == "Solos", "a nested folder is renamed");

    Send(controller, "movePresetToFolder", {{"presetId", "p1"}, {"folderId", live}});
    Send(controller, "movePresetToFolder", {{"presetId", "p1"}, {"folderId", leads}});
    Expect(folders().at(0).at("presetIds").empty() &&
               folders().at(0).at("children").at(0).at("presetIds") == nlohmann::json::array({"p1"}),
           "a preset is in one folder at most");

    Send(controller, "movePresetFolder", {{"folderId", live}, {"parentId", leads}});
    Expect(folders().size() == 1 && folders().at(0).at("id") == live, "a folder cannot go inside its own child");
    Send(controller, "movePresetFolder", {{"folderId", leads}, {"parentId", ""}});
    Expect(folders().size() == 2 && folders().at(0).at("children").empty(), "moved to the top level");

    Send(controller, "deletePreset", {{"presetId", "p1"}});
    Send(controller, "selectPresetFolder", {{"folderId", leads}});
    Expect(active() == leads, "selectPresetFolder sets the folder shown");

    Send(controller, "deletePresetFolder", {{"folderId", leads}});
    Expect(folders().size() == 1 && active() == "__all__", "a deleted folder goes, and the list goes back to All");

    Send(controller, "getPresetFolders");
    Expect(folders().size() == 1 && folders().at(0).at("name") == "Live", "the stored tree holds the edits");
}

// A save can set the preset's tags and file it in a folder, as the details dialog asks.
void TestSaveSetsTagsAndFolder()
{
    TestHost host(Sandbox("save-details"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "createPresetFolder", {{"name", "Live"}});
    const auto live = Latest(host, "presetFolders")->at("folders").at(0).at("id").get<std::string>();
    Send(controller, "savePreset",
         {{"saveMode", "save-as"},
          {"name", "Tagged"},
          {"category", "User"},
          {"tags", {"live", "rhythm"}},
          {"folderId", live},
          {"designedPeakInputDbfs", -12.5}});
    const auto saved = Latest(host, "presetSaved");
    Expect(saved && saved->at("preset").at("tags") == nlohmann::json::array({"live", "rhythm"}),
           "the save sets the tags");
    Expect(saved && saved->at("preset").value("designedPeakInputDbfs", 0.0) == -12.5,
           "and the input peak it was designed at (the save dialog's Apply Current)");
    const auto id = saved->at("preset").at("id").get<std::string>();
    Expect(Latest(host, "presetFolders")->at("folders").at(0).at("presetIds") == nlohmann::json::array({id}),
           "and files the preset in the folder named");
    Send(controller, "getPresetList");
    const auto reply = Latest(host, "presetList");
    const auto list = reply ? reply->value("presets", nlohmann::json::array()) : nlohmann::json::array();
    const auto it = std::find_if(list.begin(), list.end(),
                                 [&id](const nlohmann::json& p) { return p.value("id", std::string()) == id; });
    Expect(it != list.end() && it->value("tags", nlohmann::json()) == nlohmann::json::array({"live", "rhythm"}),
           "the preset list carries the tags");
}

// Edit details changes the name, description, tags and folder. A sound being edited is not saved with
// them, and still counts as changed.
void TestDetailsLeaveTheSoundAlone()
{
    TestHost host(Sandbox("edit-details"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    Send(controller, "createPresetFolder", {{"name", "Live"}});
    const auto live = Latest(host, "presetFolders")->at("folders").at(0).at("id").get<std::string>();
    Store(controller, BuildTwoScenePreset("user-details"));
    Send(controller, "loadPreset", {{"presetId", "user-details"}});
    const auto stored = [&] {
        Send(controller, "getPresetById", {{"presetId", "user-details"}});
        return Latest(host, "presetData").value_or(nlohmann::json::object()).value("preset", nlohmann::json::object());
    };
    const auto scenesBefore = stored().value("scenes", nlohmann::json());

    Send(controller, "updateSignalPathNodeParam", {{"nodeId", "gain_1"}, {"paramKey", "gain"}, {"value", 1.5}});
    SettleDirty(controller);
    Send(controller, "updatePresetDetails",
         {{"presetId", "user-details"},
          {"name", "New name"},
          {"description", "Bright"},
          {"tags", {"live"}},
          {"folderId", live}});

    const auto after = stored();
    Expect(after.value("name", "") == "New name" && after.value("description", "") == "Bright" &&
               after.value("tags", nlohmann::json()) == nlohmann::json::array({"live"}),
           "the stored preset has the new details");
    Expect(!scenesBefore.is_null() && after.value("scenes", nlohmann::json()) == scenesBefore,
           "and the sound it had, without the change being edited");
    Expect(Latest(host, "presetDetailsUpdated")->value("name", "") == "New name", "the UI is told");
    SettleDirty(controller);
    Expect(Latest(host, "presetDirtyChanged")->value("dirty", false), "the change being edited is still unsaved");
    Expect(controller.GetActivePreset()->name == "New name", "and the preset being edited has the new name");

    Send(controller, "updateSignalPathNodeParam", {{"nodeId", "gain_1"}, {"paramKey", "gain"}, {"value", 3.0}});
    SettleDirty(controller);
    Expect(!Latest(host, "presetDirtyChanged")->value("dirty", true), "undoing it leaves nothing to save");
    Expect(Latest(host, "presetFolders")->at("folders").at(0).at("presetIds") ==
               nlohmann::json::array({"user-details"}),
           "and it is filed in the folder named");

    Send(controller, "updatePresetDetails", {{"presetId", "user-details"}, {"name", ""}});
    Expect(stored().value("name", "") == "New name", "a preset keeps its name when none is given");
    Send(controller, "updatePresetDetails", {{"presetId", "not-there"}, {"name", "X"}});
    Expect(stored().value("name", "") == "New name", "and an unknown preset changes nothing");
}

// The list and a save say what is in a preset, by name, so that a search can look there.
void TestListNamesWhatAPresetPlays()
{
    TestHost host(Sandbox("list-contents"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    auto preset = BuildTwoScenePreset("user-rig");
    guitarfx::GraphNode amp;
    amp.id = "amp";
    amp.type = guitarfx::EffectGuids::kAmpNam;
    amp.resources = {{"nam", "not-in-the-library"}};
    amp.resources[0].source = {{"name", "Marshall JCM 800"}};
    preset.scenes[1].graph.nodes.push_back(amp);
    Store(controller, preset);

    const auto has = [](const nlohmann::json& contents, const char* name) {
        return std::find(contents.begin(), contents.end(), name) != contents.end();
    };
    Send(controller, "getPresetList");
    const auto list = Latest(host, "presetList");
    bool listed = false;

    for (const auto& entry : list->at("presets"))
    {
        const auto contents = entry.value("contents", nlohmann::json::array());
        listed = listed || (entry.value("id", "") == "user-rig" && has(contents, "Marshall JCM 800") &&
                            has(contents, "Neural Amp (NAM)"));
    }

    Expect(listed, "the list names a preset's effects and models, in any scene");

    Send(controller, "loadPreset", {{"presetId", "user-rig"}});
    Send(controller, "savePreset", {{"saveMode", "save-as"}, {"name", "Copy"}, {"category", "User"}});
    const auto saved = Latest(host, "presetSaved");
    Expect(saved && has(saved->value("contents", nlohmann::json::array()), "Marshall JCM 800"), "and so does a save");
}

// The setlist commands keep the web UI's rules (presets/setlists.ts) and answer with setlists
// and setlistCursorChanged.
void TestSetlistCommands()
{
    TestHost host(Sandbox("setlist-edits"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    const auto lists = [&host] { return Latest(host, "setlists")->at("setlists"); };
    const auto activeId = [&host] { return Latest(host, "setlists")->value("activeSetlistId", std::string()); };
    const auto cursor = [&host] { return Latest(host, "setlistCursorChanged")->value("cursorIndex", -1); };
    const auto slots = [&] { return lists().at(lists().size() - 1).at("slots"); };

    // A profile with no setlists starts with Bank 1, active.
    Send(controller, "getSetlists", nlohmann::json::object());
    Expect(lists().size() == 1 && lists().at(0).at("name") == "Setlist 1" && lists().at(0).at("bank") == 1 &&
               activeId() == lists().at(0).at("id").get<std::string>(),
           "a new profile starts with Bank 1");
    Send(controller, "deleteSetlist", {{"setlistId", activeId()}});
    Expect(lists().empty() && activeId().empty(), "the first bank can be deleted");

    Send(controller, "createSetlist", {{"name", "Gig"}, {"bank", 2}});
    const auto gig = lists().at(0).at("id").get<std::string>();
    Expect(lists().size() == 1 && activeId() == gig && lists().at(0).at("bank") == 2,
           "a new setlist is stored and active");
    Send(controller, "createSetlist", {{"name", "Other"}, {"bank", 2}});
    Expect(lists().size() == 1, "a bank number belongs to one setlist");
    Send(controller, "updateSetlist", {{"name", "Gig night"}, {"bank", nullptr}});
    Expect(lists().at(0).at("name") == "Gig night" && lists().at(0).at("bank").is_null(),
           "the active setlist is renamed, its bank cleared");

    for (const auto* id : {"a", "b", "c"})
    {
        Send(controller, "addSetlistSlot", {{"presetId", id}});
    }

    Send(controller, "setSetlistSlot", {{"index", 5}, {"presetId", "pad"}});
    Expect(slots().size() == 6 && slots().at(4).at("presetId") == "" && slots().at(5).at("presetId") == "pad",
           "a pad past the end pads with empty slots");
    Send(controller, "setSetlistSlot", {{"index", 5}, {"presetId", ""}});
    Expect(slots().at(5).at("presetId") == "", "an empty id clears a slot");

    Send(controller, "setSetlistCursor", {{"cursorIndex", 1}});
    Send(controller, "moveSetlistSlot", {{"fromIndex", 0}, {"toIndex", 2}});
    Expect(slots().at(0).at("presetId") == "b" && slots().at(2).at("presetId") == "a" && cursor() == 0,
           "a move keeps the cursor on the slot it was on");
    Send(controller, "removeSetlistSlot", {{"index", 0}});
    Expect(slots().at(0).at("presetId") == "c" && cursor() == 0,
           "removing the slot under the cursor keeps it in range");

    Send(controller, "createSetlist", {{"name", "Rehearsal"}});
    const auto rehearsal = activeId();
    Send(controller, "deleteSetlist", {{"setlistId", rehearsal}});
    Expect(lists().size() == 1 && activeId() == gig, "deleting the active setlist makes the one before active");
}

void TestRecentsKeepTheWebUiRules()
{
    TestHost host(Sandbox("recents"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    for (const auto* id : {"r1", "r2", "r3"})
    {
        Store(controller, BuildTwoScenePreset(id));
    }

    for (const auto* id : {"r1", "r2", "r1", "r3"})
    {
        Send(controller, "loadPreset", {{"presetId", id}});
    }

    Send(controller, "getPresetRecents");
    Expect(Latest(host, "presetRecents")->at("presetIds") == nlohmann::json::array({"r3", "r2", "r1"}),
           "a new preset goes first; one already listed keeps its place");

    // A tone-sharing preview plays under an id that is never saved: it is not a recent.
    Send(controller, "previewPreset",
         {{"preset", PresetJson(BuildTwoScenePreset("shared-x"))}, {"presetId", "preview-item-x"}});
    Send(controller, "getPresetRecents");
    Expect(Latest(host, "presetRecents")->at("presetIds") == nlohmann::json::array({"r3", "r2", "r1"}),
           "a preview is not recorded as recently played");

    for (const auto* id : {"r4", "r5"})
    {
        Store(controller, BuildTwoScenePreset(id));
        Send(controller, "loadPreset", {{"presetId", id}});
    }

    Send(controller, "getPresetRecents");
    Expect(Latest(host, "presetRecents")->at("presetIds") == nlohmann::json::array({"r5", "r4", "r3", "r2"}),
           "the list keeps four");
}

/// An archive, pack or Tone Builder import saves each preset with saveMode "import": it joins
/// the library, answered by presetImported rather than presetSaved, and the preset playing is
/// neither re-keyed nor replaced, however many presets the import brings.
void TestImportSaveLeavesThePlayingPresetAlone()
{
    TestHost host(Sandbox("import-save"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Store(controller, BuildTwoScenePreset("playing"));
    Send(controller, "loadPreset", {{"presetId", "playing"}});
    const auto savedBefore = host.sent.size();

    for (const char* id : {"imported-1", "imported-2"})
    {
        auto imported = BuildTwoScenePreset(id);
        imported.name = std::string{"Imported "} + id;
        Send(controller, "savePreset",
             {{"saveMode", "import"},
              {"presetId", id},
              {"name", imported.name},
              {"category", "User"},
              {"preset", PresetJson(imported)}});

        const auto reply = Latest(host, "presetImported");
        Expect(reply && reply->at("preset").value("id", std::string{}) == id,
               "the import is answered with presetImported for the imported preset");
    }

    Expect(!SentSince(host, savedBefore, "presetSaved"), "no import is answered with presetSaved");
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->id == "playing",
           "the preset playing is still the working copy");
    Expect(controller.GetMixer().GetActivePresetIds() == std::vector<std::string>{"playing"},
           "the mixer slot keeps the playing preset's id");

    Send(controller, "loadPreset", {{"presetId", "imported-2"}});
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->name == "Imported imported-2",
           "the imported preset is in the library to load");
}

/// An import names the body to store; one without a body is refused rather than taken as a
/// request to save the preset playing under the import's name.
void TestImportWithoutABodyIsRefused()
{
    TestHost host(Sandbox("import-no-body"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Store(controller, BuildTwoScenePreset("playing"));
    Send(controller, "loadPreset", {{"presetId", "playing"}});

    const auto before = host.sent.size();
    Send(controller, "savePreset", {{"saveMode", "import"}, {"presetId", "bodiless"}, {"name", "Bodiless"}});

    Expect(!SentSince(host, before, "presetImported") && !SentSince(host, before, "presetSaved"), "nothing is saved");
    Expect(SentSince(host, before, "error"), "the import is refused with an error");
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->id == "playing",
           "the preset playing is left alone");

    Send(controller, "loadPreset", {{"presetId", "bodiless"}});
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->id == "playing",
           "nothing reached the library under the import's id");
}

/// A body that cannot be read is refused, whatever the mode, rather than taken as a request to
/// save the preset playing under the import's name.
void TestUnreadableSaveBodyIsRefused()
{
    TestHost host(Sandbox("unreadable-save"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Store(controller, BuildTwoScenePreset("playing"));
    Send(controller, "loadPreset", {{"presetId", "playing"}});

    const auto before = host.sent.size();
    Send(controller, "savePreset",
         {{"saveMode", "import"},
          {"presetId", "broken"},
          {"name", "Broken"},
          {"preset", {{"id", "broken"}, {"name", 5}}}});

    Expect(!SentSince(host, before, "presetImported") && !SentSince(host, before, "presetSaved"),
           "nothing is saved under the unreadable preset's id");
    Expect(SentSince(host, before, "error"), "the save is refused with an error");
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->id == "playing",
           "the preset playing is left alone");

    Send(controller, "loadPreset", {{"presetId", "broken"}});
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->id == "playing",
           "the unreadable preset never reached the library");
}

void TestNewPresetUsesTheDefaultTemplate()
{
    TestHost host(Sandbox("new"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "newPreset");
    const auto& preset = *controller.GetActivePreset();
    const auto loaded = Latest(host, "presetLoaded");

    Expect(loaded && loaded->value("created", false), "newPreset reports the preset as created");
    Expect(preset.id.rfind("user-", 0) == 0, "a new preset has a user- id");
    Expect(preset.name == "New Preset" && preset.category == "User", "a new preset is named as the web UI names it");

    std::vector<std::string> ids;

    for (const auto& node : preset.graph.nodes)
    {
        ids.push_back(node.id);
    }

    Expect(ids == std::vector<std::string>{"__input__", "gate_0", "fx_0", "amp_0", "cab_0", "__output__"},
           "the template's nodes, in order");
    const auto* amp = preset.graph.FindNode("amp_0");
    Expect(amp && amp->enabled && amp->type == guitarfx::EffectGuids::kAmpNamOptimized, "the amp is the one node on");
    Expect(!preset.graph.FindNode("gate_0")->enabled && !preset.graph.FindNode("cab_0")->enabled,
           "the gate and cab start bypassed");
}

void TestNewPresetConfigurations()
{
    TestHost host(Sandbox("new-configurations"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "newPreset", {{"configuration", "empty"}});
    const auto& empty = *controller.GetActivePreset();
    Expect(empty.graph.nodes.size() == 2 && empty.graph.FindNode("__input__") && empty.graph.FindNode("__output__"),
           "an empty preset contains only the input and output");
    Expect(empty.graph.edges.size() == 1 && empty.graph.edges.front().from == "__input__" &&
               empty.graph.edges.front().to == "__output__",
           "an empty preset passes input directly to output");
    Expect(empty.scenes.size() == 1 && empty.scenes.front().graph.nodes.size() == 2,
           "the initial scene keeps the empty graph");
    const auto loaded = Latest(host, "presetLoaded");
    Expect(loaded && loaded->value("created", false) && !loaded->value("activePresetDirty", true),
           "the empty preset is new and clean");
    const auto emptyId = empty.id;

    for (const auto& configuration : {nlohmann::json("unknown"), nlohmann::json(42), nlohmann::json(nullptr)})
    {
        const auto before = host.sent.size();
        Send(controller, "newPreset", {{"configuration", configuration}});
        Expect(SentSince(host, before, "error") && !SentSince(host, before, "presetLoaded"),
               "invalid configurations report an error without creating a preset");
        Expect(controller.GetActivePreset()->id == emptyId, "invalid configurations leave the active preset alone");
    }

    Send(controller, "newPreset", {{"configuration", "basic"}});
    const auto& basic = *controller.GetActivePreset();
    Expect(basic.id != emptyId && basic.graph.nodes.size() == 6 && basic.graph.edges.size() == 5 &&
               basic.graph.FindNode("amp_0"),
           "the explicit basic configuration uses the existing template with a fresh id");
}

void TestOutputMuteSurvivesAPresetLoad()
{
    TestHost host(Sandbox("mute"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "setOutputMuted", {{"muted", true}});
    Expect(controller.GetMixer().IsOutputMuted(), "setOutputMuted mutes the output stage");
    Expect(Latest(host, "outputMutedChanged")->value("muted", false), "and says so");

    LoadBody(controller, BuildTwoScenePreset("p-after-mute"));
    Expect(controller.GetMixer().IsOutputMuted(), "a preset load, which rebuilds the global chain, keeps the mute");

    Send(controller, "setOutputMuted", {{"muted", false}});
    Expect(!controller.GetMixer().IsOutputMuted(), "unmuting restores the output");
}

void TestSelectSetlistMovesTheCursorOnly()
{
    TestHost host(Sandbox("setlists"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    const nlohmann::json setlists = nlohmann::json::array(
        {{{"id", "s1"}, {"name", "One"}, {"slots", nlohmann::json::array()}},
         {{"id", "s2"}, {"name", "Two"}, {"slots", nlohmann::json::array({{{"presetId", "x"}}})}}});
    Send(controller, "setSetlists", {{"setlists", setlists}, {"activeSetlistId", "s1"}, {"cursorIndex", 0}});
    Send(controller, "selectSetlist", {{"setlistId", "s2"}});

    const auto cursor = Latest(host, "setlistCursorChanged");
    Expect(cursor && cursor->value("activeSetlistId", std::string{}) == "s2", "selectSetlist activates the setlist");
    Send(controller, "getSetlists");
    const auto stored = Latest(host, "setlists");
    Expect(stored->value("activeSetlistId", std::string{}) == "s2", "and stores it");
    Expect(stored->at("setlists") == setlists, "without touching the setlists themselves");
}

void TestUiSettingsArePatched()
{
    TestHost host(Sandbox("ui-settings"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    // One UI folds the bar while another, which has not heard of it, changes the zoom.
    Send(controller, "uiSettingsChanged", {{"patch", {{"controlBarCollapsed", true}}}});
    Send(controller, "uiSettingsChanged", {{"patch", {{"zoom", 1.1}}}});
    Send(controller, "uiReady");
    controller.OnIdle();
    const auto state = Latest(host, "state");
    Expect(state && state->at("uiSettings").value("zoom", 0.0) == 1.1, "a changed UI setting is stored");
    Expect(state && state->at("uiSettings").value("controlBarCollapsed", false),
           "and leaves another UI's change alone");
}

void TestDemoClipsPlayById()
{
    const auto root = Sandbox("demo");
    std::error_code ec;
    fs::create_directories(root / "ui" / "demo", ec);
    fs::copy_file(fs::path(GUITARFX_DEMO_AUDIO_DIR) / "guitar-riff-01.wav", root / "ui" / "demo" / "riff.wav", ec);
    std::ofstream(root / "ui" / "demo" / "clips.json")
        << R"({"clips":[{"id":"riff","title":"A Riff","file":"riff.wav"},{"id":"escape","file":"../../x.wav"}]})";

    TestHost host(root);
    guitarfx::PluginController controller(host);
    controller.Initialize();
    controller.OnWebContentLoaded();
    controller.OnIdle();

    const auto state = Latest(host, "state");
    Expect(state && state->at("demoClips").size() == 2 && state->at("demoClips")[0].value("title", "") == "A Riff",
           "the full state lists the demo clips");

    Send(controller, "previewDemoAudio", {{"clipId", "riff"}, {"repeat", true}});
    const auto started = Latest(host, "previewStarted");
    Expect(started && started->value("title", std::string{}) == "A Riff", "previewDemoAudio {clipId} plays the clip");

    host.sent.clear();
    Send(controller, "previewDemoAudio", {{"clipId", "escape"}});
    Expect(Latest(host, "error").has_value() && !Latest(host, "previewStarted"),
           "a clip naming a file outside the demo folder is refused");
}

void TestResourceFavoritePatch()
{
    TestHost host(Sandbox("resource-favorites"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Send(controller, "setResourceFavorite", {{"resourceId", "nam-1"}, {"favorite", true}});
    Send(controller, "setResourceFavorite", {{"resourceId", "ir-2"}, {"favorite", true}});
    Send(controller, "setResourceFavorite", {{"resourceId", "nam-1"}, {"favorite", false}});
    Expect(controller.GetAppSettings().value("resources.favorites", nlohmann::json()) ==
               nlohmann::json::array({"ir-2"}),
           "setResourceFavorite edits the one id in resources.favorites");
    Expect(Latest(host, "appSettingChanged")->at("value") == nlohmann::json::array({"ir-2"}),
           "and tells the UI the setting's new value");
}

void TestSceneEditsKeepTheMix()
{
    TestHost host(Sandbox("scene-mix"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    controller.Prepare(48000.0, 256);

    auto first = BuildTwoScenePreset("user-mix-a");
    auto second = BuildTwoScenePreset("user-mix-b");
    second.name = "Second";
    Store(controller, first);
    Store(controller, second);
    LoadBody(controller, first);
    Send(controller, "addActivePreset", {{"presetId", second.id}});

    const auto mixSize = [&controller] { return controller.GetMixer().GetActivePresetIds().size(); };
    Expect(mixSize() == 2, "the mix holds both presets before the scene edits");

    // Whichever preset is being edited, its scene switch rebuilds its slot alone.
    Send(controller, "selectScene", {{"sceneId", "scene-2"}});
    Expect(mixSize() == 2, "selectScene on a preset in a mix keeps the other preset playing");
    Expect(controller.GetActivePreset() && !controller.GetActivePreset()->graph.nodes[1].enabled,
           "and the edited preset now plays the new scene");

    Send(controller, "removeScene", {{"sceneId", "scene-2"}});
    Expect(mixSize() == 2, "removing the scene that is playing keeps the mix too");
    Expect(controller.GetActivePreset() && controller.GetActivePreset()->graph.nodes[1].enabled,
           "and the scene that takes its place is heard");
}

void TestStartupAlwaysHasAPreset()
{
    {
        TestHost host(Sandbox("startup-empty"));
        guitarfx::PluginController controller(host);
        controller.Initialize();

        const auto& active = controller.GetActivePreset();
        Expect(active && active->name == "New Preset", "an empty library starts on a new preset");
        Send(controller, "getPresetRecents");
        Expect(Latest(host, "presetRecents")->at("presetIds").empty(),
               "the startup preset is not recorded as recently played");
    }

    const auto missingRoot = Sandbox("startup-missing");
    {
        TestHost host(missingRoot);
        guitarfx::PluginController controller(host);
        controller.Initialize();
        Store(controller, BuildTwoScenePreset("s-kept"));
        Store(controller, BuildTwoScenePreset("s-gone"));
        Send(controller, "loadPreset", {{"presetId", "s-gone"}});
        Send(controller, "deletePreset", {{"presetId", "s-gone"}});
    }
    {
        TestHost host(missingRoot);
        guitarfx::PluginController controller(host);
        controller.Initialize();
        const auto& active = controller.GetActivePreset();
        Expect(active && active->id == "s-kept", "a last preset that is gone falls back to one in the library");
    }

    const auto previewRoot = Sandbox("startup-preview");
    {
        TestHost host(previewRoot);
        guitarfx::PluginController controller(host);
        controller.Initialize();
        Store(controller, BuildTwoScenePreset("s-first"));
        Store(controller, BuildTwoScenePreset("s-played"));
        Send(controller, "loadPreset", {{"presetId", "s-played"}});
        LoadBody(controller, BuildTwoScenePreset("preview-itm_1"));
    }
    {
        TestHost host(previewRoot);
        guitarfx::PluginController controller(host);
        controller.Initialize();
        const auto& active = controller.GetActivePreset();
        Expect(active && active->id == "s-played", "a tone-sharing preview is never restored; the preset before it is");
    }
}

void TestDeleteSendsTheNewList()
{
    TestHost host(Sandbox("delete"));
    guitarfx::PluginController controller(host);
    controller.Initialize();

    Store(controller, BuildTwoScenePreset("user-delete-me"));
    host.sent.clear();
    Send(controller, "deletePreset", {{"presetId", "user-delete-me"}});

    // Shared sync only reaches other instances, so the UI that asked must get the list itself.
    const auto list = Latest(host, "presetList");
    Expect(list.has_value(), "deletePreset sends the preset list to the UI that asked");

    if (list)
    {
        bool stillListed = false;

        for (const auto& preset : list->value("presets", nlohmann::json::array()))
        {
            stillListed = stillListed || preset.value("id", std::string{}) == "user-delete-me";
        }

        Expect(!stillListed, "and the deleted preset is not in it");
    }
}

void TestBypassMarksStateDirtyImmediately()
{
    TestHost host(Sandbox("bypass-dirty-immediate"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    Store(controller, BuildTwoScenePreset("p-bypass-imm"));
    Send(controller, "loadPreset", {{"presetId", "p-bypass-imm"}});
    SettleDirty(controller);

    // Without waiting for the throttled dirty-check interval, toggling bypass and ticking
    // OnIdle once must report activePresetDirty=true in the preset-only state broadcast.
    Send(controller, "updateSignalPathNodeBypass", {{"nodeId", "gain_1"}, {"bypassed", true}});
    controller.OnIdle();
    const auto afterBypass = Latest(host, "state");
    Expect(afterBypass.has_value() && afterBypass->value("activePresetDirty", false),
           "bypass toggle marks activePresetDirty immediately in the next state broadcast");
}

void TestStompSwitchesATypeAndRemembersWhatPlayed()
{
    TestHost host(Sandbox("switch-stomp"));
    guitarfx::PluginController controller(host);
    controller.Initialize();
    Send(controller, "uiReady");

    auto preset = BuildTwoScenePreset("p-stomp");

    for (auto* graph : {&preset.graph, &preset.scenes[0].graph, &preset.scenes[1].graph})
    {
        graph->nodes.insert(graph->nodes.end() - 1, Node("gain_2", guitarfx::EffectGuids::kGain, false, 0.0));
        graph->edges = {GraphEdge{"__input__", "gain_1", 0, 0, 1.0}, GraphEdge{"gain_1", "gain_2", 0, 0, 1.0},
                        GraphEdge{"gain_2", "__output__", 0, 0, 1.0}};
    }

    Store(controller, preset);
    Send(controller, "loadPreset", {{"presetId", "p-stomp"}});
    SettleDirty(controller);

    const auto press = [&controller](bool enabled) {
        Send(controller, "switchStomp",
             {{"presetId", "p-stomp"}, {"stomp", "drive"}, {"nodeIds", {"gain_1", "gain_2"}}, {"enabled", enabled}});
    };
    const auto playing = [&controller] {
        std::string ids;

        for (const auto& node : controller.GetActivePreset()->graph.nodes)
        {
            if (node.id.rfind("gain", 0) == 0 && node.enabled)
            {
                ids += node.id + " ";
            }
        }

        return ids;
    };

    Expect(playing() == "gain_1 ", "the first of the two plays");
    press(false);
    Expect(playing().empty(), "a stomp switches off every effect it has");
    controller.OnIdle();
    const auto state = Latest(host, "state");
    Expect(state.has_value() && state->value("activePresetDirty", false), "a stomp is an edit, and the UI hears of it");
    press(true);
    Expect(playing() == "gain_1 ", "and on again only those that played");

    // Scene 2 has both off, and no memory of its own yet: what scene 1 remembers is not its.
    Send(controller, "selectScene", {{"sceneId", "scene-2"}});
    press(true);
    Expect(playing() == "gain_1 gain_2 ", "with nothing remembered, all of them");
    press(false);
    press(true);
    Expect(playing() == "gain_1 gain_2 ", "both were on, so both come back");
    Send(controller, "switchStomp", {{"stomp", "drive"}, {"nodeIds", {"gone", 3}}, {"enabled", false}});
    Send(controller, "switchStomp", {{"stomp", "drive"}, {"enabled", false}});
    Expect(playing() == "gain_1 gain_2 ", "a press for effects that are not there changes nothing");
}
} // namespace

int main()
{
    TestSelectSceneMatchesLoadWithSceneId();
    TestAddRenameRemoveSceneFollowWebRules();
    TestMoveSceneReordersWithoutSwitching();
    TestRenameNodeNamesItInEveryScene();
    TestLoadByIdMatchesLoadWithBody();
    TestDirtyFlagFollowsTheWorkingCopy();
    TestBypassMarksStateDirtyImmediately();
    TestStompSwitchesATypeAndRemembersWhatPlayed();
    TestRestoredProjectOpensClean();
    TestAutomationIsNotAnEdit();
    TestFavoriteAndRatingPatches();
    TestPresetFolderCommands();
    TestSetlistCommands();
    TestSaveSetsTagsAndFolder();
    TestDetailsLeaveTheSoundAlone();
    TestListNamesWhatAPresetPlays();
    TestRecentsKeepTheWebUiRules();
    TestImportSaveLeavesThePlayingPresetAlone();
    TestImportWithoutABodyIsRefused();
    TestUnreadableSaveBodyIsRefused();
    TestNewPresetUsesTheDefaultTemplate();
    TestNewPresetConfigurations();
    TestStartupAlwaysHasAPreset();
    TestOutputMuteSurvivesAPresetLoad();
    TestSelectSetlistMovesTheCursorOnly();
    TestUiSettingsArePatched();
    TestDemoClipsPlayById();
    TestResourceFavoritePatch();
    TestDeleteSendsTheNewList();
    TestSceneEditsKeepTheMix();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "PresetEditCommandsTests passed" << std::endl;
    return 0;
}
