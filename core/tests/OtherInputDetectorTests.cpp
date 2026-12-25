/**
 * @file OtherInputDetectorTests.cpp
 * @brief Unit and integration tests for detecting sustained audio on the unselected mono input
 *        channel (OtherInputDetector, MultiPresetMixer, PluginController, UiClient).
 */

#include "IPluginHost.h"
#include "PluginController.h"
#include "dsp/OtherInputDetector.h"
#include "helpers/MessageThreadTestHost.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"

#include <cmath>
#include <filesystem>
#include <iostream>
#include <limits>
#include <string>
#include <vector>

namespace fs = std::filesystem;
using namespace guitarfx;
using namespace guitarfx::uiclient;

namespace
{
constexpr double kSampleRate = 48000.0;
constexpr double kTwoPi = 6.28318530717958647692;

int gFailures = 0;

bool Check(bool condition, const std::string& what)
{
    std::cout << (condition ? "  [PASS] " : "  [FAIL] ") << what << "\n";
    gFailures += condition ? 0 : 1;
    return condition;
}

void FillSine(std::vector<float>& buf, double freqHz, float amp, std::size_t startSample)
{
    for (std::size_t i = 0; i < buf.size(); ++i)
    {
        const double phase = kTwoPi * freqHz * static_cast<double>(startSample + i) / kSampleRate;
        buf[i] = static_cast<float>(std::sin(phase)) * amp;
    }
}

void TestDetectorBasicAndBlockSizeInvariance()
{
    std::cout << "\n[Test] OtherInputDetector basic detection & block-size invariance\n";

    for (const int blockSize : {32, 64, 256, 512})
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);

        std::vector<float> left(static_cast<std::size_t>(blockSize), 0.0f);
        std::vector<float> right(static_cast<std::size_t>(blockSize), 0.0f);

        int detected = -1;
        int samplesFed = 0;
        const int maxSamples = static_cast<int>(kSampleRate * 1.0);

        while (samplesFed < maxSamples && detected < 0)
        {
            FillSine(right, 220.0, 0.12f, static_cast<std::size_t>(samplesFed));
            det.Feed(left.data(), right.data(), blockSize, 0);
            detected = det.ActiveChannel();
            samplesFed += blockSize;
        }

        Check(detected == 1, "block=" + std::to_string(blockSize) + ": detects Input 2 when Input 1 selected");
        const double seconds = static_cast<double>(samplesFed) / kSampleRate;
        Check(seconds >= 0.38 && seconds <= 0.50,
              "block=" + std::to_string(blockSize) + ": triggers near 0.40s (got " + std::to_string(seconds) + "s)");
    }

    // Reverse direction: Input 2 selected, signal on Input 1.
    OtherInputDetector det;
    det.Prepare(kSampleRate);
    std::vector<float> left(128, 0.0f);
    std::vector<float> right(128, 0.0f);
    int detected = -1;

    for (int pos = 0; pos < static_cast<int>(kSampleRate * 0.6) && detected < 0; pos += 128)
    {
        FillSine(left, 196.0, 0.15f, static_cast<std::size_t>(pos));
        det.Feed(left.data(), right.data(), 128, 1);
        detected = det.ActiveChannel();
    }

    Check(detected == 0, "detects Input 1 when Input 2 is selected");
}

void TestDetectorRejections()
{
    std::cout << "\n[Test] OtherInputDetector rejects transients, DC, noise floor, and active selected input\n";

    // 1. Short 20ms cable-plug transient click at full scale.
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);
        std::vector<float> left(64, 0.0f);
        std::vector<float> right(64, 0.0f);
        int detected = -1;

        for (int pos = 0; pos < static_cast<int>(kSampleRate * 1.0); pos += 64)
        {
            if (pos < static_cast<int>(kSampleRate * 0.02))
            {
                FillSine(right, 440.0, 0.95f, static_cast<std::size_t>(pos));
            }
            else
            {
                std::fill(right.begin(), right.end(), 0.0f);
            }

            det.Feed(left.data(), right.data(), 64, 0);
            detected = std::max(detected, det.ActiveChannel());
        }

        Check(detected < 0, "ignores 20ms full-scale transient");
    }

    // 2. Constant DC offset on unselected channel.
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);
        std::vector<float> left(128, 0.0f);
        std::vector<float> right(128, 0.25f);
        int detected = -1;

        for (int pos = 0; pos < static_cast<int>(kSampleRate * 1.0); pos += 128)
        {
            det.Feed(left.data(), right.data(), 128, 0);
            detected = std::max(detected, det.ActiveChannel());
        }

        Check(detected < 0, "ignores constant DC offset");
    }

    // 3. Quiet preamp noise floor below threshold (-50 dBFS = 0.00316).
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);
        std::vector<float> left(128, 0.0f);
        std::vector<float> right(128, 0.0f);
        int detected = -1;

        for (int pos = 0; pos < static_cast<int>(kSampleRate * 1.0); pos += 128)
        {
            FillSine(right, 60.0, 0.003f, static_cast<std::size_t>(pos));
            det.Feed(left.data(), right.data(), 128, 0);
            detected = std::max(detected, det.ActiveChannel());
        }

        Check(detected < 0, "ignores low noise floor below threshold");
    }

    // 4. Selected channel has real signal -> suppressed during playing and during grace window.
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);
        std::vector<float> left(256, 0.0f);
        std::vector<float> right(256, 0.0f);
        int detected = -1;

        // Play briefly on Input 1 (selected).
        for (int pos = 0; pos < static_cast<int>(kSampleRate * 0.2); pos += 256)
        {
            FillSine(left, 110.0, 0.15f, static_cast<std::size_t>(pos));
            det.Feed(left.data(), right.data(), 256, 0);
            detected = std::max(detected, det.ActiveChannel());
        }

        // Now Input 1 is silent and Input 2 plays for 2 seconds (well inside 10s grace window).
        std::fill(left.begin(), left.end(), 0.0f);

        for (int pos = 0; pos < static_cast<int>(kSampleRate * 2.0); pos += 256)
        {
            FillSine(right, 220.0, 0.20f, static_cast<std::size_t>(pos));
            det.Feed(left.data(), right.data(), 256, 0);
            detected = std::max(detected, det.ActiveChannel());
        }

        Check(detected < 0, "does not trigger during 10s grace window after selected input activity");
    }

    // 5. A long signal is one report, and NaN/Inf inputs are safely ignored.
    {
        OtherInputDetector det;
        det.Prepare(kSampleRate);
        std::vector<float> left(256, 0.0f);
        std::vector<float> right(256, 0.0f);
        int fireCount = 0;
        int last = -1;

        for (int pos = 0; pos < static_cast<int>(kSampleRate * 2.0); pos += 256)
        {
            FillSine(right, 220.0, 0.20f, static_cast<std::size_t>(pos));

            if (pos == 0)
            {
                left[0] = std::numeric_limits<float>::quiet_NaN();
                right[0] = std::numeric_limits<float>::infinity();
            }
            else
            {
                left[0] = 0.0f;
            }

            det.Feed(left.data(), right.data(), 256, 0);

            const int active = det.ActiveChannel();
            fireCount += active == 1 && last != 1 ? 1 : 0;
            last = active;
        }

        Check(fireCount == 1 && last == 1, "reports 2s of continuous signal once, for as long as it lasts");
    }
}

void TestDetectorEnds()
{
    std::cout << "\n[Test] OtherInputDetector takes its report back when the signal stops or is answered\n";

    OtherInputDetector det;
    det.Prepare(kSampleRate);
    std::vector<float> left(256, 0.0f);
    std::vector<float> right(256, 0.0f);
    std::size_t pos = 0;

    const auto feed = [&](double seconds, float leftAmp, float rightAmp) {
        for (std::size_t end = pos + static_cast<std::size_t>(kSampleRate * seconds); pos < end; pos += 256)
        {
            FillSine(left, 110.0, leftAmp, pos);
            FillSine(right, 220.0, rightAmp, pos);
            det.Feed(left.data(), right.data(), 256, 0);
        }

        return det.ActiveChannel();
    };

    Check(feed(1.0, 0.0f, 0.2f) == 1, "reports Input 2");
    Check(feed(8.0, 0.0f, 0.0f) == 1, "a pause between phrases keeps the report");
    Check(feed(1.0, 0.0f, 0.2f) == 1, "playing on keeps it");
    Check(feed(9.0, 0.0f, 0.0f) == 1, "and starts the pause again");
    Check(feed(2.0, 0.0f, 0.0f) == -1, "ten quiet seconds end it");
    Check(feed(1.0, 0.0f, 0.2f) == 1, "playing the wrong input again reports it again");
    Check(feed(0.1, 0.2f, 0.2f) == -1, "playing the selected input ends it at once");
}

class TestHost final : public IPluginHost
{
  public:
    TestHost(fs::path root, bool standalone, int inputChannels)
        : mRoot(std::move(root)), mStandalone(standalone), mInputChannels(inputChannels)
    {
    }

    void SendMessageToUI(const std::string& json) override
    {
        messages.push_back(json);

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
        return kSampleRate;
    }

    [[nodiscard]] int GetBlockSize() const override
    {
        return 256;
    }

    [[nodiscard]] AudioChannelCounts GetAudioChannelCounts() const override
    {
        return {mInputChannels, 2};
    }

    [[nodiscard]] bool IsStandalone() const override
    {
        return mStandalone;
    }

    UiClient* client = nullptr;
    std::vector<std::string> messages;

  private:
    fs::path mRoot;
    bool mStandalone = true;
    int mInputChannels = 2;
};

fs::path MakeSandbox(const std::string& name)
{
    static const auto run = std::to_string(std::chrono::steady_clock::now().time_since_epoch().count() % 100000000);
    const auto root = fs::temp_directory_path() / ("guitarfx-other-input-tests-" + run) / name;
    std::error_code ec;
    fs::remove_all(root, ec);
    fs::create_directories(root, ec);
    guitarfx::test::SetSettingsEnvRoot(root);
    return root;
}

void FeedAudioBlocks(PluginController& controller, double seconds, float leftAmp, float rightAmp)
{
    constexpr int kBlock = 256;
    std::vector<float> inL(kBlock, 0.0f);
    std::vector<float> inR(kBlock, 0.0f);
    std::vector<float> outL(kBlock, 0.0f);
    std::vector<float> outR(kBlock, 0.0f);
    float* inputs[2] = {inL.data(), inR.data()};
    float* outputs[2] = {outL.data(), outR.data()};

    const int totalSamples = static_cast<int>(kSampleRate * seconds);

    for (int pos = 0; pos < totalSamples; pos += kBlock)
    {
        if (leftAmp > 0.0f)
        {
            FillSine(inL, 220.0, leftAmp, static_cast<std::size_t>(pos));
        }
        else
        {
            std::fill(inL.begin(), inL.end(), 0.0f);
        }

        if (rightAmp > 0.0f)
        {
            FillSine(inR, 220.0, rightAmp, static_cast<std::size_t>(pos));
        }
        else
        {
            std::fill(inR.begin(), inR.end(), 0.0f);
        }

        controller.ProcessAudio(inputs, outputs, kBlock);
    }
}

void TestControllerAndUiClientIntegration()
{
    std::cout << "\n[Test] PluginController + UiClient end-to-end otherInputSignalDetected\n";

    // Standalone with 2 inputs, Mono In 1 selected -> signal on Input 2 fires message & updates UiClient.
    {
        TestHost host(MakeSandbox("standalone-mono1"), true, 2);
        PluginController controller(host);
        controller.Initialize();
        controller.Prepare(kSampleRate, 256);

        UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
        host.client = &client;
        UiCommands commands(client);

        controller.OnWebContentLoaded();
        client.Start();
        commands.SetInputMode(true, 0, false); // Mono In 1
        controller.OnIdle();
        client.DrainPending();

        int globalChainNotifies = 0;
        auto sub = client.Subscribe(Topic::GlobalChain, [&globalChainNotifies] { ++globalChainNotifies; });

        FeedAudioBlocks(controller, 0.55, 0.0f, 0.15f);
        controller.OnIdle();
        client.DrainPending();

        const auto& hint = client.State().otherInputHint;
        Check(hint.activeChannel == 1 && hint.selectedChannel == 0 && hint.suggestedMode == "mono2" && hint.serial >= 1,
              "standalone Mono In 1 emits otherInputSignalDetected for Input 2 and UiClient records it");
        Check(globalChainNotifies >= 1, "UiClient notifies Topic::GlobalChain when otherInputSignalDetected arrives");

        // One report however long it lasts, and an end once it stops.
        const auto countOf = [&host](const std::string& type) {
            int count = 0;

            for (const auto& message : host.messages)
            {
                count += message.find("\"type\":\"" + type + "\"") != std::string::npos ? 1 : 0;
            }

            return count;
        };

        FeedAudioBlocks(controller, 1.0, 0.0f, 0.15f);
        controller.OnIdle();
        Check(countOf("otherInputSignalDetected") == 1 && countOf("otherInputSignalEnded") == 0,
              "a signal that goes on is reported once");
        FeedAudioBlocks(controller, 11.0, 0.0f, 0.0f);
        controller.OnIdle();
        controller.OnIdle();
        Check(countOf("otherInputSignalEnded") == 1, "its end is reported once");
        FeedAudioBlocks(controller, 0.55, 0.0f, 0.15f);
        controller.OnIdle();
        client.DrainPending();
        Check(countOf("otherInputSignalDetected") == 2, "and the next one is reported again");

        // A page that loads while it lasts is told as well.
        controller.OnWebContentLoaded();
        controller.OnIdle();
        client.DrainPending();
        Check(countOf("otherInputSignalDetected") == 3, "a page that loads later hears about it");

        // Switching to Mono In 2 clears the hint.
        commands.SetInputMode(true, 1, false);
        controller.OnIdle();
        client.DrainPending();
        Check(client.State().otherInputHint.activeChannel == -1,
              "switching input mode clears otherInputHint.activeChannel");

        // Switching to Stereo must NOT emit a hint even if only one side has audio.
        commands.SetInputMode(false, 0, false);
        controller.OnIdle();
        client.DrainPending();
        const auto serialBeforeStereo = client.State().otherInputHint.serial;
        FeedAudioBlocks(controller, 0.60, 0.0f, 0.20f);
        controller.OnIdle();
        client.DrainPending();
        Check(client.State().otherInputHint.serial == serialBeforeStereo,
              "Stereo mode does not emit otherInputSignalDetected");

        // Mono 1+2 (summed) must NOT emit a hint either.
        commands.SetInputMode(true, 2, false);
        controller.OnIdle();
        client.DrainPending();
        FeedAudioBlocks(controller, 0.60, 0.0f, 0.20f);
        controller.OnIdle();
        client.DrainPending();
        Check(client.State().otherInputHint.serial == serialBeforeStereo,
              "Mono 1+2 mode does not emit otherInputSignalDetected");
    }

    // DAW (non-standalone): host controls inputs, so otherInputSignalDetected never fires.
    {
        TestHost host(MakeSandbox("daw-stereo"), false, 2);
        PluginController controller(host);
        controller.Initialize();
        controller.Prepare(kSampleRate, 256);

        UiClient client([&controller](const std::string& json) { controller.HandleUIMessage(json); });
        host.client = &client;
        controller.OnWebContentLoaded();
        client.Start();
        controller.OnIdle();
        client.DrainPending();

        FeedAudioBlocks(controller, 0.60, 0.0f, 0.20f);
        controller.OnIdle();
        client.DrainPending();
        Check(client.State().otherInputHint.serial == 0,
              "DAW host-controlled input never emits otherInputSignalDetected");
    }
}
} // namespace

int main()
{
    TestDetectorBasicAndBlockSizeInvariance();
    TestDetectorRejections();
    TestDetectorEnds();
    TestControllerAndUiClientIntegration();

    if (gFailures > 0)
    {
        std::cerr << "\n" << gFailures << " test(s) failed.\n";
        return 1;
    }

    std::cout << "\nAll OtherInputDetectorTests passed.\n";
    return 0;
}
