#pragma once

/**
 * AudioDevices.h - What a standalone app says about its audio devices, from the engine's
 * `audioDeviceState`: the web UI's audioDeviceAlert (ts/settings/audioDevice.ts). Settings > Audio
 * shows it with the button that fixes it; every other page shows its text under the top bar, where
 * a missing input otherwise looks just like nobody playing.
 */

#include <nlohmann/json.hpp>

#include <optional>
#include <string>

namespace guitarfx::uiclient
{
struct ClientState;

struct AudioDeviceAlert
{
    std::string text;
    std::string actionLabel, action; // a button that fixes it, if any
};

/// The one thing most worth saying about the setup, if anything. `error` is why the last request
/// was refused.
[[nodiscard]] std::optional<AudioDeviceAlert> DescribeAudioDeviceAlert(const nlohmann::json& state,
                                                                       const std::string& error);

/// Why the player is not heard, for the pages other than Settings; "" when nothing is wrong, before
/// the devices are known, and in a plugin, where the host owns them.
[[nodiscard]] std::string AudioDeviceNotice(const ClientState& state);
} // namespace guitarfx::uiclient
