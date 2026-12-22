// LibraryManagerGroups.cpp - The grouping half of LibraryManager.h: the library's entries gathered
// into tones and packs, and what a pack is called when nothing names it.

#include "uiclient/LibraryManager.h"

#include "uiclient/LibraryManagerDetail.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/NameOrder.h"

#include "i18n/Strings.h"
#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::library_manager
{
using namespace detail;

namespace
{
/// The one value of a set, or `many`.
std::string OneOr(const std::set<std::string>& values, const char* many)
{
    return values.size() == 1 ? *values.begin() : std::string(many);
}
} // namespace

std::vector<ToneGroup> GroupByTone(const std::vector<Item>& items)
{
    struct Building
    {
        ToneGroup group;
        std::set<std::string> types, categories, origins;
    };

    std::map<std::string, Building> groups;
    std::vector<std::string> order;

    for (const auto& item : items)
    {
        const auto& r = *item.resource;
        std::string id = Meta(r, "toneId");
        std::string title = Meta(r, "toneTitle");

        if (id.empty())
        {
            id = Meta(r, "groupId");
        }

        if (title.empty())
        {
            title = Meta(r, "groupName");
        }

        if (id.empty() || title.empty())
        {
            continue;
        }

        const std::string key = id + ":" + title;
        auto [it, added] = groups.try_emplace(key);

        if (added)
        {
            it->second.group.groupId = id;
            it->second.group.title = title;
            it->second.group.author = Meta(r, "authorUsername");
            order.push_back(key);
        }

        it->second.types.insert(TypeLabel(item.type));
        it->second.categories.insert(Category(r));
        it->second.origins.insert(OriginLabel(Origin(r)));
        it->second.group.items.push_back(item);
    }

    std::vector<ToneGroup> out;

    for (const auto& key : order)
    {
        auto& b = groups[key];
        b.group.typeLabel = OneOr(b.types, Tr("library.mixed"));
        b.group.categoryLabel = OneOr(b.categories, Tr("library.multiple"));
        b.group.originLabel = OneOr(b.origins, Tr("library.mixed"));
        out.push_back(std::move(b.group));
    }

    std::stable_sort(out.begin(), out.end(),
                     [](const ToneGroup& a, const ToneGroup& b) { return Lower(a.title) < Lower(b.title); });
    return out;
}

std::string PackTitleFromNames(const std::vector<std::string>& names)
{
    if (names.empty())
    {
        return {};
    }

    const auto isSeparator = [](char c) {
        return c == ' ' || c == '-' || c == '_' || c == '|' || c == ':' || c == ',' || c == '(' || c == '[';
    };

    std::size_t common = names.front().size();

    for (const auto& name : names)
    {
        std::size_t i = 0;

        while (i < common && i < name.size() &&
               std::tolower(static_cast<unsigned char>(name[i])) ==
                   std::tolower(static_cast<unsigned char>(names.front()[i])))
        {
            ++i;
        }

        common = i;
    }

    // Back to a whole word, unless every name is that prefix or continues it at a separator.
    const bool wholeWord = std::all_of(names.begin(), names.end(), [&](const std::string& name) {
        return name.size() == common || isSeparator(name[common]);
    });

    if (!wholeWord)
    {
        while (common > 0 && !isSeparator(names.front()[common - 1]))
        {
            --common;
        }
    }

    while (common > 0 && isSeparator(names.front()[common - 1]))
    {
        --common;
    }

    if (common >= 3)
    {
        return names.front().substr(0, common);
    }

    // Nothing shared: a name like "Boost Pack - SD1 - 57" leads with what it belongs to.
    const auto& first = names.front();
    const auto cut = std::min(first.find(" - "), first.find(" | "));

    if (cut != std::string::npos)
    {
        const std::string head = Trim(first.substr(0, cut));

        if (head.size() >= 3)
        {
            return head;
        }
    }

    return names.size() > 1 ? Tr("common.more", {{"value", names.front()}, {"count", names.size() - 1}})
                            : names.front();
}

std::vector<PackEntry> GroupByPack(const ClientState& state, const std::vector<Item>& items,
                                   const std::string& sortMode)
{
    std::map<std::string, std::size_t> packIndex;
    std::set<std::string> untitledPacks;
    std::vector<PackEntry> entries;

    for (const auto& item : items)
    {
        const auto& r = *item.resource;
        std::string key;
        std::string title;

        std::string toneId = Trim(Meta(r, "toneId"));

        if (toneId.empty())
        {
            toneId = Trim(Meta(r, "groupId"));
        }

        if (!toneId.empty())
        {
            key = "tone:" + toneId;
            title = Trim(Meta(r, "toneTitle"));

            if (title.empty())
            {
                title = Trim(Meta(r, "groupName"));
            }

            if (title.empty())
            {
                untitledPacks.insert(key); // named from its members once they are all known
            }
        }
        else if (const std::string archive = Trim(Meta(r, "factoryArchiveKey")); !archive.empty())
        {
            key = "archive:" + archive;
            title = archive;
            std::replace(title.begin(), title.end(), '-', ' ');
            std::replace(title.begin(), title.end(), '_', ' ');
        }

        if (!key.empty())
        {
            if (const auto it = packIndex.find(key); it != packIndex.end())
            {
                auto& entry = entries[it->second];
                entry.items.push_back(item);

                if (entry.resourceType != item.type)
                {
                    entry.resourceType = "mixed";
                }

                continue;
            }

            packIndex[key] = entries.size();
        }

        PackEntry entry;
        entry.isPack = !key.empty();
        entry.packKey = std::move(key);
        entry.title = entry.isPack ? std::move(title) : (r.name.empty() ? r.id : r.name);
        entry.resourceType = item.type;
        entry.items.push_back(item);
        entries.push_back(std::move(entry));
    }

    for (auto& entry : entries)
    {
        if (entry.items.size() < 2)
        {
            entry.isPack = false;
            entry.packKey.clear();
            const auto& r = *entry.items.front().resource;
            entry.title = r.name.empty() ? r.id : r.name;
        }
        else
        {
            if (untitledPacks.count(entry.packKey) > 0)
            {
                std::vector<std::string> names;

                for (const auto& item : entry.items)
                {
                    names.push_back(item.resource->name.empty() ? item.resource->id : item.resource->name);
                }

                entry.title = PackTitleFromNames(names);
            }

            std::string firstCreator;
            bool sameCreator = true;

            for (const auto& item : entry.items)
            {
                const std::string c = ResourceCreator(*item.resource);

                if (c.empty())
                {
                    continue;
                }

                if (firstCreator.empty())
                {
                    firstCreator = c;
                }
                else if (Lower(c) != Lower(firstCreator))
                {
                    sameCreator = false;
                }
            }

            entry.creator = sameCreator ? firstCreator : std::string();
        }
    }

    // By name the packs fall in with the single entries, A to Z by title; any other sort keeps
    // the order the entries came in, a pack standing where its first member did.
    if (sortMode == "name" || sortMode.empty())
    {
        std::stable_sort(entries.begin(), entries.end(),
                         [](const PackEntry& a, const PackEntry& b) { return NameLess(a.title, b.title); });
    }

    return entries;
}
} // namespace guitarfx::uiclient::library_manager
