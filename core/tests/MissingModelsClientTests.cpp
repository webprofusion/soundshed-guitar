/**
 * MissingModelsClientTests.cpp - A loaded preset's lost Tone3000 models, as the native UIs find
 * and fetch them (uiclient Tone3000.h MissingPresetRefs, ToneService::CheckMissingModels), the
 * web UI's presets/missingResources.ts. The finding is checked against the web UI's own vectors
 * (core/ui/tests/missingPresetResources.test.ts); then, end to end against a headless engine, a
 * preset naming a model the library has lost is answered with one question, the model is
 * fetched from its tone's listing and stored under its old id, the engine rebuilds the slots,
 * and the same preset loaded again asks nothing.
 */

#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <filesystem>
#include <functional>
#include <iostream>
#include <map>
#include <mutex>
#include <string>
#include <thread>
#include <utility>
#include <vector>

#include <nlohmann/json.hpp>

#include "IPluginHost.h"
#include "PluginController.h"
#include "net/Http.h"
#include "presets/PresetStorage.h"
#include "resources/ResourceLibrary.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/Tone3000.h"
#include "uiclient/ToneService.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

namespace fs = std::filesystem;
using namespace guitarfx;
using namespace guitarfx::uiclient;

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

const std::string kContentHash = "nam-content-v1:" + std::string(64, 'a');

std::map<std::string, std::string> Tone3000Source()
{
    return {{"name", "Test Tone - Model"},
            {"provider", "tone3000"},
            {"providerKey", "42"},
            {"toneId", "7"},
            {"modelId", "42"},
            {"contentHash", kContentHash}};
}

ResourceRef Ref(const std::string& type, const std::string& id, std::map<std::string, std::string> source = {})
{
    ResourceRef ref;
    ref.resourceType = type;
    ref.resourceId = id;
    ref.source = std::move(source);
    return ref;
}

Preset PresetWith(std::vector<ResourceRef> refs, std::vector<ResourceRef> sceneRefs = {})
{
    Preset preset;
    preset.id = "missing-models";
    preset.name = "Project tone";

    GraphNode input;
    input.id = "in";
    input.type = kNodeTypeInput;
    GraphNode effect;
    effect.id = "amp";
    effect.type = "utility";
    effect.enabled = true;
    effect.resources = std::move(refs);
    GraphNode output;
    output.id = "out";
    output.type = kNodeTypeOutput;
    preset.graph.nodes = {input, effect, output};
    preset.graph.edges = {{"in", "amp", 0, 0, 1.0}, {"amp", "out", 0, 0, 1.0}};

    if (!sceneRefs.empty())
    {
        PresetScene scene;
        scene.id = "solo";
        scene.graph = preset.graph;
        scene.graph.nodes[1].resources = std::move(sceneRefs);
        preset.scenes.push_back(std::move(scene));
    }

    return preset;
}

guitarfx::uiclient::LibraryResource Entry(const std::string& id, nlohmann::json metadata = nlohmann::json::object(),
                                          bool fileMissing = false)
{
    guitarfx::uiclient::LibraryResource resource;
    resource.id = id;
    resource.type = "nam";
    resource.name = id;
    resource.filePath = "/lib/" + id + ".nam";
    resource.metadata = std::move(metadata);
    resource.fileMissing = fileMissing;
    return resource;
}

void TestFindingLostModels()
{
    ClientState state;
    state.resources["nam"] = {Entry("present")};
    state.resources["ir"] = {};

    auto missing = tone3000::MissingPresetRefs(
        state, PresetWith({Ref("nam", "present"), Ref("nam", "tone3000:42", Tone3000Source())}));
    Expect(missing.size() == 1 && missing[0].id == "tone3000:42" && missing[0].type == "nam" &&
               missing[0].name == "Test Tone - Model",
           "a missing model is named by its saved source");
    Expect(!missing.empty() && tone3000::CanFetchAgain(missing[0]) && missing[0].toneId == "7" &&
               missing[0].modelId == "42" && missing[0].providerKey == "42" && missing[0].contentHash == kContentHash,
           "a Tone3000 model is fetched again under its library id, by its tone and model");

    state.resources["nam"] = {Entry("lost", nlohmann::json::object(), true)};
    missing = tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "lost"), Ref("nam", "lost")}));
    Expect(missing.size() == 1 && missing[0].id == "lost", "an entry whose file is gone is missing, once");

    state.resources["nam"] = {Entry("tone3000:42:Model.nam", {{"provider", "tone3000"}, {"providerKey", "42"}})};
    Expect(tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "tone3000:42", Tone3000Source())})).empty(),
           "one the library has under another id is not missing, as the engine finds it");
    state.resources["nam"] = {Entry("copy", {{"contentHash", kContentHash}})};
    Expect(tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "tone3000:42", Tone3000Source())})).empty(),
           "one the library has by its content hash is not missing");
    state.resources["nam"] = {Entry("copy", {{"provider", "tone3000"}, {"providerKey", "42"}}, true)};
    Expect(tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "tone3000:42", Tone3000Source())})).size() == 1,
           "a copy whose own file is gone does not count");

    state.resources["nam"] = {};
    auto byPath = Ref("nam", "");
    byPath.filePath = "/somewhere/model.nam";
    Expect(tone3000::MissingPresetRefs(state, PresetWith({byPath})).empty(),
           "a reference by file path is left out: the UI cannot check it");

    missing = tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "local", {{"name", "Local"}})}));
    Expect(missing.size() == 1 && missing[0].name == "Local" && !tone3000::CanFetchAgain(missing[0]),
           "a model with no provider is named but cannot be fetched");
    missing = tone3000::MissingPresetRefs(state, PresetWith({Ref("nam", "bare")}));
    Expect(missing.size() == 1 && missing[0].name == "bare", "with no source it is named by its id");

    missing = tone3000::MissingPresetRefs(
        state, PresetWith({Ref("nam", "a", {{"provider", "tone3000"}, {"contentHash", kContentHash}})},
                          {Ref("ir", "b", {{"provider", "tone3000"}, {"toneId", "1"}, {"modelId", "2"}})}));
    Expect(missing.size() == 2 && missing[1].type == "ir" && missing[1].id == "b" &&
               tone3000::CanFetchAgain(missing[0]) && tone3000::CanFetchAgain(missing[1]),
           "every scene's graph is looked at, IRs too; a content hash alone can be fetched");

    const auto labelled = PresetWith({Ref("nam", "tone3000:42", Tone3000Source()), Ref("nam", "bare")});
    Expect(NodeResourceName(state, labelled.graph.nodes[1], 0) == "Test Tone - Model" &&
               NodeResourceName(state, labelled.graph.nodes[1], 1) == "bare",
           "a lost model's slot is named as the preset saved it, else by its id");

    Expect(tone3000::MissingModelsQuestion({"Plexi"}) ==
               "This tone uses a Tone3000 model that is no longer in your library:\n\n\xE2\x80\xA2 Plexi\n\n"
               "Download it again from Tone3000?",
           "the question for one model");
    const auto many = tone3000::MissingModelsQuestion({"1", "2", "3", "4", "5", "6", "7", "8"});
    Expect(many.rfind("This tone uses 8 Tone3000 models that are", 0) == 0 &&
               many.find("\xE2\x80\xA2 6\n\xE2\x80\xA2 and 2 more\n\nDownload them again") != std::string::npos &&
               many.find("\xE2\x80\xA2 7") == std::string::npos,
           "the question lists six names, then how many more");
}

// ── End to end ─────────────────────────────────────────────────────────────────

class LoopbackHost final : public IPluginHost
{
  public:
    explicit LoopbackHost(fs::path root) : mRoot(std::move(root))
    {
    }

    void SendMessageToUI(const std::string& json) override
    {
        if (client != nullptr)
        {
            client->Enqueue(json);
        }
    }

    void BrowseFileAsync(BrowseFileType, const std::string&, std::function<void(const BrowseFileResult&)> cb) override
    {
        cb(BrowseFileResult{});
    }

    void SaveFileAsync(BrowseFileType, const std::string&, const std::string&,
                       std::function<void(const BrowseFileResult&)> cb) override
    {
        cb(BrowseFileResult{});
    }

    void RunOnMainThread(std::function<void()> fn) override
    {
        fn();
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

    UiClient* client = nullptr;

  private:
    fs::path mRoot;
};

/// Tone 7's first page of models lists model 55 with a download; the download is the model.
/// Everything else is a 404 (which also ends the listing and its A2 pass).
struct FakeTone3000 final : net::HttpTransport
{
    std::mutex mutex;
    std::vector<std::string> urls;
    const std::string modelUrl = "https://files.example.test/models/55.nam";
    const std::string model = R"({"version":"0.5.4","architecture":"WaveNet"})";

    net::HttpResponse Perform(const net::HttpRequest& request, net::CancelToken&) override
    {
        const std::lock_guard<std::mutex> lock(mutex);
        urls.push_back(request.url);

        if (request.url.find("/models?tone_id=7&page=1") != std::string::npos &&
            request.url.find("architecture") == std::string::npos)
        {
            const nlohmann::json page = {
                {"data", nlohmann::json::array({{{"id", 55}, {"name", "Crunch"}, {"model_url", modelUrl}}})},
                {"page", 1},
                {"total_pages", 1}};
            return {200, page.dump(), {}, "", false};
        }

        if (request.url == modelUrl)
        {
            return {200, model, {}, "", false};
        }

        return {404, "", {}, "", false};
    }

    std::size_t Count()
    {
        const std::lock_guard<std::mutex> lock(mutex);
        return urls.size();
    }
};

fs::path Sandbox()
{
    const auto root = fs::temp_directory_path() / "guitarfx-missing-models-client-tests";
    std::error_code ec;
    fs::remove_all(root, ec);
    fs::create_directories(root, ec);
#ifdef _WIN32
    _putenv_s("APPDATA", root.string().c_str());
#else
    setenv("HOME", root.string().c_str(), 1);
#endif
    return root;
}

struct Toast
{
    std::string title, detail;
    bool error = false;
};

struct Session
{
    Session(LoopbackHost& host, PluginController& controller, std::shared_ptr<FakeTone3000> network)
        : client([this, &controller](const std::string& json) {
              const auto message = nlohmann::json::parse(json, nullptr, false);
              sent.push_back(message.is_object() ? message.value("type", "") : std::string());
              controller.HandleUIMessage(json);
          }),
          commands(client), tones(client, commands, MakeHost(), network), engine(controller)
    {
        host.client = &client;
    }

    ToneService::Host MakeHost()
    {
        ToneService::Host h;
        h.post = [this](std::function<void()> fn) {
            const std::lock_guard<std::mutex> lock(postedMutex);
            posted.push_back(std::move(fn));
        };
        h.toast = [this](const std::string& title, const std::string& detail, bool error) {
            toasts.push_back({title, detail, error});
        };
        h.offerMissingModels = [this](const std::string& title, const std::string& question,
                                      std::function<void()> download) {
            offers.push_back(title + "\n" + question);

            if (answerDownload)
            {
                download();
            }
        };
        return h;
    }

    bool PumpUntil(const std::function<bool()>& done, std::chrono::milliseconds limit = std::chrono::seconds(5))
    {
        const auto until = std::chrono::steady_clock::now() + limit;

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

            engine.OnIdle();
            client.DrainPending();

            if (done())
            {
                return true;
            }

            std::this_thread::sleep_for(std::chrono::milliseconds(2));
        }

        return false;
    }

    bool Sent(const std::string& type) const
    {
        return std::find(sent.begin(), sent.end(), type) != sent.end();
    }

    std::mutex postedMutex;
    std::vector<std::function<void()>> posted;
    std::vector<std::string> sent;
    std::vector<Toast> toasts;
    std::vector<std::string> offers;
    bool answerDownload = true;
    UiClient client;
    UiCommands commands;
    ToneService tones;
    PluginController& engine;
};

void LoadPreset(PluginController& controller, const Preset& preset)
{
    controller.HandleUIMessage(nlohmann::json{{"type", "loadPreset"},
                                              {"preset", nlohmann::json::parse(PresetStorage::SerializeToJson(preset))}}
                                   .dump());
}

void TestLostModelIsFetchedAgain()
{
    const auto root = Sandbox();
    LoopbackHost host(root);
    PluginController controller(host);
    controller.Initialize();
    guitarfx::LibraryResource present;
    present.type = "nam";
    present.id = "present";
    present.name = "present";
    controller.GetResourceLibrary().AddResource(present);

    auto network = std::make_shared<FakeTone3000>();
    Session session(host, controller, network);
    session.client.Start();
    Expect(session.PumpUntil([&] { return session.client.State().resourcesKnown; }), "the library arrives");

    LoadPreset(controller, PresetWith({Ref("nam", "tone3000:55",
                                           {{"name", "Crunch Tone - Crunch"},
                                            {"provider", "tone3000"},
                                            {"providerKey", "55"},
                                            {"toneId", "7"},
                                            {"modelId", "55"},
                                            {"creatorName", "Ann"}}),
                                       Ref("ir", "gone-ir", {{"name", "Old Room"}})}));

    const auto stored = [&] {
        const auto resource = controller.GetResourceLibrary().LookupResource("nam", "tone3000:55");
        return resource && fs::exists(resource->filePath);
    };
    const auto downloaded = [&] {
        return std::any_of(session.toasts.begin(), session.toasts.end(),
                           [](const Toast& t) { return t.title == "Models downloaded"; });
    };
    Expect(session.PumpUntil([&] { return stored() && downloaded() && session.Sent("reloadPresetResources"); }),
           "the lost model is fetched, stored under its old id, and the slots rebuilt");
    Expect(session.offers.size() == 1 && session.offers[0].rfind("Missing Tone3000 models\n", 0) == 0 &&
               session.offers[0].find("\xE2\x80\xA2 Crunch Tone - Crunch\n") != std::string::npos,
           "one question names the model");
    Expect(std::any_of(session.toasts.begin(), session.toasts.end(),
                       [](const Toast& t) { return t.title == "A model is missing" && t.detail == "Old Room"; }),
           "a model that cannot be fetched is named in a toast");

    const auto resource = controller.GetResourceLibrary().LookupResource("nam", "tone3000:55");
    Expect(resource && resource->metadata.count("toneId") && resource->metadata.at("toneId") == "7" &&
               resource->metadata.count("creatorName") && resource->metadata.at("creatorName") == "Ann",
           "the model keeps where it came from");

    // Loading it again, or another preset with the same lost IR, asks and says nothing more.
    const auto toasts = session.toasts.size();
    const auto asked = network->Count();
    LoadPreset(controller, PresetWith({Ref("nam", "present")}));
    LoadPreset(controller, PresetWith({Ref("nam", "tone3000:55"), Ref("ir", "gone-ir", {{"name", "Old Room"}})}));
    session.PumpUntil([] { return false; }, std::chrono::milliseconds(400)); // nothing should come
    Expect(session.offers.size() == 1 && session.toasts.size() == toasts && network->Count() == asked,
           "a model already raised this session is not raised again");
    host.client = nullptr;
}

void TestNotNowFetchesNothing()
{
    const auto root = Sandbox();
    LoopbackHost host(root);
    PluginController controller(host);
    controller.Initialize();
    auto network = std::make_shared<FakeTone3000>();
    Session session(host, controller, network);
    session.answerDownload = false;
    session.client.Start();
    Expect(session.PumpUntil([&] { return session.client.State().resourcesKnown; }), "an empty library arrives too");

    // A community tone's preview plays from its download: the library has lost nothing.
    auto lost = PresetWith({Ref("nam", "tone3000:55", {{"provider", "tone3000"}, {"toneId", "7"}, {"modelId", "55"}}),
                            Ref("ir", "gone-ir")});
    const auto id = std::exchange(lost.id, "preview-itm_1");
    LoadPreset(controller, lost);
    session.PumpUntil([] { return false; }, std::chrono::milliseconds(400));
    Expect(session.client.State().activePresetId == "preview-itm_1" && session.offers.empty() && session.toasts.empty(),
           "a preview is not said to have lost its models");

    lost.id = id;
    LoadPreset(controller, lost);
    Expect(session.PumpUntil([&] { return !session.offers.empty(); }), "the question is asked");
    session.PumpUntil([] { return false; }, std::chrono::milliseconds(400));
    Expect(network->Count() == 0 && !session.Sent("reloadPresetResources") &&
               !controller.GetResourceLibrary().LookupResource("nam", "tone3000:55"),
           "Not now fetches nothing");
    host.client = nullptr;
}

/// A model asked for again while its import is under way answers both callers when it ends, so
/// a count of models done (Import All, "Importing 2/5") reaches its total.
void TestImportAskedTwiceAnswersBoth()
{
    const auto root = Sandbox();
    LoopbackHost host(root);
    PluginController controller(host);
    controller.Initialize();
    auto network = std::make_shared<FakeTone3000>();
    Session session(host, controller, network);
    session.client.Start();
    Expect(session.PumpUntil([&] { return session.client.State().resourcesKnown; }), "the library arrives");

    tone3000::Tone tone;
    tone.id = "7";
    tone.title = "Crunch Tone";
    tone.platform = "nam";
    tone3000::Model model;
    model.id = "55";
    model.name = "Crunch";
    model.toneId = "7";
    model.modelUrl = network->modelUrl;

    std::vector<std::string> answers;
    const auto answer = [&answers](const std::string& id, const std::string& error) {
        answers.push_back(error.empty() ? id : "error: " + error);
    };
    session.tones.ImportTone3000(tone, model, "nam", {}, answer);
    Expect(session.tones.IsImporting("55"), "the import is under way");
    session.tones.ImportTone3000(tone, model, "nam", {}, answer);
    Expect(session.PumpUntil([&] { return answers.size() == 2; }), "both callers are answered");
    Expect(answers.size() == 2 && !answers[0].empty() && answers[0].rfind("error: ", 0) != 0 &&
               answers[0] == answers[1],
           "with the same library id");
    Expect(!session.tones.IsImporting("55"), "and the import is over");
    Expect(std::count(network->urls.begin(), network->urls.end(), network->modelUrl) == 1,
           "the model is downloaded once");
    host.client = nullptr;
}

/// An import the engine refuses is over: its caller is told why, and shows it, so the failure is
/// not a notification too.
void TestRefusedImportAnswersItsCaller()
{
    const auto root = Sandbox();
    LoopbackHost host(root);
    PluginController controller(host);
    controller.Initialize();
    auto network = std::make_shared<FakeTone3000>();
    Session session(host, controller, network);
    session.client.Start();
    Expect(session.PumpUntil([&] { return session.client.State().resourcesKnown; }), "the library arrives");
    (void)session.client.TakeNotifications();

    tone3000::Tone tone;
    tone.id = "7";
    tone.title = "Crunch Tone";
    tone3000::Model model;
    model.id = "55";
    model.name = "Crunch";
    model.toneId = "7";
    model.modelUrl = network->modelUrl;

    // The engine takes only models and IRs from a download, so it refuses any other type.
    std::vector<std::string> ids, errors;
    session.tones.ImportTone3000(tone, model, "wasm", {}, [&](const std::string& id, const std::string& error) {
        ids.push_back(id);
        errors.push_back(error);
    });
    Expect(session.PumpUntil([&] { return !errors.empty(); }), "a refused import is answered");
    Expect(errors.size() == 1 && ids[0].empty() && errors[0].rfind("Only models and IRs can be imported", 0) == 0,
           "once, with the engine's reason and no library id");
    Expect(!session.tones.IsImporting("55"), "and the import is over");
    Expect(session.client.TakeNotifications().empty(), "its caller shows it, so no notification does as well");
    host.client = nullptr;
}
} // namespace

int main()
{
    TestFindingLostModels();
    TestLostModelIsFetchedAgain();
    TestNotNowFetchesNothing();
    TestImportAskedTwiceAnswersBoth();
    TestRefusedImportAnswersItsCaller();
    std::cout << (gFailures == 0 ? "Missing models client tests passed" : "Missing models client tests FAILED")
              << std::endl;
    return gFailures == 0 ? 0 : 1;
}
