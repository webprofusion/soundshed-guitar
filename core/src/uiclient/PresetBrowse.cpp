/**
 * PresetBrowse.cpp - Preset browser filtering and ordering (see PresetBrowse.h).
 */

#include "uiclient/PresetBrowse.h"

#include "dsp/EffectGuids.h"
#include "i18n/Strings.h"
#include "uiclient/FeatureFlags.h"

#include <algorithm>
#include <cctype>
#include <iterator>
#include <set>
#include <sstream>

namespace guitarfx::uiclient
{
namespace
{
std::string Lower(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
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

/// Case-insensitive, with runs of digits compared by value.
int NaturalCompare(const std::string& a, const std::string& b)
{
    std::size_t i = 0;
    std::size_t j = 0;

    while (i < a.size() && j < b.size())
    {
        const auto ca = static_cast<unsigned char>(a[i]);
        const auto cb = static_cast<unsigned char>(b[j]);

        if (std::isdigit(ca) && std::isdigit(cb))
        {
            std::size_t ei = i;
            std::size_t ej = j;

            while (ei < a.size() && std::isdigit(static_cast<unsigned char>(a[ei])))
            {
                ++ei;
            }

            while (ej < b.size() && std::isdigit(static_cast<unsigned char>(b[ej])))
            {
                ++ej;
            }

            auto na = a.substr(i, ei - i);
            auto nb = b.substr(j, ej - j);
            na.erase(0, std::min(na.find_first_not_of('0'), na.size() - 1));
            nb.erase(0, std::min(nb.find_first_not_of('0'), nb.size() - 1));

            if (na.size() != nb.size())
            {
                return na.size() < nb.size() ? -1 : 1;
            }

            if (const int c = na.compare(nb); c != 0)
            {
                return c < 0 ? -1 : 1;
            }

            i = ei;
            j = ej;
            continue;
        }

        const auto la = std::tolower(ca);
        const auto lb = std::tolower(cb);

        if (la != lb)
        {
            return la < lb ? -1 : 1;
        }

        ++i;
        ++j;
    }

    if (i < a.size())
    {
        return 1;
    }

    return j < b.size() ? -1 : 0;
}

void CollectPresetIds(const PresetFolder& folder, std::set<std::string>& ids)
{
    ids.insert(folder.presetIds.begin(), folder.presetIds.end());

    for (const auto& child : folder.children)
    {
        CollectPresetIds(child, ids);
    }
}
} // namespace

int CompareNamesNaturally(const std::string& left, const std::string& right)
{
    return NaturalCompare(left, right);
}

int ComparePresetNames(const PresetSummary& left, const PresetSummary& right)
{
    const auto leftName = Trim(left.name).empty() ? left.id : Trim(left.name);
    const auto rightName = Trim(right.name).empty() ? right.id : Trim(right.name);

    if (const int byName = NaturalCompare(leftName, rightName); byName != 0)
    {
        return byName;
    }

    return NaturalCompare(left.id, right.id);
}

namespace
{
void Flatten(const std::vector<PresetFolder>& folders, int depth, std::vector<std::pair<const PresetFolder*, int>>& out)
{
    std::vector<const PresetFolder*> sorted;

    for (const auto& f : folders)
    {
        sorted.push_back(&f);
    }

    const auto lower = [](std::string text) {
        std::transform(text.begin(), text.end(), text.begin(),
                       [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
        return text;
    };
    std::stable_sort(sorted.begin(), sorted.end(), [&lower](const PresetFolder* a, const PresetFolder* b) {
        return lower(a->name) < lower(b->name);
    });

    for (const auto* f : sorted)
    {
        out.emplace_back(f, depth);
        Flatten(f->children, depth + 1, out);
    }
}

std::string FolderPath(const std::vector<PresetFolder>& folders, const std::string& presetId, const std::string& prefix)
{
    for (const auto& f : folders)
    {
        const auto path = prefix.empty() ? f.name : prefix + " > " + f.name;

        if (std::find(f.presetIds.begin(), f.presetIds.end(), presetId) != f.presetIds.end())
        {
            return path;
        }

        if (auto inner = FolderPath(f.children, presetId, path); !inner.empty())
        {
            return inner;
        }
    }

    return {};
}
} // namespace

bool IsFactoryPresetFolder(const std::string& folderId)
{
    return folderId.starts_with("factory-archive::") || folderId.starts_with("factory-archive-folder::");
}

SaveFolderChoices ChooseSaveFolder(const std::vector<PresetFolder>& folders, const std::string& presetId,
                                   const std::string& lastFolderId)
{
    SaveFolderChoices choices;
    std::vector<int> unlisted; // the depths of the folders left out over the one being looked at

    for (const auto& [folder, depth] : FlattenPresetFolders(folders))
    {
        while (!unlisted.empty() && unlisted.back() >= depth)
        {
            unlisted.pop_back();
        }

        const bool holdsPreset = !presetId.empty() && std::find(folder->presetIds.begin(), folder->presetIds.end(),
                                                                presetId) != folder->presetIds.end();

        if (holdsPreset)
        {
            choices.selected = folder->id;
        }

        if (holdsPreset || !IsFactoryPresetFolder(folder->id))
        {
            choices.folders.emplace_back(folder, depth - static_cast<int>(unlisted.size()));
        }
        else
        {
            unlisted.push_back(depth);
        }
    }

    if (choices.selected.empty() && !IsFactoryPresetFolder(lastFolderId) &&
        std::any_of(choices.folders.begin(), choices.folders.end(),
                    [&lastFolderId](const auto& entry) { return entry.first->id == lastFolderId; }))
    {
        choices.selected = lastFolderId;
    }

    return choices;
}

std::vector<std::pair<const PresetFolder*, int>> FlattenPresetFolders(const std::vector<PresetFolder>& folders)
{
    std::vector<std::pair<const PresetFolder*, int>> out;
    Flatten(folders, 0, out);
    return out;
}

std::string PresetFolderPath(const std::vector<PresetFolder>& folders, const std::string& presetId)
{
    return FolderPath(folders, presetId, {});
}

namespace
{
void AddFolderPaths(const std::vector<PresetFolder>& folders, const std::string& prefix,
                    std::unordered_map<std::string, std::string>& paths)
{
    for (const auto& folder : folders)
    {
        const auto path = prefix + folder.name;

        for (const auto& id : folder.presetIds)
        {
            paths.try_emplace(id, path);
        }

        AddFolderPaths(folder.children, path + " > ", paths);
    }
}
} // namespace

std::unordered_map<std::string, std::string> PresetFolderPaths(const std::vector<PresetFolder>& folders)
{
    std::unordered_map<std::string, std::string> paths;
    AddFolderPaths(folders, {}, paths);
    return paths;
}

const Setlist* ActiveSetlist(const ClientState& state)
{
    for (const auto& s : state.setlists)
    {
        if (s.id == state.activeSetlistId)
        {
            return &s;
        }
    }

    return state.setlists.empty() ? nullptr : &state.setlists.front();
}

int NextSetlistBank(const std::vector<Setlist>& setlists)
{
    int highest = 0;

    for (const auto& s : setlists)
    {
        if (s.bank)
        {
            highest = std::max(highest, *s.bank);
        }
    }

    return highest + 1;
}

std::string SetlistBankLabel(const Setlist* setlist)
{
    if (setlist == nullptr)
    {
        return Tr("common.noBank");
    }

    return setlist->bank ? Tr("common.bank", {{"bank", *setlist->bank}}) : std::string(Tr("common.unassignedBank"));
}

int FilledSetlistSlots(const std::vector<std::string>& presetIds)
{
    const auto last =
        std::find_if(presetIds.rbegin(), presetIds.rend(), [](const std::string& id) { return !id.empty(); });
    return static_cast<int>(std::distance(last, presetIds.rend()));
}

int SetlistPadCount(std::optional<int> chosen, const std::vector<std::string>& presetIds)
{
    if (chosen == 4 || chosen == 6 || chosen == 8)
    {
        return *chosen;
    }

    const int used = FilledSetlistSlots(presetIds);
    return used <= 4 ? 4 : used <= 6 ? 6 : 8;
}

int PerformancePadCount(const ClientState& state)
{
    const auto it = state.appSettings.find(kPerformancePadCountSetting);
    const auto* setlist = ActiveSetlist(state);
    return SetlistPadCount(it != state.appSettings.end() && it->is_number() ? std::optional(it->get<int>())
                                                                            : std::nullopt,
                           setlist != nullptr ? setlist->presetIds : std::vector<std::string>());
}

int PresetRating(const ClientState& state, const std::string& presetId)
{
    const auto it = state.presetRatings.find(presetId);
    return it != state.presetRatings.end() && it->is_number() ? std::clamp(it->get<int>(), 0, 5) : 0;
}

bool IsUserPresetId(const std::string& presetId)
{
    if (presetId.empty())
    {
        return false;
    }

    if (std::all_of(presetId.begin(), presetId.end(), [](unsigned char c) { return std::isdigit(c) != 0; }) ||
        presetId.rfind("user-", 0) == 0)
    {
        return true;
    }

    // A UUID, version 1 to 5 and the RFC 4122 variant: 8-4-4-4-12 hex digits.
    if (presetId.size() != 36)
    {
        return false;
    }

    for (std::size_t i = 0; i < presetId.size(); ++i)
    {
        const char c = presetId[i];

        if (i == 8 || i == 13 || i == 18 || i == 23)
        {
            if (c != '-')
            {
                return false;
            }
        }
        else if (std::isxdigit(static_cast<unsigned char>(c)) == 0)
        {
            return false;
        }
    }

    const char version = presetId[14];
    const char variant = static_cast<char>(std::tolower(static_cast<unsigned char>(presetId[19])));
    return version >= '1' && version <= '5' && (variant == '8' || variant == '9' || variant == 'a' || variant == 'b');
}

bool CanModifyActivePreset(const ClientState& state)
{
    // An archive session's presets are all its own to edit.
    if (state.presetArchiveSession)
    {
        return !state.activePresetId.empty();
    }

    const bool held = !state.activePresetId.empty() &&
                      (state.FindPresetSummary(state.activePresetId) != nullptr || state.activePreset.has_value());

    if (held && IsUserPresetId(state.activePresetId))
    {
        return true;
    }

    return IsFeatureEnabled(state, Feature::FactoryPresetArchives);
}

namespace
{
/// Settings changed in a hosted plugin's own window do not count as unsaved, since plugins change them
/// on their own too, so Save stays on for a preset with one.
bool HasHostedPlugin(const Preset& preset)
{
    const auto has = [](const SignalGraph& graph) {
        return std::any_of(graph.nodes.begin(), graph.nodes.end(),
                           [](const GraphNode& node) { return node.type == EffectGuids::kPluginHost; });
    };
    return has(preset.graph) || std::any_of(preset.scenes.begin(), preset.scenes.end(),
                                            [&has](const PresetScene& scene) { return has(scene.graph); });
}
} // namespace

bool CanSaveActivePreset(const ClientState& state)
{
    return state.activePreset.has_value() &&
           (state.activePresetDirty || state.FindPresetSummary(state.activePresetId) == nullptr ||
            HasHostedPlugin(*state.activePreset));
}

bool SavesActivePresetAsCopy(const ClientState& state)
{
    const auto* summary = state.FindPresetSummary(state.activePresetId);
    return summary == nullptr || summary->source != "user";
}

std::string NextUnsavedPreset(const ClientState& state, const std::string& rigId)
{
    const auto unsaved = [&state](const std::string& id) {
        // The one being edited has its own flag, which follows each change as it is made.
        if (id == state.activePresetId)
        {
            return state.activePresetDirty;
        }

        const auto slot = state.mixer.slots.find(id);
        return slot != state.mixer.slots.end() && slot->second.unsaved;
    };

    if (!rigId.empty())
    {
        return unsaved(rigId) ? rigId : std::string();
    }

    if (!state.activePresetId.empty() && unsaved(state.activePresetId))
    {
        return state.activePresetId;
    }

    for (const auto& id : state.mixer.activePresetIds)
    {
        if (unsaved(id))
        {
            return id;
        }
    }

    return {};
}

bool IsPresetFavorite(const ClientState& state, const std::string& presetId)
{
    return std::find(state.presetFavorites.begin(), state.presetFavorites.end(), presetId) !=
           state.presetFavorites.end();
}

const PresetFolder* FindPresetFolder(const std::vector<PresetFolder>& folders, const std::string& id)
{
    for (const auto& folder : folders)
    {
        if (folder.id == id)
        {
            return &folder;
        }

        if (const auto* found = FindPresetFolder(folder.children, id))
        {
            return found;
        }
    }

    return nullptr;
}

PresetSourceFilter ParsePresetSourceFilter(const std::string& value)
{
    const auto normalized = Lower(Trim(value));

    if (normalized == "user")
    {
        return PresetSourceFilter::User;
    }

    if (normalized == "factory")
    {
        return PresetSourceFilter::Factory;
    }

    return PresetSourceFilter::All;
}

const char* PresetSourceFilterValue(PresetSourceFilter filter)
{
    switch (filter)
    {
    case PresetSourceFilter::User:
        return "user";
    case PresetSourceFilter::Factory:
        return "factory";
    case PresetSourceFilter::All:
    default:
        return "all";
    }
}

PresetSourceFilter ActivePresetSourceFilter(const ClientState& state)
{
    const auto it = state.appSettings.find(kPresetSourceFilterSetting);

    if (it != state.appSettings.end() && it->is_string())
    {
        return ParsePresetSourceFilter(it->get<std::string>());
    }

    return PresetSourceFilter::All;
}

PresetSort ParsePresetSort(const std::string& value)
{
    return value == "rating" ? PresetSort::Rating : PresetSort::Name;
}

const char* PresetSortValue(PresetSort sort)
{
    return sort == PresetSort::Rating ? "rating" : "name";
}

PresetSort ActivePresetSort(const ClientState& state)
{
    const auto it = state.appSettings.find(settings::kPresetsSort);
    return it != state.appSettings.end() && it->is_string() ? ParsePresetSort(it->get<std::string>())
                                                            : PresetSort::Name;
}

std::vector<std::string> PresetSearchWords(const std::string& text)
{
    std::istringstream in(Lower(text));
    return {std::istream_iterator<std::string>(in), std::istream_iterator<std::string>()};
}

bool PresetMatchesSearch(const PresetSummary& preset, const std::string& folder, const std::vector<std::string>& words)
{
    // Joined by a line break, which no word holds, so a word cannot match across two of them.
    std::string all = preset.name + "\n" + preset.description + "\n" + folder + "\n" + preset.contents;

    for (const auto& tag : preset.tags)
    {
        all += "\n" + tag;
    }

    all = Lower(std::move(all));
    return std::all_of(words.begin(), words.end(),
                       [&all](const std::string& word) { return all.find(word) != std::string::npos; });
}

std::vector<PresetSummary> FilterPresets(const ClientState& state, const PresetQuery& query)
{
    const bool recents = query.folderId == kPresetFolderRecents;
    std::vector<PresetSummary> base;

    if (recents)
    {
        for (const auto& id : state.presetRecents)
        {
            if (const auto* summary = state.FindPresetSummary(id))
            {
                base.push_back(*summary);
            }
        }
    }
    else
    {
        base = state.presetList;
    }

    if (query.source == PresetSourceFilter::User)
    {
        std::erase_if(base, [](const PresetSummary& p) { return p.source == "factory"; });
    }
    else if (query.source == PresetSourceFilter::Factory)
    {
        std::erase_if(base, [](const PresetSummary& p) { return p.source != "factory"; });
    }

    if (query.folderId == kPresetFolderFavorites)
    {
        std::erase_if(base, [&state](const PresetSummary& p) { return !IsPresetFavorite(state, p.id); });
    }
    else if (const auto* folder = FindPresetFolder(state.presetFolders, query.folderId))
    {
        std::set<std::string> allowed;
        CollectPresetIds(*folder, allowed);
        std::erase_if(base, [&allowed](const PresetSummary& p) { return !allowed.contains(p.id); });
    }

    // Every tag chip that is on must be on the preset.
    if (!query.tags.empty())
    {
        std::erase_if(base, [&query](const PresetSummary& p) {
            return !std::all_of(query.tags.begin(), query.tags.end(), [&p](const std::string& tag) {
                return std::find(p.tags.begin(), p.tags.end(), tag) != p.tags.end();
            });
        });
    }

    if (const auto words = PresetSearchWords(query.text); !words.empty())
    {
        const auto folders = PresetFolderPaths(state.presetFolders);
        std::erase_if(base, [&](const PresetSummary& p) {
            const auto folder = folders.find(p.id);
            return !PresetMatchesSearch(p, folder != folders.end() ? folder->second : std::string(), words);
        });
    }

    if (query.sort == PresetSort::Rating)
    {
        std::stable_sort(base.begin(), base.end(), [&state](const PresetSummary& a, const PresetSummary& b) {
            const int left = PresetRating(state, a.id), right = PresetRating(state, b.id);
            return left != right ? left > right : ComparePresetNames(a, b) < 0;
        });
    }
    else if (!recents)
    {
        std::stable_sort(base.begin(), base.end(),
                         [](const PresetSummary& a, const PresetSummary& b) { return ComparePresetNames(a, b) < 0; });
    }

    return base;
}

std::vector<std::string> CompositeSlotNames(const ClientState& state, const CompositePreset& rig)
{
    std::vector<std::string> names;

    for (const auto& id : rig.presetIds)
    {
        const auto* summary = state.FindPresetSummary(id);
        names.push_back(summary != nullptr ? summary->name : id);
    }

    return names;
}

std::vector<const CompositePreset*> FilterCompositePresets(const ClientState& state, const std::string& text)
{
    const auto needle = Lower(Trim(text));
    std::vector<const CompositePreset*> kept;

    for (const auto& rig : state.mixer.compositePresets)
    {
        if (!needle.empty())
        {
            std::string haystack = rig.name + "\n" + rig.description;

            for (const auto& tag : rig.tags)
            {
                haystack += "\n" + tag;
            }

            for (const auto& name : CompositeSlotNames(state, rig))
            {
                haystack += "\n" + name;
            }

            if (Lower(haystack).find(needle) == std::string::npos)
            {
                continue;
            }
        }

        kept.push_back(&rig);
    }

    return kept;
}

std::vector<std::string> CompositePresetTags(const std::vector<CompositePreset>& rigs)
{
    std::set<std::string> tags;

    for (const auto& rig : rigs)
    {
        for (const auto& tag : rig.tags)
        {
            if (auto t = Lower(Trim(tag)); !t.empty())
            {
                tags.insert(std::move(t));
            }
        }
    }

    return {tags.begin(), tags.end()};
}

std::string SuggestPresetCopyName(const std::string& name, const std::vector<std::string>& taken)
{
    std::set<std::string> names;

    for (const auto& other : taken)
    {
        names.insert(Lower(Trim(other)));
    }

    std::string base = Trim(name);

    if (base.empty() || !names.contains(Lower(base)))
    {
        return base;
    }

    // "Crunch 2" beside a "Crunch" is that one's copy, so the next is "Crunch 3". On its own the
    // number is part of the name ("JCM 800").
    if (const auto space = base.find_last_of(' ');
        space != std::string::npos && space + 1 < base.size() &&
        std::all_of(base.begin() + static_cast<std::ptrdiff_t>(space) + 1, base.end(),
                    [](unsigned char c) { return std::isdigit(c); }))
    {
        if (const auto stem = Trim(base.substr(0, space)); names.contains(Lower(stem)))
        {
            base = stem;
        }
    }

    for (int number = 2;; ++number)
    {
        if (auto candidate = base + " " + std::to_string(number); !names.contains(Lower(candidate)))
        {
            return candidate;
        }
    }
}
} // namespace guitarfx::uiclient
