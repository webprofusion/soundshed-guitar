#include "uiclient/FeatureFlags.h"
#include "config/AppConfig.generated.h"

#include <cstddef>

namespace guitarfx::uiclient
{
const features::Definition& FeatureInfo(Feature feature)
{
    return features::kAll[static_cast<std::size_t>(feature)];
}

bool IsFeatureEnabled(const ClientState& state, Feature feature)
{
    if (feature == Feature::AlwaysOn)
    {
        return true;
    }

    const auto& info = FeatureInfo(feature);
    const auto it = state.appSettings.find(info.key);

    if (it != state.appSettings.end() && it->is_boolean())
    {
        return it->get<bool>();
    }

    if (info.legacyAdvanced)
    {
        const auto legacy = state.appSettings.find(settings::kUiAdvancedOptionsEnabled);

        if (legacy != state.appSettings.end() && legacy->is_boolean())
        {
            return legacy->get<bool>();
        }
    }

    return info.core;
}
} // namespace guitarfx::uiclient
