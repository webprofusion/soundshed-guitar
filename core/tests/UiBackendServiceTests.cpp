/**
 * UiBackendServiceTests.cpp — Verifies shared thin-UI backend handlers in
 * UiBackendService and UiBackendBlendLayoutService.
 */

#include "MessageHandlerRegistry.h"
#include "automation/AutomationSlotTable.h"
#include "controller/UiBackendBlendLayout.h"
#include "controller/UiBackendService.h"
#include "dsp/EffectGuids.h"
#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"
#include "storage/LocalResourceIndex.h"

#include <iostream>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

using guitarfx::AutomationSlotTable;
using guitarfx::LibraryResource;
using guitarfx::MessageHandlerRegistry;
using guitarfx::Preset;
using guitarfx::ResourceLibrary;
using guitarfx::UiBackendBlendLayoutService;
using guitarfx::UiBackendService;
using guitarfx::storage::LocalResourceIndex;

namespace
{
int gFailures = 0;

void Check(bool condition, const char* what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << "\n";
        ++gFailures;
    }
}

nlohmann::json LastReply(const std::vector<nlohmann::json>& replies, const std::string& type)
{
    for (auto it = replies.rbegin(); it != replies.rend(); ++it)
    {
        if (it->value("type", "") == type)
        {
            return *it;
        }
    }

    return nlohmann::json{};
}
} // namespace

int main()
{
    std::vector<nlohmann::json> replies;
    std::vector<std::string> errors;
    std::map<std::string, nlohmann::json> settings;
    ResourceLibrary lib;
    LocalResourceIndex localIdx;
    AutomationSlotTable slots;

    LibraryResource r1;
    r1.id = "m1";
    r1.type = "nam";
    r1.name = "Amp Gain 3";
    r1.tags = {"High-Gain", "Lead"};
    r1.metadata["toneId"] = "t-1";
    r1.metadata["loudness"] = "-12.0";
    lib.AddResource(r1);

    LibraryResource r2;
    r2.id = "m2";
    r2.type = "nam";
    r2.name = "Amp Gain 8";
    r2.tags = {"high gain", "Rhythm"};
    r2.metadata["toneId"] = "t-1";
    r2.metadata["loudness"] = "-8.0";
    lib.AddResource(r2);

    Preset storedPreset;
    storedPreset.id = "p-orig";
    storedPreset.name = "Crunch Rig";
    guitarfx::GraphNode blendNode;
    blendNode.id = "n1";
    blendNode.type = guitarfx::EffectGuids::kAmpNamBlend;
    blendNode.config = {{"blendId", "blend-1"}, {"layoutId", "lay-1"}};
    storedPreset.graph.nodes.push_back(blendNode);

    guitarfx::GraphNode compNode;
    compNode.id = "n2";
    compNode.type = "composite:comp-1";
    storedPreset.graph.nodes.push_back(compNode);

    std::vector<Preset> savedPresets;
    std::vector<nlohmann::json> slotUpdates;
    std::vector<nlohmann::json> slotRemovals;
    std::vector<nlohmann::json> armedLearns;
    std::vector<nlohmann::json> savedLayouts;

    UiBackendService svc(UiBackendService::Callbacks{
        [&](const std::string& raw) { replies.push_back(nlohmann::json::parse(raw)); },
        [&](const std::string& title, const std::string& detail) { errors.push_back(title + ": " + detail); },
        [&](const std::string& key) -> std::optional<nlohmann::json> {
            const auto it = settings.find(key);
            return it == settings.end() ? std::nullopt : std::optional<nlohmann::json>(it->second);
        },
        [&](const std::string& key, const nlohmann::json& value) { settings[key] = value; },
        [&]() -> std::optional<Preset> { return storedPreset; },
        [&]() -> std::string { return storedPreset.id; },
        [&](const std::string& id) -> std::optional<Preset> {
            return id == storedPreset.id ? std::optional<Preset>(storedPreset) : std::nullopt;
        },
        [&](const Preset& p, const std::string&) {
            savedPresets.push_back(p);
            return true;
        },
        []() {},
        [&]() -> ResourceLibrary& { return lib; },
        [&]() -> LocalResourceIndex& { return localIdx; },
        [](const std::string& id) { return id == "m1"; },
        [&](const std::string& id) {
            lib.RemoveResource("nam", id);
            return true;
        },
        []() {},
        [&]() -> AutomationSlotTable& { return slots; },
        [&](const nlohmann::json& p) { slotUpdates.push_back(p); },
        [&](const nlohmann::json& p) { slotRemovals.push_back(p); },
        [&](const nlohmann::json& p) { armedLearns.push_back(p); },
        []() { return nullptr; },
    });

    UiBackendBlendLayoutService blSvc(UiBackendBlendLayoutService::Callbacks{
        [&](const std::string& raw) { replies.push_back(nlohmann::json::parse(raw)); },
        [&](const std::string& key) -> std::optional<nlohmann::json> {
            const auto it = settings.find(key);
            return it == settings.end() ? std::nullopt : std::optional<nlohmann::json>(it->second);
        },
        [&](const std::string& key, const nlohmann::json& value) { settings[key] = value; },
        [&]() -> ResourceLibrary& { return lib; },
        [&]() { return std::vector<Preset>{storedPreset}; },
        [&]() -> std::optional<Preset> { return storedPreset; },
        []() { return nlohmann::json::array(); },
        [](const std::string& id) -> std::optional<nlohmann::json> {
            if (id == "lay-1")
            {
                return nlohmann::json{
                    {"layoutId", "lay-1"},
                    {"effectType", "amp_nam"},
                    {"name", "Original"},
                    {"overlays", nlohmann::json::array({{{"id", "ov-1"}}})},
                    {"textLabels", nlohmann::json::array({{{"text", "GAIN"}}})},
                };
            }

            return std::nullopt;
        },
        [&](const nlohmann::json& p) { savedLayouts.push_back(p); },
    });

    MessageHandlerRegistry reg;
    svc.RegisterMessageHandlers(reg);
    blSvc.RegisterMessageHandlers(reg);

    // 1. Validate & cleanup preset
    const nlohmann::json dirtyPreset = {
        {"id", "p1"},
        {"name", "Test"},
        {"bogusKey", 123},
        {"description", "   "},
        {"graph", {{"nodes", nlohmann::json::array()}, {"edges", nlohmann::json::array()}}},
    };
    reg.Dispatch("validatePreset", {{"preset", dirtyPreset}});
    const auto valRes = LastReply(replies, "presetValidationResult");
    Check(!valRes.value("valid", true), "validatePreset detects bogusKey");

    reg.Dispatch("cleanupPreset", {{"preset", dirtyPreset}});
    const auto clnRes = LastReply(replies, "presetCleanupResult");
    Check(!clnRes["cleaned"].contains("bogusKey"), "cleanupPreset strips bogusKey");
    Check(!clnRes["cleaned"].contains("description"), "cleanupPreset strips blank description");

    // 2. Duplicate preset by ID
    reg.Dispatch("duplicatePreset", {{"presetId", "p-orig"}, {"name", "Crunch Rig Copy"}});
    const auto dupRes = LastReply(replies, "presetDuplicated");
    Check(savedPresets.size() == 1 && savedPresets[0].name == "Crunch Rig Copy", "duplicatePreset saves copy");
    Check(dupRes.value("presetId", "") != "p-orig", "duplicatePreset assigns fresh ID");

    // 3. Tag facets + near-duplicate merge suggestions
    reg.Dispatch("getResourceTagFacets", nlohmann::json::object());
    const auto tagRes = LastReply(replies, "resourceTagFacets");
    Check(tagRes["tags"].size() == 4, "getResourceTagFacets returns all 4 tags");
    Check(tagRes["mergeSuggestions"].size() == 1, "getResourceTagFacets flags High-Gain / high gain merge");

    // 4. Saved resource filters
    reg.Dispatch("saveResourceFilter", {{"filter", {{"id", "f1"}, {"name", "My Amps"}, {"category", "amp"}}}});
    Check(settings["resources.savedFilters"].size() == 1, "saveResourceFilter stores filter");
    reg.Dispatch("deleteResourceFilter", {{"id", "f1"}});
    Check(settings["resources.savedFilters"].empty(), "deleteResourceFilter removes filter");

    // 5. Delete resource group skips in-use
    reg.Dispatch("deleteResourceGroup", {{"toneId", "t-1"}});
    const auto delGrp = LastReply(replies, "resourceGroupDeleted");
    Check(delGrp.value("deletedCount", -1) == 1, "deleteResourceGroup deletes unused m2");
    Check(delGrp.value("skippedInUseCount", -1) == 1, "deleteResourceGroup skips in-use m1");

    // 6. Arm control MIDI learn (global + preset)
    reg.Dispatch("armControlMidiLearn", {{"address", "node.drive.gain"}, {"scope", "preset"}, {"nodeId", "n9"}});
    Check(!slotUpdates.empty() && slotUpdates.back().value("nodeSelector", "") == "id:n9",
          "armControlMidiLearn sets per-preset nodeSelector");
    Check(!armedLearns.empty(), "armControlMidiLearn arms MIDI learn");

    // 7. Practice tool project + links
    reg.Dispatch(
        "practiceProjectAction",
        {{"action", "save"}, {"project", {{"id", "proj1"}, {"name", "Song A"}, {"youtube", {{"id", "yt1"}}}}}});
    reg.Dispatch("practiceProjectAction", {{"action", "save"}, {"project", {{"id", "proj1"}, {"name", "Song A v2"}}}});
    Check(settings["practiceTool.projects"][0]["youtube"]["id"] == "yt1",
          "practiceProjectAction preserves kept fields");
    reg.Dispatch("practiceProjectAction",
                 {{"action", "addLink"}, {"projectId", "proj1"}, {"title", "Tab"}, {"url", "https://example.com"}});
    Check(settings["practiceTool.projects"][0]["links"].size() == 1, "practiceProjectAction adds link");

    // 8. Scale guide custom progression
    reg.Dispatch("scaleGuideProgressionAction",
                 {{"action", "save"},
                  {"progression", {{"id", "pr1"}, {"name", "Jazz II-V-I"}, {"bars", nlohmann::json::array({1, 2})}}}});
    Check(settings["scaleGuide.progressions"].size() == 1, "scaleGuideProgressionAction saves progression");
    reg.Dispatch("scaleGuideProgressionAction", {{"action", "delete"}, {"id", "pr1"}});
    Check(settings["scaleGuide.progressions"].empty(), "scaleGuideProgressionAction deletes progression");

    // 9. Collection usage
    reg.Dispatch("getCollectionUsage", nlohmann::json::object());
    const auto usage = LastReply(replies, "collectionUsage");
    Check(usage["blends"]["blend-1"].value("inUse", false), "collectionUsage tracks blend usage");
    Check(usage["composites"]["comp-1"].value("inUse", false), "collectionUsage tracks composite usage");
    Check(usage["layouts"]["lay-1"].value("inUse", false), "collectionUsage tracks layout usage");

    // 10. Blend tools (inferParams + validate)
    reg.Dispatch("blendToolAction",
                 {{"action", "inferParams"},
                  {"models", nlohmann::json::array({{{"modelId", "m1"}, {"modelName", "Amp Gain 3 Bass 6"}},
                                                    {{"modelId", "m2"}, {"modelName", "Amp Gain 8 Bass 4"}}})}});
    const auto infer = LastReply(replies, "blendToolResult");
    Check(infer["valuesByModel"]["m1"].value("gain", 0.0) == 3.0, "blendToolAction infers gain=3");
    Check(infer["valuesByModel"]["m2"].value("bass", 0.0) == 4.0, "blendToolAction infers bass=4");

    // 11. Layout preference priority (preset > keyword > effectType)
    reg.Dispatch("layoutPreferenceAction",
                 {{"action", "set"}, {"effectType", "amp_nam"}, {"scope", "effectType"}, {"layoutId", "lay-def"}});
    reg.Dispatch("layoutPreferenceAction", {{"action", "set"},
                                            {"effectType", "amp_nam"},
                                            {"scope", "keyword"},
                                            {"keyword", "marshall"},
                                            {"layoutId", "lay-kw"}});
    reg.Dispatch("layoutPreferenceAction",
                 {{"action", "resolve"}, {"effectType", "amp_nam"}, {"matchText", "Marshall JCM800"}});
    const auto prefKw = LastReply(replies, "layoutPreferenceResult");
    Check(prefKw.value("resolvedLayoutId", "") == "lay-kw", "layoutPreferenceAction keyword beats effectType");

    // 12. Patch-safe layout save preserves overlays & textLabels
    reg.Dispatch("patchEffectLayout", {{"layoutId", "lay-1"}, {"layout", {{"name", "Renamed"}}}});
    Check(savedLayouts.size() == 1, "patchEffectLayout forwards save");
    Check(savedLayouts[0]["layout"]["name"] == "Renamed", "patchEffectLayout updates name");
    Check(savedLayouts[0]["layout"]["overlays"].size() == 1, "patchEffectLayout preserves overlays");
    Check(savedLayouts[0]["layout"]["textLabels"].size() == 1, "patchEffectLayout preserves textLabels");

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "UiBackendServiceTests: all checks passed\n";
    return 0;
}
