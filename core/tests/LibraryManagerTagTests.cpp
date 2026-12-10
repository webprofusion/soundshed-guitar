/**
 * LibraryManagerTagTests.cpp - Settings > Library's tag chips as the native UIs offer them
 * (uiclient/LibraryManager.h Tags and Filter::tags), against the web UI's settings/libraryData.ts
 * and libraryView.ts: the tags of what the type filter keeps, from an entry's tags and its
 * metadata.tags split on , ; / and |, each once and sorted; an entry kept only with every chosen
 * tag, compared trimmed, with single spaces and in lower case.
 */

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
    Expect(lm::Origin(localNam) == "Local", "external D:\\NAM file is Local, not Built-in: " + lm::Origin(localNam));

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
} // namespace

int main()
{
    TestTagSplitting();
    TestFacetsAndFilter();
    TestOriginCountsGroupingAndCleanup();
    std::cout << (gFailures == 0 ? "Library manager tag tests passed" : "Library manager tag tests FAILED")
              << std::endl;
    return gFailures == 0 ? 0 : 1;
}
