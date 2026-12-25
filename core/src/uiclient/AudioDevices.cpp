#include "uiclient/AudioDevices.h"

#include "i18n/Strings.h"
#include "uiclient/ClientState.h"

#include <algorithm>

namespace guitarfx::uiclient
{
namespace
{
std::string Str(const nlohmann::json& state, const char* key)
{
    const auto it = state.find(key);
    return it != state.end() && it->is_string() ? it->get<std::string>() : std::string();
}

bool On(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_boolean() && it->get<bool>();
}

bool AnyActive(const nlohmann::json& state, const char* key)
{
    const auto it = state.find(key);
    return it != state.end() && it->is_array() && std::any_of(it->begin(), it->end(), [](const nlohmann::json& group) {
               return group.is_object() && On(group, "active");
           });
}
} // namespace

std::optional<AudioDeviceAlert> DescribeAudioDeviceAlert(const nlohmann::json& s, const std::string& error)
{
    if (Str(s, "inputPermission") == "denied")
    {
        return AudioDeviceAlert{Tr("settings.microphoneAccessIsOffSo"), Tr("common.allowAccess"),
                                "requestInputPermission"};
    }

    if (!error.empty())
    {
        return AudioDeviceAlert{error, Tr("common.resetDevice"), "resetDevice"};
    }

    if (Str(s, "inputDevice").empty() && Str(s, "outputDevice").empty())
    {
        return AudioDeviceAlert{Tr("settings.noAudioDeviceIsSelected"), {}, {}};
    }

    if (!On(s, "deviceOpen"))
    {
        return AudioDeviceAlert{Tr("settings.theAudioDeviceCouldntBe"), Tr("common.retry"), "resetDevice"};
    }

    if (Str(s, "outputDevice").empty() || !AnyActive(s, "outputChannels"))
    {
        return AudioDeviceAlert{Tr("settings.noOutputIsSelectedSo"), {}, {}};
    }

    if (Str(s, "inputDevice").empty() || !AnyActive(s, "inputChannels"))
    {
        return AudioDeviceAlert{Tr("settings.noInputIsSelectedSo"), {}, {}};
    }

    return std::nullopt;
}

std::string AudioDeviceNotice(const ClientState& state)
{
    if (!state.environment.audioDeviceSettings || !state.device.known || !state.device.available)
    {
        return {};
    }

    // Without the last request's error, which belongs to the Settings page it was made on.
    const auto alert = DescribeAudioDeviceAlert(state.device.state, {});
    return alert ? alert->text : std::string();
}
} // namespace guitarfx::uiclient
