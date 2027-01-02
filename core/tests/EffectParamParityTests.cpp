/**
 * EffectParamParityTests.cpp — the engine's parameter names against the shared list.
 *
 * core/protocol/effect-params.json holds every name a UI may send a value under: each
 * effect's parameters, the gain of the Input and Output nodes, and the global chain's
 * paths. The engine stores or logs a name it does not know and says nothing, so a
 * misspelt one is a control that does nothing. This test holds the list to the engine;
 * nano-rune/src/param_names.rs holds the Rust UI's names to the list.
 *
 * After changing an effect's parameters, rewrite the list:
 *
 *   EffectParamParityTests --write
 */

#include "PluginController.h"
#include "dsp/EffectGuids.h"
#include "dsp/EffectRegistry.h"
#include "dsp/effects/BuiltinEffects.h"
#include "helpers/MessageThreadTestHost.h"
#include "presets/PresetTypes.h"
#include "presets/PresetTypesJson.h"

#include <algorithm>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <set>
#include <string>
#include <string_view>
#include <thread>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
int gFailures = 0;

void Fail(const std::string& what)
{
    std::cerr << "FAIL: " << what << "\n";
    ++gFailures;
}

fs::path ListPath()
{
    return fs::path(GUITARFX_TEST_RESOURCES_DIR) / ".." / ".." / "protocol" / "effect-params.json";
}

std::vector<std::string> ParamIds(const EffectTypeInfo& info)
{
    std::vector<std::string> ids;

    for (const auto& param : info.parameters)
    {
        ids.push_back(param.id);
    }

    return ids;
}

/// The paths setGlobalChainParam takes. TestGlobalPathsReachTheChain checks each one.
std::vector<std::string> GlobalChainPaths()
{
    std::vector<std::string> paths{"input.gain",    "output.gain", "doubler.enabled",
                                   "doubler.delay", "doubler.mix", "transpose.semitones"};
    const std::pair<const char*, const char*> sections[] = {{"gate", EffectGuids::kDynamicsGate},
                                                            {"pickup", EffectGuids::kPickupMatch},
                                                            {"transpose", EffectGuids::kTranspose},
                                                            {"eq", EffectGuids::kEqParametric}};

    for (const auto& [section, type] : sections)
    {
        paths.push_back(std::string(section) + ".enabled");

        if (const auto info = EffectRegistry::Instance().GetTypeInfo(type))
        {
            for (const auto& id : ParamIds(*info))
            {
                paths.push_back(std::string(section) + "." + id);
            }
        }
        else
        {
            Fail(std::string("the global ") + section + "'s effect is not registered");
        }
    }

    std::sort(paths.begin(), paths.end());
    paths.erase(std::unique(paths.begin(), paths.end()), paths.end());
    return paths;
}

nlohmann::ordered_json BuildList()
{
    nlohmann::ordered_json list;
    list["$comment"] = {"Every name a UI may send a value under: each effect's parameters by effect type, the",
                        "Input and Output nodes' gain, and the paths setGlobalChainParam takes.",
                        "EffectParamParityTests checks the engine against it, and rewrites it with --write;",
                        "nano-rune/src/param_names.rs checks the names the Rust UI uses."};
    auto& effects = list["effects"] = nlohmann::ordered_json::object();
    auto types = EffectRegistry::Instance().GetAllTypes();
    std::sort(types.begin(), types.end(), [](const auto& a, const auto& b) { return a.type < b.type; });

    for (const auto& info : types)
    {
        effects[info.type] = {{"name", info.displayName}, {"params", ParamIds(info)}};
    }

    list["routing"] = {{kNodeTypeInput, {kBoundaryGainParam}}, {kNodeTypeOutput, {kBoundaryGainParam}}};
    list["globalChain"] = GlobalChainPaths();
    return list;
}

void CheckEffects(const nlohmann::json& listed, const nlohmann::json& engine)
{
    for (const auto& [type, entry] : engine.items())
    {
        if (!listed.contains(type))
        {
            Fail(entry.at("name").get<std::string>() + " (" + type + ") is not in the list");
        }
        else if (listed.at(type) != entry)
        {
            Fail(entry.at("name").get<std::string>() + " differs: engine " + entry.dump() + ", list " +
                 listed.at(type).dump());
        }
    }

    for (const auto& [type, entry] : listed.items())
    {
        // A build without WebAssembly registers no host for it.
        if (!engine.contains(type) && type != EffectGuids::kWasmHost)
        {
            Fail(entry.at("name").get<std::string>() + " (" + type + ") is listed but not registered");
        }
    }
}

void TestListMatchesEngine(const nlohmann::json& list, const nlohmann::json& engine)
{
    CheckEffects(list.at("effects"), engine.at("effects"));

    for (const char* section : {"routing", "globalChain"})
    {
        if (list.at(section) != engine.at(section))
        {
            Fail(std::string(section) + " differs: engine " + engine.at(section).dump());
        }
    }
}

/// Sends each path two values no setting can both be at already, and expects one to move the chain.
void TestGlobalPathsReachTheChain(const std::vector<std::string>& paths)
{
    std::error_code ec;
    const fs::path sandbox = fs::temp_directory_path() / "guitarfx-effect-param-parity-tests";
    fs::remove_all(sandbox, ec);
    fs::create_directories(sandbox);
    test::SetSettingsEnvRoot(sandbox);

    {
        test::PumpedTestHost host(sandbox, std::this_thread::get_id(), 48000.0, 256);
        PluginController controller(host);
        controller.Initialize();
        const auto chain = [&] { return nlohmann::json(controller.GetMixer().GetGlobalChainConfig()); };
        const auto moves = [&](const std::string& path) {
            const bool isSwitch = path.ends_with(".enabled");
            const auto before = chain();

            for (const double value : {-1000.0, 1000.0})
            {
                nlohmann::json message{{"type", "setGlobalChainParam"}, {"path", path}};
                message["value"] = isSwitch ? nlohmann::json(value > 0.0) : nlohmann::json(value);
                controller.HandleUIMessage(message.dump());

                if (chain() != before)
                {
                    return true;
                }
            }

            return false;
        };

        for (const auto& path : paths)
        {
            if (!moves(path))
            {
                Fail(path + " does not reach the global chain");
            }
        }

        for (const char* path : {"pickup.mix", "pickup.outputGain", "gate.gone", "input.gainDb"})
        {
            if (moves(path))
            {
                Fail(std::string(path) + " is not a path, but it moved the global chain");
            }
        }
    }

    fs::remove_all(sandbox, ec);
}
} // namespace

int main(int argc, char** argv)
{
    RegisterAllEffects();
    const auto engine = BuildList();

    if (argc > 1 && std::string_view(argv[1]) == "--write")
    {
        std::ofstream(ListPath(), std::ios::binary) << engine.dump(2) << "\n";
        std::cout << "Wrote " << fs::weakly_canonical(ListPath()).string() << "\n";
        return 0;
    }

    std::ifstream input(ListPath(), std::ios::binary);

    if (!input)
    {
        Fail("cannot open " + ListPath().string());
    }
    else
    {
        TestListMatchesEngine(nlohmann::json::parse(input), engine);
    }

    TestGlobalPathsReachTheChain(engine.at("globalChain").get<std::vector<std::string>>());

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed. If the engine is right, run EffectParamParityTests --write\n";
        return 1;
    }

    std::cout << "EffectParamParityTests passed\n";
    return 0;
}
