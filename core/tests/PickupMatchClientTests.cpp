/**
 * PickupMatchClientTests.cpp - The global Pickup Match as the native UIs read it
 * (uiclient/PickupMatch.h), held to the web UI's pickupMatchGlobal.ts: which saved guitar the node
 * is set to, what choosing one sends, the indicator's wording, when the tab redraws, and the
 * switch-off while the feature flag is off.
 */

#include "dsp/EffectGuids.h"
#include "uiclient/PickupMatch.h"

#include <cmath>
#include <iostream>
#include <string>
#include <vector>

using namespace guitarfx;
using namespace guitarfx::uiclient;
namespace pm = guitarfx::uiclient::pickup_match;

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

EffectParamInfo Picker(const char* key, std::vector<std::string> labels, std::vector<std::string> icons)
{
    EffectParamInfo info;
    info.key = key;
    info.name = key;
    info.minValue = 0.0;
    info.maxValue = static_cast<double>(labels.size() - 1);
    info.step = 1.0;
    info.labels = std::move(labels);
    info.labelIcons = std::move(icons);
    info.control = "picker";
    return info;
}

EffectParamInfo Number(const char* key, double def)
{
    EffectParamInfo info;
    info.key = key;
    info.name = key;
    info.minValue = -12.0;
    info.maxValue = 12.0;
    info.defaultValue = def;
    return info;
}

EffectPresetInfo Guitar(const char* id, const char* name, std::map<std::string, double> parameters)
{
    EffectPresetInfo entry;
    entry.id = id;
    entry.name = name;
    entry.source = "custom";
    entry.parameters = std::move(parameters);
    return entry;
}

/// A state with Pickup Match in the catalog and the global chain, and the flag `flag`.
ClientState MakeState(bool flag, bool on)
{
    ClientState state;
    state.haveState = true;
    state.appSettings["features.pickupMatch.enabled"] = flag;

    EffectTypeInfo type;
    type.type = EffectGuids::kPickupMatch;
    type.name = "Pickup Match";
    type.parameters = {Picker("source", {"Single Coil (Bridge)", "Humbucker (Bridge)", "Custom Design"},
                              {"pickup-single", "pickup-humbucker", "pickup-custom"}),
                       Picker("target", {"Single Coil (Bridge)", "Humbucker (Bridge)", "Custom Design"},
                              {"pickup-single", "pickup-humbucker", "pickup-custom"}),
                       Number("amount", 1.0), Number("output", 0.0)};
    type.parameters[1].defaultValue = 1.0;
    state.catalog.push_back(type);

    GraphNode node;
    node.id = pm::kGlobalNodeId;
    node.type = EffectGuids::kPickupMatch;
    node.enabled = on;
    node.params = {{"source", 0.0}, {"target", 1.0}, {"amount", 1.0}, {"output", 0.0}};
    state.globalChain.preChainGraph.nodes.push_back(node);
    return state;
}

void TestNodeAndFlag()
{
    auto state = MakeState(true, false);
    Expect(pm::GlobalNode(state) != nullptr, "global_pickup is found");
    Expect(!pm::IsOn(state), "a bypassed node is off");
    Expect(pm::TabShown(state), "the flag shows the tab");
    Expect(!pm::IndicatorShown(state), "no indicator while it is off");
    Expect(!pm::ShouldSwitchOff(state), "nothing to switch off while it is off");

    state.globalChain.preChainGraph.nodes[0].enabled = true;
    Expect(pm::IndicatorShown(state), "the indicator while it is on, the flag on");

    state.appSettings["features.pickupMatch.enabled"] = false;
    Expect(!pm::TabShown(state) && !pm::IndicatorShown(state), "the flag off hides the tab and the indicator");
    Expect(pm::ShouldSwitchOff(state), "on with the flag off: switched off");
    state.haveState = false;
    Expect(!pm::ShouldSwitchOff(state), "not before the app settings arrive");

    // The fallback: the first Pickup Match of the pre-chain, whatever its id.
    auto other = MakeState(true, true);
    other.globalChain.preChainGraph.nodes[0].id = "pickup_2";
    Expect(pm::GlobalNode(other) != nullptr && pm::GlobalNode(other)->id == "pickup_2",
           "the first Pickup Match node when global_pickup is missing");
    other.globalChain.preChainGraph.nodes[0].type = "something-else";
    Expect(pm::GlobalNode(other) == nullptr && !pm::IsOn(other), "no node: nothing on");
}

void TestParamValue()
{
    auto state = MakeState(true, true);
    const auto& params = pm::Params(state);
    Expect(params.size() == 4, "the catalog's parameters");
    auto& node = state.globalChain.preChainGraph.nodes[0];
    node.params.erase("output");
    Expect(pm::ParamValue(&node, params[3]) == 0.0, "a missing value reads as the default");
    node.params["amount"] = 0.25;
    Expect(pm::ParamValue(&node, params[2]) == 0.25, "a stored value");
    Expect(pm::ParamValue(nullptr, params[2]) == 1.0, "no node: the default");
}

void TestMatching()
{
    auto state = MakeState(true, true);
    auto& list = state.customEffectPresets[EffectGuids::kPickupMatch];
    list.push_back(Guitar("g1", "Tele", {{"source", 0.0}, {"target", 1.0}, {"amount", 1.0}, {"output", 0.0}}));
    list.push_back(Guitar("g2", "Les Paul", {{"source", 1.0}, {"target", 0.0}}));
    list.push_back(Guitar("g3", "guitar 10", {{"source", 0.0}}));
    list.push_back(Guitar("g4", "Guitar 9", {}));

    const auto sorted = pm::SavedGuitars(state);
    Expect(sorted.size() == 4, "four saved guitars");
    Expect(sorted[0]->name == "Guitar 9" && sorted[1]->name == "guitar 10" && sorted[2]->name == "Les Paul" &&
               sorted[3]->name == "Tele",
           "in name order, numbers by value, ignoring case");

    Expect(pm::GuitarMatches(state, list[0]), "every saved value equal: a match");
    Expect(!pm::GuitarMatches(state, list[1]), "a differing value: no match");
    Expect(pm::GuitarMatches(state, list[2]), "parameters the entry lacks are not compared");
    Expect(!pm::GuitarMatches(state, list[3]), "nothing compared: no match");

    // Within 1e-6 still matches; past it, not.
    auto& node = state.globalChain.preChainGraph.nodes[0];
    node.params["amount"] = 1.0 + 5e-7;
    Expect(pm::GuitarMatches(state, list[0]), "a difference within 1e-6 matches");
    node.params["amount"] = 1.0 + 5e-6;
    Expect(!pm::GuitarMatches(state, list[0]), "a difference past 1e-6 does not");

    // The current one is the first match in the stored order.
    Expect(pm::CurrentGuitar(state) != nullptr && pm::CurrentGuitar(state)->id == "g3",
           "the first stored guitar the node matches");
    node.params["amount"] = 1.0;
    Expect(pm::CurrentGuitar(state)->id == "g1", "Tele, stored first, once it matches again");
    node.params["source"] = 2.0;
    Expect(pm::CurrentGuitar(state) == nullptr, "none matches: unsaved settings");

    // An entry's non-finite value is not a saved value.
    list.push_back(Guitar("g5", "Odd", {{"source", std::nan("")}, {"target", 1.0}}));
    Expect(pm::GuitarMatches(state, list.back()), "a NaN saved value is skipped, not compared");
}

void TestChangesAndSave()
{
    auto state = MakeState(true, true);
    const auto lesPaul = Guitar("g2", "Les Paul", {{"source", 1.0}, {"target", 1.0}, {"extra", 3.0}});
    const auto changes = pm::GuitarChanges(state, lesPaul);
    Expect(changes.size() == 1 && changes[0].first == "source" && changes[0].second == 1.0,
           "only the differing setting is sent, and nothing the effect does not have");

    const auto all = pm::SaveParameters(state);
    Expect(all.size() == 4 && all.at("target") == 1.0 && all.at("amount") == 1.0, "a save sends every parameter");

    state.customEffectPresets[EffectGuids::kPickupMatch].push_back(Guitar("g1", "Tele", {{"source", 0.0}}));
    Expect(pm::GuitarNameTaken(state, "Tele"), "an existing name is taken");
    Expect(pm::GuitarNameTaken(state, "  Tele "), "trimmed first");
    Expect(!pm::GuitarNameTaken(state, "tele"), "names compare exactly");
}

void TestWording()
{
    auto state = MakeState(true, true);
    const auto conversion = pm::CurrentConversion(state);
    Expect(conversion.text == "Single Coil (Bridge) \xE2\x86\x92 Humbucker (Bridge)", "source then target");
    Expect(conversion.icon == "pickup-humbucker", "the target's picture");

    Expect(pm::IndicatorTitle("My Strat", "A \xE2\x86\x92 B") == "Pickup Match on: My Strat (A \xE2\x86\x92 B)",
           "a guitar and its conversion");
    Expect(pm::IndicatorTitle("My Strat", "") == "Pickup Match on: My Strat", "a guitar alone");
    Expect(pm::IndicatorTitle("", "A \xE2\x86\x92 B") == "Pickup Match on: A \xE2\x86\x92 B", "a conversion alone");
    Expect(pm::IndicatorTitle("", "") == "Pickup Match on", "neither");

    Expect(pm::IndicatorTitle(state) == "Pickup Match on: Single Coil (Bridge) \xE2\x86\x92 Humbucker (Bridge)",
           "no saved guitar: the conversion");
    state.customEffectPresets[EffectGuids::kPickupMatch].push_back(
        Guitar("g1", "Tele", {{"source", 0.0}, {"target", 1.0}}));
    Expect(pm::IndicatorAccessName(state) ==
               "Pickup Match on: Tele (Single Coil (Bridge) \xE2\x86\x92 Humbucker (Bridge)). Open its settings",
           "the accessible name says what a click does");

    // A saved guitar's own conversion, defaults for what it lacks.
    const auto saved = pm::SavedConversion(state, Guitar("g9", "Strat", {{"source", 1.0}}));
    Expect(saved.text == "Humbucker (Bridge) \xE2\x86\x92 Humbucker (Bridge)", "the saved source, the default target");

    Expect(pm::DeleteGuitarLabel(nullptr) == "Load a saved guitar to delete it", "nothing to delete");
    const auto tele = Guitar("g1", "Tele", {});
    Expect(pm::DeleteGuitarLabel(&tele) == "Delete Tele", "the current one");
}

void TestKeys()
{
    auto state = MakeState(true, true);
    const auto before = pm::LayoutKey(state);
    auto& node = state.globalChain.preChainGraph.nodes[0];
    node.params["amount"] = 0.5;
    Expect(pm::LayoutKey(state) == before, "a knob turn leaves the layout alone");
    node.params["target"] = 2.0;
    Expect(pm::LayoutKey(state) != before, "a new target changes it");
    const auto custom = pm::LayoutKey(state);
    node.params["targetDesignType"] = 1.0;
    Expect(pm::LayoutKey(state) != custom, "a design type changes it");
    const auto typed = pm::LayoutKey(state);
    node.enabled = false;
    Expect(pm::LayoutKey(state) != typed, "on/off changes it");
}
} // namespace

int main()
{
    TestNodeAndFlag();
    TestParamValue();
    TestMatching();
    TestChangesAndSave();
    TestWording();
    TestKeys();

    if (gFailures == 0)
    {
        std::cout << "PickupMatchClientTests: all passed" << std::endl;
        return 0;
    }

    std::cerr << "PickupMatchClientTests: " << gFailures << " failure(s)" << std::endl;
    return 1;
}
