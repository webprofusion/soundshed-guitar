#include "controller/PracticeToolService.h"
#include "dsp/BeatGridAnalyzer.h"
#include "dsp/StemSeparator.h"
#include "uiclient/FeatureFlags.h"
#include "util/Qoa.h"
#include "util/Wav.h"

#include <cmath>
#include <cstdlib>
#include <filesystem>
#include <iostream>
#include <mutex>
#include <string>
#include <vector>

using namespace guitarfx;

namespace
{
int gFailures = 0;

void Check(bool cond, const char* msg)
{
    if (!cond)
    {
        std::cerr << "FAIL: " << msg << "\n";
        ++gFailures;
    }
}

/// Synthesizes a clean percussive click track at `bpm` and `beatsPerBar` (beat 1 accented
/// with a low kick thump, other beats with a crisp mid-high click).
std::vector<float> MakeDrumTrack(double sampleRate, double durationSec, double bpm, int beatsPerBar,
                                 double offsetSec = 0.0)
{
    const std::size_t total = static_cast<std::size_t>(sampleRate * durationSec);
    std::vector<float> samples(total, 0.0f);
    const double beatSec = 60.0 / bpm;

    for (int beat = 0;; ++beat)
    {
        const double t = offsetSec + static_cast<double>(beat) * beatSec;
        if (t >= durationSec - 0.05)
        {
            break;
        }
        const std::size_t start = static_cast<std::size_t>(std::llround(t * sampleRate));
        const bool isDownbeat = (beat % beatsPerBar) == 0;
        const std::size_t len = static_cast<std::size_t>(sampleRate * (isDownbeat ? 0.08 : 0.035));

        for (std::size_t i = 0; i < len && start + i < total; ++i)
        {
            const double dt = static_cast<double>(i) / sampleRate;
            const double env = std::exp(-dt * (isDownbeat ? 35.0 : 90.0));
            const double freq = isDownbeat ? (110.0 * std::exp(-dt * 12.0) + 55.0) : 1400.0;
            const double amp = isDownbeat ? 0.95 : 0.45;
            samples[start + i] += static_cast<float>(amp * env * std::sin(2.0 * 3.14159265358979323846 * freq * dt));
        }
    }

    return samples;
}

class StubHost final : public IPluginHost
{
  public:
    explicit StubHost(std::filesystem::path dataRoot) : mDataRoot(std::move(dataRoot))
    {
    }
    void SendMessageToUI(const std::string&) override
    {
    }
    void BrowseFileAsync(BrowseFileType, const std::string&, std::function<void(const BrowseFileResult&)>) override
    {
    }
    void SaveFileAsync(BrowseFileType, const std::string&, const std::string&,
                       std::function<void(const BrowseFileResult&)>) override
    {
    }
    void RunOnMainThread(std::function<void()> fn) override
    {
        if (fn)
        {
            fn();
        }
    }
    [[nodiscard]] std::filesystem::path GetUserDataPath() const override
    {
        return mDataRoot;
    }
    [[nodiscard]] std::filesystem::path GetBundledAssetsPath() const override
    {
        return mDataRoot;
    }
    [[nodiscard]] double GetSampleRate() const override
    {
        return 48000.0;
    }
    [[nodiscard]] int GetBlockSize() const override
    {
        return 64;
    }

  private:
    std::filesystem::path mDataRoot;
};

void TestBeatGridAnalyzer44()
{
    const auto audio = MakeDrumTrack(48000.0, 12.0, 120.0, 4, 0.12);
    const auto grid = BeatGridAnalyzer::Analyze(audio, audio, 48000.0, true);
    Check(grid.valid, "120 BPM 4/4 grid should be valid");
    Check(std::abs(grid.bpm - 120.0) <= 1.0, "120 BPM 4/4 should detect ~120 BPM");
    Check(grid.timeSigNum == 4 && grid.timeSigDen == 4, "120 BPM 4/4 should detect 4/4");
    Check(grid.fromDrumsStem, "fromDrumsStem flag should be preserved");
}

void TestBeatGridAnalyzer34()
{
    const auto audio = MakeDrumTrack(44100.0, 14.0, 96.0, 3, 0.05);
    const auto grid = BeatGridAnalyzer::Analyze(audio, {}, 44100.0, false);
    Check(grid.valid, "96 BPM 3/4 grid should be valid");
    Check(std::abs(grid.bpm - 96.0) <= 1.0, "96 BPM 3/4 should detect ~96 BPM");
    Check(grid.timeSigNum == 3 && grid.timeSigDen == 4, "96 BPM 3/4 should detect 3/4");
}

void TestStemSeparatorMetadataAndCache()
{
    Check(StemIndexFromKey("drums") == 0, "drums index is 0");
    Check(StemIndexFromKey("bass") == 1, "bass index is 1");
    Check(StemIndexFromKey("other") == 2, "other index is 2");
    Check(StemIndexFromKey("vocals") == 3, "vocals index is 3");
    Check(StemIndexFromKey("guitar") == 4, "guitar index is 4");
    Check(StemIndexFromKey("piano") == 5, "piano index is 5");
    Check(StemIndexFromKey("unknown") == -1, "unknown stem returns -1");

    const auto tmpDir = std::filesystem::temp_directory_path() / "soundshed_stem_cache_test";
    std::error_code ec;
    std::filesystem::remove_all(tmpDir, ec);

    SeparatedStems stems;
    stems.sampleRate = 44100.0;
    stems.totalFrames = 256;
    for (int i = 0; i < kStemCount; ++i)
    {
        stems.stems[static_cast<std::size_t>(i)].left.assign(256, 0.1f * static_cast<float>(i + 1));
        stems.stems[static_cast<std::size_t>(i)].right.assign(256, -0.1f * static_cast<float>(i + 1));
    }

    const std::string hash = "deadbeef01234567";
    Check(!StemSeparator::HasCachedStems(tmpDir, hash), "cache should start empty");
    Check(StemSeparator::SaveCachedStems(tmpDir, hash, stems), "SaveCachedStems should succeed");
    Check(StemSeparator::HasCachedStems(tmpDir, hash), "HasCachedStems should be true after save");
    const auto cacheDir = StemSeparator::TrackCacheDir(tmpDir, hash);
    Check(std::filesystem::is_regular_file(cacheDir / "guitar.qoa"),
          "SaveCachedStems should write .qoa files");
    Check(!std::filesystem::exists(cacheDir / "guitar.wav"),
          "SaveCachedStems should not write .wav files");

    SeparatedStems loaded;
    std::string err;
    Check(StemSeparator::LoadCachedStems(tmpDir, hash, 44100.0, 256, loaded, err), "LoadCachedStems should succeed");
    Check(loaded.totalFrames == 256, "loaded frame count matches");
    Check(std::abs(loaded.stems[4].left[128] - 0.5f) < 0.01f, "loaded guitar stem sample matches");

    // Multi-frame QOA round-trip: verify exact length, fidelity, and ~5x size reduction vs 16-bit WAV.
    constexpr std::size_t kTestFrames = 12000;
    std::vector<float> sineL(kTestFrames), sineR(kTestFrames);
    for (std::size_t n = 0; n < kTestFrames; ++n)
    {
        sineL[n] = 0.6f * std::sin(2.0f * 3.14159265f * 440.0f * static_cast<float>(n) / 44100.0f);
        sineR[n] = 0.4f * std::sin(2.0f * 3.14159265f * 660.0f * static_cast<float>(n) / 44100.0f);
    }
    const auto qoaBytes = util::EncodeStereoQoa(sineL, sineR, 44100);
    const auto wavBytes = util::EncodeStereo16BitWav(sineL, sineR, 44100);
    Check(!qoaBytes.empty(), "EncodeStereoQoa produces bytes");
    Check(qoaBytes.size() * 4 < wavBytes.size(), "QOA is at least 4x smaller than 16-bit WAV");

    const auto decodedQoa = util::DecodeQoa(qoaBytes);
    Check(decodedQoa.has_value(), "DecodeQoa succeeds");
    if (decodedQoa)
    {
        Check(decodedQoa->sampleRate == 44100 && decodedQoa->channels == 2, "QOA header metadata matches");
        Check(decodedQoa->channelSamples[0].size() == kTestFrames &&
                  decodedQoa->channelSamples[1].size() == kTestFrames,
              "QOA decode is sample-exact");
        float maxErr = 0.0f;
        for (std::size_t n = 0; n < kTestFrames; ++n)
        {
            maxErr = std::max(maxErr, std::abs(decodedQoa->channelSamples[0][n] - sineL[n]));
            maxErr = std::max(maxErr, std::abs(decodedQoa->channelSamples[1][n] - sineR[n]));
        }
        Check(maxErr < 0.02f, "QOA round-trip fidelity within 0.02");
    }

    std::filesystem::remove_all(tmpDir, ec);
}

void TestSmartMetronomeSpeedScaling()
{
    const auto tmpDir = std::filesystem::temp_directory_path() / "soundshed_practice_smart_metro_test";
    std::error_code ec;
    std::filesystem::remove_all(tmpDir, ec);
    std::filesystem::create_directories(tmpDir, ec);

    StubHost host(tmpDir);
    std::mutex dspMutex;
    std::vector<std::string> messages;
    PracticeToolService service(
        host, dspMutex, [](const std::string&, const std::string&) {},
        [&](const std::string& msg) { messages.push_back(msg); });

    double syncedBpm = 0.0;
    int syncedNum = 0;
    int syncedDen = 0;
    service.SetMetronomeSyncCallback([&](double bpm, int num, int den) {
        syncedBpm = bpm;
        syncedNum = num;
        syncedDen = den;
    });

    service.Prepare(48000.0, 64);

    const auto track = MakeDrumTrack(48000.0, 8.0, 120.0, 4, 0.0);
    const auto wavBytes = util::EncodeStereo16BitWav(track, track, 48000);
    service.LoadFileFromBytes(wavBytes, "test-120bpm.wav");

    service.SetSmartMetronomeEnabled(true);
    Check(std::abs(syncedBpm - 120.0) <= 1.0, "Smart Metronome syncs ~120 BPM at 1.0x speed");
    Check(syncedNum == 4 && syncedDen == 4, "Smart Metronome syncs 4/4 meter");

    service.SetSpeed(0.75);
    Check(std::abs(syncedBpm - 90.0) <= 1.0, "Smart Metronome scales BPM to ~90 BPM at 0.75x speed");

    // While paused/stopped, BuildClickSync holds the click silent.
    const auto stoppedSync = service.BuildClickSync();
    Check(stoppedSync.following && stoppedSync.silentUntil > 100000, "Paused track holds synced click silent");

    service.Shutdown();
    std::filesystem::remove_all(tmpDir, ec);
}

void TestFeatureFlagDefaults()
{
    uiclient::ClientState state;
    Check(uiclient::IsFeatureEnabled(state, uiclient::Feature::PracticeStems),
          "PracticeStems should default to enabled (core feature)");
    state.appSettings[uiclient::FeatureSettingKey(uiclient::Feature::PracticeStems)] = false;
    Check(!uiclient::IsFeatureEnabled(state, uiclient::Feature::PracticeStems),
          "PracticeStems should disable when setting is false");
}
} // namespace

int main()
{
    TestBeatGridAnalyzer44();
    TestBeatGridAnalyzer34();
    TestStemSeparatorMetadataAndCache();
    TestSmartMetronomeSpeedScaling();
    TestFeatureFlagDefaults();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "PracticeToolStemsAndBeatGridTests passed.\n";
    return 0;
}
