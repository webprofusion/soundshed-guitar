#pragma once
// Pure data & suggestion helpers for Nano Q's Edit Riff dialog (RiffEditDialog.cpp).

#include "uiclient/ClientState.h"
#include "uiclient/Riffs.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <cmath>
#include <memory>
#include <string>
#include <vector>

namespace nanoq::ui::riff_edit_detail
{
struct RenderRateOption
{
    int rate;
    const char* label;
};

inline constexpr std::array<RenderRateOption, 7> kRenderRates = {{
    {0, "Device rate"},
    {44100, "44.1 kHz"},
    {48000, "48 kHz"},
    {88200, "88.2 kHz"},
    {96000, "96 kHz"},
    {176400, "176.4 kHz"},
    {192000, "192 kHz"},
}};

inline constexpr std::array<int, 4> kTimeSigDens = {2, 4, 8, 16};

inline const std::vector<std::string>& DefaultCategories()
{
    static const std::vector<std::string> kDefaults = {"Rhythm", "Lead", "Clean", "Metal", "Rock", "Blues"};
    return kDefaults;
}

inline const std::vector<std::string>& DefaultTags()
{
    static const std::vector<std::string> kDefaults = {"intro", "verse", "chorus", "solo", "drop d", "palm-muted"};
    return kDefaults;
}

struct RiffEditDraft
{
    std::string riffId;
    std::string takeId;
    std::string title;
    std::vector<std::string> categories;
    std::vector<std::string> tags;
    std::string notes;
    bool favorite = false;
    bool used = false;
    std::string usedSongTitle;
    bool hasTake = false;
    double tempoBpm = 120.0;
    int timeSigNum = 4;
    int timeSigDen = 4;
    bool click = true;
    std::string beatPattern;
    std::string presetId;
    std::string presetName;
    bool pickingPreset = false;
    std::string presetSearch;
    double fullDurationSec = 0.0;
    float trimStart = 0.0f;
    float trimEnd = 1.0f;
    bool trimDirty = false;
    bool advanced = true;
    bool audioRequested = false;
    bool repeat = true;
    std::size_t renderRateIndex = 0;
    bool exportBusy = false;
    double lastRegionSend = 0.0;
};

inline std::string TrimText(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t");
    const auto last = text.find_last_not_of(" \t");
    return first == std::string::npos ? std::string() : text.substr(first, last - first + 1);
}

inline std::string LowerText(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char ch) { return static_cast<char>(std::tolower(ch)); });
    return text;
}

inline bool HasItemCaseInsensitive(const std::vector<std::string>& list, const std::string& item)
{
    const std::string key = LowerText(TrimText(item));

    if (key.empty())
    {
        return true;
    }

    for (const auto& existing : list)
    {
        if (LowerText(existing) == key)
        {
            return true;
        }
    }

    return false;
}

inline void AddItemsFromInput(std::vector<std::string>& list, const std::string& raw)
{
    for (const auto& item : guitarfx::uiclient::SplitRiffList(raw))
    {
        if (!HasItemCaseInsensitive(list, item))
        {
            list.push_back(item);
        }
    }
}

inline std::vector<std::string> CollectSuggestions(const guitarfx::uiclient::RiffState& riffs, bool forCategories,
                                                   const std::vector<std::string>& active)
{
    std::vector<std::string> out;
    auto pushUnique = [&](const std::string& item) {
        if (!HasItemCaseInsensitive(active, item) && !HasItemCaseInsensitive(out, item))
        {
            out.push_back(item);
        }
    };

    for (const auto& riff : riffs.riffs)
    {
        for (const auto& item : (forCategories ? riff.categories : riff.tags))
        {
            pushUnique(item);
        }
    }

    for (const auto& item : (forCategories ? DefaultCategories() : DefaultTags()))
    {
        pushUnique(item);
    }

    if (out.size() > 6)
    {
        out.resize(6);
    }

    return out;
}

inline double EffectiveFullDuration(const guitarfx::uiclient::RiffTake& take)
{
    if (take.fullDurationSec > 0.0)
    {
        return take.fullDurationSec;
    }

    const double span = std::max(0.001, take.trimEndRatio - take.trimStartRatio);
    return take.durationSec > 0.0 ? take.durationSec / span : 0.0;
}

inline int ComputeBars(double seconds, double bpm, int sigNum, int sigDen)
{
    if (seconds <= 0.0 || bpm <= 0.0 || sigNum <= 0 || sigDen <= 0)
    {
        return 1;
    }

    const double barSec = (60.0 / bpm) * (4.0 / static_cast<double>(sigDen)) * static_cast<double>(sigNum);
    return barSec > 0.0 ? std::max(1, static_cast<int>(std::lround(seconds / barSec))) : 1;
}

inline std::string ResolvePresetDisplayName(const guitarfx::uiclient::ClientState& state, const std::string& presetId,
                                            const std::string& fallbackName)
{
    if (presetId.empty())
    {
        return "None (use active preset)";
    }

    if (presetId == state.activePresetId && state.activePreset && !state.activePreset->name.empty())
    {
        return state.activePreset->name;
    }

    for (const auto& p : state.presetList)
    {
        if (p.id == presetId && !p.name.empty())
        {
            return p.name;
        }
    }

    return !fallbackName.empty() ? fallbackName : presetId;
}

inline std::vector<const guitarfx::uiclient::PresetSummary*> FilterPresetsForRiff(
    const std::vector<guitarfx::uiclient::PresetSummary>& presets, const std::string& query)
{
    const std::string q = LowerText(TrimText(query));
    std::vector<const guitarfx::uiclient::PresetSummary*> out;

    for (const auto& p : presets)
    {
        if (p.id.empty())
        {
            continue;
        }

        if (!q.empty() && LowerText(p.name).find(q) == std::string::npos &&
            LowerText(p.category).find(q) == std::string::npos)
        {
            continue;
        }

        out.push_back(&p);
    }

    std::sort(out.begin(), out.end(), [](const auto* a, const auto* b) {
        return LowerText(a->name.empty() ? a->id : a->name) < LowerText(b->name.empty() ? b->id : b->name);
    });
    return out;
}

inline std::shared_ptr<RiffEditDraft> MakeRiffEditDraft(const guitarfx::uiclient::Riff& riff, const std::string& takeId)
{
    const guitarfx::uiclient::RiffTake* take = nullptr;

    if (!takeId.empty())
    {
        for (const auto& t : riff.takes)
        {
            if (t.id == takeId)
            {
                take = &t;
                break;
            }
        }
    }

    if (take == nullptr)
    {
        take = riff.PreferredTake();
    }

    auto draft = std::make_shared<RiffEditDraft>();
    draft->riffId = riff.id;
    draft->title = riff.title;
    draft->categories = riff.categories;
    draft->tags = riff.tags;
    draft->notes = riff.notes;
    draft->favorite = riff.favorite;
    draft->used = riff.used;
    draft->usedSongTitle = riff.usedSongTitle;
    draft->advanced = take != nullptr;

    if (take != nullptr)
    {
        draft->hasTake = true;
        draft->takeId = take->id;
        draft->tempoBpm = take->tempoBpm > 0.0 ? take->tempoBpm : 120.0;
        draft->timeSigNum = std::clamp(take->timeSigNum, 1, 16);
        draft->timeSigDen = std::clamp(take->timeSigDen, 1, 16);
        draft->click = take->metronomeClickEnabled;
        draft->beatPattern = take->beatPattern;
        draft->presetId = take->presetId;
        draft->presetName = take->presetName;
        draft->fullDurationSec = EffectiveFullDuration(*take);
        draft->trimStart = static_cast<float>(std::clamp(take->trimStartRatio, 0.0, 1.0));
        draft->trimEnd = static_cast<float>(std::clamp(take->trimEndRatio, 0.0, 1.0));

        if (draft->trimEnd <= draft->trimStart)
        {
            draft->trimStart = 0.0f;
            draft->trimEnd = 1.0f;
        }
    }

    return draft;
}

inline bool SameRiffTag(const std::string& a, const std::string& b)
{
    return LowerText(TrimText(a)) == LowerText(TrimText(b));
}

inline bool HasRiffTag(const std::vector<std::string>& tags, const std::string& tag)
{
    const std::string key = LowerText(TrimText(tag));
    return !key.empty() && std::any_of(tags.begin(), tags.end(),
                                       [&key](const std::string& t) { return LowerText(TrimText(t)) == key; });
}

inline std::vector<std::string> ToggleRiffTag(const std::vector<std::string>& tags, const std::string& tag)
{
    const std::string clean = TrimText(tag);
    const std::string key = LowerText(clean);

    if (key.empty())
    {
        return tags;
    }

    std::vector<std::string> out;
    bool removed = false;

    for (const auto& t : tags)
    {
        if (LowerText(TrimText(t)) == key)
        {
            removed = true;
        }
        else
        {
            out.push_back(t);
        }
    }

    if (!removed)
    {
        out.push_back(clean);
    }

    return out;
}

inline bool RiffHasAllTags(const guitarfx::uiclient::Riff& riff, const std::vector<std::string>& selectedTags)
{
    for (const auto& selected : selectedTags)
    {
        const std::string key = LowerText(TrimText(selected));

        if (key.empty())
        {
            continue;
        }

        const auto matches = [&key](const std::vector<std::string>& list) {
            return std::any_of(list.begin(), list.end(),
                               [&key](const std::string& t) { return LowerText(TrimText(t)) == key; });
        };

        if (!matches(riff.categories) && !matches(riff.tags))
        {
            return false;
        }
    }

    return true;
}

inline std::vector<std::pair<std::string, int>> CollectRiffTagCounts(const guitarfx::uiclient::RiffState& state)
{
    std::vector<std::pair<std::string, int>> counts;

    for (const auto& riff : state.riffs)
    {
        std::vector<std::string> seen;
        const auto record = [&](const std::vector<std::string>& list) {
            for (const auto& raw : list)
            {
                const std::string clean = TrimText(raw);
                const std::string key = LowerText(clean);

                if (key.empty() || std::find(seen.begin(), seen.end(), key) != seen.end())
                {
                    continue;
                }

                seen.push_back(key);
                auto it = std::find_if(counts.begin(), counts.end(),
                                       [&key](const auto& entry) { return LowerText(entry.first) == key; });

                if (it != counts.end())
                {
                    ++it->second;
                }
                else
                {
                    counts.emplace_back(clean, 1);
                }
            }
        };
        record(riff.categories);
        record(riff.tags);
    }

    std::sort(counts.begin(), counts.end(), [](const auto& a, const auto& b) {
        const std::string la = LowerText(a.first);
        const std::string lb = LowerText(b.first);
        return la != lb ? la < lb : a.first < b.first;
    });
    return counts;
}
} // namespace nanoq::ui::riff_edit_detail
