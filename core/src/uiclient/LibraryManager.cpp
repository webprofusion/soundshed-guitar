#include "uiclient/LibraryManager.h"

#include "uiclient/ModelsIrs.h"
#include "uiclient/NameOrder.h"

#include "i18n/Strings.h"
#include "uiclient/ResourceIndex.h"
#include "uiclient/UiCommands.h"

#include <algorithm>
#include <cctype>
#include <initializer_list>
#include <map>
#include <set>

namespace guitarfx::uiclient::library_manager
{
namespace
{
std::string Lower(std::string text)
{
    for (auto& c : text)
    {
        c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return text;
}

std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

std::string Meta(const LibraryResource& resource, const char* key)
{
    const auto it = resource.metadata.find(key);
    return it != resource.metadata.end() && it->is_string() ? it->get<std::string>() : std::string();
}

std::string Category(const LibraryResource& resource)
{
    return resource.category.empty() ? std::string("Uncategorized") : resource.category;
}

/// The one value of a set, or `many`.
std::string OneOr(const std::set<std::string>& values, const char* many)
{
    return values.size() == 1 ? *values.begin() : std::string(many);
}

void AddSorted(std::vector<std::string>& out, std::set<std::string> values)
{
    out.assign(values.begin(), values.end());
    std::sort(out.begin(), out.end(), [](const std::string& a, const std::string& b) { return Lower(a) < Lower(b); });
}

/// normalizeLibraryFilterValue: trimmed, each run of spaces one space, lower case.
std::string Normalised(const std::string& value)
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
} // namespace

std::string Origin(const LibraryResource& resource)
{
    std::string provider = Meta(resource, "provider");

    if (provider.empty())
    {
        provider = Meta(resource, "archiveProvider");
    }

    if (provider.empty())
    {
        provider = Meta(resource, "source");
    }

    provider = Lower(Trim(provider));

    if (provider == "tone3000")
    {
        return "tone3000";
    }

    if (provider == "built-in" || provider == "builtin" || provider == "factory")
    {
        return "built-in";
    }

    if (provider == "local" || Lower(Trim(Meta(resource, "origin"))) == "folder-browser")
    {
        return "local";
    }

    static const std::set<std::string> imported{"presetarchive",  "blendarchive",  "factory-archives",
                                                "remote",         "generatedpack", "zipimport",
                                                "tonesharingapi", "imported",      "manual"};

    if (!provider.empty() && imported.contains(provider))
    {
        return "imported";
    }

    if (resource.filePath.empty())
    {
        return "unknown";
    }

    std::string path = Lower(resource.filePath);
    std::replace(path.begin(), path.end(), '\\', '/');
    const auto has = [&path](const char* part) { return path.find(part) != std::string::npos; };

    if (has("/content/tone3000/"))
    {
        return "tone3000";
    }

    if (has("/content/presetarchive/") || has("/content/blendarchive/") || has("/content/factory-archives/") ||
        has("/content/remote/") || has("/imports/"))
    {
        return "imported";
    }

    if (resource.inAppData)
    {
        return "imported";
    }

    if (has("/assets/") || has("/factory/") || has("/bundled/"))
    {
        return "built-in";
    }

    return "local";
}

std::string OriginLabel(const std::string& origin)
{
    return origin == "tone3000"   ? "Tone3000"
           : origin == "built-in" ? Tr("library.builtIn")
           : origin == "imported" ? Tr("common.imported2")
           : origin == "local"    ? Tr("library.local")
                                  : Tr("common.unknown");
}

std::string TypeLabel(const std::string& type)
{
    if (type == "nam")
    {
        return Tr("common.model");
    }

    if (type == "ir")
    {
        return Tr("common.ir");
    }

    std::string upper = type;

    for (auto& c : upper)
    {
        c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
    }

    return upper;
}

std::vector<Item> AllItems(const ClientState& state)
{
    std::vector<Item> items;
    const auto add = [&items](const std::string& type, const std::vector<LibraryResource>& resources) {
        for (const auto& r : resources)
        {
            items.push_back({&r, type});
        }
    };

    // Models, then IRs, then anything else the library holds.
    for (const char* first : {"nam", "ir"})
    {
        if (const auto it = state.resources.find(first); it != state.resources.end())
        {
            add(it->first, it->second);
        }
    }

    for (const auto& [type, resources] : state.resources)
    {
        if (type != "nam" && type != "ir")
        {
            add(type, resources);
        }
    }

    return items;
}

std::vector<Item> OfType(const std::vector<Item>& items, const std::string& type)
{
    if (type == "all")
    {
        return items;
    }

    std::vector<Item> kept;
    std::copy_if(items.begin(), items.end(), std::back_inserter(kept),
                 [&type](const Item& item) { return item.type == type; });
    return kept;
}

std::vector<std::string> Categories(const std::vector<Item>& items)
{
    std::set<std::string> values;

    for (const auto& item : items)
    {
        if (!Trim(item.resource->category).empty())
        {
            values.insert(item.resource->category);
        }
    }

    std::vector<std::string> out;
    AddSorted(out, std::move(values));
    return out;
}

std::vector<std::pair<std::string, int>> TagCounts(const std::vector<Item>& items)
{
    std::map<std::string, std::pair<std::string, int>> counts;

    for (const auto& item : items)
    {
        std::set<std::string> seenInItem;

        for (const auto& tag : ResourceTags(*item.resource))
        {
            const std::string norm = Normalised(tag);

            if (norm.empty() || !seenInItem.insert(norm).second)
            {
                continue;
            }

            auto& slot = counts[norm];

            if (slot.first.empty())
            {
                slot.first = Trim(tag);
            }

            ++slot.second;
        }
    }

    std::vector<std::pair<std::string, int>> out;
    out.reserve(counts.size());

    for (auto& [norm, pair] : counts)
    {
        out.emplace_back(std::move(pair.first), pair.second);
    }

    std::sort(out.begin(), out.end(), [](const auto& a, const auto& b) {
        if (a.second != b.second)
        {
            return a.second > b.second;
        }

        return Lower(a.first) < Lower(b.first);
    });
    return out;
}

std::vector<std::string> Creators(const std::vector<Item>& items)
{
    std::set<std::string> values;

    for (const auto& item : items)
    {
        if (const auto creator = ResourceCreator(*item.resource); !creator.empty())
        {
            values.insert(creator);
        }
    }

    std::vector<std::string> out;
    AddSorted(out, std::move(values));
    return out;
}

std::vector<std::string> Tags(const std::vector<Item>& items)
{
    std::set<std::string> values;

    for (const auto& item : items)
    {
        for (auto& tag : ResourceTags(*item.resource))
        {
            values.insert(std::move(tag));
        }
    }

    std::vector<std::string> out;
    AddSorted(out, std::move(values));
    return out;
}

std::vector<Item> Filtered(const ClientState& state, const Filter& filter)
{
    const auto query = Lower(Trim(filter.query));
    const auto creator = Lower(Trim(filter.creator));
    std::vector<std::string> wantedTags;

    for (const auto& tag : filter.tags)
    {
        wantedTags.push_back(Normalised(tag));
    }

    std::vector<Item> kept;

    for (const auto& item : OfType(AllItems(state), filter.type))
    {
        const auto& r = *item.resource;

        if (filter.category != "all" && !models_irs::SameCategory(r.category, filter.category))
        {
            continue;
        }

        if (filter.source != "all" && Origin(r) != filter.source)
        {
            continue;
        }

        if (filter.creator != "all" && Lower(ResourceCreator(r)) != creator)
        {
            continue;
        }

        if (filter.architecture != "all" && (item.type != "nam" || ResourceArchitecture(r) != filter.architecture))
        {
            continue;
        }

        if (filter.favoritesOnly && !IsLibraryResourceFavorite(state, r))
        {
            continue;
        }

        if (filter.usage == "missing")
        {
            if (!r.fileMissing)
            {
                continue;
            }
        }
        else if (filter.usage == "used" || filter.usage == "unused")
        {
            const auto usageIt = state.resourceUsage.find(item.type + ":" + r.id);
            const bool used = r.inUse || (usageIt != state.resourceUsage.end() && usageIt->second.inUse);

            if ((filter.usage == "used" && !used) || (filter.usage == "unused" && used))
            {
                continue;
            }
        }

        if (!wantedTags.empty())
        {
            std::vector<std::string> tags;

            for (const auto& tag : ResourceTags(r))
            {
                tags.push_back(Normalised(tag));
            }

            if (!std::all_of(wantedTags.begin(), wantedTags.end(), [&tags](const std::string& wanted) {
                    return std::find(tags.begin(), tags.end(), wanted) != tags.end();
                }))
            {
                continue;
            }
        }

        if (!query.empty())
        {
            std::string haystack = r.name + " " + r.id + " " + r.category + " " + r.description + " " + r.filePath +
                                   " " + ResourceCreator(r) + " " + Meta(r, "gearMake") + " " + Meta(r, "gearModel") +
                                   " " + Meta(r, "gear") + " " + Meta(r, "toneTitle");

            for (const auto& tag : ResourceTags(r))
            {
                haystack += " " + tag;
            }

            if (Lower(haystack).find(query) == std::string::npos)
            {
                continue;
            }
        }

        kept.push_back(item);
    }

    // The name order both UIs share (NameOrder.h), then the id so equal names keep one order.
    const auto byName = [](const Item& a, const Item& b) {
        const int order = CompareNames(a.resource->name, b.resource->name);
        return order != 0 ? order < 0 : a.resource->id < b.resource->id;
    };

    if (filter.sort == "recent")
    {
        const auto importedAt = [](const Item& it) -> std::string {
            if (const auto m = it.resource->metadata.find("importedAt");
                m != it.resource->metadata.end() && m->is_string())
            {
                return m->get<std::string>();
            }

            if (const auto m = it.resource->metadata.find("createdAt");
                m != it.resource->metadata.end() && m->is_string())
            {
                return m->get<std::string>();
            }

            return {};
        };
        std::stable_sort(kept.begin(), kept.end(), [&](const Item& a, const Item& b) {
            const auto ta = importedAt(a);
            const auto tb = importedAt(b);

            if (ta != tb)
            {
                return ta > tb;
            }

            return byName(a, b);
        });
    }
    else if (filter.sort == "creator")
    {
        std::stable_sort(kept.begin(), kept.end(), [&](const Item& a, const Item& b) {
            const auto ca = Lower(ResourceCreator(*a.resource));
            const auto cb = Lower(ResourceCreator(*b.resource));

            if (ca.empty() != cb.empty())
            {
                return !ca.empty();
            }

            if (ca != cb)
            {
                return ca < cb;
            }

            return byName(a, b);
        });
    }
    else if (filter.sort == "used")
    {
        const auto isUsed = [&state](const Item& it) {
            const auto u = state.resourceUsage.find(it.type + ":" + it.resource->id);
            return it.resource->inUse || (u != state.resourceUsage.end() && u->second.inUse);
        };
        std::stable_sort(kept.begin(), kept.end(), [&](const Item& a, const Item& b) {
            const bool ua = isUsed(a);
            const bool ub = isUsed(b);

            if (ua != ub)
            {
                return ua;
            }

            return byName(a, b);
        });
    }
    else if (filter.sort == "size")
    {
        std::stable_sort(kept.begin(), kept.end(), [&](const Item& a, const Item& b) {
            if (a.resource->fileSizeBytes != b.resource->fileSizeBytes)
            {
                return a.resource->fileSizeBytes > b.resource->fileSizeBytes;
            }

            return byName(a, b);
        });
    }
    else
    {
        // Plain A to Z: a favourite is found with the star filter, not by floating it.
        std::stable_sort(kept.begin(), kept.end(), byName);
    }

    return kept;
}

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

std::string RowMeta(const Item& item)
{
    const auto& r = *item.resource;
    std::string meta = TypeLabel(item.type) + " \xC2\xB7 " + Category(r) + " \xC2\xB7 " + OriginLabel(Origin(r));

    if (const auto creator = ResourceCreator(r); !creator.empty())
    {
        meta += Tr("common.by2", {{"author", creator}});
    }

    for (const auto& tag : ResourceTags(r))
    {
        meta += " #" + TruncateTagLabel(tag);
    }

    return meta;
}

std::string GroupMeta(const ToneGroup& group)
{
    std::string meta = Tr("library.models", {{"typeLabel", group.typeLabel},
                                             {"categoryLabel", group.categoryLabel},
                                             {"originLabel", group.originLabel},
                                             {"count", group.items.size()}});

    if (!group.author.empty())
    {
        meta += Tr("common.by2", {{"author", group.author}});
    }

    return meta;
}

std::string Summary(std::size_t shown, std::size_t total, bool grouped)
{
    return Tr("library.showingOfResources2",
              {{"shown", shown}, {"total", total}, {"grouped", (grouped ? " (grouped)" : "")}});
}

std::string PathActionLabel(const Item& item)
{
    if (Origin(*item.resource) != "local")
    {
        return {};
    }

    return item.resource->fileMissing ? Tr("common.setPath") : Tr("library.changePath2");
}

bool CanEdit(const Item& item)
{
    return Origin(*item.resource) != "built-in";
}

std::vector<Item> CleanupCandidates(const ClientState& state, const std::string& scope)
{
    std::vector<Item> out;

    for (const auto& item : OfType(AllItems(state), scope))
    {
        if (item.type != "nam" && item.type != "ir")
        {
            continue;
        }

        const auto& r = *item.resource;
        const auto usageIt = state.resourceUsage.find(item.type + ":" + r.id);
        const bool used = r.inUse || (usageIt != state.resourceUsage.end() && usageIt->second.inUse);

        if (used)
        {
            continue;
        }

        // Trust the engine's explicit inAppData flag when present (e.g. a local folder file
        // identified on Tone3000 is not stored in app data); fall back to origin otherwise.
        const auto origin = Origin(r);
        const bool storedByApp =
            r.inAppDataKnown ? r.inAppData : (r.inAppData || origin == "tone3000" || origin == "imported");

        if (storedByApp)
        {
            out.push_back(item);
        }
    }

    return out;
}

CleanupSummary CleanupStats(const ClientState& state, const std::string& scope)
{
    CleanupSummary summary;

    for (const auto& item : CleanupCandidates(state, scope))
    {
        ++summary.count;
        summary.bytes += item.resource->fileSizeBytes;
    }

    return summary;
}

void RemoveUnused(UiCommands& commands, const std::string& scope, const std::vector<Item>& items)
{
    std::vector<std::pair<std::string, std::string>> resources;

    for (const auto& item : items)
    {
        resources.emplace_back(item.type, item.resource->id);
    }

    commands.CleanupResourceLibrary(scope, resources, true);
}

std::string TruncateTagLabel(const std::string& tag, std::size_t maxChars)
{
    std::size_t count = 0;
    std::size_t cut = 0;

    for (std::size_t i = 0; i < tag.size();)
    {
        if (count == maxChars)
        {
            return tag.substr(0, cut) + "\xE2\x80\xA6";
        }

        const auto c = static_cast<unsigned char>(tag[i]);
        std::size_t step = 1;

        if ((c & 0xE0u) == 0xC0u)
        {
            step = 2;
        }
        else if ((c & 0xF0u) == 0xE0u)
        {
            step = 3;
        }
        else if ((c & 0xF8u) == 0xF0u)
        {
            step = 4;
        }

        i = std::min(tag.size(), i + step);
        cut = i;
        ++count;
    }

    return tag;
}

TagReplaceResult ReplaceTagInList(const std::vector<std::string>& tags, const std::string& oldTag,
                                  const std::string& newTag)
{
    TagReplaceResult result;
    const std::string targetNorm = Normalised(oldTag);
    const std::string replacement = Trim(newTag);
    const std::string repNorm = Normalised(replacement);
    std::set<std::string> seen;

    for (const auto& raw : tags)
    {
        const std::string trimmed = Trim(raw);

        if (trimmed.empty())
        {
            continue;
        }

        const std::string norm = Normalised(trimmed);

        if (norm == targetNorm)
        {
            result.changed = true;

            if (!replacement.empty() && seen.insert(repNorm).second)
            {
                result.tags.push_back(replacement);
            }

            continue;
        }

        if (seen.insert(norm).second)
        {
            result.tags.push_back(trimmed);
        }
    }

    return result;
}

bool IsBuiltInTag(const std::vector<Item>& allItems, const std::string& tag)
{
    const std::string targetNorm = Normalised(tag);

    if (targetNorm.empty())
    {
        return false;
    }

    for (const auto& item : allItems)
    {
        if (CanEdit(item))
        {
            continue;
        }

        for (const auto& t : ResourceTags(*item.resource))
        {
            if (Normalised(t) == targetNorm)
            {
                return true;
            }
        }
    }

    return false;
}

// ── Suggested tags ──────────────────────────────────────────────────────────────────────────────
namespace
{
/// Lower case, each run of anything but letters and digits as one space, and a space at each end
/// so a word is matched whole. A byte of a character past ASCII counts as a letter.
std::string AsWords(const std::string& text)
{
    std::string out = " ";

    for (const char c : text)
    {
        const auto byte = static_cast<unsigned char>(c);

        if (byte >= 0x80 || std::isalnum(byte) != 0)
        {
            out += static_cast<char>(std::tolower(byte));
        }
        else if (out.back() != ' ')
        {
            out += ' ';
        }
    }

    if (out.back() != ' ')
    {
        out += ' ';
    }

    return out;
}

/// The length the web UI counts (UTF-16 units), so a tag past ASCII scores as it does there.
int ScoreLength(const std::string& text)
{
    int length = 0;

    for (const char c : text)
    {
        const auto byte = static_cast<unsigned char>(c);
        length += (byte & 0xC0) != 0x80 ? 1 : 0;
        length += byte >= 0xF0 ? 1 : 0;
    }

    return length;
}

bool Contains(const std::string& text, const char* part)
{
    return text.find(part) != std::string::npos;
}

/// A speaker layout in `words` (" 4x12 ", " 2 x 12 "): 1, 2, 4 or 8 speakers of 8, 10, 12 or 15
/// inches, as "4x12"; empty for none.
std::string SpeakerLayout(const std::string& words)
{
    for (std::size_t i = 0; i + 1 < words.size(); ++i)
    {
        if (words[i] != ' ' || std::string("1248").find(words[i + 1]) == std::string::npos)
        {
            continue;
        }

        std::size_t at = i + 2;
        at += at < words.size() && words[at] == ' ' ? 1 : 0;

        if (at >= words.size() || words[at] != 'x')
        {
            continue;
        }

        ++at;
        at += at < words.size() && words[at] == ' ' ? 1 : 0;

        for (const char* size : {"8", "10", "12", "15"})
        {
            const std::string inches = size;

            if (words.compare(at, inches.size(), inches) == 0 && at + inches.size() < words.size() &&
                words[at + inches.size()] == ' ')
            {
                return std::string(1, words[i + 1]) + "x" + inches;
            }
        }
    }

    return {};
}

/// The voicing words, in the order they are offered.
std::vector<std::pair<const char*, bool>> Voicings(const std::string& words)
{
    return {
        {"clean", Contains(words, " clean ")},
        {"crunch", Contains(words, " crunch ")},
        {"high gain", Contains(words, " high gain ") || Contains(words, " hi gain ") || Contains(words, " higain ")},
        {"lead", Contains(words, " lead ")},
        {"rhythm", Contains(words, " rhythm ")},
        {"boost", Contains(words, " boost ") || Contains(words, " boosted ")},
        {"fuzz", Contains(words, " fuzz ")},
        {"acoustic", Contains(words, " acoustic ")},
        {"stereo", Contains(words, " stereo ")},
    };
}

constexpr std::size_t kMaxGearTagLength = 32;
} // namespace

bool IsPlaceholderGear(const std::string& gear)
{
    const auto words = AsWords(gear);
    return (Contains(words, " make ") && Contains(words, " model ")) || Contains(words, " null ") ||
           words == " unknown " || words == " n a " || words == " none " || words == " other ";
}

std::vector<std::string> SuggestTags(const TagSuggestionSubject& subject, const std::vector<std::string>& knownTags,
                                     const std::vector<std::vector<std::string>>& siblingTags, std::size_t limit)
{
    std::set<std::string> have;

    for (const auto& tag : subject.tags)
    {
        have.insert(Normalised(tag));
    }

    const std::string text = AsWords(subject.name + " " + subject.gear + " " + subject.toneType + " " + subject.folder);
    std::map<std::string, std::string> spelling;
    std::map<std::string, int> scores;

    const auto offer = [&](const std::string& tag, int score) {
        const auto key = Normalised(tag);

        if (key.empty() || have.count(key) > 0)
        {
            return;
        }

        spelling.emplace(key, Trim(tag));

        if (auto& best = scores[key]; best < score)
        {
            best = score;
        }
    };

    // The library's spelling of a tag wins over one made up here.
    for (const auto& tag : knownTags)
    {
        if (const auto key = Normalised(tag); !key.empty())
        {
            spelling.emplace(key, Trim(tag));
        }
    }

    std::map<std::string, int> siblingCounts;

    for (const auto& tags : siblingTags)
    {
        std::set<std::string> keys;

        for (const auto& tag : tags)
        {
            keys.insert(Normalised(tag));
        }

        for (const auto& key : keys)
        {
            ++siblingCounts[key];
        }
    }

    for (const auto& tags : siblingTags)
    {
        for (const auto& tag : tags)
        {
            offer(tag, 1000 + siblingCounts[Normalised(tag)]);
        }
    }

    for (const auto& tag : knownTags)
    {
        const auto spelled = AsWords(tag);
        const int length = ScoreLength(spelled);

        if (length >= 4 && text.find(spelled) != std::string::npos)
        {
            offer(tag, 500 + length);
        }
    }

    if (!Trim(subject.toneType).empty() && !IsPlaceholderGear(subject.toneType))
    {
        offer(subject.toneType, 300);
    }

    if (const auto gear = Trim(subject.gear);
        !gear.empty() && gear.size() <= kMaxGearTagLength && !IsPlaceholderGear(gear))
    {
        offer(subject.gear, 200);
    }

    if (const auto layout = SpeakerLayout(text); !layout.empty())
    {
        offer(layout, 100);
    }

    int index = 0;

    for (const auto& [tag, found] : Voicings(text))
    {
        if (found)
        {
            offer(tag, 50 - index);
        }

        ++index;
    }

    std::vector<std::pair<std::string, int>> ranked(scores.begin(), scores.end());
    std::stable_sort(ranked.begin(), ranked.end(), [](const auto& a, const auto& b) {
        return a.second != b.second ? a.second > b.second : a.first < b.first;
    });

    std::vector<std::string> out;

    for (const auto& [key, score] : ranked)
    {
        if (out.size() >= limit)
        {
            break;
        }

        const auto it = spelling.find(key);
        out.push_back(it != spelling.end() ? it->second : key);
    }

    return out;
}

std::vector<std::string> SuggestTagsForMany(const std::vector<TagSuggestionSubject>& subjects,
                                            const std::vector<std::string>& knownTags, std::size_t limit)
{
    struct Entry
    {
        std::string tag;
        int count = 0;
    };

    std::vector<Entry> entries; // in the order each was first suggested
    std::map<std::string, std::size_t> byKey;

    for (const auto& subject : subjects)
    {
        for (const auto& tag : SuggestTags(subject, knownTags, {}, 12))
        {
            const auto key = Normalised(tag);

            if (const auto it = byKey.find(key); it != byKey.end())
            {
                ++entries[it->second].count;
            }
            else
            {
                byKey[key] = entries.size();
                entries.push_back({tag, 1});
            }
        }
    }

    std::stable_sort(entries.begin(), entries.end(), [](const Entry& a, const Entry& b) { return a.count > b.count; });

    std::vector<std::string> out;

    for (const auto& entry : entries)
    {
        if (out.size() >= limit)
        {
            break;
        }

        out.push_back(entry.tag);
    }

    return out;
}

std::vector<std::string> KnownTags(const ClientState& state)
{
    std::vector<std::string> out;
    std::set<std::string> seen;

    for (const auto& item : AllItems(state))
    {
        for (const auto& tag : ResourceTags(*item.resource))
        {
            if (const auto key = Normalised(tag); !key.empty() && seen.insert(key).second)
            {
                out.push_back(tag);
            }
        }
    }

    return out;
}

TagSuggestionSubject TagSubjectFor(const Item& item)
{
    const auto& r = *item.resource;
    TagSuggestionSubject subject;
    subject.name = Trim(r.name).empty() ? r.id : Trim(r.name);
    subject.gear = Trim(Meta(r, "gearMake"));

    if (const auto model = Trim(Meta(r, "gearModel")); !model.empty())
    {
        subject.gear += (subject.gear.empty() ? "" : " ") + model;
    }

    subject.toneType = Meta(r, "toneType");
    subject.tags = ResourceTags(r);
    return subject;
}

std::string PackKeyOf(const LibraryResource& resource)
{
    // As GroupByPack keys them: a tone (or group) id first, else the archive it came in.
    auto toneId = Trim(Meta(resource, "toneId"));

    if (toneId.empty())
    {
        toneId = Trim(Meta(resource, "groupId"));
    }

    if (!toneId.empty())
    {
        return "tone:" + toneId;
    }

    const auto archive = Trim(Meta(resource, "factoryArchiveKey"));
    return archive.empty() ? std::string() : "archive:" + archive;
}

std::vector<std::string> SuggestTagsForItem(const ClientState& state, const Item& item, const std::string& name,
                                            const std::vector<std::string>& tags, std::size_t limit)
{
    auto subject = TagSubjectFor(item);
    subject.name = name;
    subject.tags = tags;
    std::vector<std::vector<std::string>> siblings;

    if (const auto packKey = PackKeyOf(*item.resource); !packKey.empty())
    {
        for (const auto& other : AllItems(state))
        {
            if (other.resource != item.resource && PackKeyOf(*other.resource) == packKey)
            {
                siblings.push_back(ResourceTags(*other.resource));
            }
        }
    }

    return SuggestTags(subject, KnownTags(state), siblings, limit);
}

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

    add(filter.favoritesOnly ? "\xE2\x98\x85" : "");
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
