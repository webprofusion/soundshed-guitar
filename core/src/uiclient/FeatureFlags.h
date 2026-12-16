#pragma once

/**
 * FeatureFlags.h - The features a user can switch off (or on) in Settings > Features.
 *
 * Each is the app setting
 * "features.<key>.enabled", shared by every UI, and reads as its default until set. A native
 * UI hides what the web UI hides, so a feature switched off in one is off in both.
 */

#include "config/AppConfig.generated.h"
#include "uiclient/ClientState.h"

namespace guitarfx::uiclient
{
/// core/ui/data/features.json's, through the generated table.
using Feature = features::Id;

/// Its setting's key, its name and the line under it in Settings, and whether it is on by default.
[[nodiscard]] const features::Definition& FeatureInfo(Feature feature);
[[nodiscard]] bool IsFeatureEnabled(const ClientState& state, Feature feature);
} // namespace guitarfx::uiclient
