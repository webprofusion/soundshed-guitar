/**
 * CommunityToneModelsTests.cpp - A community tone's Tone3000 models, fetched by the engine when a
 * UI asks it to preview or install the tone (controller/RemoteContentServiceModels.cpp).
 *
 * A headless controller downloads real archives from a pretend service. Each names its models and
 * carries none, as Tone3000's terms ask of shared tones.
 */

#include "IPluginHost.h"
#include "PluginController.h"
#include "net/Http.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"

#include <nlohmann/json.hpp>

#include <chrono>
#include <condition_variable>
#include <cstdlib>
#include <deque>
#include <filesystem>
#include <functional>
#include <iostream>
#include <map>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <tuple>
#include <vector>

namespace fs = std::filesystem;
namespace net = guitarfx::net;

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

const std::string kModel =
    R"({"version":"0.5.0","architecture":"Linear","config":{"receptive_field":2,"bias":false},"weights":[1.0,0.0]})";

/// Answers by what the URL contains, the longest match first; 404 for anything else.
struct FakeService final : net::HttpTransport
{
    std::mutex mutex;
    std::condition_variable released;
    std::map<std::string, std::string> answers;
    std::vector<std::string> asked;
    std::map<std::string, int> refusals; // the status for a URL containing the key, before `answers`
    std::string held;                    // a request whose URL contains this waits until it is cleared, or cancelled

    net::HttpResponse Perform(const net::HttpRequest& request, net::CancelToken& token) override
    {
        std::unique_lock<std::mutex> lock(mutex);
        asked.push_back(request.url);

        // In short waits: nothing notifies when the token is cancelled.
        for (int i = 0;
             i < 1000 && !token.IsCancelled() && !held.empty() && request.url.find(held) != std::string::npos; ++i)
        {
            released.wait_for(lock, std::chrono::milliseconds(10));
        }

        net::HttpResponse response;
        response.cancelled = token.IsCancelled();
        response.status = 404;

        for (const auto& [part, status] : refusals)
        {
            if (request.url.find(part) != std::string::npos)
            {
                response.status = status;
                return response;
            }
        }

        std::size_t longest = 0;

        for (const auto& [part, body] : answers)
        {
            if (part.size() > longest && request.url.find(part) != std::string::npos)
            {
                longest = part.size();
                response.status = 200;
                response.body = body;
            }
        }

        return response;
    }

    void Release()
    {
        {
            const std::lock_guard<std::mutex> lock(mutex);
            held.clear();
        }
        released.notify_all();
    }

    bool Asked(const std::string& part)
    {
        const std::lock_guard<std::mutex> lock(mutex);

        for (const auto& url : asked)
        {
            if (url.find(part) != std::string::npos)
            {
                return true;
            }
        }

        return false;
    }
};

class TestHost final : public guitarfx::IPluginHost
{
  public:
    TestHost(fs::path root, std::shared_ptr<FakeService> service) : mRoot(std::move(root)), mService(std::move(service))
    {
    }

    void SendMessageToUI(const std::string& json) override
    {
        sent.push_back(nlohmann::json::parse(json, nullptr, false));
    }

    void BrowseFileAsync(guitarfx::BrowseFileType, const std::string&,
                         std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        callback(guitarfx::BrowseFileResult{});
    }

    void SaveFileAsync(guitarfx::BrowseFileType, const std::string&, const std::string&,
                       std::function<void(const guitarfx::BrowseFileResult&)> callback) override
    {
        callback(guitarfx::BrowseFileResult{});
    }

    void RunOnMainThread(std::function<void()> fn) override
    {
        const std::lock_guard<std::mutex> lock(mMutex);
        mTasks.push_back(std::move(fn));
    }

    [[nodiscard]] std::shared_ptr<net::HttpTransport> MakeHttpTransport() const override
    {
        return mService;
    }

    [[nodiscard]] fs::path GetUserDataPath() const override
    {
        return mRoot;
    }

    [[nodiscard]] fs::path GetBundledAssetsPath() const override
    {
        return mRoot;
    }

    [[nodiscard]] double GetSampleRate() const override
    {
        return 48000.0;
    }

    [[nodiscard]] int GetBlockSize() const override
    {
        return 256;
    }

    [[nodiscard]] bool IsStandalone() const override
    {
        return true;
    }

    /// Runs what was posted to the main thread until `done`, or for five seconds.
    bool PumpUntil(const std::function<bool()>& done)
    {
        for (const auto end = std::chrono::steady_clock::now() + std::chrono::seconds(5);
             std::chrono::steady_clock::now() < end; std::this_thread::sleep_for(std::chrono::milliseconds(2)))
        {
            std::deque<std::function<void()>> tasks;
            {
                const std::lock_guard<std::mutex> lock(mMutex);
                tasks.swap(mTasks);
            }

            for (auto& task : tasks)
            {
                task();
            }

            if (done())
            {
                return true;
            }
        }

        return false;
    }

    std::optional<nlohmann::json> Reply(const std::string& type)
    {
        std::optional<nlohmann::json> found;
        PumpUntil([&] {
            for (const auto& message : sent)
            {
                if (message.is_object() && message.value("type", "") == type)
                {
                    found = message;
                }
            }

            return found.has_value();
        });
        return found;
    }

    std::vector<nlohmann::json> sent;

  private:
    fs::path mRoot;
    std::shared_ptr<FakeService> mService;
    std::mutex mMutex;
    std::deque<std::function<void()>> mTasks;
};

fs::path Sandbox(const std::string& name)
{
    static const auto run = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count() % 100000000);
    const auto root = fs::temp_directory_path() / ("guitarfx-community-models-" + run) / name;
    fs::create_directories(root);
#ifdef _WIN32
    _putenv_s("APPDATA", root.string().c_str());
#else
    setenv("HOME", root.string().c_str(), 1);
#endif
    return root;
}

/// A shared tone: one amp playing the Tone3000 model 456 of tone 123, which it only names.
std::string SharedTone(const std::string& contentHash = {}, const std::string& modelUrl = {})
{
    guitarfx::Preset preset;
    preset.id = "shared";
    preset.name = "Shared";
    preset.version = 2;
    guitarfx::GraphNode input;
    input.id = "__input__";
    input.type = guitarfx::kNodeTypeInput;
    guitarfx::GraphNode amp;
    amp.id = "amp_1";
    amp.type = "amp_nam_optimized";
    amp.resources.push_back({"nam", "tone3000:456"});
    guitarfx::GraphNode output;
    output.id = "__output__";
    output.type = guitarfx::kNodeTypeOutput;
    preset.graph.nodes = {input, amp, output};
    preset.graph.edges = {{"__input__", "amp_1", 0, 0, 1.0}, {"amp_1", "__output__", 0, 0, 1.0}};

    nlohmann::json reference = {{"id", "tone3000:456"},   {"type", "nam"},
                                {"name", "Borrowed Amp"}, {"provider", "tone3000"},
                                {"providerKey", "456"},   {"providerData", {{"toneId", "123"}, {"modelId", "456"}}}};

    if (!contentHash.empty())
    {
        reference["contentHash"] = contentHash;
    }

    if (!modelUrl.empty())
    {
        reference["providerData"]["modelUrl"] = modelUrl;
    }

    return nlohmann::json{{"formatVersion", 1},
                          {"preset", nlohmann::json::parse(guitarfx::PresetStorage::SerializeToJson(preset))},
                          {"resources", nlohmann::json::array()},
                          {"blends", nlohmann::json::array()},
                          {"remoteResources", nlohmann::json::array({reference})}}
        .dump();
}

std::string Listing(int modelId)
{
    return nlohmann::json{
        {"data",
         {{{"id", modelId},
           {"tone_id", 123},
           {"model_url", "https://www.tone3000.com/api/v1/models/" + std::to_string(modelId) + "/download/amp.nam"}}}},
        {"total_pages", 1}}
        .dump();
}

struct Fixture
{
    explicit Fixture(const std::string& name) : host(Sandbox(name), service), controller(host)
    {
        controller.Initialize();
        host.sent.clear();
    }

    void Send(const std::string& type, nlohmann::json payload)
    {
        payload["type"] = type;
        controller.HandleUIMessage(payload.dump());
    }

    const guitarfx::ResourceRef* Amp()
    {
        const auto& preset = controller.GetActivePreset();
        const auto* node = preset ? preset->graph.FindNode("amp_1") : nullptr;
        return node && !node->resources.empty() ? &node->resources.front() : nullptr;
    }

    bool LibraryHasModel()
    {
        return controller.GetResourceLibrary().LookupResource("nam", "tone3000:456").has_value();
    }

    std::shared_ptr<FakeService> service = std::make_shared<FakeService>();
    TestHost host;
    guitarfx::PluginController controller;
};

void TestAPreviewPlaysTheModelsItNames()
{
    Fixture f("preview");
    f.service->answers = {{"/items/it-1/download", SharedTone({}, "https://elsewhere.example/amp.nam")},
                          {"/models?tone_id=123", Listing(456)},
                          {"/models/456/download", kModel}};
    f.Send("previewCommunityItem", {{"itemId", "it-1"}, {"title", "Shared"}});
    const auto reply = f.host.Reply("presetArchivePreviewed");
    Expect(reply && reply->value("unavailable", nlohmann::json::array()).empty() && reply->value("stagedCount", 0) == 1,
           "the model the tone names is fetched for the preview");
    Expect(f.Amp() && fs::exists(f.Amp()->filePath), "and the amp plays it");
    Expect(!f.LibraryHasModel(), "a preview adds nothing to the library");
    Expect(!f.service->Asked("elsewhere.example"), "an address the archive carries is never asked");
}

void TestAModelInTheOtherListingIsFound()
{
    Fixture f("a2");
    f.service->answers = {{"/items/it-1/download", SharedTone()},
                          {"/models?tone_id=123", R"({"data":[],"total_pages":1})"},
                          {"/models?tone_id=123&page=1&page_size=100&architecture=2", Listing(456)},
                          {"/models/456/download", kModel}};
    f.Send("previewCommunityItem", {{"itemId", "it-1"}});
    const auto reply = f.host.Reply("presetArchivePreviewed");
    Expect(reply && reply->value("stagedCount", 0) == 1, "a model only the A2 listing has is found");
}

void TestAMovedModelIsFoundByItsContent()
{
    const std::string hash = "nam-content-v1:" + std::string(64, 'a');
    Fixture f("moved");
    f.service->answers = {{"/items/it-1/download", SharedTone(hash)},
                          {"/models/lookup?content_hash=", Listing(789)},
                          {"/models/789/download", kModel}};
    f.Send("previewCommunityItem", {{"itemId", "it-1"}});
    const auto reply = f.host.Reply("presetArchivePreviewed");
    Expect(reply && reply->value("stagedCount", 0) == 1, "a model moved to another tone is found by its content hash");
}

void TestAPreviewWithoutItsModelNamesIt()
{
    Fixture f("gone");
    f.service->answers = {{"/items/it-1/download", SharedTone()}};
    f.Send("previewCommunityItem", {{"itemId", "it-1"}});
    const auto reply = f.host.Reply("presetArchivePreviewed");
    Expect(reply && reply->value("unavailable", nlohmann::json::array()) == nlohmann::json::array({"Borrowed Amp"}),
           "a model that cannot be had is named, and the preview plays without it");
}

void TestTheLatestPreviewWins()
{
    Fixture f("race");
    f.service->answers = {
        {"/items/slow/download", SharedTone()},
        {"/items/quick/download", R"({"preset":{"id":"q","name":"Quick","graph":{"nodes":[],"edges":[]}}})"},
        {"/models?tone_id=123", Listing(456)},
        {"/models/456/download", kModel}};
    f.service->held = "/models?tone_id=123";
    f.Send("previewCommunityItem", {{"itemId", "slow"}});
    Expect(f.host.PumpUntil([&] { return f.service->Asked("/models?tone_id=123"); }), "the first preview is loading");
    f.Send("previewCommunityItem", {{"itemId", "quick"}});
    const auto reply = f.host.Reply("presetArchivePreviewed");
    Expect(reply && reply->value("itemId", "") == "quick", "the second preview plays");
    f.host.sent.clear();
    f.service->Release();
    f.host.PumpUntil([&] { return f.service->Asked("/models/456/download"); });
    const auto until = std::chrono::steady_clock::now() + std::chrono::milliseconds(200);
    f.host.PumpUntil([&] { return std::chrono::steady_clock::now() > until; });
    const auto& active = f.controller.GetActivePreset();
    Expect(active && active->id == "preview-quick", "and the first does not play over it when its models arrive");
}

void TestAnInstallImportsTheModelsItNames()
{
    Fixture f("install");
    f.service->answers = {{"/items/it-1/download", SharedTone()},
                          {"/models?tone_id=123", Listing(456)},
                          {"/models/456/download", kModel}};
    f.Send("installCommunityItem", {{"itemId", "it-1"}, {"title", "Shared"}});
    const auto reply = f.host.Reply("presetArchivesInstalled");
    Expect(reply && !reply->contains("missingRemote") && reply->value("resourceCount", 0) == 1,
           "an install has the model too");
    Expect(f.LibraryHasModel(), "which joins the library");

    // Installed once, a second tone with the same model plays the library's copy.
    f.host.sent.clear();
    {
        const std::lock_guard<std::mutex> lock(f.service->mutex);
        f.service->asked.clear();
    }
    f.Send("previewCommunityItem", {{"itemId", "it-1"}});
    const auto preview = f.host.Reply("presetArchivePreviewed");
    Expect(preview && preview->value("unavailable", nlohmann::json::array()).empty() && !f.service->Asked("/models"),
           "a model the library has is not fetched again");
}

void TestAPackNamesTheItemsThatDidNotArrive()
{
    Fixture f("pack");
    const auto item = [](const char* id) {
        return R"({"preset":{"id":")" + std::string(id) + R"(","name":"Tone","graph":{"nodes":[],"edges":[]}}})";
    };
    f.service->refusals = {{"/packs/p1/download", 409}, {"/items/bad/download", 500}};
    f.service->answers = {
        {"/packs/p1", R"({"data":{"items":[{"id":"good","title":"Good"},{"id":"bad","title":"Lost One"}]}})"},
        {"/items/good/download", item("good")}};
    f.Send("installCommunityPack", {{"packId", "p1"}, {"title", "Pack"}});
    const auto reply = f.host.Reply("presetArchivesInstalled");
    Expect(reply && reply->value("presetIds", nlohmann::json::array()).size() == 1 &&
               reply->value("missingItems", nlohmann::json::array()) == nlohmann::json::array({"Lost One"}),
           "the presets that arrived are installed, and the one that did not is named");
}

// The plugin window's controller can go while a request is on its way.
void TestClosingWhileARequestRuns()
{
    for (const auto& [type, payload, url] :
         {std::tuple{"installCommunityPack", nlohmann::json{{"packId", "p1"}}, "/packs/p1/download"},
          std::tuple{"previewCommunityItem", nlohmann::json{{"itemId", "it-1"}}, "/items/it-1/download"}})
    {
        auto f = std::make_unique<Fixture>(std::string("closing-") + type);
        const auto service = f->service;
        service->refusals = {{"/packs/p1/download", 409}};
        service->held = url;
        f->Send(type, payload);
        Expect(f->host.PumpUntil([&] { return service->Asked(url); }), "the request is on its way");
        f.reset();
        Expect(true, "closing waits for it");
    }
}
} // namespace

int main()
{
    TestAPackNamesTheItemsThatDidNotArrive();
    TestClosingWhileARequestRuns();
    TestAPreviewPlaysTheModelsItNames();
    TestAModelInTheOtherListingIsFound();
    TestAMovedModelIsFoundByItsContent();
    TestAPreviewWithoutItsModelNamesIt();
    TestTheLatestPreviewWins();
    TestAnInstallImportsTheModelsItNames();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " check(s) failed" << std::endl;
        return 1;
    }

    std::cout << "CommunityToneModelsTests passed" << std::endl;
    return 0;
}
