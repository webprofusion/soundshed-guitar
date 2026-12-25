/**
 * PerformancePadsClientTests.cpp - The performance pads' Effects mode and the preset archive
 * session as the native UIs have them (core/src/uiclient PresetBrowse.h, UiCommands, the state
 * handler), held to the web UI's performancePads.ts and presets/archive.ts: the assignments
 * setting read and written as the web UI does, the pads' labels and states, a tap's outcome, the
 * assignment panel's choice, and the archive session's state, messages and requests.
 */

#include "uiclient/PresetBrowse.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

#include "dsp/EffectGuids.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"

#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

namespace fs = std::filesystem;
namespace uic = guitarfx::uiclient;
using nlohmann::json;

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

guitarfx::GraphNode Node(const std::string& id, const std::string& type, const std::string& title = {},
                         bool enabled = true)
{
    guitarfx::GraphNode node;
    node.id = id;
    node.type = type;
    node.title = title;
    node.enabled = enabled;
    return node;
}

/// A preset playing with a drive, a splitter, two delays (one off and named), a mixer, and the
/// input and output; the catalog names the drive and the delay.
uic::ClientState StateWithChain()
{
    uic::ClientState state;
    guitarfx::Preset preset;
    preset.id = "p1";
    preset.name = "Lead";
    preset.graph.nodes = {Node("in", guitarfx::kNodeTypeInput),
                          Node("drive", "drive-type"),
                          Node("split", guitarfx::kNodeTypeSplitter),
                          Node("delayA", "delay-type"),
                          Node("delayB", "delay-type", "  Slapback ", false),
                          Node("mix", guitarfx::kNodeTypeMixer),
                          Node("out", guitarfx::kNodeTypeOutput)};
    state.activePreset = preset;
    state.activePresetId = preset.id;
    state.catalog.push_back({.type = "drive-type", .name = "Overdrive"});
    state.catalog.push_back({.type = "delay-type", .name = "Delay"});
    return state;
}

void TestNormalise()
{
    const json stored = {
        {"p1",
         {{{"padIndex", 2}, {"nodeId", " delayA "}, {"effectType", "delay-type"}, {"label", " Delay "}},
          {{"padIndex", 0.0}, {"nodeId", "drive"}},
          {{"padIndex", 1.5}, {"nodeId", "x"}},
          {{"padIndex", -1}, {"nodeId", "x"}},
          {{"padIndex", "3"}, {"nodeId", "x"}},
          {{"padIndex", 4}, {"nodeId", "  "}},
          "junk"}},
        {"p2", json::array({{{"padIndex", 1}}})},
        {"p3", "not a list"}};
    const auto pads = uic::NormalisePadAssignments(stored);
    Expect(pads.size() == 1 && pads.count("p1") == 1, "a preset left with no pads is dropped");
    const auto& p1 = pads.at("p1");
    Expect(p1.size() == 2, "only whole, non-negative pad indexes with a node are kept");
    Expect(p1[0] == uic::PerformancePadAssignment{2, "delayA", "delay-type", "Delay"}, "fields are trimmed");
    Expect(p1[1].padIndex == 0 && p1[1].nodeId == "drive" && p1[1].label.empty(), "2.0 is a whole number");
    Expect(uic::NormalisePadAssignments(json::array()).empty(), "a list is not the setting");
    Expect(uic::NormalisePadAssignments(nullptr).empty(), "no setting");

    // Written back as the web UI writes it, and read again unchanged.
    const auto written = uic::PadAssignmentsJson(pads);
    Expect(written == json{{"p1",
                            {{{"padIndex", 2}, {"nodeId", "delayA"}, {"effectType", "delay-type"}, {"label", "Delay"}},
                             {{"padIndex", 0}, {"nodeId", "drive"}, {"effectType", ""}, {"label", ""}}}}},
           "the setting's JSON");
    Expect(uic::NormalisePadAssignments(written) == pads, "the round trip");
}

void TestWithPadAssignment()
{
    uic::PerformancePadAssignments pads;
    pads = uic::WithPadAssignment(pads, "p1", 3, uic::PerformancePadAssignment{0, "a", "t", "A"});
    pads = uic::WithPadAssignment(pads, "p1", 1, uic::PerformancePadAssignment{0, "b", "t", "B"});
    Expect(pads.at("p1").size() == 2 && pads.at("p1")[0].padIndex == 1 && pads.at("p1")[1].padIndex == 3,
           "a preset's pads in order, each its own index");
    pads = uic::WithPadAssignment(pads, "p1", 3, uic::PerformancePadAssignment{0, "c", "t", "C"});
    Expect(pads.at("p1").size() == 2 && pads.at("p1")[1].nodeId == "c", "assigning a pad replaces what it had");
    pads = uic::WithPadAssignment(pads, "p1", 1, std::nullopt);
    pads = uic::WithPadAssignment(pads, "p1", 3, std::nullopt);
    Expect(pads.count("p1") == 1 && pads.at("p1").empty(), "an emptied preset keeps its empty list");
    Expect(uic::PadAssignmentsJson(pads) == json{{"p1", json::array()}}, "written as []");
    Expect(uic::NormalisePadAssignments(uic::PadAssignmentsJson(pads)).empty(), "and dropped when read");
}

void TestLabelsAndNodes()
{
    auto state = StateWithChain();
    const auto nodes = uic::PadAssignableNodes(state);
    Expect(nodes.size() == 3 && nodes[0]->id == "drive" && nodes[1]->id == "delayA" && nodes[2]->id == "delayB",
           "every node but the splitter, the mixer and the boundaries");
    Expect(uic::PadNodeLabel(state, *nodes[0]) == "Overdrive", "an unnamed node is its effect's name");
    Expect(uic::PadNodeLabel(state, *nodes[2]) == "Slapback \xC2\xB7 Delay", "a named node, then its effect");

    auto named = Node("n", "drive-type", "Overdrive");
    Expect(uic::PadNodeLabel(state, named) == "Overdrive", "a name that is the effect's is said once");
    auto unknown = Node("u", "mystery");
    Expect(uic::PadNodeTypeLabel(state, unknown) == "mystery", "an effect the catalog lacks is its type");
    unknown.label = "Old Label";
    Expect(uic::PadNodeTypeLabel(state, unknown) == "Old Label", "else the node's label");

    Expect(uic::PadEffectType(guitarfx::EffectGuids::kAmpNam) == guitarfx::EffectGuids::kAmpNamOptimized,
           "a retired NAM amp records the effect it runs as");
    Expect(uic::PadEffectType(guitarfx::EffectGuids::kAutoWah) == guitarfx::EffectGuids::kWah, "and the auto-wah");
    Expect(uic::PadEffectType("drive-type") == "drive-type", "a current type is itself");

    const auto options = uic::PadEffectTypeOptions(state);
    Expect(options.size() == 2 && options[0] == std::pair<std::string, std::string>{"drive-type", "Overdrive"} &&
               options[1].first == "delay-type",
           "each type once, in chain order");

    state.activePreset.reset();
    Expect(uic::PadAssignableNodes(state).empty(), "no preset, nothing to assign");
}

void TestDraft()
{
    auto state = StateWithChain();
    uic::EffectPadDraft draft;
    uic::SettleEffectPadDraft(state, draft);
    Expect(draft.effectType == "drive-type" && draft.nodeId == "drive", "the first type and its first node");

    draft.effectType = "delay-type";
    draft.nodeId.clear();
    uic::SettleEffectPadDraft(state, draft);
    Expect(draft.nodeId == "delayA", "a type picked takes its first node");

    draft.nodeId = "delayB";
    uic::SettleEffectPadDraft(state, draft);
    Expect(draft.nodeId == "delayB", "a node of the type is kept");

    draft.nodeId = "drive";
    uic::SettleEffectPadDraft(state, draft);
    Expect(draft.nodeId == "delayA", "a node of another type gives way to the type's first");

    draft.padIndex = 5;
    draft.nodeId = "delayB";
    const auto assignment = uic::DraftPadAssignment(state, draft);
    Expect(assignment &&
               *assignment == uic::PerformancePadAssignment{5, "delayB", "delay-type", "Slapback \xC2\xB7 Delay"},
           "Assign records the node picked, its type and its name");

    draft.nodeId = "gone";
    Expect(uic::DraftPadAssignment(state, draft)->nodeId == "delayA", "else the first of the type");
    draft.effectType = "gone";
    Expect(uic::DraftPadAssignment(state, draft)->nodeId == "drive", "else the first node");

    state.activePreset->graph.nodes = {Node("split", guitarfx::kNodeTypeSplitter)};
    Expect(!uic::DraftPadAssignment(state, draft), "nothing a pad can toggle");
    uic::SettleEffectPadDraft(state, draft);
    Expect(draft.effectType.empty() && draft.nodeId.empty(), "and the draft is emptied");
}

void TestPads()
{
    auto state = StateWithChain();
    uic::PerformancePadAssignments pads;
    pads["p1"] = {{0, "drive", "drive-type", "Overdrive"},
                  {1, "delayB", "delay-type", "Old name"},
                  {2, "gone", "delay-type", "Lost Delay"},
                  {3, "gone2", "delay-type", ""}};

    auto look = uic::DescribeEffectPad(state, pads, 0);
    Expect(look.assigned && look.on && !look.missing && look.label == "Overdrive" && look.sub == "On", "an on pad");
    look = uic::DescribeEffectPad(state, pads, 1);
    Expect(!look.on && look.sub == "Off" && look.label == "Slapback \xC2\xB7 Delay", "an off pad, named as it is now");
    look = uic::DescribeEffectPad(state, pads, 2);
    Expect(look.missing && look.sub == "Missing" && look.label == "Lost Delay", "a missing node keeps its name");
    look = uic::DescribeEffectPad(state, pads, 3);
    Expect(look.missing && look.label == "Unassigned", "a missing node without a name");
    look = uic::DescribeEffectPad(state, pads, 4);
    Expect(!look.assigned && !look.on && look.sub == "Tap to assign" && look.label == "Unassigned", "an empty pad");

    const guitarfx::GraphNode* node = nullptr;
    Expect(uic::TapEffectPad(state, pads, 1, &node) == uic::EffectPadTap::Toggle && node != nullptr &&
               node->id == "delayB",
           "a tap toggles the node");
    Expect(uic::TapEffectPad(state, pads, 2) == uic::EffectPadTap::Missing, "a tap on a missing node");
    Expect(uic::TapEffectPad(state, pads, 4) == uic::EffectPadTap::Unassigned, "a tap on an empty pad");

    pads["p2"] = {{4, "drive", "drive-type", "X"}};
    Expect(uic::TapEffectPad(state, pads, 4) == uic::EffectPadTap::Unassigned, "pads are per preset");

    state.activePreset->id.clear();
    Expect(uic::TapEffectPad(state, pads, 0) == uic::EffectPadTap::NoPreset, "a preset without an id");
    Expect(uic::DescribeEffectPad(state, pads, 0).label == "Unassigned", "draws as unassigned");
    state.activePreset.reset();
    Expect(uic::TapEffectPad(state, pads, 0) == uic::EffectPadTap::NoPreset, "no preset");
}

/// Save: off only with nothing to keep, and a copy for what cannot be saved over.
void TestSaveRules()
{
    uic::ClientState state;
    Expect(!uic::CanSaveActivePreset(state), "nothing playing, nothing to save");

    uic::PresetSummary factory, own;
    factory.id = "factory-clean";
    factory.source = "factory";
    own.id = "user-crunch";
    own.source = "user";
    state.presetList = {factory, own};
    state.activePreset.emplace();

    for (const auto* id : {"factory-clean", "user-crunch"})
    {
        state.activePresetId = id;
        state.activePresetDirty = false;
        Expect(!uic::CanSaveActivePreset(state), "nothing changed, nothing to save");
        state.activePresetDirty = true;
        Expect(uic::CanSaveActivePreset(state), "any changed preset can be saved");
    }

    Expect(!uic::SavesActivePresetAsCopy(state), "the player's own is saved over");
    state.activePresetId = "factory-clean";
    Expect(uic::SavesActivePresetAsCopy(state), "a factory preset is saved as a copy");

    // A new preset is in no list yet: it can be kept before anything changes.
    state.activePresetId = "new-draft";
    state.activePresetDirty = false;
    Expect(uic::CanSaveActivePreset(state) && uic::SavesActivePresetAsCopy(state), "a new preset");
}

void TestPresetForEmptyPad()
{
    uic::ClientState state;
    Expect(uic::PresetForEmptyPad(state) == nullptr, "nothing playing");

    uic::PresetSummary own;
    own.id = "user-crunch";
    own.name = "Crunch";
    state.presetList = {own};
    state.activePresetId = "new-draft";
    Expect(uic::PresetForEmptyPad(state) == nullptr, "a preset never saved could not be loaded by the pad");
    state.activePresetId = "user-crunch";
    const auto* preset = uic::PresetForEmptyPad(state);
    Expect(preset != nullptr && preset->name == "Crunch", "the one playing");
}

/// What would be lost when another preset takes the place of those playing, or a rig leaves the mix.
void TestUnsavedRules()
{
    std::vector<json> sent;
    uic::UiClient client([&sent](const std::string& text) { sent.push_back(json::parse(text)); });
    client.Enqueue(json{{"type", "state"},
                        {"mixer",
                         {{"activePresetIds", {"a", "b", "c"}},
                          {"presets",
                           {{"a", {{"name", "A"}, {"unsaved", false}}},
                            {"b", {{"name", "B"}, {"unsaved", true}}},
                            {"c", {{"name", "C"}}}}}}}}
                       .dump());
    client.DrainPending();
    auto& state = client.MutableState();
    state.activePresetId = "a";

    Expect(uic::NextUnsavedPreset(state) == "b", "a rig edited and then left still counts");
    Expect(uic::NextUnsavedPreset(state, "b") == "b", "taking that rig out would lose it");
    Expect(uic::NextUnsavedPreset(state, "a").empty() && uic::NextUnsavedPreset(state, "c").empty(),
           "taking an unchanged one out loses nothing");
    Expect(uic::NextUnsavedPreset(state, "gone").empty(), "a rig that has left the mix");

    state.activePresetDirty = true;
    Expect(uic::NextUnsavedPreset(state) == "a", "the one being edited comes first");
    // Its own flag is the newest: the mix's may be a state behind.
    state.activePresetId = "b";
    state.activePresetDirty = false;
    Expect(uic::NextUnsavedPreset(state).empty(), "saved, whatever the mix last said");

    uic::ClientState empty;
    Expect(uic::NextUnsavedPreset(empty).empty(), "nothing playing");
}

void TestMode()
{
    uic::ClientState state;
    Expect(!uic::EffectsPadModeActive(state), "setlist by default");
    state.appSettings[uic::kPerformancePadModeSetting] = "effects";
    Expect(!uic::EffectsPadModeActive(state), "effects only while the feature is on");
    state.appSettings["features.effectsPerformancePads.enabled"] = true;
    Expect(uic::EffectsPadModeActive(state), "effects with the feature");
    state.appSettings[uic::kPerformancePadModeSetting] = "setlist";
    Expect(!uic::EffectsPadModeActive(state), "setlist chosen");
}

void TestArchiveSession()
{
    std::vector<json> sent;
    uic::UiClient client([&sent](const std::string& text) { sent.push_back(json::parse(text)); });
    uic::UiCommands commands(client);
    const auto receive = [&client](const json& message) {
        client.Enqueue(message.dump());
        client.DrainPending();
    };

    receive({{"type", "state"}, {"presetArchiveSession", {{"active", false}}}});
    Expect(!client.State().presetArchiveSession, "no session");

    receive({{"type", "state"},
             {"presetArchiveSession",
              {{"active", true}, {"archiveName", "Gig.soundshed.presets"}, {"archiveKey", "k1"}, {"presetCount", 3}}}});
    const auto& session = client.State().presetArchiveSession;
    Expect(session && session->archiveName == "Gig.soundshed.presets" && session->archiveKey == "k1" &&
               session->presetCount == 3,
           "the state's session");

    receive({{"type", "state"}, {"presetArchiveSession", {{"active", true}}}});
    Expect(session && session->archiveName == "Gig.soundshed.presets" && session->presetCount == 3,
           "a session keeps what the state leaves out");

    // While it lasts any preset playing can be saved over.
    auto& state = client.MutableState();
    state.activePresetId = "factory-clean";
    Expect(uic::CanModifyActivePreset(state), "a session's preset can be modified");
    state.activePresetId.clear();
    Expect(!uic::CanModifyActivePreset(state), "but not with none playing");

    receive({{"type", "state"}});
    Expect(!session, "a state without it ends it");

    (void)client.TakeNotifications();
    receive({{"type", "presetArchiveSessionStarted"},
             {"active", true},
             {"archiveName", "Gig.soundshed.presets"},
             {"archiveKey", "k2"},
             {"presetCount", 2}});
    Expect(session && session->archiveKey == "k2" && session->presetCount == 2, "started");
    receive({{"type", "presetArchiveSessionFailed"}, {"message", "Invalid archive payload"}});
    Expect(session.has_value(), "a failure leaves the session as it was");
    receive({{"type", "presetArchiveSessionEnded"}, {"active", false}});
    Expect(!session, "ended");

    const auto notes = client.TakeNotifications();
    Expect(notes.size() == 3, "three notices");

    if (notes.size() == 3)
    {
        Expect(notes[0].title == "Preset archive session started" && notes[0].detail == "Gig.soundshed.presets",
               "the start, with the archive's name");
        Expect(notes[1].title == "Preset archive session failed" && notes[1].detail == "Invalid archive payload" &&
                   notes[1].kind == uic::Notification::Kind::Error,
               "the failure, with why");
        Expect(notes[2].title == "Preset archive session ended" && notes[2].detail.empty(), "the end");
    }

    // The requests.
    const auto dir = fs::temp_directory_path() / "PerformancePadsClientTests";
    fs::create_directories(dir);
    const auto file = dir / "Small Set.soundshed.presets";
    {
        std::ofstream out(file, std::ios::binary);
        out << "PK\x03\x04zip";
    }

    sent.clear();
    Expect(commands.StartPresetArchiveSession(guitarfx::util::PathToUtf8(file)), "a file is read");
    Expect(sent.size() == 1 && sent[0].value("type", "") == "startPresetArchiveSession" &&
               sent[0].value("fileName", "") == "Small Set.soundshed.presets",
           "startPresetArchiveSession names the file");

    if (!sent.empty())
    {
        const auto bytes = guitarfx::util::DecodeBase64(sent[0].value("data", ""));
        Expect(std::string(bytes.begin(), bytes.end()) == "PK\x03\x04zip", "and carries its bytes");
    }

    sent.clear();
    Expect(!commands.StartPresetArchiveSession(guitarfx::util::PathToUtf8(dir / "missing.soundshed.presets")),
           "a file that is not there");
    Expect(sent.empty(), "sends nothing");

    commands.EndPresetArchiveSession();
    Expect(sent.size() == 1 && sent[0].value("type", "") == "endPresetArchiveSession", "endPresetArchiveSession");

    state.presetList = {{.id = "a", .name = "A"}, {.id = "b", .name = "B"}};
    state.presetArchiveSession = uic::ClientState::PresetArchiveSession{"Gig.soundshed.presets", "k", 2};
    sent.clear();
    commands.ExportPresetArchiveSession();
    Expect(sent.size() == 1 && sent[0]["presetIds"] == json::array({"a", "b"}) &&
               sent[0].value("name", "") == "Gig.soundshed.presets" && sent[0].value("folderId", "") == "__all__" &&
               sent[0].value("collection", false),
           "the session's export: every preset, named after the archive");

    state.presetArchiveSession->archiveName.clear();
    sent.clear();
    commands.ExportPresetArchiveSession();
    Expect(!sent.empty() && sent[0].value("name", "") == "Preset-Archive-Session", "a session without a name");

    fs::remove_all(dir);
}
} // namespace

int main()
{
    TestNormalise();
    TestWithPadAssignment();
    TestLabelsAndNodes();
    TestDraft();
    TestPads();
    TestSaveRules();
    TestPresetForEmptyPad();
    TestUnsavedRules();
    TestMode();
    TestArchiveSession();

    if (gFailures == 0)
    {
        std::cout << "PerformancePadsClientTests: all passed" << std::endl;
    }

    return gFailures == 0 ? 0 : 1;
}
