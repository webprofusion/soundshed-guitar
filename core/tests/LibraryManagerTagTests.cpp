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
} // namespace

int main()
{
    TestTagSplitting();
    TestFacetsAndFilter();
    std::cout << (gFailures == 0 ? "Library manager tag tests passed" : "Library manager tag tests FAILED")
              << std::endl;
    return gFailures == 0 ? 0 : 1;
}
