#pragma once

/**
 * ResourceTagSupport.h — How the resource library and the local index compare and edit tags.
 * Shared by the controller files that handle either.
 */

#include "resources/ResourceLibrary.h"

#include <cctype>
#include <string>
#include <unordered_set>
#include <vector>

namespace guitarfx::controller_detail
{
/// A tag as it is compared: lower case, each run of whitespace one space, none at either end.
[[nodiscard]] inline std::string NormalizeTagKey(const std::string& raw)
{
    std::string out;
    bool inSpace = false;

    for (const char c : raw)
    {
        if (std::isspace(static_cast<unsigned char>(c)))
        {
            inSpace = true;
            continue;
        }

        if (inSpace && !out.empty())
        {
            out += ' ';
        }

        inSpace = false;
        out += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return out;
}

/// The text without the whitespace around it.
[[nodiscard]] inline std::string TrimWhitespace(const std::string& raw)
{
    const auto first = raw.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return raw.substr(first, raw.find_last_not_of(" \t\r\n") - first + 1);
}

/// A library resource's tags, each once: its own list, then any still in its "tags" metadata.
[[nodiscard]] inline std::vector<std::string> CollectEffectiveTags(const LibraryResource& res)
{
    std::vector<std::string> out;
    std::unordered_set<std::string> seen;
    const auto push = [&](const std::string& raw) {
        const auto t = TrimWhitespace(raw);
        const auto norm = NormalizeTagKey(t);

        if (!norm.empty() && seen.insert(norm).second)
        {
            out.push_back(t);
        }
    };

    for (const auto& t : res.tags)
    {
        push(t);
    }

    if (const auto it = res.metadata.find("tags"); it != res.metadata.end() && !it->second.empty())
    {
        std::string cur;

        for (const char c : it->second)
        {
            if (c == ',' || c == ';' || c == '/' || c == '|')
            {
                push(cur);
                cur.clear();
            }
            else
            {
                cur += c;
            }
        }

        push(cur);
    }

    return out;
}

/// Renames `oldTag` to `newTag` in `tags`, or removes it when `newTag` is empty. True when the
/// list changed.
inline bool ReplaceOrRemoveTag(std::vector<std::string>& tags, const std::string& oldTag, const std::string& newTag)
{
    const std::string targetNorm = NormalizeTagKey(oldTag);

    if (targetNorm.empty())
    {
        return false;
    }

    const std::string rep = TrimWhitespace(newTag);
    const std::string repNorm = NormalizeTagKey(rep);
    std::vector<std::string> next;
    std::unordered_set<std::string> seen;
    bool changed = false;

    for (const auto& raw : tags)
    {
        const auto t = TrimWhitespace(raw);
        const auto norm = NormalizeTagKey(t);

        if (norm.empty())
        {
            continue;
        }

        if (norm == targetNorm)
        {
            changed = true;

            if (!rep.empty() && seen.insert(repNorm).second)
            {
                next.push_back(rep);
            }

            continue;
        }

        if (seen.insert(norm).second)
        {
            next.push_back(t);
        }
    }

    if (changed)
    {
        tags = std::move(next);
    }

    return changed;
}

/// True for a resource the app ships, which the user's edits leave alone.
[[nodiscard]] inline bool IsBuiltInLibraryResource(const LibraryResource& res)
{
    auto provIt = res.metadata.find("provider");

    if (provIt == res.metadata.end())
    {
        provIt = res.metadata.find("source");
    }

    if (provIt != res.metadata.end())
    {
        std::string p = NormalizeTagKey(provIt->second);

        if (p == "built-in" || p == "builtin" || p == "factory")
        {
            return true;
        }
    }

    return false;
}
} // namespace guitarfx::controller_detail
