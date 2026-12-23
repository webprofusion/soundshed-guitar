// The UIs' view state (uiViewStateChanged) is one object saved with the project, which every UI
// shares. A UI sends a merge patch of what the player changed, so it never undoes another's change.

#include <filesystem>
#include <iostream>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "MessageThreadTestHost.h"
#include "PluginController.h"

namespace fs = std::filesystem;
using namespace guitarfx;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr int kBlock = 256;

int gFailures = 0;

void Check(bool condition, const std::string& label)
{
    std::cout << "  " << label << ": " << (condition ? "PASS" : "FAIL") << "\n";

    if (!condition)
    {
        ++gFailures;
    }
}

class TestHost final : public test::PumpedTestHost
{
  public:
    explicit TestHost(fs::path userDataPath)
        : PumpedTestHost(std::move(userDataPath), std::this_thread::get_id(), kSampleRate, kBlock)
    {
    }

    void SendMessageToUI(const std::string& message) override
    {
        sentMessages.push_back(message);
    }

    std::vector<std::string> sentMessages;
};

void Send(PluginController& controller, TestHost& host, const nlohmann::json& message)
{
    controller.HandleUIMessage(message.dump());
    host.Pump();
}

nlohmann::json ViewState(PluginController& controller)
{
    const auto state = nlohmann::json::parse(controller.SerializeState(), nullptr, false);
    return state.is_object() ? state.value("uiViewState", nlohmann::json::object()) : nlohmann::json::object();
}

void TestPatchesKeepTheRest(const fs::path& root)
{
    std::cout << "\n--- A view patch keeps the rest ---\n";
    TestHost host(root);
    PluginController controller(host);
    controller.Initialize();
    host.Pump();

    Send(controller, host, {{"type", "uiViewStateChanged"}, {"patch", {{"mainPanel", "tones"}}}});
    Send(
        controller, host,
        {{"type", "uiViewStateChanged"}, {"patch", {{"settings", {{"libraryTab", "blends"}}}, {"tonesTab", "local"}}}});
    Send(controller, host, {{"type", "uiViewStateChanged"}, {"patch", {{"settings", {{"equipmentTab", "audio"}}}}}});
    const auto view = ViewState(controller);
    Check(view.value("mainPanel", "") == "tones", "the panel is kept");
    Check(view.value("tonesTab", "") == "local", "the Tones tab is stored");
    Check(view.contains("settings") && view["settings"].value("libraryTab", "") == "blends" &&
              view["settings"].value("equipmentTab", "") == "audio",
          "one settings tab does not replace the others");
}

// What a project or the standalone saves is the host state; a JUCE or DAW reload hands it back
// through DeserializeState. It must come back in the state the next editor reads, whichever UI that is.
void TestViewSurvivesSaveAndRestore(const fs::path& root)
{
    std::cout << "\n--- The view survives a save and restore ---\n";
    std::string saved;
    {
        TestHost host(root / "first");
        PluginController controller(host);
        controller.Initialize();
        host.Pump();
        Send(controller, host,
             {{"type", "uiViewStateChanged"}, {"patch", {{"mainPanel", "jam"}, {"tonesTab", "tone3000"}}}});
        saved = controller.SerializeState();
    }

    TestHost host(root / "second");
    PluginController controller(host);
    controller.Initialize();
    host.Pump();
    Check(controller.DeserializeState(saved), "the saved state restores");
    host.Pump();
    auto view = ViewState(controller);
    Check(view.value("mainPanel", "") == "jam", "the panel is restored");
    Check(view.value("tonesTab", "") == "tone3000", "the Tones tab is restored");

    // The editor that opens next says it is ready and reads the view from the full state.
    host.sentMessages.clear();
    Send(controller, host, {{"type", "uiReady"}});
    controller.OnIdle(); // the state broadcast goes out on the next idle tick
    host.Pump();
    bool broadcast = false;

    for (const auto& raw : host.sentMessages)
    {
        const auto message = nlohmann::json::parse(raw, nullptr, false);

        if (message.is_object() && message.value("type", "") == "state" && message.contains("uiViewState"))
        {
            broadcast = message["uiViewState"].value("mainPanel", "") == "jam";
        }
    }

    Check(broadcast, "the full state broadcast carries the view");
}
} // namespace

int main()
{
    const auto root = fs::temp_directory_path() / "soundshed-ui-view-state-tests";
    std::error_code ec;
    fs::remove_all(root, ec);
    fs::create_directories(root, ec);
    test::SetSettingsEnvRoot(root); // never the real profile

    TestPatchesKeepTheRest(root / "replace");
    TestViewSurvivesSaveAndRestore(root / "restore");

    fs::remove_all(root, ec);
    std::cout << "\n" << (gFailures == 0 ? "All UI view state tests passed" : "UI view state tests FAILED") << "\n";
    return gFailures == 0 ? 0 : 1;
}
