#include "dsp/effects/CompositeEffectProcessor.h"
#include "dsp/EffectRegistry.h"
#include "presets/PresetTypesJson.h"
#include "resources/ResourceLibrary.h"
#include "util/FileIO.h"

#include <algorithm>
#include <filesystem>
#include <fstream>
#include <nlohmann/json.hpp>

namespace guitarfx
{
// ─────────────────────────────────────────────────────────────
// CompositeEffectProcessor
// ─────────────────────────────────────────────────────────────

CompositeEffectProcessor::CompositeEffectProcessor(const CompositeEffectDefinition& definition)
    : mDefinition(definition)
{
    BuildParamMap();
    mInnerExecutor.SetGraph(mDefinition.innerGraph);
}

void CompositeEffectProcessor::BuildParamMap()
{
    mParamMap.clear();

    for (const auto& ep : mDefinition.exposedParams)
    {
        mParamMap[ep.paramId] = &ep;
    }
}

void CompositeEffectProcessor::SetResourceLibrary(ResourceLibrary* library)
{
    mInnerExecutor.SetResourceLibrary(library);
}

void CompositeEffectProcessor::Prepare(double sampleRate, int maxBlockSize)
{
    mSampleRate = sampleRate;
    mMaxBlockSize = maxBlockSize;
    mInnerExecutor.Prepare(sampleRate, maxBlockSize);
    mInnerPrepared = true;
    ApplyPendingResourceOverrides();
}

void CompositeEffectProcessor::Reset()
{
    mInnerExecutor.Reset();
}

void CompositeEffectProcessor::Process(float** inputs, float** outputs, int numSamples)
{
    if (!mEnabled)
    {
        CopyStereoInputToOutput(inputs, outputs, numSamples);
        return;
    }

    // Composite effects run an inner signal graph; each exposed parameter/resource
    // is mapped onto the corresponding inner node before audio reaches this call.
    mInnerExecutor.Process(inputs, outputs, numSamples);
}

void CompositeEffectProcessor::SetParam(const std::string& key, double value)
{
    // The host tempo, which the parent graph pushes because every composite is registered as
    // wanting it: the inner graph hands it on to whatever inside is tempo-synced, as the parent
    // does for its own nodes. Without it a synced delay or tremolo inside a custom effect ran at
    // the default tempo whatever the host's.
    if (key == "bpm")
    {
        mInnerExecutor.SetTempo(value);
    }

    auto it = mParamMap.find(key);

    if (it != mParamMap.end())
    {
        const ExposedParameter* ep = it->second;

        // Clamp to the composite's public range before routing to the inner node.
        double clamped = std::clamp(value, ep->minValue, ep->maxValue);

        mInnerExecutor.SetNodeParam(ep->nodeId, ep->nodeParamKey, clamped);
    }
}

void CompositeEffectProcessor::SetConfig(const std::string& key, const std::string& value)
{
    // Config values are not currently exposed on composites.
    // Could be extended if needed to route to inner node configs.
    (void)key;
    (void)value;
}

double CompositeEffectProcessor::GetParam(const std::string& key) const
{
    auto it = mParamMap.find(key);

    if (it != mParamMap.end())
    {
        const ExposedParameter* ep = it->second;

        if (const auto* proc = mInnerExecutor.GetNodeProcessor(ep->nodeId))
        {
            return proc->GetParam(ep->nodeParamKey);
        }

        return ep->defaultValue;
    }

    return 0.0;
}

std::string CompositeEffectProcessor::GetConfig(const std::string& key) const
{
    (void)key;
    return "";
}

bool CompositeEffectProcessor::LoadResources(const std::vector<ResourceRef>& refs,
                                             const std::vector<std::filesystem::path>& /*paths*/)
{
    mPendingResourceOverrides.clear();

    if (refs.empty() || mDefinition.exposedResources.empty())
    {
        return false;
    }

    const std::size_t count = std::min(refs.size(), mDefinition.exposedResources.size());

    for (std::size_t i = 0; i < count; ++i)
    {
        const auto& surface = mDefinition.exposedResources[i];
        ResourceRef mapped = refs[i];

        if (mapped.resourceType.empty())
        {
            mapped.resourceType = surface.resourceType;
        }

        if (mapped.parameterId.empty() && !surface.parameterId.empty())
        {
            mapped.parameterId = surface.parameterId;
        }

        if (!mapped.parameterValue.has_value() && surface.parameterValue.has_value())
        {
            mapped.parameterValue = *surface.parameterValue;
        }

        if (!mapped.parameterId.empty() && mapped.parameterValue.has_value())
        {
            mapped.parameters[mapped.parameterId] = *mapped.parameterValue;
        }

        mPendingResourceOverrides.push_back({surface.nodeId, std::max(0, surface.resourceIndex), std::move(mapped)});
    }

    if (mInnerPrepared)
    {
        ApplyPendingResourceOverrides();
    }

    return !mPendingResourceOverrides.empty();
}

std::string CompositeEffectProcessor::GetType() const
{
    return mDefinition.GetEffectTypeId();
}

std::string CompositeEffectProcessor::GetCategory() const
{
    return mDefinition.category;
}

void CompositeEffectProcessor::ApplyPendingResourceOverrides()
{
    if (!mInnerPrepared || mPendingResourceOverrides.empty())
    {
        return;
    }

    std::map<std::string, std::vector<ResourceRef>> perNode;

    for (const auto& entry : mPendingResourceOverrides)
    {
        auto& slots = perNode[entry.nodeId];

        if (slots.empty())
        {
            if (const auto* innerNode = mDefinition.innerGraph.FindNode(entry.nodeId))
            {
                slots = innerNode->resources;
            }
        }

        const std::size_t idx = static_cast<std::size_t>(std::max(0, entry.resourceIndex));

        if (slots.size() <= idx)
        {
            slots.resize(idx + 1);
        }

        slots[idx] = entry.ref;
    }

    for (const auto& [nodeId, slots] : perNode)
    {
        mInnerExecutor.LoadNodeResources(nodeId, slots);
    }
}

// ─────────────────────────────────────────────────────────────
// CompositeEffectLibrary
// ─────────────────────────────────────────────────────────────

void CompositeEffectLibrary::AddDefinition(const CompositeEffectDefinition& def)
{
    if (!def.IsValid())
    {
        return;
    }

    // Replace existing definition with same ID
    auto it = std::find_if(mDefinitions.begin(), mDefinitions.end(), [&](const auto& d) { return d.id == def.id; });

    if (it != mDefinitions.end())
    {
        UnregisterDefinition(it->id);
        *it = def;
    }
    else
    {
        mDefinitions.push_back(def);
    }

    RegisterDefinition(def);
}

void CompositeEffectLibrary::RemoveDefinition(const std::string& id)
{
    UnregisterDefinition(id);
    mDefinitions.erase(
        std::remove_if(mDefinitions.begin(), mDefinitions.end(), [&](const auto& d) { return d.id == id; }),
        mDefinitions.end());
}

const CompositeEffectDefinition* CompositeEffectLibrary::GetDefinition(const std::string& id) const
{
    for (const auto& def : mDefinitions)
    {
        if (def.id == id)
        {
            return &def;
        }
    }

    return nullptr;
}

bool CompositeEffectLibrary::HasDefinition(const std::string& id) const
{
    return GetDefinition(id) != nullptr;
}

void CompositeEffectLibrary::RegisterAll()
{
    for (const auto& def : mDefinitions)
    {
        RegisterDefinition(def);
    }
}

void CompositeEffectLibrary::RegisterDefinition(const CompositeEffectDefinition& def)
{
    auto& registry = EffectRegistry::Instance();
    const std::string typeId = def.GetEffectTypeId();

    // Don't re-register if already present
    if (registry.HasType(typeId))
    {
        return;
    }

    EffectTypeInfo info;
    info.type = typeId;
    info.displayName = def.name;
    info.category = def.category;
    info.description = def.description;
    info.requiresResource = false;
    // So the parent graph pushes the host tempo, which SetParam hands to the inner graph. An
    // inner graph with nothing synced in it ignores it at the cost of one comparison.
    info.requiresTempo = true;

    // Build parameter definitions from exposed parameters. A "log" curve is the log taper; an
    // "exp" one has no taper of its own yet, so it stays linear, as every curve was before.
    for (const auto& ep : def.exposedParams)
    {
        ParameterDef param{ep.paramId, ep.displayName, ep.defaultValue, ep.minValue, ep.maxValue, ep.unit};
        param.taper = ParseParamTaper(ep.curve).value_or(ParamTaper::Linear);
        info.parameters.push_back(std::move(param));
    }

    // Capture definition by value for the factory lambda
    CompositeEffectDefinition capturedDef = def;
    ResourceLibrary* resLib = mResourceLibrary;

    registry.Register(typeId, info, [capturedDef, resLib]() {
        auto processor = std::make_unique<CompositeEffectProcessor>(capturedDef);

        if (resLib)
        {
            processor->SetResourceLibrary(resLib);
        }

        return processor;
    });
}

void CompositeEffectLibrary::UnregisterDefinition(const std::string& id)
{
    // Build the type ID from the definition ID
    std::string typeId = "composite:" + id;
    EffectRegistry::Instance().Unregister(typeId);
}

void CompositeEffectLibrary::LoadFromDirectory(const std::filesystem::path& dir)
{
    if (!std::filesystem::exists(dir))
    {
        return;
    }

    auto loadDir = [this](const std::filesystem::path& subdir) {
        if (!std::filesystem::exists(subdir))
        {
            return;
        }

        for (const auto& entry : std::filesystem::directory_iterator(subdir))
        {
            if (!entry.is_regular_file())
            {
                continue;
            }

            if (entry.path().extension() != ".json")
            {
                continue;
            }

            try
            {
                std::ifstream file(entry.path());

                if (!file.is_open())
                {
                    continue;
                }

                nlohmann::json j = nlohmann::json::parse(file);
                CompositeEffectDefinition def = DeserializeCompositeEffectDefinition(j);

                if (def.IsValid())
                {
                    AddDefinition(def);
                }
            }
            catch (const std::exception&)
            {
                // Skip malformed definition files
                continue;
            }
        }
    };

    loadDir(dir / "factory");
    loadDir(dir / "user");
}

namespace
{
bool IsSafeCompositeFilenameId(const std::string& id)
{
    if (id.empty() || id.size() > 128 || id.front() == '.' || id.back() == '.' || id.find("..") != std::string::npos)
    {
        return false;
    }

    for (unsigned char ch : id)
    {
        const bool ok = (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z') || (ch >= '0' && ch <= '9') ||
                        ch == '-' || ch == '_' || ch == '.';

        if (!ok)
        {
            return false;
        }
    }

    return true;
}
} // namespace

bool CompositeEffectLibrary::SaveDefinition(const CompositeEffectDefinition& def, const std::filesystem::path& userDir)
{
    if (!def.IsValid() || !IsSafeCompositeFilenameId(def.id))
    {
        return false;
    }

    try
    {
        std::filesystem::create_directories(userDir);
        nlohmann::json j = SerializeCompositeEffectDefinition(def);

        // Use the definition ID as filename
        std::string filename = def.id + ".json";
        std::filesystem::path filePath = userDir / filename;

        return util::WriteTextFileAtomic(filePath, j.dump(2));
    }
    catch (const std::exception&)
    {
        return false;
    }
}

bool CompositeEffectLibrary::DeleteDefinition(const std::string& id, const std::filesystem::path& userDir)
{
    if (!IsSafeCompositeFilenameId(id))
    {
        return false;
    }

    std::filesystem::path filePath = userDir / (id + ".json");

    if (std::filesystem::exists(filePath))
    {
        std::filesystem::remove(filePath);
    }

    RemoveDefinition(id);
    return true;
}
} // namespace guitarfx
