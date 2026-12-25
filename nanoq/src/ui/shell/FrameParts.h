#pragma once

// Small pieces both frames (ShellFrame.cpp, the compact one; WideFrame.cpp, the full one) build
// their bars from.

#include "config/AppConfig.generated.h"
#include "ui/UiText.h"
#include "ui/widgets/Buttons.h"
#include "uiclient/ClientState.h"
#include "uiclient/PresetBrowse.h"

#include <functional>
#include <memory>
#include <string>

namespace nanoq::ui::frame
{
// The web UI's settings for the demo clip, shared with Soundshed Guitar and Nano.
inline constexpr const char* kDemoClipSetting = guitarfx::settings::kDemoAudioSelectedId;
inline constexpr const char* kDemoRenderRateSetting = guitarfx::settings::kDemoAudioRenderSampleRate;
/// Whether Riff Library playback switches to a riff's stored preset (never used by Demo Audio).
inline constexpr const char* kRiffUsePresetSetting = guitarfx::settings::kRiffLibraryUsePresetOnPlayback;
/// The web UI's density preference (compactMode.ts): auto, compact or full.
inline constexpr const char* kDensitySetting = guitarfx::settings::kUiDensity;
// uiSettings.signalPathHeight, shared with the web UI: the chain as cards or as icon tiles, by the
// two heights its splitter has (signalPath/layout.ts).
inline constexpr int kSignalPathCards = 96;
inline constexpr int kSignalPathTiles = 48;
inline constexpr int kSignalPathTilesUpTo = 80;
/// Touch sizes (Shell::TouchSizes): auto (a touch-first device), on or off.
inline constexpr const char* kTouchControlsSetting = guitarfx::settings::kUiTouchControls;

inline bool BoolSetting(const nlohmann::json& settings, const char* key, bool fallback)
{
    return settings.contains(key) && settings[key].is_boolean() ? settings[key].get<bool>() : fallback;
}

inline double NumberSetting(const nlohmann::json& settings, const char* key, double fallback)
{
    return settings.contains(key) && settings[key].is_number() ? settings[key].get<double>() : fallback;
}

inline std::string StringSetting(const nlohmann::json& settings, const char* key, const std::string& fallback)
{
    return settings.contains(key) && settings[key].is_string() ? settings[key].get<std::string>() : fallback;
}

inline std::string PresetTitle(const guitarfx::uiclient::ClientState& state)
{
    if (const auto* summary = state.FindPresetSummary(state.activePresetId))
    {
        return summary->name;
    }

    if (state.activePreset && !state.activePreset->name.empty())
    {
        return state.activePreset->name;
    }

    return Tr("common.noPreset");
}

/// The preset pill's badge for where the preset comes from: it says why Save makes a copy of a
/// factory preset.
inline std::string SourceLabel(const std::string& source)
{
    if (source == "user")
    {
        return Tr("common.user");
    }

    if (source == "factory")
    {
        return Tr("common.factory");
    }

    if (source == "session")
    {
        return Tr("app.session");
    }

    return {};
}

/// What the preset toolbar's Save says under the pointer (presets/toolbar.ts): why it is off, or
/// that a factory preset's changes go to a copy.
inline std::string SaveTooltip(const guitarfx::uiclient::ClientState& state)
{
    if (!guitarfx::uiclient::CanSaveActivePreset(state))
    {
        return Tr("presets.noChangesToSave");
    }

    return guitarfx::uiclient::SavesActivePresetAsCopy(state) ? Tr("presets.saveThisPresetAsA")
                                                              : Tr("presets.saveChangesToThisPreset");
}

inline std::shared_ptr<IconButton> ToolButton(const Theme& theme, Icons& icons, const char* icon,
                                              std::function<void()> onClick, float size = 28.0f, float iconSize = 14.0f)
{
    auto b = std::make_shared<IconButton>(theme, icons, icon);
    b->Size(size, size).IconSize(iconSize);
    b->onClick = std::move(onClick);
    return b;
}
} // namespace nanoq::ui::frame
