// LibraryManagerSavedFilters.cpp - The saved filters of LibraryManager.h: reading and writing the
// setting that holds them, and describing one in words.

#include "uiclient/LibraryManager.h"

#include "uiclient/LibraryManagerDetail.h"

#include "i18n/Strings.h"

#include <algorithm>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::library_manager
{
using namespace detail;

// ── Saved filters ───────────────────────────────────────────────────────────────────────────────
namespace
{
/// A setting's text, trimmed, or `fallback` for anything else.
std::string TextOr(const nlohmann::json& entry, const char* key, const char* fallback)
{
    const auto it = entry.find(key);

    if (it == entry.end() || !it->is_string())
    {
        return fallback;
    }

    const auto text = Trim(it->get<std::string>());
    return text.empty() ? std::string(fallback) : text;
}

/// The first `count` characters of UTF-8 `text`, never half of one.
std::string FirstChars(const std::string& text, std::size_t count)
{
    std::size_t at = 0;

    for (std::size_t chars = 0; at < text.size(); ++at)
    {
        if ((static_cast<unsigned char>(text[at]) & 0xC0) != 0x80 && chars++ == count)
        {
            break;
        }
    }

    return text.substr(0, at);
}

std::set<std::string> TagSet(const std::vector<std::string>& tags)
{
    std::set<std::string> keys;

    for (const auto& tag : tags)
    {
        keys.insert(Normalised(tag));
    }

    return keys;
}
} // namespace

std::vector<SavedFilter> ParseSavedFilters(const nlohmann::json& setting)
{
    std::vector<SavedFilter> filters;

    if (!setting.is_array())
    {
        return filters;
    }

    for (const auto& entry : setting)
    {
        if (!entry.is_object())
        {
            continue;
        }

        SavedFilter saved;
        saved.name = TextOr(entry, "name", "");

        if (saved.name.empty())
        {
            continue;
        }

        auto& f = saved.filter;
        f.query = TextOr(entry, "query", "");
        f.type = TextOr(entry, "type", "all");
        f.category = TextOr(entry, "category", "all");
        f.architecture = TextOr(entry, "architecture", "all");
        f.creator = TextOr(entry, "creator", "all");
        f.source = TextOr(entry, "source", "all");
        f.usage = TextOr(entry, "usage", "all");
        f.sort = TextOr(entry, "sort", "name");
        const auto favourites = entry.find("favoritesOnly");
        f.favoritesOnly = favourites != entry.end() && favourites->is_boolean() && favourites->get<bool>();

        if (const auto tags = entry.find("tags"); tags != entry.end() && tags->is_array())
        {
            for (const auto& tag : *tags)
            {
                if (tag.is_string() && !Trim(tag.get<std::string>()).empty())
                {
                    f.tags.push_back(tag.get<std::string>());
                }
            }
        }

        filters.push_back(std::move(saved));

        if (filters.size() >= kMaxSavedFilters)
        {
            break;
        }
    }

    return filters;
}

std::string SavedFilterName(const std::string& name)
{
    return FirstChars(Trim(name), kMaxSavedFilterName);
}

nlohmann::json SavedFiltersJson(const std::vector<SavedFilter>& filters)
{
    auto out = nlohmann::json::array();

    for (const auto& saved : filters)
    {
        const auto& f = saved.filter;
        out.push_back({{"name", saved.name},
                       {"query", f.query},
                       {"type", f.type},
                       {"category", f.category},
                       {"architecture", f.architecture},
                       {"creator", f.creator},
                       {"source", f.source},
                       {"usage", f.usage},
                       {"sort", f.sort},
                       {"favoritesOnly", f.favoritesOnly},
                       {"tags", f.tags}});
    }

    return out;
}

std::vector<SavedFilter> WithSavedFilter(std::vector<SavedFilter> filters, const std::string& name,
                                         const Filter& filter)
{
    SavedFilter saved;
    saved.name = SavedFilterName(name);
    saved.filter = filter;
    saved.filter.query = Trim(filter.query);

    const auto same = std::find_if(filters.begin(), filters.end(),
                                   [&saved](const SavedFilter& f) { return Lower(f.name) == Lower(saved.name); });

    if (same != filters.end())
    {
        *same = std::move(saved);
    }
    else
    {
        filters.push_back(std::move(saved));
    }

    if (filters.size() > kMaxSavedFilters)
    {
        filters.erase(filters.begin(), filters.end() - static_cast<std::ptrdiff_t>(kMaxSavedFilters));
    }

    return filters;
}

bool IsFilterActive(const Filter& filter)
{
    return !Trim(filter.query).empty() || filter.favoritesOnly || !filter.tags.empty() || filter.type != "all" ||
           filter.category != "all" || filter.architecture != "all" || filter.creator != "all" ||
           filter.source != "all" || filter.usage != "all";
}

bool SameFilter(const Filter& a, const Filter& b)
{
    return Lower(Trim(a.query)) == Lower(Trim(b.query)) && a.favoritesOnly == b.favoritesOnly && a.type == b.type &&
           a.category == b.category && a.architecture == b.architecture && a.creator == b.creator &&
           a.source == b.source && a.usage == b.usage && TagSet(a.tags) == TagSet(b.tags);
}

std::string DescribeFilter(const Filter& filter)
{
    std::vector<std::string> parts;
    const auto add = [&parts](std::string part) {
        if (!part.empty())
        {
            parts.push_back(std::move(part));
        }
    };
    const auto labelled = [](const std::string& value,
                             std::initializer_list<std::pair<const char*, const char*>> labels) {
        for (const auto& [key, label] : labels)
        {
            if (value == key)
            {
                return std::string(label);
            }
        }

        return value;
    };

    add(filter.favoritesOnly ? "\xE2\x99\xA5" : "");
    add(filter.type != "all" ? labelled(filter.type, {{"nam", Tr("common.models")}, {"ir", Tr("common.irs")}}) : "");
    add(filter.category != "all" ? filter.category : "");
    add(filter.architecture != "all" ? filter.architecture : "");
    add(filter.creator != "all" ? Tr("common.by", {{"author", filter.creator}}) : "");
    add(filter.source != "all" ? labelled(filter.source, {{"built-in", Tr("library.builtIn")},
                                                          {"local", Tr("library.local")},
                                                          {"tone3000", "Tone3000"},
                                                          {"imported", Tr("common.imported2")}})
                               : "");
    add(filter.usage != "all" ? labelled(filter.usage, {{"used", Tr("common.inUse2")},
                                                        {"unused", Tr("common.unused")},
                                                        {"missing", Tr("library.fileNotFound")}})
                              : "");

    for (const auto& tag : filter.tags)
    {
        add("#" + tag);
    }

    if (const auto query = Trim(filter.query); !query.empty())
    {
        add("\"" + query + "\"");
    }

    std::string out;

    for (const auto& part : parts)
    {
        out += (out.empty() ? "" : " ") + part;
    }

    return out.empty() ? std::string(Tr("common.everything")) : out;
}
} // namespace guitarfx::uiclient::library_manager
