/**
 * UiCommandsBackend.cpp — Thin Nano Q client forwards to the shared C++ backend services
 * (UiBackendService, UiBackendBlendLayoutService, ToneSharingBackendService,
 * RemoteDiscoveryBackendService).
 */

#include "uiclient/UiCommands.h"

namespace guitarfx::uiclient
{
void UiCommands::ValidatePreset(const std::optional<nlohmann::json>& preset)
{
    nlohmann::json payload = nlohmann::json::object();

    if (preset)
    {
        payload["preset"] = *preset;
    }

    mClient.Send("validatePreset", std::move(payload));
}

void UiCommands::CleanupPreset(const std::optional<nlohmann::json>& preset)
{
    nlohmann::json payload = nlohmann::json::object();

    if (preset)
    {
        payload["preset"] = *preset;
    }

    mClient.Send("cleanupPreset", std::move(payload));
}

void UiCommands::DuplicatePreset(const std::string& presetId, const std::string& name, const std::string& folderId)
{
    nlohmann::json payload = {{"presetId", presetId}};

    if (!name.empty())
    {
        payload["name"] = name;
    }

    if (!folderId.empty())
    {
        payload["folderId"] = folderId;
    }

    mClient.Send("duplicatePreset", std::move(payload));
}

void UiCommands::GetResourceTagFacets(const std::string& resourceType)
{
    mClient.Send("getResourceTagFacets", {{"resourceType", resourceType}});
}

void UiCommands::SaveResourceFilter(const nlohmann::json& filter)
{
    mClient.Send("saveResourceFilter", {{"filter", filter}});
}

void UiCommands::DeleteResourceFilter(const std::string& id)
{
    mClient.Send("deleteResourceFilter", {{"id", id}});
}

void UiCommands::DeleteResourceGroup(const std::string& toneId, const std::vector<std::string>& resourceIds)
{
    mClient.Send("deleteResourceGroup", {{"toneId", toneId}, {"resourceIds", resourceIds}});
}

void UiCommands::ArmControlMidiLearn(const std::string& address, const std::string& scope, const std::string& nodeId,
                                     const std::string& label, std::optional<int> mode)
{
    nlohmann::json payload = {{"address", address}, {"scope", scope}, {"label", label}};

    if (!nodeId.empty())
    {
        payload["nodeId"] = nodeId;
    }

    if (mode)
    {
        payload["mode"] = *mode;
    }

    mClient.Send("armControlMidiLearn", std::move(payload));
}

void UiCommands::ClearControlMidiLearn(const std::string& address, const std::string& scope, const std::string& nodeId)
{
    nlohmann::json payload = {{"address", address}, {"scope", scope}};

    if (!nodeId.empty())
    {
        payload["nodeId"] = nodeId;
    }

    mClient.Send("clearControlMidiLearn", std::move(payload));
}

void UiCommands::PracticeProjectAction(const nlohmann::json& payload)
{
    mClient.Send("practiceProjectAction", payload);
}

void UiCommands::ScaleGuideProgressionAction(const nlohmann::json& payload)
{
    mClient.Send("scaleGuideProgressionAction", payload);
}

void UiCommands::GetCollectionUsage()
{
    mClient.Send("getCollectionUsage", nlohmann::json::object());
}

void UiCommands::BlendToolAction(const nlohmann::json& payload)
{
    mClient.Send("blendToolAction", payload);
}

void UiCommands::LayoutPreferenceAction(const nlohmann::json& payload)
{
    mClient.Send("layoutPreferenceAction", payload);
}

void UiCommands::PatchEffectLayout(const std::string& effectType, const std::string& layoutId,
                                   const nlohmann::json& patch, const std::string& blendId)
{
    nlohmann::json payload = {{"effectType", effectType}, {"layoutId", layoutId}, {"layout", patch}};

    if (!blendId.empty())
    {
        payload["blendId"] = blendId;
    }

    mClient.Send("patchEffectLayout", std::move(payload));
}

void UiCommands::ToneSharingAction(const nlohmann::json& payload)
{
    mClient.Send("toneSharingAction", payload);
}

void UiCommands::Tone3000Action(const nlohmann::json& payload)
{
    mClient.Send("tone3000Action", payload);
}

void UiCommands::JamBackingAction(const nlohmann::json& payload)
{
    mClient.Send("jamBackingAction", payload);
}
} // namespace guitarfx::uiclient
