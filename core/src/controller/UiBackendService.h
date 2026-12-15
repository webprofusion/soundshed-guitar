#pragma once

/**
 * UiBackendService.h — Shared local UI-backend operations for all UI clients
 * (WebView, Nano Q, Rust Rune).
 *
 * Centralises non-visual domain workflows so UIs stay thin and never drift:
 *   - `validatePreset`             -> `presetValidationResult`
 *   - `cleanupPreset`              -> `presetCleanupResult`
 *   - `duplicatePreset`            -> `presetDuplicated`
 *   - `getResourceTagFacets`       -> `resourceTagFacets` (counts + near-duplicate merge suggestions)
 *   - `saveResourceFilter`         -> updates `resources.savedFilters`
 *   - `deleteResourceFilter`       -> updates `resources.savedFilters`
 *   - `deleteResourceGroup`        -> deletes unused resources in a group -> `resourceGroupDeleted`
 *   - `armControlMidiLearn`        -> resolves global/preset slot + starts MIDI learn -> `midiLearnArmed`
 *   - `clearControlMidiLearn`      -> clears/removes global or preset slot MIDI mapping
 *   - `practiceProjectAction`      -> unified Practice Tool projects/loops/links/jumpBack/resetEq
 *   - `scaleGuideProgressionAction`-> CRUD for user custom progressions in `scaleGuide.progressions`
 */

#include "presets/PresetTypes.h"
#include "resources/ResourceLibrary.h"
#include "storage/LocalResourceIndex.h"

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

namespace guitarfx
{
class AutomationSlotTable;
class MessageHandlerRegistry;
class PracticeToolService;

class UiBackendService
{
  public:
    struct Callbacks
    {
        std::function<void(const std::string&)> sendToUI;
        std::function<void(const std::string&, const std::string&)> reportError;
        std::function<std::optional<nlohmann::json>(const std::string& key)> readSetting;
        std::function<void(const std::string& key, const nlohmann::json& value)> writeSetting;

        // Presets
        std::function<std::optional<Preset>()> getActivePreset;
        std::function<std::string()> getActivePresetId;
        std::function<std::optional<Preset>(const std::string& presetId)> loadPresetById;
        std::function<bool(const Preset& preset, const std::string& folderId)> saveNewPreset;
        std::function<void()> broadcastPresetsAndFolders;

        // Resources
        std::function<ResourceLibrary&()> getResourceLibrary;
        std::function<storage::LocalResourceIndex&()> getLocalResourceIndex;
        std::function<bool(const std::string& resourceId)> isResourceInUse;
        std::function<bool(const std::string& resourceId)> removeResourceById;
        std::function<void()> broadcastResourceLibrary;

        // Automation / MIDI Learn
        std::function<AutomationSlotTable&()> getAutomationSlots;
        std::function<void(const nlohmann::json& payload)> updateAutomationSlot;
        std::function<void(const nlohmann::json& payload)> removeAutomationSlot;
        std::function<void(const nlohmann::json& payload)> startMidiLearn;

        // Practice Tool
        std::function<PracticeToolService*()> getPracticeTool;
    };

    explicit UiBackendService(Callbacks callbacks);

    void RegisterMessageHandlers(MessageHandlerRegistry& registry);

  private:
    void HandleValidatePreset(const nlohmann::json& msg);
    void HandleCleanupPreset(const nlohmann::json& msg);
    void HandleDuplicatePreset(const nlohmann::json& msg);
    void HandleGetResourceTagFacets(const nlohmann::json& msg);
    void HandleSaveResourceFilter(const nlohmann::json& msg);
    void HandleDeleteResourceFilter(const nlohmann::json& msg);
    void HandleDeleteResourceGroup(const nlohmann::json& msg);
    void HandleArmControlMidiLearn(const nlohmann::json& msg);
    void HandleClearControlMidiLearn(const nlohmann::json& msg);
    void HandlePracticeProjectAction(const nlohmann::json& msg);
    void HandleScaleGuideProgressionAction(const nlohmann::json& msg);

    Callbacks mCallbacks;
};
} // namespace guitarfx
