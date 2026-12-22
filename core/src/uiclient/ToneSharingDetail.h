/**
 * ToneSharingDetail.h - What ToneSharing.cpp, ToneSharingLinks.cpp and ToneSharingPublishing.cpp
 * share: reading the service's JSON field by field. Not part of the API (ToneSharing.h).
 */

#pragma once

#include <nlohmann/json.hpp>

#include <string>

namespace guitarfx::uiclient::tones::detail
{
inline std::string Text(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_string() ? it->get<std::string>() : std::string{};
}

// The service's JSON is read field by field with its type checked: nlohmann's value() throws
// when a key is there with another type (a null), and one odd field must not lose a page.
inline bool Flag(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_boolean() && it->get<bool>();
}

inline int Integer(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_number() ? it->get<int>() : 0;
}

inline const nlohmann::json& Array(const nlohmann::json& object, const char* key)
{
    static const nlohmann::json empty = nlohmann::json::array();

    if (!object.is_object())
    {
        return empty;
    }

    const auto it = object.find(key);
    return it != object.end() && it->is_array() ? *it : empty;
}

inline std::string Trimmed(std::string value)
{
    const auto first = value.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return value.substr(first, value.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace guitarfx::uiclient::tones::detail
