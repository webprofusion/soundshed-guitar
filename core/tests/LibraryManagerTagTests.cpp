/**
 * LibraryManagerTagTests.cpp - Settings > Library's tag chips as the native UIs offer them
 * (uiclient/LibraryManager.h Tags and Filter::tags), against the web UI's settings/libraryData.ts
 * and libraryView.ts: the tags of what the type filter keeps, from an entry's tags and its
 * metadata.tags split on , ; / and |, each once and sorted; an entry kept only with every chosen
 * tag, compared trimmed, with single spaces and in lower case.
 */

#include <algorithm>
#include <functional>
#include <iostream>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

#include "uiclient/LibraryManager.h"
#include "uiclient/ResourceIndex.h"

using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        ++gFailures;
        std::cerr << "FAIL: " << what << "\n";
    }
}

LibraryResource Entry(const std::string& id, const std::string& type, std::vector<std::string> tags,
                      const std::string& metadataTags = {})
{
    LibraryResource r;
    r.id = id;
    r.type = type;
    r.name = id;
    r.tags = std::move(tags);

    if (!metadataTags.empty())
    {
        r.metadata["tags"] = metadataTags;
    }

    return r;
}

std::string Ids(const std::vector<lm::Item>& items)
{
    std::string text;

    for (const auto& item : items)
    {
        text += (text.empty() ? "" : ",") + item.resource->id;
    }

    return text;
}

std::string Join(const std::vector<std::string>& values)
{
    std::string text;

    for (const auto& v : values)
    {
        text += (text.empty() ? "" : "|") + v;
    }

    return text;
}

void TestTagSplitting()
{
    // splitLibraryTags and the resource browser's splitTagValues: , ; / and |.
    const auto tags = ResourceTags(Entry("a", "nam", {" Clean ", "Vintage"}, "crunch; high gain/ british |Clean,,"));
    Expect(Join(tags) == "Clean|Vintage|crunch|high gain|british",
           "an entry's tags, then its metadata's: " + Join(tags));
}

void TestFacetsAndFilter()
{
    ClientState state;
    state.resources["nam"] = {Entry("amp1", "nam", {"Clean", "Vintage"}), Entry("amp2", "nam", {"high  gain"}),
                              Entry("amp3", "nam", {}, "clean / High Gain")};
    state.resources["ir"] = {Entry("cab1", "ir", {"Room"}), Entry("cab2", "ir", {})};

    const auto all = lm::AllItems(state);
    // As the web's Set: each spelling once; sorted ignoring case (Clean and clean either way round).
    const auto facets = Join(lm::Tags(all));
    Expect(facets == "clean|Clean|high  gain|High Gain|Room|Vintage" ||
               facets == "Clean|clean|high  gain|High Gain|Room|Vintage",
           "every tag once as written, sorted ignoring case: " + facets);
    Expect(Join(lm::Tags(lm::OfType(all, "ir"))) == "Room", "the chips follow the type filter");
    Expect(lm::Tags(lm::OfType(std::vector<lm::Item>{all.back()}, "ir")).empty(), "an untagged entry has none");

    lm::Filter filter;
    Expect(Ids(lm::Filtered(state, filter)) == "amp1,amp2,amp3,cab1,cab2", "no chip on: everything");

    filter.tags = {"clean"};
    Expect(Ids(lm::Filtered(state, filter)) == "amp1,amp3", "a tag matches whatever its case");

    filter.tags = {"High Gain"};
    Expect(Ids(lm::Filtered(state, filter)) == "amp2,amp3", "and whatever its spacing");

    filter.tags = {"Clean", "high gain"};
    Expect(Ids(lm::Filtered(state, filter)) == "amp3", "every chosen tag is needed");

    filter.tags = {"Room"};
    filter.type = "nam";
    Expect(lm::Filtered(state, filter).empty(), "the tags and the type together");
}

void TestOriginCountsGroupingAndCleanup()
{
    ClientState state;

    LibraryResource localNam = Entry("local-1", "nam", {"Crunch", "Metal"});
    localNam.filePath = "D:\\NAM\\Marshall\\JCM800.nam";
    localNam.fileSizeBytes = 1024 * 200;
    localNam.inAppData = false;
    Expect(lm::Origin(localNam) == "local", "external D:\\NAM file is Local, not Built-in: " + lm::Origin(localNam));

    LibraryResource t3a = Entry("t3-1", "nam", {"Metal", "Lead"});
    t3a.filePath = "C:\\Users\\me\\AppData\\Roaming\\Soundshed Guitar\\data\\v1\\resources\\content\\a.nam";
    t3a.metadata["provider"] = "tone3000";
    t3a.metadata["toneId"] = "99";
    t3a.metadata["toneTitle"] = "Dual Recto Pack";
    t3a.fileSizeBytes = 1024 * 500;
    t3a.inAppData = true;
    t3a.inUse = false;

    LibraryResource t3b = Entry("t3-2", "nam", {"Metal"});
    t3b.filePath = "C:\\Users\\me\\AppData\\Roaming\\Soundshed Guitar\\data\\v1\\resources\\content\\b.nam";
    t3b.metadata["provider"] = "tone3000";
    t3b.metadata["toneId"] = "99";
    t3b.metadata["toneTitle"] = "Dual Recto Pack";
    t3b.fileSizeBytes = 1024 * 300;
    t3b.inAppData = true;
    t3b.inUse = true;

    LibraryResource builtIn = Entry("factory-1", "ir", {"Cab"});
    builtIn.metadata["provider"] = "built-in";
    builtIn.fileSizeBytes = 1024 * 100;
    builtIn.inAppData = false;

    state.resources["nam"] = {localNam, t3a, t3b};
    state.resources["ir"] = {builtIn};

    const auto all = lm::AllItems(state);
    const auto counts = lm::TagCounts(all);
    Expect(!counts.empty() && counts.front().first == "Metal" && counts.front().second == 3,
           "TagCounts sorts most frequent tag first");

    const auto grouped = lm::GroupByPack(state, all, "name");
    // Expect 1 pack (Dual Recto Pack with 2 models) + 2 standalone rows (localNam, builtIn) = 3 entries.
    Expect(grouped.size() == 3, "GroupByPack keeps standalone/local items visible alongside packs");
    int packCount = 0;

    for (const auto& entry : grouped)
    {
        if (entry.isPack)
        {
            ++packCount;
            Expect(entry.items.size() == 2, "pack holds both models");
        }
    }

    Expect(packCount == 1, "exactly one multi-item pack");

    // A pack with no title of its own is named from what its members share, never from its id.
    Expect(lm::PackTitleFromNames({"JCM800 Clean", "JCM800 Crunch", "JCM800 Lead"}) == "JCM800",
           "PackTitleFromNames keeps the shared words: " +
               lm::PackTitleFromNames({"JCM800 Clean", "JCM800 Crunch", "JCM800 Lead"}));
    Expect(lm::PackTitleFromNames({"Recto - Red", "Recto - Raw"}) == "Recto", "PackTitleFromNames cuts at a word");
    Expect(lm::PackTitleFromNames({"5150 III", "5150 III Blue"}) == "5150 III", "a whole name can be the title");
    Expect(lm::PackTitleFromNames({"Clean", "Dirty", "Lead"}) == "Clean + 2 more",
           "nothing in common names the first and counts the rest");
    Expect(lm::PackTitleFromNames({"Boost Pack - SD1 - 57", "Other - TS9"}) == "Boost Pack",
           "nothing in common, but the first name leads with its pack");

    state.resources["nam"][1].metadata.erase("toneTitle");
    state.resources["nam"][2].metadata.erase("toneTitle");
    state.resources["nam"][1].name = "Dual Recto Red";
    state.resources["nam"][2].name = "Dual Recto Raw";

    for (const auto& entry : lm::GroupByPack(state, lm::AllItems(state), "name"))
    {
        if (entry.isPack)
        {
            Expect(entry.title == "Dual Recto", "an untitled pack is named from its models: " + entry.title);
        }
    }

    state.resources["nam"][1].metadata["toneTitle"] = "Dual Recto Pack";
    state.resources["nam"][2].metadata["toneTitle"] = "Dual Recto Pack";

    // "local" and "built-in" are where a file is kept, not who made it.
    Expect(lm::RowMeta(all.front()).find(" by ") == std::string::npos, "no creator for a local file");

    // CleanupCandidates / CleanupStats includes unused Tone3000 app-data resources, excludes inUse / Local / Built-in.
    const auto candidates = lm::CleanupCandidates(state, "all");
    Expect(candidates.size() == 1 && candidates.front().resource->id == "t3-1",
           "CleanupCandidates includes unused Tone3000 app-data resource only");
    const auto stats = lm::CleanupStats(state, "all");
    Expect(stats.count == 1 && stats.bytes == 1024 * 500, "CleanupStats sums exact unused app-data bytes");
}

std::string Joined(const std::vector<std::string>& values)
{
    std::string text;

    for (const auto& value : values)
    {
        text += (text.empty() ? "" : ",") + value;
    }

    return text;
}

lm::TagSuggestionSubject Subject(const std::string& name, std::vector<std::string> tags = {})
{
    lm::TagSuggestionSubject subject;
    subject.name = name;
    subject.tags = std::move(tags);
    return subject;
}

/// The cases of the web UI's tests/tagSuggestions.test.ts, with the same lists expected.
void TestTagSuggestions()
{
    // What the pack-mates carry comes first, most shared first.
    auto tags = lm::SuggestTags(Subject("JCM800 Lead"), {}, {{"gold", "studio"}, {"gold"}, {"Gold", "live"}});
    tags.resize(std::min<std::size_t>(tags.size(), 3));
    Expect(Joined(tags) == "gold,live,studio", "pack-mates' tags first, most shared first: " + Joined(tags));

    // The user's own tags that the name spells out, in their spelling.
    tags = lm::SuggestTags(Subject("Mesa_OS-4x12 V30 sm57"), {"SM57", "V30", "ribbon"});
    Expect(Joined(tags) == "SM57,V30,4x12", "own tags the name spells out, in their spelling: " + Joined(tags));

    // Whole words only.
    tags = lm::SuggestTags(Subject("Cleanest Leadership"), {"lean", "ship"});
    Expect(tags.empty(), "whole words only: " + Joined(tags));

    // Never a tag the item already has.
    tags = lm::SuggestTags(Subject("Clean 2x12", {"CLEAN", "2x12"}), {"clean"});
    Expect(tags.empty(), "never a tag the item has: " + Joined(tags));

    // Tone type and gear, and a speaker layout and voicing read from the name.
    auto recto = Subject("Hi-Gain rhythm 4 x 12");
    recto.gear = "Dual Recto";
    recto.toneType = "Overdrive";
    tags = lm::SuggestTags(recto, {});
    Expect(Joined(tags) == "Overdrive,Dual Recto,4x12,high gain,rhythm",
           "tone type, gear, speaker layout and voicing: " + Joined(tags));

    // Gear left as a placeholder is no tag; real gear with "model" in its name is.
    auto placeholder = Subject("Amp");
    placeholder.gear = "tz-make tz-model";
    placeholder.toneType = "Overdrive";
    tags = lm::SuggestTags(placeholder, {});
    Expect(Joined(tags) == "Overdrive", "placeholder gear is not offered: " + Joined(tags));
    placeholder.gear = "Unknown";
    placeholder.toneType.clear();
    Expect(lm::SuggestTags(placeholder, {}).empty(), "\"Unknown\" gear is not offered");
    placeholder.gear = "T3K-Null";
    placeholder.toneType = "T3K-Null";
    Expect(lm::SuggestTags(placeholder, {}).empty(), "a \"...-Null\" gear and tone type are not offered");
    placeholder.toneType.clear();
    placeholder.gear = "Sunn Model T";
    tags = lm::SuggestTags(placeholder, {});
    Expect(Joined(tags) == "Sunn Model T", "gear with \"model\" in its name is offered: " + Joined(tags));

    // The folder a file is in.
    auto take = Subject("take 3");
    take.folder = "Plexi crunch";
    tags = lm::SuggestTags(take, {"plexi"});
    Expect(Joined(tags) == "plexi,crunch", "the folder a file is in: " + Joined(tags));

    // The limit.
    tags = lm::SuggestTags(Subject("clean crunch lead rhythm boost fuzz"), {}, {}, 3);
    Expect(tags.size() == 3, "keeps to the limit: " + Joined(tags));

    // Several at once: by how many of the selection a tag suits.
    tags = lm::SuggestTagsForMany(
        {Subject("Plexi clean 4x12"), Subject("Plexi crunch 4x12"), Subject("Plexi crunch 2x12", {"4x12"})}, {"plexi"});
    Expect(Joined(tags) == "plexi,4x12,crunch,clean,2x12", "ranked by how many it suits: " + Joined(tags));

    // A library entry: its gear and tone type from its metadata, its pack-mates' tags first.
    ClientState state;
    auto red = Entry("red", "nam", {"clean"});
    red.name = "Recto Red";
    red.metadata["toneId"] = "77";
    red.metadata["gearMake"] = "Mesa";
    red.metadata["gearModel"] = "Dual Recto";
    red.metadata["toneType"] = "Overdrive";
    auto raw = Entry("raw", "nam", {"Gold"});
    raw.metadata["toneId"] = "77";
    auto other = Entry("other", "nam", {"silver"});
    state.resources["nam"] = {red, raw, other};
    const auto all = lm::AllItems(state);
    const auto subject = lm::TagSubjectFor(all.front());
    Expect(subject.name == "Recto Red" && subject.gear == "Mesa Dual Recto" && subject.toneType == "Overdrive" &&
               Joined(subject.tags) == "clean",
           "a library entry as a subject: " + subject.gear);
    Expect(lm::PackKeyOf(*all[0].resource) == "tone:77" && lm::PackKeyOf(*all[2].resource).empty(),
           "the pack an entry belongs to");
    Expect(Joined(lm::KnownTags(state)) == "clean,Gold,silver", "every tag once: " + Joined(lm::KnownTags(state)));
    tags = lm::SuggestTagsForItem(state, all.front(), subject.name, subject.tags);
    Expect(Joined(tags) == "Gold,Overdrive,Mesa Dual Recto", "an entry's suggestions: " + Joined(tags));
}

lm::Filter FilterWith(const std::function<void(lm::Filter&)>& change)
{
    lm::Filter filter;
    change(filter);
    return filter;
}

/// The cases of the web UI's tests/savedFilters.test.ts.
void TestSavedFilters()
{
    // The sort order is not a filter.
    Expect(!lm::IsFilterActive(FilterWith([](lm::Filter& f) { f.sort = "recent"; })), "a sort is not a filter");
    Expect(lm::IsFilterActive(FilterWith([](lm::Filter& f) { f.tags = {"gold"}; })), "a tag is a filter");
    Expect(!lm::IsFilterActive(FilterWith([](lm::Filter& f) { f.query = "  "; })), "spaces are no search");
    Expect(!lm::IsFilterActive(FilterWith([](lm::Filter& f) { f.grouped = false; })), "grouping is not a filter");
    Expect(lm::SameFilter(FilterWith([](lm::Filter& f) {
                              f.type = "ir";
                              f.sort = "size";
                          }),
                          FilterWith([](lm::Filter& f) { f.type = "ir"; })),
           "the same filter whatever the sort");

    // The search and tags without regard to case or order.
    Expect(lm::SameFilter(FilterWith([](lm::Filter& f) {
                              f.query = " Plexi ";
                              f.tags = {"Gold", "live"};
                          }),
                          FilterWith([](lm::Filter& f) {
                              f.query = "plexi";
                              f.tags = {"LIVE", "gold"};
                          })),
           "search and tags compared without case or order");
    Expect(!lm::SameFilter(FilterWith([](lm::Filter& f) { f.tags = {"gold"}; }),
                           FilterWith([](lm::Filter& f) { f.tags = {"gold", "live"}; })),
           "another tag is another filter");
    Expect(!lm::SameFilter(FilterWith([](lm::Filter& f) { f.favoritesOnly = true; }), lm::Filter{}),
           "favourites only is another filter");

    // In a few words.
    Expect(lm::DescribeFilter(lm::Filter{}) == "Everything", "nothing narrowed is Everything");
    const auto described = lm::DescribeFilter(FilterWith([](lm::Filter& f) {
        f.favoritesOnly = true;
        f.type = "nam";
        f.architecture = "A2";
        f.creator = "sam";
        f.usage = "unused";
        f.tags = {"gold"};
        f.query = "plexi";
    }));
    Expect(described == "\xE2\x99\xA5 Models A2 by sam Unused #gold \"plexi\"",
           "a filter in a few words: " + described);

    // The setting, dropping what is not a named filter.
    const auto parsed = lm::ParseSavedFilters(nlohmann::json::array(
        {{{"name", "Cabs"}, {"type", "ir"}, {"category", "cab"}, {"favoritesOnly", true}, {"tags", {"gold", 3, ""}}},
         {{"type", "nam"}},
         "nonsense",
         nullptr}));
    Expect(parsed.size() == 1, "only the named filter is read");

    if (parsed.size() == 1)
    {
        const auto& f = parsed.front().filter;
        Expect(parsed.front().name == "Cabs" && f.type == "ir" && f.category == "cab" && f.favoritesOnly &&
                   Joined(f.tags) == "gold" && f.query.empty() && f.architecture == "all" && f.creator == "all" &&
                   f.source == "all" && f.usage == "all" && f.sort == "name",
               "a saved filter's fields, the rest at their defaults");
    }

    Expect(lm::ParseSavedFilters("nope").empty(), "a setting that is no list has none");

    // Written as it is read.
    const auto written = lm::SavedFiltersJson(parsed);
    Expect(written.is_array() && written.size() == 1 && written[0].size() == 11 && written[0]["name"] == "Cabs" &&
               written[0]["favoritesOnly"] == true && written[0]["tags"] == nlohmann::json::array({"gold"}) &&
               written[0]["sort"] == "name" && written[0]["query"] == "",
           "the setting's shape: " + written.dump());
    Expect(lm::SavedFiltersJson(lm::ParseSavedFilters(written)) == written, "reads back what it wrote");

    // Over a filter of the same name, otherwise at the end.
    const auto one = lm::WithSavedFilter({}, " Cabs ", FilterWith([](lm::Filter& f) { f.type = "ir"; }));
    Expect(one.size() == 1 && one.front().name == "Cabs", "a name is trimmed");
    const auto two = lm::WithSavedFilter(one, "Amps", FilterWith([](lm::Filter& f) { f.type = "nam"; }));
    const auto three = lm::WithSavedFilter(two, "cabs", FilterWith([](lm::Filter& f) {
                                               f.type = "ir";
                                               f.favoritesOnly = true;
                                           }));
    Expect(three.size() == 2 && three[0].name == "cabs" && three[0].filter.favoritesOnly && three[1].name == "Amps" &&
               !three[1].filter.favoritesOnly,
           "saved over the one of the same name, else at the end");

    // A long name is cut, and the list keeps its newest.
    const auto longName = lm::WithSavedFilter({}, std::string(60, 'x'), lm::Filter{});
    Expect(longName.front().name.size() == lm::kMaxSavedFilterName, "a name is cut to its limit");
    Expect(lm::SavedFilterName("  \xE2\x98\x85 NAM  ") == "\xE2\x98\x85 NAM",
           "a name is trimmed, its characters whole");
    std::vector<lm::SavedFilter> many;

    for (int i = 0; i < 30; ++i)
    {
        many = lm::WithSavedFilter(std::move(many), "f" + std::to_string(i), lm::Filter{});
    }

    Expect(many.size() == lm::kMaxSavedFilters && many.back().name == "f29" && many.front().name == "f6",
           "no more than the limit, the newest kept");
}
} // namespace

int main()
{
    TestTagSplitting();
    TestFacetsAndFilter();
    TestOriginCountsGroupingAndCleanup();
    TestTagSuggestions();
    TestSavedFilters();
    std::cout << (gFailures == 0 ? "Library manager tag tests passed" : "Library manager tag tests FAILED")
              << std::endl;
    return gFailures == 0 ? 0 : 1;
}
