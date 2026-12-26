#include "uiclient/LibraryManager.h"

#include "uiclient/LibraryManagerDetail.h"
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
using namespace detail;

namespace
{
void AddSorted(std::vector<std::string>& out, std::set<std::string> values)
{
    out.assign(values.begin(), values.end());
    std::sort(out.begin(), out.end(), [](const std::string& a, const std::string& b) { return Lower(a) < Lower(b); });
}
} // namespace

bool IsFactoryProvider(const std::string& provider)
{
    static const std::set<std::string> factory{"built-in", "builtin", "factory", "factory-archives"};
    return factory.contains(Lower(Trim(provider)));
}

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
    return origin == "tone3000"   ? "TONE3000"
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
        // Plain A to Z: a favourite is found with the heart filter, not by floating it.
        std::stable_sort(kept.begin(), kept.end(), byName);
    }

    return kept;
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
    for (const char* key : {"provider", "archiveProvider", "source"})
    {
        if (const auto provider = Meta(*item.resource, key); !provider.empty())
        {
            if (IsFactoryProvider(provider))
            {
                return false;
            }

            break;
        }
    }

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
} // namespace guitarfx::uiclient::library_manager
