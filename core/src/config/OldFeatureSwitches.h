#pragma once

/**
 * OldFeatureSwitches.h - Settings > Features used to have eleven core switches. Four are left:
 * each covers what several did, and the rest of the app is always on.
 *
 * A profile, or a project, keeps the choice it holds. The one switch is off only if the user had
 * switched off every one it covers, so nothing that was in use goes missing. Which switch covers
 * which is in core/ui/data/features.json ("replaces" and "alwaysOn").
 */

#include "config/AppConfig.generated.h"

#include <map>
#include <nlohmann/json.hpp>
#include <string>

namespace guitarfx::features
{
/// Turns the old switches in these settings into the new ones, and removes them. A new switch that is
/// already set is kept. False when there were none.
inline bool ReplaceOldSwitches(nlohmann::json& settings)
{
    if (!settings.is_object())
    {
        return false;
    }

    struct Merged
    {
        bool on = false;
        bool stored = false;
    };

    std::map<std::string, Merged> merged;
    bool changed = false;

    for (const auto& old : kReplaced)
    {
        const auto it = settings.find(old.key);
        const bool stored = it != settings.end();
        // They were all on until switched off.
        const bool off = stored && it->is_boolean() && !it->get<bool>();

        auto& now = merged[old.by];
        now.on |= !off;
        now.stored |= stored;

        if (stored)
        {
            settings.erase(it);
            changed = true;
        }
    }

    for (const auto& [key, now] : merged)
    {
        if (!key.empty() && now.stored && !settings.contains(key))
        {
            settings[key] = now.on;
        }
    }

    return changed;
}
} // namespace guitarfx::features
