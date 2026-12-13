/**
 * ModelsIrsTests.cpp - what Tones > "Models & IRs" works out before it draws (uiclient/ModelsIrs.h):
 * the tag-list parser, the saved folders, the Kind list and its counts, copies by content, a row's
 * facts without placeholder gear, the selection kept to what is listed, the index query and its
 * pages, and the words for a cleanup's result. The web UI's tagList.ts and its page follow the same
 * rules.
 */

#include <algorithm>
#include <iostream>
#include <string>
#include <vector>

#include <nlohmann/json.hpp>

#include "uiclient/LibraryManager.h"
#include "uiclient/ModelsIrs.h"
#include "uiclient/NameOrder.h"
#include "uiclient/UiClientParsing.h"
#include "uiclient/ResourceIndex.h"

using namespace guitarfx::uiclient;
namespace lm = guitarfx::uiclient::library_manager;
namespace mi = guitarfx::uiclient::models_irs;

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

std::string Joined(const std::vector<std::string>& parts)
{
    std::string text;

    for (const auto& p : parts)
    {
        text += (text.empty() ? "" : "|") + p;
    }

    return text;
}

LibraryResource Entry(const std::string& id, const std::string& type, const std::string& category,
                      const std::string& contentHash = {})
{
    LibraryResource r;
    r.id = id;
    r.type = type;
    r.name = id;
    r.category = category;

    if (!contentHash.empty())
    {
        r.metadata["contentHash"] = contentHash;
    }

    return r;
}

ResourceFolderListing::File File(const std::string& name, std::int64_t size, std::int64_t mtime)
{
    ResourceFolderListing::File f;
    f.name = name;
    f.path = "D:/Captures/" + name;
    f.resourceType = "nam";
    f.sizeBytes = size;
    f.mtimeNs = mtime;
    return f;
}

void TestTags()
{
    Expect(Joined(mi::ParseTagList(" clean, Crunch ;clean\nlead\r\n , ;CRUNCH")) == "clean|Crunch|lead",
           "commas, semicolons and new lines split; trimmed; empties dropped; one spelling kept");
    Expect(mi::ParseTagList("  \n ; , ").empty(), "nothing but separators is no tags");
    Expect(Joined(mi::ParseTagList("hi gain")) == "hi gain", "a space is part of a tag");
    Expect(mi::SameTag("Clean ", "clean") && !mi::SameTag("clean", "cleans"), "tags match whatever their capitals");
    Expect(mi::HasTag({"Lead", "Clean"}, "CLEAN") && !mi::HasTag({"Lead"}, "clean"), "HasTag ignores capitals");
    Expect(Joined(mi::ToggledTag({"Lead", "Clean"}, "clean")) == "Lead",
           "a tag on is taken off, whatever its capitals");
    Expect(Joined(mi::ToggledTag({"Lead"}, " clean ")) == "Lead|clean", "a tag off is put on, trimmed");

    const auto tags = mi::SelectionTags({{"clean", "amp"}, {"Clean", "lead"}, {"CLEAN"}});
    Expect(tags.size() == 3 && tags[0].tag == "clean" && tags[0].onAll && tags[0].count == 3,
           "a tag on every selected item is whole, under its first spelling");
    Expect(tags.size() == 3 && tags[1].tag == "amp" && !tags[1].onAll && tags[2].tag == "lead" && !tags[2].onAll,
           "a tag on only some is partial; those follow, A to Z");
}

void TestFolders()
{
    nlohmann::json settings = nlohmann::json::object();
    Expect(mi::SavedFolders(settings).empty(), "no setting, no folders");
    settings["resources.folderBrowser.roots"] = nlohmann::json::array(
        {{{"id", "a"}, {"path", "D:\\Captures\\Amps\\"}, {"label", ""}}, {{"id", ""}, {"path", "x"}}, 3});
    auto folders = mi::SavedFolders(settings);
    Expect(folders.size() == 1 && folders[0].label == "Amps", "one with no label is called by its last part");

    bool added = false;
    Expect(mi::AddSavedFolder(folders, "d:/captures/amps", &added) == "a" && !added,
           "the same folder written another way is the one saved");
    const auto id = mi::AddSavedFolder(folders, "E:\\IRs", &added);
    Expect(added && folders.size() == 2 && folders[1].label == "IRs" && id.rfind("root-", 0) == 0,
           "a new one is added");
    const auto written = mi::SavedFoldersJson(folders);
    Expect(written.size() == 2 && written[1]["path"] == "E:\\IRs" && written[1]["id"] == id,
           "written back as id, path and label");

    Expect(mi::IsPathWithin("D:\\Captures\\Amps\\Plexi", "d:/captures/amps/") &&
               !mi::IsPathWithin("D:/CapturesX", "D:/Captures"),
           "within a root whatever the slashes and capitals, and not by a shared prefix");
    Expect(mi::FolderName("D:\\Captures\\Plexi\\") == "Plexi" &&
               mi::ParentFolder("D:\\Captures\\Plexi") == "D:\\Captures",
           "a path's last part and its parent");

    const mi::SavedFolder root{"a", "D:\\Captures", "My captures"};
    const auto crumbs = mi::Breadcrumb("D:\\Captures\\Amps\\Plexi", root);
    Expect(crumbs.size() == 3 && crumbs[0].first == "My captures" && crumbs[0].second == "D:\\Captures" &&
               crumbs[1].first == "Amps" && crumbs[2].first == "Plexi" &&
               crumbs[2].second == "D:\\Captures\\Amps\\Plexi",
           "the breadcrumb starts at the saved folder's name");
    Expect(mi::Breadcrumb("E:\\Other", root).size() == 1, "a folder outside the saved one stands alone");
}

void TestSort()
{
    std::vector<ResourceFolderListing::File> files{File("b.nam", 10, 3), File("A.nam", 30, 1), File("c.nam", 20, 2)};
    mi::SortFolderFiles(files, "name");
    Expect(files[0].name == "A.nam" && files[1].name == "b.nam" && files[2].name == "c.nam", "by name, any case");
    mi::SortFolderFiles(files, "recent");
    Expect(files[0].name == "b.nam" && files[2].name == "A.nam", "newest first");
    mi::SortFolderFiles(files, "size");
    Expect(files[0].name == "A.nam" && files[2].name == "b.nam", "largest first");
    mi::SortFolderFiles(files, "creator");
    Expect(files[0].name == "A.nam", "a sort folders do not have falls back to the name");

    ClientState state;
    state.resources["nam"] = {Entry("zeta", "nam", "amp"), Entry("Alpha", "nam", "amp"), Entry("beta", "nam", "amp")};
    state.appSettings["resources.favorites"] = nlohmann::json::array({"zeta"});
    const auto byName = lm::Filtered(state, lm::Filter{});
    Expect(byName.size() == 3 && byName[0].resource->id == "Alpha" && byName[2].resource->id == "zeta",
           "the library's name sort is plain A to Z: a favourite is not floated");

    state.resources["nam"][1].metadata = {{"gearMake", "Marshall"}, {"gearModel", "Plexi"}};
    lm::Filter search;
    search.query = "plexi";
    Expect(lm::Filtered(state, search).size() == 1, "the library's search looks at the gear");
}

void TestKinds()
{
    ClientState state;
    state.resources["nam"] = {Entry("a", "nam", "amp"),      Entry("b", "nam", "amp"), Entry("c", "nam", "pedal"),
                              Entry("d", "nam", "My stuff"), Entry("e", "nam", ""),    Entry("f", "nam", "cab")};
    state.resources["ir"] = {Entry("g", "ir", "cab"), Entry("h", "ir", "cab"), Entry("i", "ir", "reverb"),
                             Entry("j", "ir", "full-rig")};
    const auto kinds = mi::KindOptions(lm::AllItems(state));
    std::string text;

    for (const auto& k : kinds)
    {
        text += (k.indent ? " >" : " ") + k.label + "=" + std::to_string(k.count);
    }

    Expect(text == " All kinds=10 Models=6 >Amps=2 >Pedals=1 >My stuff=1 IRs=4 >Full rigs=1 >Cabs=2 >Reverbs=1",
           "kinds: types with their categories under them (one both types use goes to the type with more), known "
           "ones first, each with its count: " +
               text);
    Expect(kinds[2].type == "nam" && kinds[2].category == "amp", "a kind is still a type and a category underneath");
    Expect(mi::KindLabel("full-rig") == "Full rigs" && mi::KindLabel("outboard") == "Preamps" &&
               mi::KindLabel("My stuff") == "My stuff",
           "known categories take their label, others stay as written");
    Expect(mi::RowKind("nam", "amp") == "Model \xC2\xB7 Amps" && mi::RowKind("ir", "") == "IR", "a row's kind");
    Expect(mi::KindButtonLabel("all", "all") == "All kinds" && mi::KindButtonLabel("ir", "all") == "IRs" &&
               mi::KindButtonLabel("nam", "pedal") == "Pedals",
           "the Kind button says what is chosen");
    Expect(mi::FolderKindOptions().size() == 3, "a folder source offers the types only");

    // The library holds other things than models and IRs; the page lists and counts only these.
    state.resources["blend"] = {Entry("k", "blend", "amp")};
    Expect(lm::AllItems(state).size() == 11 && mi::LibraryItems(state).size() == 10 &&
               mi::ModelsAndIrs(lm::Filtered(state, lm::Filter{})).size() == 10 &&
               mi::KindOptions(mi::LibraryItems(state)).front().count == 10,
           "what is neither a model nor an IR is left out, so the count matches All kinds");
}

void TestCopiesAndSelection()
{
    ClientState state;
    state.resources["nam"] = {Entry("a", "nam", "amp", "nam-1"), Entry("b", "nam", "amp", "nam-1"),
                              Entry("c", "nam", "amp", "nam-2"), Entry("d", "nam", "amp")};
    state.resources["nam"][3].hash = "file-9";
    const auto items = lm::AllItems(state);
    const auto counts = mi::CopyCounts(items);
    Expect(counts.size() == 1 && counts.at("nam-1") == 2, "only content more than one entry holds is counted");
    Expect(mi::CopiesOf(items, "nam-1").size() == 2 && mi::CopiesOf(items, "").empty(),
           "the entries holding one content");
    Expect(mi::ContentKey(state.resources["nam"][3]) == "file-9", "with no content hash the file hash stands");
    Expect(mi::CopiesLabel(3) == "3 copies", "the badge");

    std::set<std::string> selected{"a", "b", "z"};
    Expect(mi::PruneSelection(selected, {"a", "c"}) && selected == std::set<std::string>{"a"},
           "the selection is kept to the rows listed");
    Expect(!mi::PruneSelection(selected, {"a"}), "nothing dropped, nothing changed");
    Expect(Joined(mi::RangeBetween({"a", "b", "c", "d"}, "c", "a")) == "a|b|c", "a range runs either way");
    Expect(Joined(mi::RangeBetween({"a", "b"}, "x", "b")) == "b", "an anchor no longer listed selects the row alone");
}

void TestRowFacts()
{
    auto entry = Entry("plexi", "nam", "amp");
    entry.metadata = {{"gearMake", "amp-make"},     {"gearModel", "amp-model"}, {"toneType", "hi_gain"},
                      {"architectureVersion", "2"}, {"creatorName", "Ann"},     {"provider", "local"}};
    entry.fileSizeBytes = 2048;
    entry.tags = {"clean"};
    auto facts = mi::LibraryRowFacts({&entry, "nam"});
    Expect(facts.kind == "Model \xC2\xB7 Amps" && facts.creator == "Ann" && facts.gear.empty() &&
               facts.source == "Local" && facts.size == "2.0 KB",
           "placeholder gear is never shown; source and size remain on the model");
    Expect(facts.Rest() == "A2 \xC2\xB7 Hi Gain",
           "quiet row metadata carries architecture and tone type only: " + facts.Rest());
    entry.metadata["toneType"] = "T3K-Null";
    Expect(mi::LibraryRowFacts({&entry, "nam"}).toneType.empty(), "a placeholder tone type is never shown");
    entry.metadata["toneType"] = "hi_gain";
    entry.metadata["gearMake"] = "Marshall";
    entry.metadata["gearModel"] = "Marshall Plexi";
    Expect(mi::LibraryRowFacts({&entry, "nam"}).gear == "Marshall Plexi", "real gear is shown, its make once");
    Expect(ResourceMetaLine(entry, "nam", false).find("Marshall Plexi") != std::string::npos,
           "the chooser's line has it too");
    entry.metadata["gearMake"] = "unknown";
    entry.metadata["gearModel"] = "";
    Expect(ResourceMetaLine(entry, "nam", false).find("unknown") == std::string::npos,
           "the chooser's line leaves placeholder gear out");

    ResourceFolderListing::File file = File("x.nam", 1024, 0);
    file.metadata = {{"gearMake", "n/a"}, {"architecture", "1"}};
    file.tags = {"index-tag"};
    const auto folderFacts = mi::FolderRowFacts(file, nullptr);
    Expect(folderFacts.kind == "Model" && folderFacts.gear.empty() && folderFacts.architecture == "A1" &&
               Joined(folderFacts.tags) == "index-tag" && folderFacts.size == "1.0 KB",
           "a folder file's facts, its index tags, no placeholder gear");
    Expect(FolderFileMetaLine(file, "nam", nullptr).find("n/a") == std::string::npos,
           "the folder line leaves placeholder gear out");
    Expect(mi::FolderRowFacts(file, &entry).kind == "Model \xC2\xB7 Amps" &&
               Joined(mi::FolderRowFacts(file, &entry).tags) == "clean",
           "in the library, its entry's category and tags stand");

    ClientState state;
    entry.filePath = "d:/captures/X.NAM";
    state.resources["nam"] = {entry};
    Expect(mi::LibraryEntryOf(state, file) != nullptr, "a folder file is its library entry by path");
    file.path = "E:/elsewhere.nam";
    Expect(mi::LibraryEntryOf(state, file) == nullptr, "one not added has none");
    file.libraryId = "plexi";
    Expect(mi::LibraryEntryOf(state, file) != nullptr, "or by the id the engine gave");

    file.indexStatus = "missing";
    Expect(mi::IndexStateLabel(file) == "Not found", "missing reads Not found");
    file.movedOrHasOtherCopy = true;
    Expect(mi::IndexStateLabel(file) == "Moved", "missing with another copy reads Moved");
    file.indexStatus = "offline";
    Expect(mi::IndexStateLabel(file) == "Drive not connected", "offline reads Drive not connected");
    file.indexStatus = "present";
    Expect(mi::IndexStateLabel(file).empty(), "a present file has no badge");

    std::set<std::string> shown;
    const auto capture = mi::CaptureFacts({{"architecture", "A2"},
                                           {"architectureVersion", "2"},
                                           {"sampleRate", 48000},
                                           {"gearMake", "unknown"},
                                           {"modeledBy", "Bo"},
                                           {"extra", "kept"}},
                                          "nam", &shown);
    std::string labels;

    for (const auto& fact : capture)
    {
        labels += fact.label + "=" + fact.value + ";";
    }

    Expect(labels == "Creator=Bo;Architecture=A2;Sample rate=48000 Hz;", "a capture's facts, each once: " + labels);
    Expect(shown.count("architecture") == 1 && shown.count("architectureVersion") == 1 &&
               shown.count("gearMake") == 1 && shown.count("extra") == 0,
           "every spelling of a shown fact counts as shown; the rest is left for All metadata");
    Expect(mi::IsToneMatched({{"toneId", 12}}) && !mi::IsToneMatched({{"toneId", ""}}) && !mi::IsToneMatched(nullptr),
           "matched to a tone when the metadata names one");
}

void TestIndexPaging()
{
    mi::IndexQuery query;
    query.folderPath = "D:/Captures";
    query.query = "plexi";
    query.type = "nam";
    query.status = "notInLibrary";
    query.tags = {"clean"};
    query.favourites = true;
    query.sort = "recent";
    auto request = mi::IndexRequest(query, "r1", 200);
    Expect(request["requestId"] == "r1" && request["scope"] == "subfolders" && request["folderPath"] == "D:/Captures" &&
               request["resourceType"] == "nam" && request["status"] == "" && request["library"] == "notIn" &&
               request["favorites"] == true && request["sort"] == "modified" && request["offset"] == 200 &&
               request["limit"] == 200 && request["tags"].size() == 1 && request["query"] == "plexi",
           "a folder's filtered view: " + request.dump());
    Expect(!request.contains("sortDescending"), "the engine's default direction for each sort is the one wanted");

    mi::IndexQuery all;
    all.status = "missing";
    all.contentHash = "nam-1";
    request = mi::IndexRequest(all, "r2", 0);
    Expect(request["scope"] == "all" && request["resourceType"] == "" && request["status"] == "missing" &&
               request["library"] == "" && request["contentHash"] == "nam-1" && request["sort"] == "name",
           "every folder, a state and one file's copies: " + request.dump());
    Expect(query == query && !(query == all), "a view's query can be compared with the one in force");

    mi::IndexPages pages;
    const auto first = pages.Begin();
    Expect(pages.loading && !pages.answered && pages.More().empty(), "no second page while the first is on its way");

    LocalIndexResults stale;
    stale.requestId = "someone-else";
    Expect(!pages.Accept(stale) && pages.loading, "an answer to another request is not taken");

    LocalIndexResults reply;
    reply.requestId = first;
    reply.files.assign(200, File("a.nam", 1, 1));
    reply.total = 893;
    reply.hasMore = true;
    reply.tagCounts = {{"clean", 4}};
    Expect(pages.Accept(reply) && !pages.loading && pages.answered && pages.files.size() == 200 && pages.total == 893 &&
               pages.hasMore && pages.tagCounts.size() == 1,
           "the first page, the engine's total and that more follow");
    Expect(mi::ShowMoreLabel(pages.files.size(), 893) == "Show more (200 of 893)", "the Show more row");

    const auto second = pages.More();
    Expect(!second.empty() && second != first && pages.loading, "the next page is asked for once");
    reply.requestId = second;
    reply.offset = 200;
    reply.files.assign(150, File("b.nam", 1, 1));
    reply.hasMore = false;
    Expect(pages.Accept(reply) && pages.files.size() == 350 && !pages.hasMore && pages.total == 893,
           "a later page is added under the rows shown");
    Expect(pages.More().empty(), "nothing more to ask for");

    // An engine that does not page: no total, so the page is everything.
    const auto again = pages.Begin();
    LocalIndexResults old;
    old.requestId = again;
    old.files.assign(7, File("c.nam", 1, 1));
    old.hasMore = true; // not believed without a total
    Expect(pages.Accept(old) && pages.files.size() == 7 && pages.total == 7 && !pages.hasMore,
           "a reply with no total is taken as complete");

    Expect(mi::CountLabel(728, 728) == "728" && mi::CountLabel(12, 728) == "12 of 728" &&
               mi::CountLabel(200, 25736) == "200 of 25,736" && mi::Grouped(1234567) == "1,234,567" &&
               mi::Grouped(999) == "999",
           "the toolbar's count");
}

void TestCleanupAndChain()
{
    // The engine counts "in use" (skippedUsed) apart from every other reason (skipped).
    Expect(mi::CleanupResultText(12, 0, 3) == "Removed 12. Skipped 3 that are in use.", "removed and skipped in use");
    Expect(mi::CleanupResultText(1, 0, 0) == "Removed 1.", "removed alone");
    Expect(mi::CleanupResultText(0, 0, 1) == "Removed 0. Skipped 1 that is in use.", "one in use");
    Expect(mi::CleanupResultText(2, 2, 1) == "Removed 2. Skipped 1 that is in use. Skipped 2 others.",
           "skipped for another reason");
    Expect(mi::CleanupResultText(0, 1, 0) == "Removed 0. Skipped 1 other.", "one left for another reason");
    Expect(mi::CleanupResultText(0, 0, 0) == "Nothing to remove.", "nothing done");

    ClientState state;
    Expect(mi::ActiveChainUse(state).keys.empty(), "no preset, nothing in the chain");
    guitarfx::Preset preset;
    guitarfx::GraphNode node;
    guitarfx::ResourceRef byId;
    byId.resourceType = "nam";
    byId.resourceId = "plexi";
    guitarfx::ResourceRef byPath;
    byPath.resourceType = "ir";
    byPath.filePath = "D:\\IRs\\Room.wav";
    node.resources = {byId, byPath};
    preset.graph.nodes.push_back(node);
    state.activePreset = preset;
    const auto use = mi::ActiveChainUse(state);
    Expect(use.Has("nam", "plexi", "") && use.Has("ir", "", "d:/irs/room.WAV") && !use.Has("ir", "plexi", "") &&
               !use.Has("nam", "", ""),
           "the chain's models and IRs, by library id and by path");
}

/// The one name order of both UIs; core/ui/tests/nameOrder.test.ts holds the same cases.
void TestNameOrder()
{
    using guitarfx::uiclient::CompareNames;
    std::vector<std::string> names = {"b", "Amp 10", "amp 2", "[AMP] x", "10 SLO", "2 SLO", " Vemuram", "Amp 2b", "A"};
    std::stable_sort(names.begin(), names.end(), guitarfx::uiclient::NameLess);
    const std::vector<std::string> expected = {"2 SLO",  "10 SLO", "[AMP] x", "A",       "amp 2",
                                               "Amp 2b", "Amp 10", "b",       " Vemuram"};
    Expect(names == expected, "digits as numbers, punctuation before letters, no case, spaces trimmed");
    Expect(CompareNames("Amp 02", "Amp 2") == 0 && CompareNames("a", "A") == 0 && CompareNames("", "") == 0,
           "leading zeros and case make no difference");
    Expect(CompareNames("Amp", "Amp 1") < 0 && CompareNames("Amp 1", "Amp") > 0 && CompareNames("9", "a") < 0,
           "a shorter name first, a digit before a letter");
}

void TestReviewRegressions()
{
    // SameTag collapses internal whitespace runs like the engine does.
    Expect(mi::SameTag("hi  gain", "Hi Gain") && mi::ParseTagList("hi gain, hi  gain").size() == 1,
           "tag matching collapses internal whitespace");

    // POSIX root prefix check.
    Expect(mi::IsPathWithin("/amps/plexi.nam", "/"), "POSIX root contains paths under /");

    // KindOptions merges mixed spellings and LibraryManager::Filtered matches them.
    ClientState state;
    LibraryResource a;
    a.id = "a";
    a.name = "A";
    a.category = "amp";
    a.inAppData = true;
    a.metadata = {{"toneTitle", "Vintage Marshall Pack"}};
    LibraryResource b;
    b.id = "b";
    b.name = "B";
    b.category = "Amp";
    b.inAppData = false;
    b.inAppDataKnown = true;
    b.metadata = {{"provider", "tone3000"}};
    state.resources["nam"] = {a, b};

    const auto kinds = mi::KindOptions(lm::AllItems(state));
    int ampKinds = 0;

    for (const auto& k : kinds)
    {
        if (k.indent && k.label == "Amps")
        {
            ++ampKinds;
            Expect(k.count == 2, "merged Amps kind counts both amp and Amp");
        }
    }

    Expect(ampKinds == 1, "KindOptions merges mixed-case spellings into one Amps entry");

    lm::Filter byKind;
    byKind.type = "nam";
    byKind.category = "amp";
    Expect(lm::Filtered(state, byKind).size() == 2, "category filter matches both amp and Amp");

    lm::Filter byPack;
    byPack.query = "marshall pack";
    const auto packHits = lm::Filtered(state, byPack);
    Expect(packHits.size() == 1 && packHits[0].resource->id == "a", "library search matches toneTitle");

    // External local file identified on Tone3000 (inAppData == false) must not be a cleanup candidate.
    const auto candidates = lm::CleanupCandidates(state, "all");
    Expect(candidates.size() == 1 && candidates[0].resource->id == "a",
           "cleanup only considers files actually stored in app data");

    // FolderRowFacts uses file.category when unimported and maps WaveNet -> A1.
    ResourceFolderListing::File f;
    f.resourceType = "nam";
    f.category = "pedal";
    f.metadata = {{"architecture", "WaveNet"}};
    const auto facts = mi::FolderRowFacts(f, nullptr);
    Expect(facts.kind == "Model \xC2\xB7 Pedals" && facts.architecture == "A1",
           "unimported folder row keeps file.category and maps WaveNet -> A1");

    // RangeBetween returns empty when target key is not in listed.
    Expect(mi::RangeBetween({"a", "b"}, "a", "missing").empty(), "RangeBetween returns empty for unlisted target");

    // IndexPages clears hasMore when an empty follow-up page arrives.
    mi::IndexPages pages;
    const auto id1 = pages.Begin();
    LocalIndexResults r1;
    r1.requestId = id1;
    r1.total = 5;
    r1.offset = 0;
    r1.hasMore = true;
    r1.files.resize(2);
    pages.Accept(r1);
    const auto id2 = pages.More();
    LocalIndexResults r2;
    r2.requestId = id2;
    r2.total = 5;
    r2.offset = 2;
    r2.hasMore = true;
    pages.Accept(r2);
    Expect(!pages.hasMore, "empty page stops further pagination");
}

void TestUsedByItemsParsing()
{
    const nlohmann::json structured = {
        {"id", "nam-1"},
        {"name", "Plexi"},
        {"inUse", true},
        {"usedBy", {"Crunch Rig", "Lead Stack"}},
        {"usedByCount", 4},
        {"usedByItems",
         {
             {{"kind", "preset"}, {"id", "p-1"}, {"name", "Crunch Rig"}},
             {{"kind", "composite"}, {"id", "c-1"}, {"name", "Lead Stack"}},
             {{"kind", "blend"}, {"id", "b-1"}, {"name", "Plexi Blend"}},
             {{"kind", "effectPreset"}, {"id", "ep-1"}, {"name", "Bright Cab"}, {"effectType", "ir_cab"}},
         }},
    };
    const auto parsed = guitarfx::uiclient::parse::Resource(structured, "nam");
    Expect(parsed.inUse && parsed.usedByCount == 4 && parsed.usedByItems.size() == 4,
           "parses all structured usedByItems");
    Expect(parsed.usedByItems[0].kind == "preset" && parsed.usedByItems[0].id == "p-1" &&
               parsed.usedByItems[0].name == "Crunch Rig",
           "preset use carries id and name");
    Expect(parsed.usedByItems[1].kind == "composite" && parsed.usedByItems[1].id == "c-1", "composite use carries id");
    Expect(parsed.usedByItems[3].kind == "effectPreset" && parsed.usedByItems[3].effectType == "ir_cab",
           "effectPreset use carries effectType");

    const nlohmann::json legacy = {
        {"id", "nam-2"},
        {"name", "Legacy"},
        {"inUse", true},
        {"usedBy", {"Clean Rig", "Blend: Dual Amp"}},
    };
    const auto fallback = guitarfx::uiclient::parse::Resource(legacy, "nam");
    Expect(fallback.usedByItems.size() == 2 && fallback.usedByItems[0].kind == "preset" &&
               fallback.usedByItems[0].name == "Clean Rig" && fallback.usedByItems[1].kind == "blend" &&
               fallback.usedByItems[1].name == "Dual Amp",
           "falls back to legacy usedBy labels when usedByItems is absent");
}

void TestAggregatedFacetsAndCategoryQuery()
{
    ClientState state;
    LibraryResource amp;
    amp.id = "lib-amp";
    amp.type = "nam";
    amp.name = "Plexi";
    amp.category = "Amps";
    amp.tags = {"crunch"};
    LibraryResource cab;
    cab.id = "lib-cab";
    cab.type = "ir";
    cab.name = "V30";
    cab.category = "cab";
    cab.tags = {"4x12"};
    state.resources["nam"] = {amp};
    state.resources["ir"] = {cab};

    // Fallback before localIndexStatus arrives: computed from Library.
    const auto fallbackKinds = mi::AggregatedKindOptions(state);
    Expect(fallbackKinds.size() == 5 && fallbackKinds[0].count == 2, "fallback aggregated kinds use library");
    const auto fallbackNamTags = mi::AggregatedTagCounts(state, "nam");
    Expect(fallbackNamTags.size() == 1 && fallbackNamTags[0].first == "crunch", "fallback nam tags use library");

    // Once engine facets arrive, both Models & IRs and single-type pickers use the aggregated set.
    state.localIndex.facets.known = true;
    state.localIndex.facets.categories = {
        {"nam", "Amps", 12}, {"nam", "pedal", 3}, {"nam", "", 5}, {"ir", "cab", 7}, {"ir", "reverb", 2},
    };
    state.localIndex.facets.tagCounts = {{"crunch", 9}, {"4x12", 4}, {"ambient", 2}};
    state.localIndex.facets.namTagCounts = {{"crunch", 9}};
    state.localIndex.facets.irTagCounts = {{"4x12", 4}, {"ambient", 2}};

    const auto allKinds = mi::AggregatedKindOptions(state);
    Expect(allKinds.size() == 7 && allKinds[0].label == "All kinds" && allKinds[0].count == 29,
           "aggregated all kinds total matches");
    Expect(allKinds[1].label == "Models" && allKinds[1].count == 20, "aggregated Models total matches");
    Expect(allKinds[2].label == "Amps" && allKinds[2].count == 12 && allKinds[2].indent, "aggregated Amps count");
    Expect(allKinds[4].label == "IRs" && allKinds[4].count == 9, "aggregated IRs total matches");

    const auto namOnly = mi::AggregatedKindOptions(state, "nam");
    Expect(namOnly.size() == 3 && namOnly[0].label == "All Categories" && namOnly[0].count == 20 &&
               namOnly[1].label == "Amps" && !namOnly[1].indent && namOnly[2].label == "Pedals",
           "single-type nam aggregated kinds");
    const auto irOnly = mi::AggregatedKindOptions(state, "ir");
    Expect(irOnly.size() == 3 && irOnly[0].label == "All Categories" && irOnly[0].count == 9 &&
               irOnly[1].label == "Cabs" && irOnly[2].label == "Reverbs",
           "single-type ir aggregated kinds");

    Expect(mi::AggregatedTagCounts(state).size() == 3, "aggregated all tags");
    Expect(mi::AggregatedTagCounts(state, "nam").size() == 1, "aggregated nam tags");
    Expect(mi::AggregatedTagCounts(state, "ir").size() == 2, "aggregated ir tags");

    mi::IndexQuery q;
    q.type = "nam";
    q.category = "Amps";
    const auto req = mi::IndexRequest(q, "req-1", 0);
    Expect(req.value("category", std::string()) == "Amps", "IndexRequest carries category filter");

    Expect(mi::AggregatedTotalCount(state) == 29 && mi::AggregatedTotalCount(state, "nam") == 20 &&
               mi::AggregatedTotalCount(state, "ir") == 9,
           "AggregatedTotalCount matches full and per-type totals");

    q.excludeInLibrary = true;
    q.status = "missing";
    const auto allMissingReq = mi::IndexRequest(q, "req-2", 0);
    Expect(allMissingReq.value("status", std::string()) == "missing" &&
               allMissingReq.value("library", std::string()) == "notIn",
           "excludeInLibrary combines with missing status");
    q.status = "offline";
    const auto allOfflineReq = mi::IndexRequest(q, "req-3", 0);
    Expect(allOfflineReq.value("status", std::string()) == "offline" &&
               allOfflineReq.value("library", std::string()).empty(),
           "offline status clears notIn library filter");
}

void TestMergeAllItems()
{
    LibraryResource a = Entry("l1", "nam", "amp", "h1");
    a.name = "Amp 10";
    a.filePath = "D:/lib/amp10.nam";
    a.fileSizeBytes = 100;
    LibraryResource b = Entry("l2", "nam", "amp", "h2");
    b.name = "Clean Twin";
    b.filePath = "D:/Captures/clean.nam";
    b.fileSizeBytes = 300;
    LibraryResource c = Entry("l3", "nam", "amp", "h3");
    c.name = "Zed Fuzz";
    c.filePath = "D:/lib/zed.nam";
    c.fileSizeBytes = 50;

    std::vector<lm::Item> lib{{&a, "nam"}, {&b, "nam"}, {&c, "nam"}};

    auto f1 = File("Amp 2.nam", 200, 1000);
    f1.displayName = "Amp 2";
    f1.contentHash = "h4";
    auto dup = File("clean.nam", 300, 2000);
    dup.path = "d:\\captures\\CLEAN.nam";
    dup.displayName = "Clean Twin";
    dup.contentHash = "h2";
    auto f2 = File("Deluxe.nam", 400, 3000);
    f2.displayName = "Deluxe";
    f2.contentHash = "h5";
    std::vector<ResourceFolderListing::File> idx{f1, dup, f2};

    const auto full = mi::MergeAllItems(lib, idx, 3, false, "name");
    std::vector<std::string> got;

    for (const auto& ref : full.order)
    {
        got.push_back(ref.isLibrary ? lib[ref.index].resource->name : mi::ListedName(idx[ref.index]));
    }

    Expect(Joined(got) == "Amp 2|Amp 10|Clean Twin|Deluxe|Zed Fuzz" && full.shown == 5 && !full.hasMore,
           "MergeAllItems deduplicates and merges in natural name order: " + Joined(got));

    const auto paged = mi::MergeAllItems(lib, idx, 10, true, "name");
    got.clear();

    for (const auto& ref : paged.order)
    {
        got.push_back(ref.isLibrary ? lib[ref.index].resource->name : mi::ListedName(idx[ref.index]));
    }

    Expect(Joined(got) == "Amp 2|Amp 10|Clean Twin|Deluxe" && paged.shown == 12 && paged.hasMore,
           "MergeAllItems holds back trailing library items while more index pages remain: " + Joined(got));

    const auto bySize = mi::MergeAllItems(lib, idx, 3, false, "size");
    got.clear();

    for (const auto& ref : bySize.order)
    {
        got.push_back(ref.isLibrary ? lib[ref.index].resource->name : mi::ListedName(idx[ref.index]));
    }

    Expect(Joined(got) == "Deluxe|Clean Twin|Amp 2|Amp 10|Zed Fuzz",
           "MergeAllItems sorts by size descending across library and index: " + Joined(got));

    // Newest-first puts newly added indexed files (both Unix-epoch ns and legacy wrapped Windows
    // FILETIME ns) ahead of older and un-timestamped library rows.
    LibraryResource legacyLib = Entry("ir1", "ir", "cab", "ih1");
    legacyLib.name = "Legacy Lib IR";
    LibraryResource olderLib = Entry("ir2", "ir", "cab", "ih2");
    olderLib.name = "Older Lib IR";
    olderLib.metadata = {{"importedAt", "2026-01-01T00:00:00Z"}};
    std::vector<lm::Item> recentLib{{&legacyLib, "ir"}, {&olderLib, "ir"}};

    auto freshIr = File("NewIR.wav", 100, 1797120484000000000LL);
    freshIr.resourceType = "ir";
    freshIr.displayName = "New Folder IR";
    auto wrappedIr = File("WrappedIR.wav", 100, -5005149989709551616LL);
    wrappedIr.resourceType = "ir";
    wrappedIr.displayName = "Wrapped Windows IR";
    std::vector<ResourceFolderListing::File> recentIdx{freshIr, wrappedIr};

    const auto byRecent = mi::MergeAllItems(recentLib, recentIdx, 2, false, "recent");
    got.clear();

    for (const auto& ref : byRecent.order)
    {
        got.push_back(ref.isLibrary ? recentLib[ref.index].resource->name : mi::ListedName(recentIdx[ref.index]));
    }

    Expect(Joined(got) == "New Folder IR|Wrapped Windows IR|Older Lib IR|Legacy Lib IR",
           "MergeAllItems sorts new indexed files (and wrapped Windows mtimeNs) ahead of older/empty library items: " +
               Joined(got));
}
} // namespace

int main()
{
    TestNameOrder();
    TestTags();
    TestFolders();
    TestSort();
    TestKinds();
    TestCopiesAndSelection();
    TestRowFacts();
    TestIndexPaging();
    TestCleanupAndChain();
    TestReviewRegressions();
    TestUsedByItemsParsing();
    TestAggregatedFacetsAndCategoryQuery();
    TestMergeAllItems();

    if (gFailures == 0)
    {
        std::cout << "ModelsIrsTests: all passed\n";
        return 0;
    }

    std::cerr << gFailures << " failure(s)\n";
    return 1;
}
