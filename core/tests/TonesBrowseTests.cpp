/**
 * TonesBrowseTests.cpp - The Tones page's Your Presets and Tone 3000 tabs as the native UIs work
 * them out (core/src/uiclient/TonesBrowse.h), held to the web UI's localPresetsModel.ts,
 * tone3000BrowserCache.ts and tone3000Browser.ts.
 */

#include "uiclient/TonesBrowse.h"

#include <iostream>
#include <string>

namespace uic = guitarfx::uiclient;
using namespace std::chrono_literals;

namespace
{
int gFailures = 0;

void Expect(bool condition, const std::string& what)
{
    if (!condition)
    {
        std::cerr << "FAIL: " << what << std::endl;
        ++gFailures;
    }
}

uic::PresetSummary Preset(const std::string& id, const std::string& name, std::vector<std::string> tags = {})
{
    uic::PresetSummary p;
    p.id = id;
    p.name = name;
    p.tags = std::move(tags);
    return p;
}

void TestLocalPresets()
{
    uic::ClientState state;
    state.presetRatings = {{"b", 5}, {"c", 3}};
    const std::vector<uic::PresetSummary> presets{Preset("a", "Tone 10"), Preset("b", "Zed"), Preset("c", "Tone 2"),
                                                  Preset("d", "alpha")};

    const auto byName = uic::SortLocalPresets(state, presets, uic::LocalPresetSort::Name, false);
    Expect(byName[0].id == "d" && byName[1].id == "c" && byName[2].id == "a" && byName[3].id == "b",
           "by name, ignoring case, numbers as numbers");

    const auto kept = uic::SortLocalPresets(state, presets, uic::LocalPresetSort::Name, true);
    Expect(kept[0].id == "a" && kept[3].id == "d", "Recents keep their order");

    const auto byRating = uic::SortLocalPresets(state, presets, uic::LocalPresetSort::Rating, false);
    Expect(byRating[0].id == "b" && byRating[1].id == "c" && byRating[2].id == "d" && byRating[3].id == "a",
           "top rated first, the unrated by name after");

    const auto tags = uic::CollectPresetTags({Preset("a", "A", {" metal ", "Clean"}), Preset("b", "B", {"clean", ""}),
                                              Preset("c", "C", {"metal"})});
    Expect(tags == std::vector<std::string>{"Clean", "clean", "metal"}, "tags trimmed, once each, in name order");

    Expect(uic::PresetInitials("01 David Gilmour - PULSE") == "DG", "a leading number is not a word");
    Expect(uic::PresetInitials("clean") == "CL", "one word: its first two letters");
    Expect(uic::PresetInitials("  ") == "?", "nothing to go on");
    Expect(uic::PresetInitials("Big (Muff)") == "BM", "punctuation is not part of a word");
    Expect(uic::PresetInitials("2024") == "20", "a name that is only a number");

    Expect(uic::DescribePresetCount(12, 12) == "12 presets", "all of them");
    Expect(uic::DescribePresetCount(1, 1) == "1 preset", "one");
    Expect(uic::DescribePresetCount(3, 12) == "3 of 12 presets", "narrowed");
}

void TestTone3000Helpers()
{
    Expect(uic::Tone3000Categories().size() == 6 && std::string(uic::Tone3000Categories()[0].id) == "pedal",
           "six categories, Pedals first");
    Expect(std::string(uic::Tone3000CategoryById("cab").platform) == "ir", "Cab IRs are IRs");
    Expect(std::string(uic::Tone3000CategoryById("nope").id) == "pedal", "an unknown category is the first");
    Expect(std::string(uic::Tone3000SortById("recent").api) == "newest", "Most Recent is newest");
    Expect(std::string(uic::Tone3000SortById("name").api) == "best-match", "Name A-Z is best-match");

    uic::tone3000::Tone nam, ir, unknown;
    nam.id = "1";
    nam.platform = "NAM";
    ir.id = "2";
    ir.platform = "ir";
    unknown.id = "3";
    const auto kept = uic::FilterTone3000ByPlatform({nam, ir, unknown}, "nam");
    Expect(kept.size() == 2 && kept[0].id == "1" && kept[1].id == "3", "another platform's tones are left out");

    Expect(uic::FormatCompactCount(999) == "999", "under a thousand");
    Expect(uic::FormatCompactCount(1200) == "1.2K", "thousands");
    Expect(uic::FormatCompactCount(1000) == "1K", "no .0");
    Expect(uic::FormatCompactCount(15600) == "15K", "whole above ten");
    Expect(uic::FormatCompactCount(2'500'000) == "2.5M", "millions");
    Expect(uic::FormatCompactCount(-1) == "0", "not known");

    Expect(uic::Tone3000Initials("Fender Twin") == "FT", "two words");
    Expect(uic::Tone3000Initials("JCM-800") == "JC", "one word, punctuation dropped");
    Expect(uic::Tone3000Initials("") == "T3", "no title");
}

void TestImportStatus()
{
    uic::ClientState state;
    uic::tone3000::Tone tone;
    tone.id = "42";
    tone.modelsCount = 2;
    Expect(uic::Tone3000ToneImportStatus(state, tone).kind == uic::Tone3000ImportStatus::Kind::None, "nothing");

    uic::LibraryResource a;
    a.id = "tone3000:7";
    a.metadata = {{"toneId", 42}, {"modelId", "7"}};
    state.resources["nam"].push_back(a);
    auto status = uic::Tone3000ToneImportStatus(state, tone);
    Expect(status.kind == uic::Tone3000ImportStatus::Kind::Partial && status.importedCount == 1,
           "one of two models, its tone id a number");

    uic::LibraryResource b;
    b.id = "tone3000:8";
    b.metadata = {{"groupId", "42"}, {"modelId", "8"}};
    state.resources["nam"].push_back(b);
    Expect(uic::Tone3000ToneImportStatus(state, tone).kind == uic::Tone3000ImportStatus::Kind::Imported,
           "every model, one by its group id");

    state.resources["nam"][1].fileMissing = true;
    Expect(uic::Tone3000ToneImportStatus(state, tone).kind == uic::Tone3000ImportStatus::Kind::Partial,
           "a missing file does not count");
}

void TestCache()
{
    uic::Tone3000ResultsCache cache;
    const auto t0 = std::chrono::system_clock::now();
    uic::Tone3000ResultsRequest request{false, "amp", "  Twin ", "popular", 1};
    uic::Tone3000CachedResults results;
    results.request = request;
    results.tones.resize(3);
    results.fetchedAt = t0;
    cache.Store(results);

    uic::Tone3000ResultsRequest same{false, "amp", "twin", "popular", 1};
    Expect(cache.Find(same, t0 + 59min).has_value(), "the same search, ignoring case and spaces, within the hour");
    Expect(!cache.Find({false, "amp", "twin", "recent", 1}, t0).has_value(), "another sort is another request");
    Expect(!cache.Find({false, "amp", "twin", "popular", 2}, t0).has_value(), "another page is another request");
    Expect(!cache.Find(same, t0 - 1min).has_value(), "a clock set back is stale");
    Expect(!cache.Find(same, t0 + 60min).has_value(), "an hour old is stale");
    Expect(!cache.Find(same, t0).has_value(), "a stale entry is dropped");

    uic::Tone3000CachedResults favourites;
    favourites.request = {true, "amp", "x", "popular", 1};
    favourites.fetchedAt = t0;
    cache.Store(favourites);
    Expect(cache.Find({true, "cab", "y", "recent", 1}, t0).has_value(), "favourites ignore all but the page");

    for (int page = 1; page <= 45; ++page)
    {
        uic::Tone3000CachedResults r;
        r.request = {false, "amp", "", "popular", page};
        r.fetchedAt = t0;
        cache.Store(r);
    }

    Expect(!cache.Find({false, "amp", "", "popular", 1}, t0).has_value(), "the oldest go past forty");
    Expect(cache.Find({false, "amp", "", "popular", 45}, t0).has_value(), "the newest stay");

    Expect(uic::DescribeTone3000ResultsAge(t0, t0 + 30s) == "just now", "under a minute");
    Expect(uic::DescribeTone3000ResultsAge(t0, t0 + 12min) == "12 min ago", "minutes");
    Expect(uic::DescribeTone3000ResultsAge(t0, t0 + 61min) == "over an hour ago", "an hour");
    Expect(uic::DescribeTone3000ResultsAge(t0, t0 + 3h) == "3 hours ago", "hours");

    // A creator's tones are their own request, whatever the category (tone3000Discover.test.ts).
    uic::Tone3000ResultsRequest base{false, "amp", "", "popular", 1};
    auto byCreator = base;
    byCreator.creator = "AmalgamAudio";
    auto otherCategory = byCreator;
    otherCategory.categoryId = "cab";
    otherCategory.creator = "amalgamaudio";
    Expect(uic::Tone3000ResultsCache::Key(byCreator) == uic::Tone3000ResultsCache::Key(otherCategory),
           "a creator's search ignores the category and the name's case");
    Expect(uic::Tone3000ResultsCache::Key(byCreator) != uic::Tone3000ResultsCache::Key(base),
           "a creator's search is apart from the category's");
}

uic::tone3000::Tone Tone(const std::string& id, const std::string& gear = {}, const std::string& format = {})
{
    uic::tone3000::Tone tone;
    tone.id = id;
    tone.title = "Tone " + id;
    tone.gear = gear;
    tone.format = format;
    return tone;
}

void TestDiscover()
{
    using std::chrono::sys_days;
    const auto day = [](int y, unsigned m, unsigned d) {
        return std::chrono::system_clock::time_point(sys_days(
                   std::chrono::year_month_day(std::chrono::year(y), std::chrono::month(m), std::chrono::day(d)))) +
               12h;
    };

    const auto& gears = uic::Tone3000SuggestionGears();
    const auto first = uic::PickTone3000SuggestionGear(day(2026, 1, 1));
    Expect(first == "cab", "the year starts on the first gear");
    Expect(uic::PickTone3000SuggestionGear(day(2026, 1, 2)) == "pedal", "a step a day");
    Expect(uic::PickTone3000SuggestionGear(day(2026, 1, 1 + static_cast<unsigned>(gears.size()))) == first,
           "round again after every gear");

    const auto ordered =
        uic::OrderTone3000Suggestions({Tone("1"), Tone("2"), Tone("3"), Tone("4")},
                                      [](const uic::tone3000::Tone& t) { return t.id == "2"; }, {Tone("3")});
    Expect(ordered.size() == 3 && ordered[0].id == "1" && ordered[1].id == "4" && ordered[2].id == "2",
           "not in the library first, the trending ones left out");

    Expect(uic::IsLoadableTone3000Tone(Tone("1", "amp", "nam")) && uic::IsLoadableTone3000Tone(Tone("1", "", "ir")) &&
               uic::IsLoadableTone3000Tone(Tone("1")),
           "NAM, IR and unknown tones load");
    Expect(!uic::IsLoadableTone3000Tone(Tone("1", "amp", "aida-x")), "AIDA-X does not");

    uic::Tone3000DiscoverAnswers answers;
    answers.trending = std::vector<uic::tone3000::Tone>{};

    for (int i = 0; i < 12; ++i)
    {
        answers.trending->push_back(Tone(std::to_string(i), "amp", i == 0 ? "aida-x" : "nam"));
    }

    answers.suggestions = std::vector<uic::tone3000::Tone>{Tone("s1", "cab", "ir"), Tone("s2", "cab", "aida-x")};
    Expect(!answers.Complete(), "the creators failed");
    const auto now = std::chrono::system_clock::now();
    auto data = uic::BuildTone3000Discover(answers, "cab", now);
    Expect(data.trending.size() == 10 && data.trending[0].id == "1", "the loadable top ten");
    Expect(data.suggestions.size() == 1 && data.creatorsFailed && data.suggestionGear == "cab",
           "loadable suggestions, the creators marked failed");
    uic::tone3000::User nameless, named;
    named.username = "@amalgamaudio";
    answers.creators = std::vector<uic::tone3000::User>{nameless, named};
    Expect(answers.Complete(), "every request answered");
    data = uic::BuildTone3000Discover(answers, "cab", now);
    Expect(!data.creatorsFailed && data.creators.size() == 1, "a creator with no username is left out");
}

void TestLabels()
{
    auto a2 = Tone("1");
    a2.modelsCount = 1;
    a2.a2ModelsCount = 1;
    Expect(uic::DescribeTone3000Contents(a2) == "1 model \xC2\xB7 A2", "one A2 model");
    auto a1 = Tone("1");
    a1.modelsCount = 1200;
    a1.a1ModelsCount = 1200;
    Expect(uic::DescribeTone3000Contents(a1) == "1,200 models \xC2\xB7 A1", "A1 models, the count grouped");
    auto irs = Tone("1", "cab", "ir");
    irs.modelsCount = 3;
    irs.irsCount = 3;
    Expect(uic::DescribeTone3000Contents(irs) == "3 IRs", "IRs");

    Expect(uic::DescribeTone3000Gear("amp-cab") == "Full rig" && uic::DescribeTone3000Gear("outboard") == "Preamp",
           "gear for people");
    Expect(uic::DescribeTone3000Gear("weird") == "Weird" && uic::DescribeTone3000Gear("") == "Tone",
           "an unknown gear capitalised, none a tone");
    Expect(uic::DescribeTone3000GearPlural("cab") == "cab IRs" &&
               uic::DescribeTone3000GearPlural("pedal") == "pedals" &&
               uic::DescribeTone3000GearPlural("outboard") == "preamps",
           "plurals");

    auto tone = Tone("1");
    tone.creatorName = "AmalgamAudio";
    tone.creatorUsername = "amalgamaudio";
    Expect(uic::Tone3000CreatorLabel(tone) == "AmalgamAudio", "the display name");
    tone.creatorName = "@flaviospanker";
    Expect(uic::Tone3000CreatorLabel(tone) == "flaviospanker", "a username without its @");
    Expect(uic::Tone3000CreatorLabel(Tone("2")) == "community", "nobody");
    uic::tone3000::User user;
    user.username = "@someone";
    Expect(uic::Tone3000CreatorLabel(user) == "someone", "a creator with no display name");

    Expect(uic::Tone3000BackLabel(nullptr, uic::Tone3000Mode::Discover, {}) == "Back to Discover", "to Discover");
    Expect(uic::Tone3000BackLabel(nullptr, uic::Tone3000Mode::Favourites, {}) == "Back to favourites", "to favourites");
    Expect(uic::Tone3000BackLabel(nullptr, uic::Tone3000Mode::Search, "Amalgam") == "Back to Amalgam",
           "to the creator");
    Expect(uic::Tone3000BackLabel(nullptr, uic::Tone3000Mode::Search, {}) == "Back to results", "to the results");
    auto previous = Tone("9");
    previous.title = " Twin ";
    Expect(uic::Tone3000BackLabel(&previous, uic::Tone3000Mode::Discover, {}) == "Back to Twin", "to the last tone");
    previous.title.clear();
    Expect(uic::Tone3000BackLabel(&previous, uic::Tone3000Mode::Discover, {}) == "Back to the last tone",
           "an untitled one");
}

void TestTonePage()
{
    auto amp = Tone("1", "amp");
    amp.makes = {"Marshall JCM800"};
    amp.tags = {"crunch"};
    auto similar = uic::PickTone3000SimilarSearch(amp);
    Expect(similar && similar->query == "Marshall JCM800" && similar->gear.empty() && similar->label == similar->query,
           "the captured gear first");

    auto rig = Tone("2", "amp-cab");
    rig.tags = {"NAM", "A2", "british crunch"};
    similar = uic::PickTone3000SimilarSearch(rig);
    Expect(similar && similar->query == "british crunch" && similar->gear == "full-rig",
           "else the first tag that describes a sound, kept to the gear");
    auto bare = Tone("3");
    bare.tags = {"nam"};
    Expect(!uic::PickTone3000SimilarSearch(bare), "nothing to go on");

    const auto paragraphs =
        uic::Tone3000DescriptionParagraphs("Hi <b>there</b>\nsee https://example.com/a?b=1.\r\n\r\nSecond");
    Expect(paragraphs.size() == 2, "paragraphs at blank lines");

    if (paragraphs.size() == 2)
    {
        const auto& p = paragraphs[0];
        Expect(p.size() == 5 && p[0].text == "Hi <b>there</b>" && p[1].lineBreak && p[2].text == "see " && p[3].link &&
                   p[3].text == "https://example.com/a?b=1" && p[4].text == ".",
               "a line break, and the URL a link without its full stop");
        Expect(paragraphs[1].size() == 1 && paragraphs[1][0].text == "Second", "the second paragraph");
    }

    const auto schemes = uic::Tone3000DescriptionParagraphs("javascript:alert(1) https://x.test/\"onmouseover=1");
    bool linkedScript = false, linkedQuote = false;

    for (const auto& run : schemes.empty() ? std::vector<uic::Tone3000TextRun>{} : schemes[0])
    {
        linkedScript |= run.link && run.text.find("javascript") != std::string::npos;
        linkedQuote |= run.link && run.text.find('"') != std::string::npos;
    }

    Expect(!linkedScript && !linkedQuote, "only http(s), and a link stops at a quote");
    Expect(uic::Tone3000DescriptionParagraphs("  \n ").empty(), "no text, no paragraphs");

    Expect(uic::DescribeTone3000Licence("t3k") == "Tone3000 licence", "Tone3000's own");
    Expect(uic::DescribeTone3000Licence("cco") == "CC0", "cc0 however it is spelt");
    Expect(uic::DescribeTone3000Licence("CC BY_NC") == "CC BY-NC", "Creative Commons");
    Expect(uic::DescribeTone3000Licence("").empty(), "none");
    Expect(uic::Tone3000LicenceUrl("cc-by-nc") == "https://creativecommons.org/licenses/by-nc/4.0/",
           "a CC licence's page");
    Expect(uic::Tone3000LicenceUrl("t3k").empty(), "no page for Tone3000's");

    auto published = Tone("4");
    published.publishedAt = "2026-09-01T10:00:00Z";
    Expect(uic::DescribeTone3000Published(published) == "1 Sep 2026", "the published date");
    published.publishedAt = "soon";
    Expect(uic::DescribeTone3000Published(published).empty(), "a date that does not read");

    uic::tone3000::Model model;
    model.architecture = "2";
    model.size = "standard";
    Expect(uic::DescribeTone3000ModelFacts(model) == "A2 \xC2\xB7 Standard", "architecture and size");
    model.size = "custom";
    Expect(uic::DescribeTone3000ModelFacts(model) == "A2", "a custom size left out");

    std::vector<uic::tone3000::Model> models(3);
    models[0].id = "1";
    models[1].id = "2";
    models[2].id = "3";
    Expect(uic::InitialTone3000ModelSelection(models, {"2"}) == std::set<std::string>{"1", "3"},
           "the models not in the library yet");
    Expect(uic::InitialTone3000ModelSelection(models, {"1", "2", "3"}) == std::set<std::string>{"1", "2", "3"},
           "all of them when every one is");
}

void TestRows()
{
    auto tone = Tone("1", "amp-cab");
    tone.creatorUsername = "@Amalgam";
    tone.tags = {"british crunch"};
    const auto creator = uic::Tone3000RowRequestFor(uic::Tone3000RowKind::Creator, tone);
    Expect(creator && creator->key == "creator:amalgam" && creator->search.creators == "Amalgam" &&
               creator->search.pageSize == 13 && creator->search.sort == "downloads-all-time",
           "a creator's row asks for thirteen of their most downloaded");
    const auto similar = uic::Tone3000RowRequestFor(uic::Tone3000RowKind::Similar, tone);
    Expect(similar && similar->key == "similar:british crunch|full-rig" && similar->search.gear == "full-rig",
           "the similar row searches its tag in the gear");
    Expect(!uic::Tone3000RowRequestFor(uic::Tone3000RowKind::Creator, Tone("2")), "no creator, no row");

    std::vector<uic::tone3000::Tone> answer{Tone("1"), Tone("2", "", "aida-x")};

    for (int i = 3; i < 20; ++i)
    {
        answer.push_back(Tone(std::to_string(i)));
    }

    const auto shown = uic::Tone3000RowTones(answer, "1");
    Expect(shown.size() == 12 && shown[0].id == "3", "twelve, not the tone itself nor one that cannot load");

    uic::Tone3000RowCache cache;
    const auto t0 = std::chrono::system_clock::now();
    cache.Store("creator:a", {Tone("5")}, t0);
    Expect(cache.Find("creator:a", t0 + 59min).has_value(), "a row is kept an hour");
    Expect(!cache.Find("creator:a", t0 + 61min).has_value(), "and not after");

    for (int i = 0; i < 30; ++i)
    {
        cache.Store("similar:" + std::to_string(i), {}, t0);
    }

    Expect(!cache.Find("similar:0", t0).has_value() && cache.Find("similar:29", t0).has_value(),
           "the oldest rows go past the limit");
}

void TestParsing()
{
    namespace t3 = uic::tone3000;
    Expect(t3::TrendingPath() == "/tones/trending", "trending");
    Expect(t3::TrendingPath("cab") == "/tones/trending?gear=cab", "trending of a gear");
    Expect(t3::UsersPath() == "/users?sort=downloads&page=1&page_size=10", "the top creators");
    t3::SearchQuery search;
    search.creators = "amalgam audio";
    search.pageSize = 13;
    search.sort = "downloads-all-time";
    Expect(t3::TonesSearchPath(search) ==
               "/tones/search?page=1&page_size=13&sort=downloads-all-time&creators=amalgam%20audio",
           "a creator's search");

    const auto tone = t3::ParseTone(nlohmann::json::parse(R"({
        "id": 7, "title": "Twin", "format": "nam", "url": "https://www.tone3000.com/tones/twin-7",
        "published_at": "2026-09-01T00:00:00Z", "a2_models_count": 3, "favorites_count": 12,
        "makes": [{"name": " Fender Twin "}, {"name": ""}],
        "user": {"username": "amp", "avatar_url": "javascript:x", "is_verified": true}})"));
    Expect(tone.format == "nam" && tone.url == "https://www.tone3000.com/tones/twin-7" && tone.a2ModelsCount == 3 &&
               tone.favorites == 12,
           "a listing's fields");
    Expect(tone.makes == std::vector<std::string>{"Fender Twin"} && tone.creatorVerified &&
               tone.creatorAvatarUrl.empty(),
           "makes trimmed, the tick, an avatar that is not http(s) dropped");

    const auto users = t3::ParseUsers(nlohmann::json::parse(R"({"data": [
        {"id": 1, "username": "a", "display_name": "A A", "tones_count": 8, "downloads_count": 537000,
         "avatar_url": "https://x.test/a.png"},
        {"id": 2}]})"));
    Expect(users.items.size() == 1 && users.items[0].displayName == "A A" && users.items[0].tonesCount == 8 &&
               users.items[0].downloads == 537000 && users.items[0].avatarUrl == "https://x.test/a.png",
           "creators, one without a username left out");
}
} // namespace

int main()
{
    TestLocalPresets();
    TestTone3000Helpers();
    TestImportStatus();
    TestCache();
    TestDiscover();
    TestLabels();
    TestTonePage();
    TestRows();
    TestParsing();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)" << std::endl;
        return 1;
    }

    std::cout << "TonesBrowseTests passed" << std::endl;
    return 0;
}
