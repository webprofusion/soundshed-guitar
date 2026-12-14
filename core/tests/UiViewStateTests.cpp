// The editors' view state (uiViewStateChanged) is one object saved with the project. The web UI
// replaces it whole; the native UIs patch their own entry ("native" for Nano Q, "rune" for the
// Rust Rune UI). A whole-object replace from the web UI must keep both native entries, so
// switching editors in a project does not reset the other editor's page and tabs.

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

void TestWebReplaceKeepsNativeEntries(const fs::path& root)
{
    std::cout << "\n--- A web view replace keeps the native entries ---\n";
    TestHost host(root);
    PluginController controller(host);
    controller.Initialize();
    host.Pump();

    Send(controller, host, {{"type", "uiViewStateChanged"}, {"patch", {{"native", {{"page", "tones"}}}}}});
    Send(controller, host, {{"type", "uiViewStateChanged"}, {"patch", {{"rune", {{"page", "jam"}}}}}});
    auto view = ViewState(controller);
    Check(view.contains("native") && view["native"].value("page", "") == "tones", "Nano Q patch is stored");
    Check(view.contains("rune") && view["rune"].value("page", "") == "jam", "Rune patch is stored");

    Send(controller, host, {{"type", "uiViewStateChanged"}, {"viewState", {{"mainPanel", "tones-models"}}}});
    view = ViewState(controller);
    Check(view.value("mainPanel", "") == "tones-models", "the web view replaces the rest");
    Check(view.contains("native") && view["native"].value("page", "") == "tones", "Nano Q entry survives the replace");
    Check(view.contains("rune") && view["rune"].value("page", "") == "jam", "Rune entry survives the replace");

    // An entry the replace carries itself wins over the kept one.
    Send(controller, host,
         {{"type", "uiViewStateChanged"}, {"viewState", {{"mainPanel", "play"}, {"rune", {{"page", "settings"}}}}}});
    view = ViewState(controller);
    Check(view.contains("rune") && view["rune"].value("page", "") == "settings", "a replace's own Rune entry wins");
    Check(view.contains("native") && view["native"].value("page", "") == "tones", "Nano Q entry still kept");
}

// What a project or the standalone saves is the host state; a JUCE or DAW reload hands it back
// through DeserializeState. The Rune entry must come back in the state the next editor reads.
void TestRuneViewSurvivesSaveAndRestore(const fs::path& root)
{
    std::cout << "\n--- The Rune view survives a save and restore ---\n";
    std::string saved;
    {
        TestHost host(root / "first");
        PluginController controller(host);
        controller.Initialize();
        host.Pump();
        Send(controller, host,
             {{"type", "uiViewStateChanged"},
              {"patch", {{"rune", {{"page", "jam"}, {"jamSection", 2}, {"tonesTab", 1}}}}}});
        saved = controller.SerializeState();
    }

    TestHost host(root / "second");
    PluginController controller(host);
    controller.Initialize();
    host.Pump();
    Check(controller.DeserializeState(saved), "the saved state restores");
    host.Pump();
    auto view = ViewState(controller);
    Check(view.contains("rune") && view["rune"].value("page", "") == "jam", "Rune page restored");
    Check(view.contains("rune") && view["rune"].value("jamSection", -1) == 2, "Rune Jam section restored");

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
            broadcast = message["uiViewState"].contains("rune")
                        && message["uiViewState"]["rune"].value("page", "") == "jam";
        }
    }
    Check(broadcast, "the full state broadcast carries the Rune view");
}
} // namespace

int main()
{
    const auto root = fs::temp_directory_path() / "soundshed-ui-view-state-tests";
    std::error_code ec;
    fs::remove_all(root, ec);
    fs::create_directories(root, ec);
    test::SetSettingsEnvRoot(root); // never the real profile

    TestWebReplaceKeepsNativeEntries(root / "replace");
    TestRuneViewSurvivesSaveAndRestore(root / "restore");

    fs::remove_all(root, ec);
    std::cout << "\n" << (gFailures == 0 ? "All UI view state tests passed" : "UI view state tests FAILED") << "\n";
    return gFailures == 0 ? 0 : 1;
}
