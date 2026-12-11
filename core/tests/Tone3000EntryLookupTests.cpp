/**
 * Tone3000EntryLookupTests.cpp - A library entry's "Find on Tone3000" as the native UIs run it
 * (uiclient/FolderToneLookup.h LookUpEntry), against the web UI's tone3000ContentHash.ts: which
 * entries can be looked up, the lookup by the hash on the entry whatever its details say, a model
 * in the entry's own tone preferred, a private tone passed over, what is written onto the entry,
 * and the notification's words. Also the resource browser's architecture filter on a tone's models
 * (ToneService::Tone3000Models with an architecture): one listing, not the default and A2 walk.
 * Tone3000 is a fake transport; no engine runs.
 */

#include <atomic>
#include <chrono>
#include <functional>
#include <iostream>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "net/Http.h"
#include "uiclient/FolderToneLookup.h"
#include "uiclient/ToneService.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

using namespace guitarfx;
using namespace guitarfx::uiclient;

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

const std::string kHash = "nam-content-v1:" + std::string(64, 'b');
const std::string kIrHash = "ir-content-v1:" + std::string(64, 'c');

/// Tone3000 as the relay answers: the hash is on three models, in tones 5 (private), 6 and 7; a
/// tone's models list A1 on the default listing and A2 under architecture=2.
struct FakeTone3000 final : net::HttpTransport
{
    std::mutex mutex;
    std::vector<std::string> urls;
    std::atomic<bool> failLookup{false};

    net::HttpResponse Perform(const net::HttpRequest& request, net::CancelToken&) override
    {
        const std::lock_guard<std::mutex> lock(mutex);
        urls.push_back(request.url);
        const auto has = [&request](const std::string& part) { return request.url.find(part) != std::string::npos; };

        // The hash goes in the query encoded (its colon as %3A): matched by its digits.
        if (has("/models/lookup?content_hash=") && has(std::string(64, 'b')))
        {
            if (failLookup)
            {
                return {503, "", {}, "", false};
            }

            const nlohmann::json page = {
                {"data",
                 nlohmann::json::array({{{"id", 50}, {"name", "Old"}, {"tone_id", 5}, {"content_hash", kHash}},
                                        {{"id", 60}, {"name", "Crunch"}, {"tone_id", 6}, {"content_hash", kHash}},
                                        {{"id", 70}, {"name", "Repost"}, {"tone_id", 7}, {"content_hash", kHash}}})},
                {"page", 1},
                {"total_pages", 1}};
            return {200, page.dump(), {}, "", false};
        }

        if (has("/models/lookup?content_hash="))
        {
            return {200, R"({"data":[],"page":1,"total_pages":1})", {}, "", false};
        }

        if (has("/tones/5"))
        {
            return {404, "", {}, "", false};
        }

        for (const char* id : {"6", "7"})
        {
            if (has(std::string("/tones/") + id))
            {
                const nlohmann::json tone = {{"id", std::stoi(id)},
                                             {"title", std::string("Tone ") + id},
                                             {"gear", "amp"},
                                             {"platform", "nam"},
                                             {"user", {{"id", 9}, {"username", "ann"}}}};
                return {200, tone.dump(), {}, "", false};
            }
        }

        if (has("/models?tone_id=6"))
        {
            const bool a2 = has("architecture=2");
            const auto model = a2 ? nlohmann::json{{"id", 62}, {"name", "Crunch A2"}, {"architecture_version", "2"}}
                                  : nlohmann::json{{"id", 61}, {"name", "Crunch A1"}, {"architecture_version", "1"}};
            const nlohmann::json page = {{"data", nlohmann::json::array({model})}, {"page", 1}, {"total_pages", 1}};
            return {200, page.dump(), {}, "", false};
        }

        return {404, "", {}, "", false};
    }

    std::size_t Count(const std::string& part)
    {
        const std::lock_guard<std::mutex> lock(mutex);
        std::size_t n = 0;

        for (const auto& url : urls)
        {
            n += url.find(part) != std::string::npos ? 1 : 0;
        }

        return n;
    }

    std::string Last()
    {
        const std::lock_guard<std::mutex> lock(mutex);
        return urls.empty() ? std::string() : urls.back();
    }
};

struct Harness
{
    explicit Harness(std::shared_ptr<FakeTone3000> network)
        : client([this](const std::string& json) { sent.push_back(nlohmann::json::parse(json, nullptr, false)); }),
          commands(client), tones(client, commands, MakeHost(), std::move(network)), lookup(client, tones)
    {
    }

    ToneService::Host MakeHost()
    {
        ToneService::Host h;
        h.post = [this](std::function<void()> fn) {
            const std::lock_guard<std::mutex> lock(postedMutex);
            posted.push_back(std::move(fn));
        };
        h.toast = [](const std::string&, const std::string&, bool) {};
        return h;
    }

    bool PumpUntil(const std::function<bool()>& done)
    {
        const auto until = std::chrono::steady_clock::now() + std::chrono::seconds(5);

        while (std::chrono::steady_clock::now() < until)
        {
            std::vector<std::function<void()>> work;
            {
                const std::lock_guard<std::mutex> lock(postedMutex);
                work.swap(posted);
            }

            for (auto& fn : work)
            {
                fn();
            }

            if (done())
            {
                return true;
            }

            std::this_thread::sleep_for(std::chrono::milliseconds(2));
        }

        return false;
    }

    const nlohmann::json* LastUpdate() const
    {
        for (auto it = sent.rbegin(); it != sent.rend(); ++it)
        {
            if (it->is_object() && it->value("type", "") == "updateLibraryResource")
            {
                return &*it;
            }
        }

        return nullptr;
    }

    std::mutex postedMutex;
    std::vector<std::function<void()>> posted;
    std::vector<nlohmann::json> sent;
    UiClient client;
    UiCommands commands;
    ToneService tones;
    FolderToneLookup lookup;
};

LibraryResource Entry(const std::string& id, nlohmann::json metadata)
{
    LibraryResource resource;
    resource.id = id;
    resource.type = "nam";
    resource.name = id == "renamed" ? "My Crunch" : id;
    resource.filePath = "D:\\Models\\" + id + ".nam";
    resource.metadata = std::move(metadata);
    return resource;
}

void TestWhichEntriesCanBeLookedUp()
{
    Expect(FolderToneLookup::kBatch == 50, "Tone3000 batch lookup handles up to 50 files per batch");
    Expect(FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", kHash}})), "a local file with a hash");
    Expect(FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", kIrHash}, {"provider", " local "}})),
           "an IR whose provider is local");
    Expect(FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", kHash}, {"provider", "tone3000"}})),
           "a Tone3000 model, whose ids may have moved");
    Expect(FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", kHash}, {"provider", "presetArchive"}})),
           "a model bundled in a shared preset archive");
    Expect(!FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", kHash}, {"provider", "built-in"}})),
           "not another provider's");
    Expect(!FolderToneLookup::CanLookUpEntry(Entry("a", {{"contentHash", "nam-content-v1:abc"}})),
           "not without a valid hash");
    Expect(!FolderToneLookup::CanLookUpEntry(Entry("a", nlohmann::json::object())), "not without a hash");
}

void TestNotices()
{
    EntryLookupResult found;
    found.found = true;
    found.toneTitle = "Tone 6";
    found.creator = "ann";
    found.others = 2;
    auto notice = NoticeFor(found, "nam", "x");
    Expect(notice.title == "Found on Tone3000" && notice.body == "\"Tone 6\" by ann (2 other uploads share it)" &&
               !notice.error,
           "found: the tone, its creator and the reposts: " + notice.body);
    found.others = 1;
    found.creator.clear();
    Expect(NoticeFor(found, "nam", "x").body == "\"Tone 6\" (1 other upload share it)", "one repost, no creator");
    found.others = 0;
    Expect(NoticeFor(found, "nam", "x").body == "\"Tone 6\"", "no reposts");

    EntryLookupResult none;
    notice = NoticeFor(none, "ir", "Room");
    Expect(notice.title == "Not on Tone3000" && notice.body == "no Tone3000 model has the same samples as \"Room\"",
           "an IR not found: " + notice.body);
    Expect(NoticeFor(none, "nam", "Amp").body == "no Tone3000 model has the same weights as \"Amp\"",
           "a model not found");

    EntryLookupResult failed;
    failed.error = "offline";
    notice = NoticeFor(failed, "nam", "Amp");
    Expect(notice.title == "Tone3000 lookup failed" && notice.body == "offline" && notice.error, "a failed lookup");
}

void TestEntryLookup()
{
    auto network = std::make_shared<FakeTone3000>();
    Harness h(network);
    // An entry already naming tone 7 prefers its model there; one naming nothing takes the first
    // readable (tone 5 is private, so tone 6).
    h.client.MutableState().resources["nam"] = {
        Entry("renamed", {{"contentHash", kHash}, {"architectureVersion", "1"}, {"note", "kept"}}),
        Entry("named", {{"contentHash", kHash}, {"provider", "tone3000"}, {"toneId", "7"}})};

    std::vector<EntryLookupResult> results;
    h.lookup.LookUpEntry("nam", "renamed", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.lookup.LookingUpEntry("nam", "renamed"), "the entry is being looked up");
    h.lookup.LookUpEntry("nam", "renamed", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.PumpUntil([&] { return !results.empty(); }), "the lookup finishes");
    Expect(results.size() == 1, "a second click while it runs asks nothing");
    Expect(!h.lookup.LookingUpEntry("nam", "renamed"), "and it is over");
    Expect(!results.empty() && results[0].found && results[0].toneTitle == "Tone 6" && results[0].creator == "ann" &&
               results[0].others == 2,
           "the private tone passed over, the next one found");

    const auto* update = h.LastUpdate();
    Expect(update != nullptr && update->value("resourceId", "") == "renamed", "the entry is updated");

    if (update != nullptr)
    {
        const auto& m = (*update)["metadata"];
        Expect(m.value("toneId", "") == "6" && m.value("modelId", "") == "60" &&
                   m.value("provider", "") == "tone3000" && m.value("authorUsername", "") == "ann" &&
                   m.value("tone3000MatchedBy", "") == "contentHash",
               "with the tone's details: " + m.dump());
        Expect(m.value("contentHash", "") == kHash && m.value("architectureVersion", "") == "1" &&
                   m.value("note", "") == "kept",
               "and what it had kept");
    }

    results.clear();
    h.lookup.LookUpEntry("nam", "named", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.PumpUntil([&] { return !results.empty(); }) && results[0].found && results[0].toneTitle == "Tone 7",
           "an entry naming a tone prefers its model there");
    update = h.LastUpdate();
    Expect(update != nullptr && (*update)["metadata"].value("modelId", "") == "70", "model 70 written");

    // Looked up again: a batch would skip it (it has details now); Find on Tone3000 asks anyway.
    const auto lookupsBefore = network->Count("/models/lookup");
    results.clear();
    h.lookup.LookUpEntry("nam", "named", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.PumpUntil([&] { return !results.empty(); }) && network->Count("/models/lookup") == lookupsBefore + 1,
           "an entry with details is asked about again");

    // Not found, and failed.
    h.client.MutableState().resources["nam"].push_back(Entry("unknown", {{"contentHash", kIrHash}}));
    results.clear();
    h.lookup.LookUpEntry("nam", "unknown", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.PumpUntil([&] { return !results.empty(); }) && !results[0].found && results[0].error.empty(),
           "a hash Tone3000 does not know is not found");

    network->failLookup = true;
    results.clear();
    h.lookup.LookUpEntry("nam", "renamed", [&results](const EntryLookupResult& r) { results.push_back(r); });
    Expect(h.PumpUntil([&] { return !results.empty(); }) && !results[0].found && !results[0].error.empty(),
           "a refused lookup is an error");

    // One that cannot be looked up asks nothing and does not answer.
    h.client.MutableState().resources["nam"].push_back(Entry("factory", {{"contentHash", kHash}, {"provider", "x"}}));
    const auto before = network->Count("/models/lookup");
    bool answered = false;
    h.lookup.LookUpEntry("nam", "factory", [&answered](const EntryLookupResult&) { answered = true; });
    h.lookup.LookUpEntry("nam", "missing", [&answered](const EntryLookupResult&) { answered = true; });
    h.PumpUntil([] { return false; });
    Expect(!answered && network->Count("/models/lookup") == before, "an entry that cannot be looked up asks nothing");
}

void TestModelsOfOneArchitecture()
{
    auto network = std::make_shared<FakeTone3000>();
    Harness h(network);
    std::vector<std::vector<tone3000::Model>> answers;
    const auto keep = [&answers](const std::vector<tone3000::Model>& models, const std::string&) {
        answers.push_back(models);
    };

    h.tones.Tone3000Models("6", keep);
    Expect(h.PumpUntil([&] { return answers.size() == 1; }) && answers[0].size() == 2 && answers[0][0].id == "61" &&
               answers[0][1].id == "62",
           "no architecture: the default listing, then A2");

    const auto asked = network->Count("");
    h.tones.Tone3000Models("6", "2", keep);
    Expect(h.PumpUntil([&] { return answers.size() == 2; }) && answers[1].size() == 1 && answers[1][0].id == "62",
           "A2: only its listing");
    Expect(network->Count("") == asked + 1 && network->Last().find("architecture=2") != std::string::npos,
           "asked once, for architecture 2");

    h.tones.Tone3000Models("6", "1", keep);
    Expect(h.PumpUntil([&] { return answers.size() == 3; }) &&
               network->Last().find("architecture=1") != std::string::npos,
           "A1 is asked by its architecture");
}
} // namespace

int main()
{
    TestWhichEntriesCanBeLookedUp();
    TestNotices();
    TestEntryLookup();
    TestModelsOfOneArchitecture();
    std::cout << (gFailures == 0 ? "Tone3000 entry lookup tests passed" : "Tone3000 entry lookup tests FAILED")
              << std::endl;
    return gFailures == 0 ? 0 : 1;
}
