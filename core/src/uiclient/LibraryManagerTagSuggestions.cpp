// LibraryManagerTagSuggestions.cpp - The suggested tags of LibraryManager.h: what a name, its gear
// and its pack say a model or IR should be tagged with.

#include "uiclient/LibraryManager.h"

#include "uiclient/LibraryManagerDetail.h"
#include "uiclient/ModelsIrs.h"

#include "uiclient/ResourceIndex.h"

#include <algorithm>
#include <cctype>
#include <initializer_list>
#include <map>
#include <set>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx::uiclient::library_manager
{
using namespace detail;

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
} // namespace guitarfx::uiclient::library_manager
