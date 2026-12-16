#include "uiclient/ModelsIrs.h"

#include "i18n/Strings.h"
#include "uiclient/ResourceIndex.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cctype>
#include <functional>

namespace guitarfx::uiclient::models_irs
{
namespace lm = library_manager;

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
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

std::string MetaText(const nlohmann::json& metadata, const char* key)
{
    if (!metadata.is_object())
    {
        return {};
    }

    const auto it = metadata.find(key);

    if (it == metadata.end())
    {
        return {};
    }

    if (it->is_string())
    {
        return Trim(it->get<std::string>());
    }

    return it->is_number() ? it->dump() : std::string();
}

std::string FirstMeta(const nlohmann::json& metadata, std::initializer_list<const char*> keys,
                      std::set<std::string>* used = nullptr)
{
    std::string found;

    for (const char* key : keys)
    {
        const auto value = MetaText(metadata, key);

        if (value.empty())
        {
            continue;
        }

        if (used != nullptr)
        {
            used->insert(key); // every spelling of the fact, so none of them is listed again
        }

        if (found.empty())
        {
            found = value;
        }
    }

    return found;
}

/// "A1", "A2", "Custom" or "" from the several ways a model's architecture is written.
std::string Architecture(const std::string& raw)
{
    const auto text = Lower(Trim(raw));

    if (text == "1" || text == "a1" || text == "v1" || text.find("wavenet") != std::string::npos)
    {
        return "A1";
    }

    if (text == "2" || text == "a2" || text == "v2" || text.find("slimmable") != std::string::npos)
    {
        return "A2";
    }

    if (text == "custom")
    {
        return Tr("common.custom");
    }

    return {};
}

std::string Spaced(std::string text)
{
    std::replace(text.begin(), text.end(), '_', ' ');
    return text;
}

/// A tone type as a row shows it: nothing for a placeholder an uploader left ("T3K-Null").
std::string ShownToneType(const std::string& toneType)
{
    auto text = Spaced(toneType);

    if (lm::IsPlaceholderGear(text))
    {
        return {};
    }

    // Each word with a capital, as the web UI's rows show it ("clean to mean" -> "Clean To Mean").
    bool wordStart = true;

    for (auto& c : text)
    {
        if (wordStart && c >= 'a' && c <= 'z')
        {
            c = static_cast<char>(c - 32);
        }

        wordStart = c == ' ';
    }

    return text;
}

/// A category boiled down for comparing: lower case letters and digits only.
std::string CategoryKey(const std::string& category)
{
    std::string key;

    for (const unsigned char c : category)
    {
        if (std::isalnum(c) != 0)
        {
            key += static_cast<char>(std::tolower(c));
        }
    }

    return key;
}

/// Where a known category stands in the Kind list; the others follow, A to Z.
int KindRank(const std::string& category)
{
    static const char* const kOrder[] = {Tr("common.amps"),      Tr("common.pedals"), Tr("common.preamps"),
                                         Tr("library.fullRigs"), Tr("library.cabs"),  Tr("library.reverbs")};
    const auto label = KindLabel(category);

    for (int i = 0; i < 6; ++i)
    {
        if (label == kOrder[i])
        {
            return i;
        }
    }

    return 6;
}
} // namespace

std::vector<std::string> ParseTagList(const std::string& text)
{
    std::vector<std::string> tags;
    std::string part;
    const auto add = [&tags, &part] {
        const auto tag = Trim(part);

        if (!tag.empty() && !HasTag(tags, tag))
        {
            tags.push_back(tag);
        }

        part.clear();
    };

    for (const char c : text)
    {
        if (c == ',' || c == ';' || c == '\n' || c == '\r')
        {
            add();
        }
        else
        {
            part += c;
        }
    }

    add();
    return tags;
}

bool SameTag(const std::string& a, const std::string& b)
{
    const auto norm = [](const std::string& raw) {
        std::string out;
        bool inSpace = true;

        for (const unsigned char c : raw)
        {
            if (std::isspace(c) != 0)
            {
                if (!inSpace)
                {
                    out += ' ';
                    inSpace = true;
                }
            }
            else
            {
                out += static_cast<char>(std::tolower(c));
                inSpace = false;
            }
        }

        if (!out.empty() && out.back() == ' ')
        {
            out.pop_back();
        }

        return out;
    };

    return norm(a) == norm(b);
}

bool HasTag(const std::vector<std::string>& tags, const std::string& tag)
{
    return std::any_of(tags.begin(), tags.end(), [&tag](const std::string& have) { return SameTag(have, tag); });
}

std::vector<std::string> ToggledTag(std::vector<std::string> tags, const std::string& tag)
{
    const auto it = std::find_if(tags.begin(), tags.end(), [&tag](const std::string& t) { return SameTag(t, tag); });

    if (it != tags.end())
    {
        tags.erase(it);
    }
    else if (!Trim(tag).empty())
    {
        tags.push_back(Trim(tag));
    }

    return tags;
}

std::vector<SelectionTag> SelectionTags(const std::vector<std::vector<std::string>>& tagsPerItem)
{
    std::vector<SelectionTag> out;

    for (const auto& tags : tagsPerItem)
    {
        std::vector<std::string> seen;

        for (const auto& raw : tags)
        {
            const auto tag = Trim(raw);

            if (tag.empty() || HasTag(seen, tag))
            {
                continue;
            }

            seen.push_back(tag);
            const auto it =
                std::find_if(out.begin(), out.end(), [&tag](const SelectionTag& t) { return SameTag(t.tag, tag); });

            if (it != out.end())
            {
                ++it->count;
            }
            else
            {
                out.push_back({tag, 1, false});
            }
        }
    }

    for (auto& tag : out)
    {
        tag.onAll = tag.count == static_cast<int>(tagsPerItem.size());
    }

    std::stable_sort(out.begin(), out.end(), [](const SelectionTag& a, const SelectionTag& b) {
        return a.count != b.count ? a.count > b.count : Lower(a.tag) < Lower(b.tag);
    });
    return out;
}

std::string KindLabel(const std::string& category)
{
    const auto key = CategoryKey(category);

    if (key == "amp" || key == "amps" || key == "amplifier" || key == "amplifiers")
    {
        return Tr("common.amps");
    }

    if (key == "pedal" || key == "pedals")
    {
        return Tr("common.pedals");
    }

    if (key == "preamp" || key == "preamps" || key == "preamplifier" || key == "preamplifiers" || key == "outboard")
    {
        return Tr("common.preamps");
    }

    if (key == "fullrig" || key == "fullrigs")
    {
        return Tr("library.fullRigs");
    }

    if (key == "cab" || key == "cabs" || key == "cabinet" || key == "cabinets" || key == "cabir" || key == "cabirs" ||
        key == "cabinetir" || key == "cabinetirs")
    {
        return Tr("library.cabs");
    }

    if (key == "reverb" || key == "reverbs" || key == "reverbir" || key == "reverbirs")
    {
        return Tr("library.reverbs");
    }

    return Trim(category);
}

bool SameCategory(const std::string& a, const std::string& b)
{
    return Lower(KindLabel(a)) == Lower(KindLabel(b));
}

std::string RowKind(const std::string& type, const std::string& category)
{
    const std::string noun = type == "ir" ? Tr("common.ir") : (type == "nam" ? Tr("common.model") : type);
    const auto label = KindLabel(category);
    return label.empty() ? noun : noun + " \xC2\xB7 " + label;
}

std::vector<KindOption> KindOptionsFromCounts(const std::vector<LocalIndexCategoryCount>& rows,
                                              const std::string& filterType)
{
    struct Counts
    {
        std::string label;
        std::map<std::string, int> spellings;
        int nam = 0, ir = 0;
    };

    // Merge spellings of one kind ("amp", "Amp", "Amps") so the Kind list never repeats a label.
    std::map<std::string, Counts> categories;
    int models = 0;
    int irs = 0;

    for (const auto& entry : rows)
    {
        if (entry.count <= 0)
        {
            continue;
        }

        const bool ir = entry.resourceType == "ir";

        if (!ir && entry.resourceType != "nam")
        {
            continue;
        }

        (ir ? irs : models) += entry.count;
        const auto written = Trim(entry.category);

        if (written.empty())
        {
            continue;
        }

        const auto label = KindLabel(written);
        auto& counts = categories[Lower(label)];

        if (counts.label.empty())
        {
            counts.label = label;
        }

        counts.spellings[written] += entry.count;
        (ir ? counts.ir : counts.nam) += entry.count;
    }

    const auto sortedUnder = [&](const char* type, bool wantIr, bool indent) {
        std::vector<KindOption> under;

        for (const auto& [key, counts] : categories)
        {
            const bool isIr = counts.ir > counts.nam;

            if (isIr != wantIr)
            {
                continue;
            }

            const int n = wantIr ? counts.ir : counts.nam;

            if (n <= 0)
            {
                continue;
            }

            std::string chosen;
            int best = -1;

            for (const auto& [spelling, seen] : counts.spellings)
            {
                if (seen > best)
                {
                    chosen = spelling;
                    best = seen;
                }
            }

            under.push_back({counts.label, type, chosen, n, indent});
        }

        std::stable_sort(under.begin(), under.end(), [](const KindOption& a, const KindOption& b) {
            const int ra = KindRank(a.category);
            const int rb = KindRank(b.category);
            return ra != rb ? ra < rb : Lower(a.label) < Lower(b.label);
        });
        return under;
    };

    std::vector<KindOption> out;

    if (filterType == "nam" || filterType == "ir")
    {
        const bool wantIr = filterType == "ir";
        out.push_back({Tr("library.allCategories"), filterType, "all", wantIr ? irs : models, false});
        auto under = sortedUnder(wantIr ? "ir" : "nam", wantIr, false);
        out.insert(out.end(), under.begin(), under.end());
        return out;
    }

    out.push_back({Tr("common.allKinds"), "all", "all", models + irs, false});

    const auto addType = [&](const char* label, const char* type, int count, bool wantIr) {
        if (count == 0)
        {
            return;
        }

        out.push_back({label, type, "all", count, false});
        auto under = sortedUnder(type, wantIr, true);
        out.insert(out.end(), under.begin(), under.end());
    };

    addType(Tr("common.models"), "nam", models, false);
    addType(Tr("common.irs"), "ir", irs, true);
    return out;
}

std::vector<KindOption> KindOptions(const std::vector<lm::Item>& items)
{
    std::vector<LocalIndexCategoryCount> counts;
    counts.reserve(items.size());

    for (const auto& item : items)
    {
        if (item.type == "nam" || item.type == "ir")
        {
            counts.push_back({item.type, item.resource->category, 1});
        }
    }

    return KindOptionsFromCounts(counts);
}

std::vector<lm::Item> ModelsAndIrs(std::vector<lm::Item> items)
{
    std::erase_if(items, [](const lm::Item& item) { return item.type != "nam" && item.type != "ir"; });
    return items;
}

std::vector<lm::Item> LibraryItems(const ClientState& state)
{
    return ModelsAndIrs(lm::AllItems(state));
}

std::vector<KindOption> FolderKindOptions()
{
    return {{Tr("common.allKinds"), "all", "all", 0, false},
            {Tr("common.models"), "nam", "all", 0, false},
            {Tr("common.irs"), "ir", "all", 0, false}};
}

std::string KindButtonLabel(const std::string& type, const std::string& category)
{
    if (category != "all" && !category.empty())
    {
        return KindLabel(category);
    }

    return type == "nam" ? Tr("common.models") : (type == "ir" ? Tr("common.irs") : Tr("common.allKinds"));
}

std::string ContentKey(const LibraryResource& resource)
{
    const auto content = MetaText(resource.metadata, "contentHash");
    return !content.empty() ? content : resource.hash;
}

std::map<std::string, int> CopyCounts(const std::vector<lm::Item>& items)
{
    std::map<std::string, int> counts;

    for (const auto& item : items)
    {
        if (const auto key = ContentKey(*item.resource); !key.empty())
        {
            ++counts[key];
        }
    }

    std::erase_if(counts, [](const auto& entry) { return entry.second < 2; });
    return counts;
}

std::vector<lm::Item> CopiesOf(const std::vector<lm::Item>& items, const std::string& key)
{
    std::vector<lm::Item> out;

    if (key.empty())
    {
        return out;
    }

    std::copy_if(items.begin(), items.end(), std::back_inserter(out),
                 [&key](const lm::Item& item) { return ContentKey(*item.resource) == key; });
    return out;
}

std::string CopiesLabel(int count)
{
    return Tr("library.copyCount", {{"count", count}});
}

std::string RowFacts::Rest() const
{
    std::string line;

    for (const auto* part : {&architecture, &gear, &toneType})
    {
        if (!part->empty())
        {
            line += (line.empty() ? "" : " \xC2\xB7 ") + *part;
        }
    }

    return line;
}

RowFacts LibraryRowFacts(const lm::Item& item)
{
    const auto& r = *item.resource;
    RowFacts facts;
    facts.kind = RowKind(item.type, r.category);
    facts.creator = ResourceCreator(r);

    if (item.type == "nam")
    {
        facts.architecture = ResourceArchitecture(r);
    }

    if (auto gear = FormatGearDescription(MetaText(r.metadata, "gearMake"), MetaText(r.metadata, "gearModel"));
        !gear.empty() && !lm::IsPlaceholderGear(gear))
    {
        facts.gear = std::move(gear);
    }

    facts.toneType = ShownToneType(MetaText(r.metadata, "toneType"));
    const auto origin = lm::Origin(r);
    facts.source = origin == "unknown" ? std::string() : lm::OriginLabel(origin);

    if (r.fileSizeBytes > 0)
    {
        facts.size = FormatBytes(static_cast<std::int64_t>(r.fileSizeBytes));
    }

    facts.tags = ResourceTags(r);
    return facts;
}

RowFacts FolderRowFacts(const ResourceFolderListing::File& file, const LibraryResource* entry)
{
    const auto& m = file.metadata;
    RowFacts facts;
    facts.kind = RowKind(file.resourceType, entry != nullptr ? entry->category : file.category);
    facts.creator = FirstMeta(m, {"creatorName", "authorUsername", "modeledBy", "modeled_by", "creator"});

    if (facts.creator.empty())
    {
        facts.creator =
            FirstMeta(file.externalMetadata, {"creatorName", "authorUsername", "modeledBy", "modeled_by", "creator"});
    }

    if (file.resourceType == "nam")
    {
        facts.architecture =
            Architecture(FirstMeta(m, {"architectureVersion", "architecture_version", "architecture"}));

        if (auto gear = FormatGearDescription(MetaText(m, "gearMake"), MetaText(m, "gearModel"));
            !gear.empty() && !lm::IsPlaceholderGear(gear))
        {
            facts.gear = std::move(gear);
        }

        facts.toneType = ShownToneType(MetaText(m, "toneType"));
    }

    if (file.sizeBytes > 0)
    {
        facts.size = FormatBytes(file.sizeBytes);
    }

    facts.tags = !file.tags.empty() && entry == nullptr ? file.tags : FolderFileTags(file, entry);
    return facts;
}

const LibraryResource* LibraryEntryOf(const ClientState& state, const ResourceFolderListing::File& file)
{
    const auto it = state.resources.find(file.resourceType);

    if (it == state.resources.end())
    {
        return nullptr;
    }

    if (!file.libraryId.empty())
    {
        for (const auto& r : it->second)
        {
            if (r.id == file.libraryId)
            {
                return &r;
            }
        }
    }

    const auto wanted = ComparablePath(file.path);

    for (const auto& r : it->second)
    {
        if (!r.filePath.empty() && ComparablePath(r.filePath) == wanted)
        {
            return &r;
        }
    }

    return nullptr;
}

std::string IndexStateLabel(const ResourceFolderListing::File& file)
{
    if (file.indexStatus == "offline")
    {
        return Tr("library.driveNotConnected");
    }

    if (file.indexStatus == "missing")
    {
        return file.movedOrHasOtherCopy ? Tr("library.moved") : Tr("library.notFound");
    }

    return {};
}

bool PruneSelection(std::set<std::string>& selected, const std::vector<std::string>& listed)
{
    if (selected.empty())
    {
        return false;
    }

    const std::set<std::string> have(listed.begin(), listed.end());
    return std::erase_if(selected, [&have](const std::string& key) { return have.count(key) == 0; }) > 0;
}

std::vector<std::string> RangeBetween(const std::vector<std::string>& listed, const std::string& anchor,
                                      const std::string& key)
{
    const auto a = std::find(listed.begin(), listed.end(), anchor);
    const auto b = std::find(listed.begin(), listed.end(), key);

    if (b == listed.end())
    {
        return {};
    }

    if (a == listed.end())
    {
        return {key};
    }

    const auto [first, last] = std::minmax(a, b);
    return {first, last + 1};
}

std::string CountLabel(std::size_t shown, std::size_t total)
{
    const auto all = Grouped(static_cast<std::int64_t>(total));
    return shown >= total ? all
                          : Tr("common.of", {{"count", Grouped(static_cast<std::int64_t>(shown))}, {"total", all}});
}

std::string CleanupResultText(int removed, int skipped, int skippedUsed)
{
    // The engine counts the two apart: skippedUsed is what was in use, skipped everything else
    // it left (not found, not the user's, a file that could not be deleted).
    removed = std::max(0, removed);
    skippedUsed = std::max(0, skippedUsed);
    const int skippedOther = std::max(0, skipped);

    if (removed == 0 && skippedUsed == 0 && skippedOther == 0)
    {
        return Tr("library.nothingToRemove");
    }

    std::string text = Tr("library.removed2", {{"removed", removed}});

    if (skippedUsed > 0)
    {
        text += Tr("library.skippedThatAreInUse", {{"count", skippedUsed}});
    }

    if (skippedOther > 0)
    {
        text += Tr("library.skippedOthers", {{"count", skippedOther}});
    }

    return text;
}

std::vector<Fact> CaptureFacts(const nlohmann::json& metadata, const std::string& type,
                               std::set<std::string>* shownKeys)
{
    std::vector<Fact> facts;
    const auto add = [&facts](const char* label, std::string value) {
        if (!value.empty())
        {
            facts.push_back({label, std::move(value)});
        }
    };

    add(Tr("common.creator"),
        FirstMeta(metadata, {"creatorName", "authorUsername", "modeledBy", "modeled_by", "creator"}, shownKeys));
    std::set<std::string> gearKeys;
    const auto gear = FormatGearDescription(FirstMeta(metadata, {"gearMake"}, &gearKeys),
                                            FirstMeta(metadata, {"gearModel"}, &gearKeys));

    if (shownKeys != nullptr)
    {
        // Counted as shown even when it is a placeholder, which is then said nowhere.
        shownKeys->insert(gearKeys.begin(), gearKeys.end());
    }

    add(Tr("common.gear"), lm::IsPlaceholderGear(gear) ? std::string() : gear);
    add(Tr("library.toneType2"), ShownToneType(FirstMeta(metadata, {"toneType"}, shownKeys)));

    if (type == "nam")
    {
        add(Tr("common.architecture"),
            Architecture(
                FirstMeta(metadata, {"architectureVersion", "architecture_version", "architecture"}, shownKeys)));
    }

    if (const auto rate = FirstMeta(metadata, {"sampleRate", "sample_rate"}, shownKeys); !rate.empty() && rate != "0")
    {
        add(Tr("library.sampleRate"), Tr("common.hz", {{"value", rate}}));
    }

    add(Tr("library.date"), FirstMeta(metadata, {"modelDate", "date"}, shownKeys));
    return facts;
}

bool IsToneMatched(const nlohmann::json& metadata)
{
    return !MetaText(metadata, "toneId").empty();
}
} // namespace guitarfx::uiclient::models_irs
