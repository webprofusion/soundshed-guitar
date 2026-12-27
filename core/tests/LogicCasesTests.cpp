/**
 * LogicCasesTests.cpp - The answers all three UIs must agree on (core/ui/data/logic-cases.json), as
 * the engine and Nano Q give them. The web UI's are checked by core/ui/tests/logicCases.test.ts
 * and Rune's by nano-rune/src/logic_cases.rs.
 */

#include "controller/InputModePresentation.h"
#include "dsp/EffectGuids.h"
#include "presets/PresetTypes.h"
#include "uiclient/BlendMix.h"
#include "uiclient/EffectLayouts.h"
#include "uiclient/Intonation.h"
#include "uiclient/LibraryManager.h"
#include "uiclient/NameOrder.h"
#include "uiclient/ParamFormat.h"
#include "uiclient/PracticeTool.h"
#include "uiclient/PresetBrowse.h"
#include "uiclient/TonesBrowse.h"

#include <nlohmann/json.hpp>

#include <algorithm>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <optional>
#include <string>
#include <vector>

namespace ui = guitarfx::uiclient;

namespace
{
int gFailures = 0;

/// Compared as JSON, so that a failure prints both answers whatever they are.
void Expect(const nlohmann::json& got, const nlohmann::json& wanted, const std::string& what)
{
    if (got != wanted)
    {
        std::cerr << "FAIL: " << what << ": got " << got.dump() << ", should be " << wanted.dump() << std::endl;
        ++gFailures;
    }
}

void ExpectNear(double got, double wanted, double tolerance, const std::string& what)
{
    if (std::abs(got - wanted) > tolerance)
    {
        std::cerr << "FAIL: " << what << ": got " << got << ", should be " << wanted << std::endl;
        ++gFailures;
    }
}

int Sign(int value)
{
    return (value > 0) - (value < 0);
}

void TestInputModes(const nlohmann::json& cases)
{
    namespace im = guitarfx::input_mode;

    for (const auto& item : cases)
    {
        const auto& in = item["input"];
        im::Capabilities caps;
        caps.known = true;
        caps.hostControlled = in["hostControlled"];
        caps.inputChannels = in["inputChannels"];
        caps.outputChannels = in["outputChannels"];
        caps.effectiveMode = in["effectiveMode"];
        caps.dualMonoShared = in["dualMonoShared"];
        Expect(im::Describe(im::FromId(in["mode"].get<std::string>()), caps), item["shows"],
               "input mode: " + item["name"].get<std::string>());
    }
}

void TestNames(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        const auto a = item[0].get<std::string>();
        const auto b = item[1].get<std::string>();
        Expect(Sign(ui::CompareNames(a, b)), item[2], "\"" + a + "\" against \"" + b + "\"");
        Expect(Sign(ui::CompareNames(b, a)), -item[2].get<int>(), "\"" + b + "\" against \"" + a + "\"");
    }
}

void TestParamValues(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        ui::EffectParamInfo param;
        param.unit = item["unit"];
        param.minValue = item["min"];
        param.maxValue = item["max"];
        param.step = item.value("step", 0.0);
        param.logTaper = item.value("logTaper", false);
        param.labels = item.value("labels", std::vector<std::string>{});
        const double value = item["value"];
        const auto what = item["value"].dump() + " " + param.unit;
        Expect(ui::FormatParamValue(param, value), item["text"], what);
        Expect(ui::FormatFlyoutParamValue(param, value), item["flyout"], what + " in a flyout");
    }
}

void TestLicences(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        const auto raw = item[0].get<std::string>();
        Expect(ui::NormaliseTone3000Licence(raw), item[1], "licence id of \"" + raw + "\"");
        Expect(ui::DescribeTone3000Licence(raw), item[2], "licence name of \"" + raw + "\"");
    }
}

void TestCounts(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        Expect(ui::FormatCompactCount(item[0].get<std::int64_t>()), item[1], "count " + item[0].dump());
    }
}

void TestFaders(const nlohmann::json& cases)
{
    namespace pt = ui::practice;
    const std::map<std::string, pt::Fader> faders = {{"volume", pt::Fader::Volume},
                                                     {"balance", pt::Fader::Balance},
                                                     {"speed", pt::Fader::Speed},
                                                     {"pitch", pt::Fader::Pitch}};

    for (const auto& item : cases["format"])
    {
        const auto name = item[0].get<std::string>();
        Expect(pt::FormatFader(faders.at(name), item[1].get<double>()), item[2], name + " " + item[1].dump());
    }

    for (const auto& item : cases["parse"])
    {
        const auto name = item[0].get<std::string>();
        const auto text = item[1].get<std::string>();
        const auto read = pt::ParseFader(faders.at(name), text);
        Expect(read.has_value(), !item[2].is_null(), name + " \"" + text + "\" reads as a number");

        if (read && !item[2].is_null())
        {
            ExpectNear(*read, item[2].get<double>(), 1e-9, name + " \"" + text + "\"");
        }
    }
}

void TestIntonation(const nlohmann::json& cases)
{
    namespace in = ui::intonation;
    const std::map<std::string, in::Quality> qualities = {{"excellent", in::Quality::Excellent},
                                                          {"good", in::Quality::Good},
                                                          {"fair", in::Quality::Fair},
                                                          {"poor", in::Quality::Poor}};

    for (const auto& item : cases["quality"])
    {
        Expect(in::QualityOf(item[0].get<double>()) == qualities.at(item[1].get<std::string>()), true,
               item[0].dump() + " cents is " + item[1].dump());
    }

    for (const auto& item : cases["fret"])
    {
        const auto read = in::ReadFret(item["open"].get<double>(), item["heard"].get<double>());
        const auto what = item["heard"].dump() + " Hz on a " + item["open"].dump() + " Hz string";
        Expect(read ? nlohmann::json(read->fret) : nlohmann::json(nullptr), item["fret"], what);

        if (read && item.contains("cents"))
        {
            ExpectNear(read->cents, item["cents"].get<double>(), 0.005, what + ", cents");
        }
    }

    for (const auto& item : cases["cents"])
    {
        Expect(in::FormatCents(item[0].get<double>()), item[1], item[0].dump() + " cents");
    }

    for (const auto& item : cases["advice"])
    {
        Expect(in::Advice(item[0].get<int>(), item[1].get<double>()), item[2],
               "advice for fret " + item[0].dump() + " at " + item[1].dump());
    }

    for (const auto& item : cases["string"])
    {
        std::vector<in::Fret> frets;

        for (const auto& fret : item["frets"])
        {
            const double cents = fret["cents"];
            frets.push_back({fret["fret"].get<int>(), cents, in::QualityOf(cents)});
        }

        Expect(in::StringAdvice(frets), item["says"], "advice for a string measured at " + item["frets"].dump());
    }
}

void TestBlendMix(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        std::vector<ui::BlendModelMapping> mappings;

        for (const auto& given : item["mappings"])
        {
            ui::BlendModelMapping mapping;
            mapping.parameterId = given.value("parameterId", std::string{});
            mapping.parameters = given.value("parameters", std::map<std::string, double>{});

            if (given.contains("parameterValue"))
            {
                mapping.parameterValue = given["parameterValue"].get<double>();
            }

            mappings.push_back(std::move(mapping));
        }

        const auto mix = ui::SelectBlendMix(mappings, item["target"].get<std::map<std::string, double>>(),
                                            item["blend"].get<double>(), item["snap"].get<bool>());
        auto plays = nlohmann::json::array();

        if (mix)
        {
            plays.push_back({mix->primary, std::lround(mix->primaryWeight * 100.0)});

            if (mix->secondary >= 0)
            {
                plays.push_back({mix->secondary, std::lround(mix->secondaryWeight * 100.0)});
            }
        }

        Expect(plays, item["plays"], "blend: " + item["name"].get<std::string>());
    }
}

void TestSuggestedTags(const nlohmann::json& cases)
{
    namespace lm = ui::library_manager;

    for (const auto& item : cases)
    {
        const auto& given = item["subject"];
        lm::TagSuggestionSubject subject;
        subject.name = given.value("name", std::string{});
        subject.gear = given.value("gear", std::string{});
        subject.toneType = given.value("toneType", std::string{});
        subject.folder = given.value("folder", std::string{});
        subject.tags = given.value("tags", std::vector<std::string>{});
        Expect(lm::SuggestTags(subject, item["known"].get<std::vector<std::string>>(),
                               item["siblings"].get<std::vector<std::vector<std::string>>>(), 6),
               item["tags"], "tags for \"" + subject.name + "\"");
    }
}

void TestPresetTagFilter(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        std::vector<ui::PresetSummary> presets;

        for (const auto& tags : item["tags"])
        {
            ui::PresetSummary preset;
            preset.tags = tags.get<std::vector<std::string>>();
            presets.push_back(std::move(preset));
        }

        Expect(ui::OfferedPresetTags(presets, item["chosen"].get<std::vector<std::string>>()),
               item["offers"].get<std::vector<std::pair<std::string, int>>>(),
               "preset tags: " + item["name"].get<std::string>());
    }
}

std::vector<ui::PresetFolder> FoldersFrom(const nlohmann::json& tree)
{
    std::vector<ui::PresetFolder> folders;

    for (const auto& f : tree)
    {
        folders.push_back({f["id"], f["name"], FoldersFrom(f["children"]), f["presetIds"]});
    }

    return folders;
}

void TestPresetSearch(const nlohmann::json& cases)
{
    const auto& from = cases["preset"];
    ui::PresetSummary preset;
    preset.name = from["name"];
    preset.description = from["description"];
    preset.tags = from["tags"].get<std::vector<std::string>>();

    for (const auto& name : from["contents"])
    {
        preset.contents += (preset.contents.empty() ? "" : "\n") + name.get<std::string>();
    }

    for (const auto& item : cases["cases"])
    {
        const std::string query = item["query"];
        Expect(ui::PresetMatchesSearch(preset, from["folder"], ui::PresetSearchWords(query)), item["finds"],
               "presetSearch: \"" + query + "\"");
    }
}

void TestPresetSort(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        ui::ClientState state;

        for (const auto& preset : item["presets"])
        {
            ui::PresetSummary summary;
            summary.id = preset[0];
            summary.name = preset[1];
            state.presetList.push_back(summary);
            state.presetRecents.push_back(summary.id);
            state.presetRatings[summary.id] = preset[2];
        }

        ui::PresetQuery query;
        query.sort = ui::ParsePresetSort(item["sort"]);
        query.folderId = item["recents"].get<bool>() ? ui::kPresetFolderRecents : ui::kPresetFolderAll;
        auto order = nlohmann::json::array();

        for (const auto& preset : ui::FilterPresets(state, query))
        {
            order.push_back(preset.id);
        }

        Expect(order, item["order"], "presetSort: " + item["name"].get<std::string>());
    }
}

void TestSuggestedNames(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        const auto name = item[0].get<std::string>();
        Expect(ui::SuggestPresetCopyName(name, item[1].get<std::vector<std::string>>()), item[2],
               "a copy of \"" + name + "\"");
    }
}

void TestFactoryProviders(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        const auto provider = item[0].get<std::string>();
        Expect(ui::library_manager::IsFactoryProvider(provider), item[1], "provider \"" + provider + "\"");
    }
}

void TestSaveFolders(const nlohmann::json& cases)
{
    const auto tree = FoldersFrom(cases["tree"]);

    for (const auto& item : cases["cases"])
    {
        const auto choices = ui::ChooseSaveFolder(
            tree, item["presetId"].is_string() ? item["presetId"].get<std::string>() : std::string(), item["last"]);
        auto offers = nlohmann::json::array();

        for (const auto& [folder, depth] : choices.folders)
        {
            offers.push_back({folder->id, depth});
        }

        Expect(offers, item["offers"], "save folders: " + item["name"].get<std::string>());
        Expect(choices.selected, item["selected"], "save folder: " + item["name"].get<std::string>());
    }
}

void TestRecorderInput(const nlohmann::json& cases)
{
    namespace im = guitarfx::input_mode;

    for (const auto& item : cases)
    {
        im::Capabilities caps;
        caps.hostControlled = item["hostControlled"];
        caps.effectiveMode = item["effectiveMode"];
        Expect(im::HeardName(im::FromId(item["mode"]), caps), item["hears"], "recorder input: " + item.dump());
    }
}

void TestSavedFilters(const nlohmann::json& cases)
{
    namespace lm = ui::library_manager;

    for (const auto& item : cases)
    {
        const auto filters = lm::ParseSavedFilters(item["setting"]);
        auto says = nlohmann::json::array();

        for (const auto& saved : filters)
        {
            says.push_back(lm::DescribeFilter(saved.filter));
        }

        Expect(lm::SavedFiltersJson(filters), item["reads"], "saved filters");
        Expect(says, item["says"], "saved filters in words");
    }
}

void TestSetlistPadCount(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        const auto chosen = item["chosen"].is_number() ? std::optional<int>(item["chosen"]) : std::nullopt;
        Expect(ui::SetlistPadCount(chosen, item["slots"]), item["pads"], "pads: " + item["name"].get<std::string>());
    }
}

void TestChainOrder(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        guitarfx::SignalGraph graph;
        const auto add = [&graph](const std::string& id, const std::string& type) {
            guitarfx::GraphNode node;
            node.id = id;
            node.type = type;
            graph.nodes.push_back(node);
        };
        add("__input__", guitarfx::kNodeTypeInput);
        add("__output__", guitarfx::kNodeTypeOutput);

        if (item.contains("splitter"))
        {
            add(item["splitter"], guitarfx::EffectGuids::kSplitter);
            add(item["mixer"], guitarfx::EffectGuids::kMixer);
        }

        for (const auto& id : item["nodes"])
        {
            add(id, id);
        }

        for (const auto& edge : item["edges"])
        {
            graph.edges.push_back({edge[0], edge[1], edge[2], 0, 1.0});
        }

        auto found = ui::ChainOrder(graph);
        std::erase_if(found, [&item](const std::string& id) {
            return std::find(item["nodes"].begin(), item["nodes"].end(), id) == item["nodes"].end();
        });
        Expect(found, item["order"], "chain order: " + item["name"].get<std::string>());
    }
}

void TestStomps(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        std::vector<ui::StompNode> nodes;

        for (const auto& node : item["nodes"])
        {
            nodes.push_back({node["id"], node["category"], node["enabled"]});
        }

        auto found = nlohmann::json::array();

        for (const auto& stomp : ui::StompPads(nodes))
        {
            found.push_back({{"id", stomp.id}, {"name", stomp.name}, {"on", stomp.on}, {"nodeIds", stomp.nodeIds}});
        }

        Expect(found, item["stomps"], "stomps: " + item["name"].get<std::string>());
    }
}

void TestCustomLayout(const nlohmann::json& cases)
{
    for (const auto& item : cases)
    {
        ui::LayoutLibrary library;

        for (const auto& [key, ids] : item["layouts"].items())
        {
            for (const auto& id : ids)
            {
                ui::LayoutLibraryEntry entry;
                entry.layoutId = id.get<std::string>();
                library.byEffectType[key].push_back(std::move(entry));
            }
        }

        for (const auto& [key, id] : item["defaults"].items())
        {
            library.defaults[key] = id.get<std::string>();
        }

        const auto rules = ui::ParseLayoutPreferenceRules({{ui::kLayoutPreferencesSetting, item["rules"]}});
        const auto* entry = ui::CustomLayoutEntryFor(library, rules, {"amp", "b1", "vox ac30 top boost", "p1"});
        Expect(entry != nullptr ? nlohmann::json(entry->layoutId) : nlohmann::json(), item["uses"],
               "custom layout: " + item["name"].get<std::string>());
    }
}
} // namespace

int main()
{
    std::ifstream file(std::filesystem::path(GUITARFX_UI_DIR) / "data/logic-cases.json");
    const auto cases = nlohmann::json::parse(file);
    TestInputModes(cases["inputMode"]);
    TestNames(cases["names"]);
    TestParamValues(cases["paramValues"]);
    TestLicences(cases["licences"]);
    TestCounts(cases["counts"]);
    TestFaders(cases["faders"]);
    TestIntonation(cases["intonation"]);
    TestBlendMix(cases["blendMix"]);
    TestSuggestedTags(cases["suggestedTags"]);
    TestSavedFilters(cases["savedFilters"]);
    TestPresetTagFilter(cases["presetTagFilter"]);
    TestSaveFolders(cases["saveFolders"]);
    TestPresetSearch(cases["presetSearch"]);
    TestPresetSort(cases["presetSort"]);
    TestSuggestedNames(cases["suggestedNames"]);
    TestFactoryProviders(cases["factoryProviders"]);
    TestRecorderInput(cases["recorderInput"]);
    TestSetlistPadCount(cases["setlistPadCount"]);
    TestChainOrder(cases["chainOrder"]);
    TestStomps(cases["stomps"]);
    TestCustomLayout(cases["customLayout"]["cases"]);

    if (gFailures == 0)
    {
        std::cout << "LogicCasesTests passed" << std::endl;
    }

    return gFailures == 0 ? 0 : 1;
}
