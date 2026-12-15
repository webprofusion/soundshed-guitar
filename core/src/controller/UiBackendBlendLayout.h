#pragma once

/**
 * UiBackendBlendLayout.h — Shared backend operations for Blends, Composites, and Effect Layouts.
 *
 * Keeps WebView, Nano Q, and Rust Rune thin by owning:
 *   - `getCollectionUsage`     -> `collectionUsage` (inUse/count/usedBy for blends, composites, layouts)
 *   - `blendToolAction`        -> `blendToolResult` (matchLevels, validate, inferParams)
 *   - `layoutPreferenceAction` -> `layoutPreferenceResult` (list, set, delete, resolve)
 *   - `patchEffectLayout`      -> merge-safe layout save preserving unedited fields
 */

#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class MessageHandlerRegistry;

class UiBackendBlendLayoutService
{
  public:
    struct Callbacks
    {
        std::function<void(const std::string&)> sendToUI;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const std::string& key, const nlohmann::json& value)> writeSetting;

        std::function<ResourceLibrary&()> getResourceLibrary;
        std::function<std::vector<Preset>()> getAllPresets;
        std::function<std::optional<Preset>()> getActivePreset;
        std::function<nlohmann::json()> getBlendLibrary;
        std::function<std::optional<nlohmann::json>(const std::string& layoutId)> getLayoutById;
        std::function<void(const nlohmann::json& payload)> saveEffectLayout;
    };

    explicit UiBackendBlendLayoutService(Callbacks callbacks);

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

  private:
    void HandleGetCollectionUsage(const nlohmann::json& msg);
    void HandleBlendToolAction(const nlohmann::json& msg);
    void HandleLayoutPreferenceAction(const nlohmann::json& msg);
    void HandlePatchEffectLayout(const nlohmann::json& msg);

    Callbacks mCallbacks;
};
} // namespace guitarfx
