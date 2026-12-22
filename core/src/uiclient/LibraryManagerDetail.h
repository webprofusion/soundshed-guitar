/**
 * LibraryManagerDetail.h - What the LibraryManager*.cpp files share: reading a resource's fields,
 * and comparing text as the web UI's filters do. Not part of the API (LibraryManager.h).
 */

#pragma once

#include "uiclient/LibraryManager.h"

#include <cctype>
#include <string>

namespace guitarfx::uiclient::library_manager::detail
{
inline std::string Lower(std::string text)
{
    for (auto& c : text)
    {
        c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return text;
}

inline std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

inline std::string Meta(const LibraryResource& resource, const char* key)
{
    const auto it = resource.metadata.find(key);
    return it != resource.metadata.end() && it->is_string() ? it->get<std::string>() : std::string();
}

inline std::string Category(const LibraryResource& resource)
{
    return resource.category.empty() ? std::string("Uncategorized") : resource.category;
}

/// normalizeLibraryFilterValue: trimmed, each run of spaces one space, lower case.
inline std::string Normalised(const std::string& value)
{
    std::string out;

    for (const char c : Trim(value))
    {
        const bool space = std::isspace(static_cast<unsigned char>(c)) != 0;

        if (space && !out.empty() && out.back() == ' ')
        {
            continue;
        }

        out += space ? ' ' : c;
    }

    return Lower(out);
}
} // namespace guitarfx::uiclient::library_manager::detail
