#pragma once

/**
 * InputModeSettings.h — the standalone app's input mode, as the app settings store it.
 *
 * Three keys, written by setInputMode (PersistInputModeToAppSettings; the web UI's inputMode.ts
 * also writes them) and read back by ApplyPreset and at startup:
 *   inputChannel.monoMode  bool  Mono (true, the default) or two inputs (false)
 *   inputChannel.mono      int   which input Mono takes: 0 input 1, 1 input 2, 2 both summed
 *   inputChannel.dualMono  bool  with two inputs, run them as two mono chains
 *
 * In a DAW none of this applies: the track's bus decides (MultiPresetMixer::ApplyInputLayout).
 */

#include "config/AppConfig.generated.h"
#include <nlohmann/json.hpp>

#include <algorithm>

namespace guitarfx::controller_detail
{
inline constexpr const char* kInputMonoModeSettingKey = settings::kInputChannelMonoMode;
inline constexpr const char* kInputChannelSettingKey = settings::kInputChannelMono;
inline constexpr const char* kInputDualMonoSettingKey = settings::kInputChannelDualMono;

struct StoredInputMode
{
    bool monoMode = settings::kInputChannelMonoModeDefault; // so a guitar on input 1 comes through on first launch
    int inputChannel = settings::kInputChannelMonoDefault;
    bool dualMono = settings::kInputChannelDualMonoDefault;
};

inline StoredInputMode ReadStoredInputMode(const nlohmann::json& appSettings)
{
    StoredInputMode stored;

    if (!appSettings.is_object())
    {
        return stored;
    }

    if (const auto it = appSettings.find(kInputMonoModeSettingKey); it != appSettings.end() && it->is_boolean())
    {
        stored.monoMode = it->get<bool>();
    }

    if (const auto it = appSettings.find(kInputChannelSettingKey); it != appSettings.end() && it->is_number_integer())
    {
        stored.inputChannel =
            std::clamp(it->get<int>(), settings::kInputChannelMonoMin, settings::kInputChannelMonoMax);
    }

    if (const auto it = appSettings.find(kInputDualMonoSettingKey); it != appSettings.end() && it->is_boolean())
    {
        stored.dualMono = it->get<bool>();
    }

    return stored;
}
} // namespace guitarfx::controller_detail
