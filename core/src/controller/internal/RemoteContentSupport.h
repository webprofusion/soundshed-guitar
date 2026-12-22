#pragma once

/**
 * RemoteContentSupport.h - What RemoteContentService's files share: where the tone sharing service
 * is, the setting that holds its session, and trimming text.
 */

#include "config/AppConfig.generated.h"

#include <string>

namespace guitarfx::controller_detail
{
inline constexpr const char* kDefaultApiBaseUrl = links::kSoundshedApi;
inline constexpr const char* kToneSharingSessionKey = settings::kToneSharingSessionId;

inline std::string Trim(std::string s)
{
    const auto isSpace = [](unsigned char ch) { return std::isspace(ch) != 0; };
    s.erase(s.begin(), std::find_if_not(s.begin(), s.end(), isSpace));
    s.erase(std::find_if_not(s.rbegin(), s.rend(), isSpace).base(), s.end());
    return s;
}
} // namespace guitarfx::controller_detail
