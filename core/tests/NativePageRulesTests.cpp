/**
 * NativePageRulesTests.cpp - Small rules the native UIs' pages share (core/src/uiclient), each held
 * to what the web UI does: when the line under the top bar says why nothing is heard.
 */

#include "uiclient/AudioDevices.h"
#include "uiclient/Riffs.h"
#include "uiclient/UiClient.h"

#include <iostream>
#include <string>

namespace uic = guitarfx::uiclient;
using nlohmann::json;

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

json Devices()
{
    const json channels = json::array({{{"name", "1"}, {"active", true}}, {{"name", "2"}, {"active", false}}});
    return {{"inputDevice", "In"},       {"outputDevice", "Out"},      {"deviceOpen", true},
            {"inputChannels", channels}, {"outputChannels", channels}, {"inputPermission", "granted"}};
}

void TestDeviceNotice()
{
    uic::UiClient client([](const std::string&) {});
    auto& state = client.MutableState();
    const auto notice = [&](const json& devices, const std::string& error = {}) {
        client.Enqueue(
            json{{"type", "audioDeviceState"}, {"available", true}, {"error", error}, {"state", devices}}.dump());
        client.DrainPending();
        return uic::AudioDeviceNotice(state);
    };
    const std::string noInput = "No input is selected, so the amp hears nothing.";

    Expect(uic::AudioDeviceNotice(state).empty(), "before anything is known");
    state.environment.audioDeviceSettings = true;
    Expect(uic::AudioDeviceNotice(state).empty(), "before the devices are known");
    Expect(notice(Devices()).empty(), "a working setup");

    auto devices = Devices();
    devices["inputDevice"] = "";
    Expect(notice(devices) == noInput, "no input chosen");
    devices = Devices();
    devices["inputChannels"][0]["active"] = false;
    Expect(notice(devices) == noInput, "an input with no channel on");

    // A refused request is said on the Settings page it was made on.
    Expect(notice(Devices(), "That rate is not supported.").empty(), "not the last request's error");
    const auto alert = uic::DescribeAudioDeviceAlert(Devices(), "That rate is not supported.");
    Expect(alert && alert->text == "That rate is not supported." && alert->action == "resetDevice", "Settings says it");

    // The most important problem, whatever else is wrong.
    devices = Devices();
    devices["deviceOpen"] = false;
    devices["inputDevice"] = "";
    Expect(uic::DescribeAudioDeviceAlert(devices, {})->action == "resetDevice", "a device that did not open");
    devices["outputDevice"] = "";
    Expect(uic::DescribeAudioDeviceAlert(devices, {})->text == "No audio device is selected.", "no device at all");
    devices["inputPermission"] = "denied";
    Expect(uic::DescribeAudioDeviceAlert(devices, {})->action == "requestInputPermission", "no permission to listen");

    // An answer with nothing usable in it is a missing device, not a crash.
    Expect(!notice(json{{"inputChannels", "x"}, {"outputChannels", {1, 2}}, {"deviceOpen", 1}}).empty(),
           "a bad answer");

    // A plugin's input is the host's.
    state.environment.audioDeviceSettings = false;
    Expect(uic::AudioDeviceNotice(state).empty(), "never in a plugin");
}

void TestRiffWaiting()
{
    uic::ClientState state;
    state.globalChain.monoMode = true;
    state.globalChain.inputChannel = 1;
    Expect(uic::RiffWaitingText(state) == "Play to start. Listening to Input 2.", "names the input it hears");
    state.inputCapabilities.hostControlled = true;
    Expect(uic::RiffWaitingText(state) == "Play to start. Listening to the track.", "in a plugin, the track");
}
} // namespace

int main()
{
    TestDeviceNotice();
    TestRiffWaiting();

    if (gFailures == 0)
    {
        std::cout << "NativePageRulesTests: all passed" << std::endl;
    }

    return gFailures == 0 ? 0 : 1;
}
