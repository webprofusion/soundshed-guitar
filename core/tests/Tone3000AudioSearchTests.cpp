/**
 * Tone3000AudioSearchTests.cpp - Unit tests for native Tone3000 Tone2Vec Search by Audio:
 * mono 48 kHz 24-bit PCM WAV encoding (util/Wav.h), snippet slicing/resampling/silence check
 * (uiclient/Tone3000Audio.h), and ToneService's hybrid OAuth/proxy upload -> presigned PUT ->
 * embed -> similar-models workflow against a fake HttpTransport.
 */

#include <atomic>
#include <chrono>
#include <cmath>
#include <cstdint>
#include <functional>
#include <iostream>
#include <limits>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#include <nlohmann/json.hpp>

#include "net/Http.h"
#include "uiclient/Tone3000.h"
#include "uiclient/Tone3000Audio.h"
#include "uiclient/ToneService.h"
#include "uiclient/UiClient.h"
#include "uiclient/UiCommands.h"
#include "util/Wav.h"

using namespace guitarfx;
using namespace guitarfx::uiclient;
namespace t3 = guitarfx::uiclient::tone3000;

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

std::uint16_t ReadU16(const std::vector<std::uint8_t>& b, std::size_t off)
{
    return static_cast<std::uint16_t>(b[off] | (b[off + 1] << 8u));
}

std::uint32_t ReadU32(const std::vector<std::uint8_t>& b, std::size_t off)
{
    return static_cast<std::uint32_t>(b[off]) | (static_cast<std::uint32_t>(b[off + 1]) << 8u) |
           (static_cast<std::uint32_t>(b[off + 2]) << 16u) | (static_cast<std::uint32_t>(b[off + 3]) << 24u);
}

std::int32_t ReadInt24(const std::vector<std::uint8_t>& b, std::size_t off)
{
    const std::uint32_t v = static_cast<std::uint32_t>(b[off]) | (static_cast<std::uint32_t>(b[off + 1]) << 8u) |
                            (static_cast<std::uint32_t>(b[off + 2]) << 16u);
    return (v & 0x800000u) != 0 ? static_cast<std::int32_t>(v | ~0xFFFFFFu) : static_cast<std::int32_t>(v);
}

struct RecordedRequest
{
    std::string method;
    std::string url;
    std::string auth;
    std::string body;
};

struct FakeTone2VecTransport final : net::HttpTransport
{
    std::mutex mutex;
    std::vector<RecordedRequest> requests;
    std::atomic<int> embedStatus{200};
    std::atomic<int> similarStatus{200};

    net::HttpResponse Perform(const net::HttpRequest& req, net::CancelToken&) override
    {
        std::string auth;

        for (const auto& [k, v] : req.headers)
        {
            if (k == "Authorization" || k == "authorization")
            {
                auth = v;
            }
        }

        {
            const std::lock_guard<std::mutex> lock(mutex);
            requests.push_back({req.method, req.url, auth, req.body});
        }

        if (req.url.find("/uploads") != std::string::npos && req.method == "POST")
        {
            const nlohmann::json body = {
                {"upload_id", "up-42"},
                {"url", "https://uploads.tone3000.test/slot-42?sig=xyz"},
                {"method", "PUT"},
                {"headers", {{"Content-Type", "audio/wav"}}},
            };
            return {200, body.dump(), {}, "", false};
        }

        if (req.url.rfind("https://uploads.tone3000.test/", 0) == 0 && req.method == "PUT")
        {
            return {200, "", {}, "", false};
        }

        if (req.url.find("/embeddings") != std::string::npos && req.method == "POST")
        {
            const int st = embedStatus.load();

            if (st != 200)
            {
                return {st, R"({"detail":"silent"})", {}, "", false};
            }

            nlohmann::json vec = nlohmann::json::array();

            for (int i = 0; i < 128; ++i)
            {
                vec.push_back(static_cast<double>(i) / 128.0);
            }

            const nlohmann::json body = {
                {"model", "tone2vec-128-v1"}, {"metric", "cosine"}, {"dimensions", 128},
                {"embedding", vec},           {"paired", false},    {"seconds", 4.0},
            };
            return {200, body.dump(), {}, "", false};
        }

        if (req.url.find("/models/similar") != std::string::npos && req.method == "POST")
        {
            const int st = similarStatus.load();

            if (st != 200)
            {
                return {st, R"({"reason":"unsupported"})", {}, "", false};
            }

            const nlohmann::json body = {
                {"data",
                 nlohmann::json::array({{
                     {"similarity", 0.914},
                     {"model",
                      {{"id", 501},
                       {"name", "JCM800 Lead"},
                       {"model_url", "https://www.tone3000.com/api/v1/models/501/download"},
                       {"tone_id", 77},
                       {"architecture_version", "2"}}},
                     {"tone", {{"id", 77}, {"title", "British Stack"}, {"gear", "amp-cab"}, {"platform", "nam"}}},
                 }})},
            };
            return {200, body.dump(), {}, "", false};
        }

        return {404, "", {}, "", false};
    }
};

struct UiLoop
{
    std::mutex mutex;
    std::vector<std::function<void()>> queue;

    void Post(std::function<void()> fn)
    {
        const std::lock_guard<std::mutex> lock(mutex);
        queue.push_back(std::move(fn));
    }

    void PumpUntil(const std::function<bool()>& done, int timeoutMs = 4000)
    {
        const auto deadline = std::chrono::steady_clock::now() + std::chrono::milliseconds(timeoutMs);

        while (!done() && std::chrono::steady_clock::now() < deadline)
        {
            std::vector<std::function<void()>> batch;
            {
                const std::lock_guard<std::mutex> lock(mutex);
                batch.swap(queue);
            }

            for (auto& fn : batch)
            {
                fn();
            }

            if (!done())
            {
                std::this_thread::sleep_for(std::chrono::milliseconds(5));
            }
        }
    }
};

void TestWav24BitEncoder()
{
    const std::vector<float> samples = {0.0f,  1.0f, -1.0f, 0.5f,
                                        -0.5f, 2.0f, -3.0f, std::numeric_limits<float>::quiet_NaN()};
    const auto wav = util::EncodeMono24BitWav(samples, 48000);
    Expect(wav.size() == 44 + samples.size() * 3, "24-bit WAV exact byte size");
    Expect(std::string(reinterpret_cast<const char*>(wav.data()), 4) == "RIFF", "RIFF header");
    Expect(std::string(reinterpret_cast<const char*>(wav.data() + 8), 4) == "WAVE", "WAVE header");
    Expect(ReadU16(wav, 20) == 1, "PCM audio format");
    Expect(ReadU16(wav, 22) == 1, "mono channel count");
    Expect(ReadU32(wav, 24) == 48000, "48 kHz sample rate");
    Expect(ReadU32(wav, 28) == 48000 * 3, "byte rate");
    Expect(ReadU16(wav, 32) == 3, "block align 3 bytes");
    Expect(ReadU16(wav, 34) == 24, "24 bits per sample");
    Expect(ReadInt24(wav, 44) == 0, "sample 0");
    Expect(ReadInt24(wav, 47) == 0x7FFFFF, "sample +1.0");
    Expect(ReadInt24(wav, 50) == -0x800000, "sample -1.0");
    Expect(ReadInt24(wav, 59) == 0x7FFFFF, "clamped +2.0");
    Expect(ReadInt24(wav, 62) == -0x800000, "clamped -3.0");
    Expect(ReadInt24(wav, 65) == 0, "NaN becomes 0");

    const auto decoded = util::DecodePcmWav(wav);
    Expect(decoded.has_value() && decoded->channels == 1 && decoded->bitsPerSample == 24 &&
               decoded->sampleRate == 48000.0,
           "24-bit WAV round-trips through DecodePcmWav");
}

void TestSnippetSelectionAndBuild()
{
    const int sr = 1000;
    std::vector<float> mono(20 * sr, 0.0f);

    for (int i = 10 * sr; i < 18 * sr; ++i)
    {
        mono[static_cast<std::size_t>(i)] = 0.4f;
    }

    const auto [startSec, endSec] = t3::PickInitialSnippetRange(20.0, mono, sr);
    Expect(startSec >= 9.5 && std::fabs((endSec - startSec) - 6.0) < 0.2, "skips silent intro");

    t3::DecodedSnippetSource src;
    src.path = "test.wav";
    src.fileName = "test.wav";
    src.sampleRate = 44100;
    src.channels = 1;
    src.durationSec = 4.0;
    src.monoSamples.resize(44100 * 4, 0.25f);

    std::string err;
    const auto wav = t3::BuildTone2VecSnippetWav(src, 0.5, 3.0, err);
    Expect(err.empty() && wav.size() > 44, "resamples 44.1 kHz slice to 48 kHz 24-bit WAV");

    const auto tooShort = t3::BuildTone2VecSnippetWav(src, 0.0, 1.0, err);
    Expect(tooShort.empty() && !err.empty(), "rejects snippet shorter than 2 s");

    t3::DecodedSnippetSource silentSrc = src;
    std::fill(silentSrc.monoSamples.begin(), silentSrc.monoSamples.end(), 0.0f);
    const auto silentWav = t3::BuildTone2VecSnippetWav(silentSrc, 0.0, 3.0, err);
    Expect(silentWav.empty() && err.find("silent") != std::string::npos, "rejects silent snippet");
}

void TestToneServiceHybridFlow()
{
    auto transport = std::make_shared<FakeTone2VecTransport>();
    UiLoop loop;
    UiClient client([](std::string) {});
    UiCommands commands(client);
    ToneService::Host host;
    host.post = [&loop](std::function<void()> fn) { loop.Post(std::move(fn)); };
    ToneService service(client, commands, host, transport);

    // 1. Signed out -> routes uploads & embeddings through proxy, PUTs directly to presigned URL without Authorization.
    const auto wavVec = util::EncodeMono24BitWav(std::vector<float>(4800, 0.3f), 48000);
    const std::string wavBytes(reinterpret_cast<const char*>(wavVec.data()), wavVec.size());

    bool embedDone = false;
    std::optional<t3::AudioEmbedding> embedOut;
    std::string embedErr;
    std::vector<std::string> stages;

    service.Tone3000EmbedAudioWav(
        wavBytes, "My Riff.mp3", [&stages](const std::string& st) { stages.push_back(st); },
        [&](const std::optional<t3::AudioEmbedding>& emb, const std::string& err) {
            embedOut = emb;
            embedErr = err;
            embedDone = true;
        });
    loop.PumpUntil([&] { return embedDone; });

    Expect(embedErr.empty() && embedOut.has_value() && embedOut->embedding.size() == 128,
           "embed workflow returns 128-dim vector");
    Expect(stages.size() == 2 && stages[0] == "uploading" && stages[1] == "embedding", "stage callbacks fired");
    {
        const std::lock_guard<std::mutex> lock(transport->mutex);
        Expect(transport->requests.size() == 3, "three HTTP calls made");
        Expect(transport->requests[0].url.find("api-guitar.soundshed.com/v1/resourcesearch/uploads") !=
                   std::string::npos,
               "signed-out uploads goes via proxy");
        Expect(transport->requests[1].method == "PUT" && transport->requests[1].auth.empty(),
               "presigned PUT sends no Authorization header");
        Expect(transport->requests[2].url.find("api-guitar.soundshed.com/v1/resourcesearch/embeddings") !=
                   std::string::npos,
               "signed-out embeddings goes via proxy");
    }

    // 2. Signed in -> routes POST /models/similar directly to official Tone3000 API with OAuth Bearer token.
    const auto futureMs =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count() +
        3600000;
    client.MutableState().appSettings[t3::kOAuthAccessTokenSetting] = "tok-abc";
    client.MutableState().appSettings[t3::kOAuthExpiresAtSetting] = futureMs;

    bool simDone = false;
    std::vector<t3::SimilarModel> matches;
    std::string simErr;
    t3::SimilarRequest req;
    req.modelId = "99";
    req.limit = 10;
    req.gear = {"amp-cab"};
    req.verified = true;

    service.Tone3000FindSimilar(req, [&](const std::vector<t3::SimilarModel>& m, const std::string& err) {
        matches = m;
        simErr = err;
        simDone = true;
    });
    loop.PumpUntil([&] { return simDone; });

    Expect(simErr.empty() && matches.size() == 1, "similar models returns 1 match");
    Expect(matches.size() == 1 && t3::FormatSimilarityPercent(matches[0].similarity) == "91% match",
           "similarity percent formatted");
    {
        const std::lock_guard<std::mutex> lock(transport->mutex);
        Expect(transport->requests.back().url == "https://www.tone3000.com/api/v1/models/similar",
               "signed-in similar goes directly to official Tone3000 API");
        Expect(transport->requests.back().auth == "Bearer tok-abc", "signed-in similar carries OAuth Bearer token");
    }

    // 3. 422 silent error translation
    transport->embedStatus.store(422);
    embedDone = false;
    service.Tone3000EmbedAudioWav(wavBytes, "silent.wav", {},
                                  [&](const std::optional<t3::AudioEmbedding>&, const std::string& err) {
                                      embedErr = err;
                                      embedDone = true;
                                  });
    loop.PumpUntil([&] { return embedDone; });
    Expect(embedErr.find("silent") != std::string::npos, "422 translated to silent message");
}
} // namespace

int main()
{
    TestWav24BitEncoder();
    TestSnippetSelectionAndBuild();
    TestToneServiceHybridFlow();

    if (gFailures > 0)
    {
        std::cerr << gFailures << " failure(s)\n";
        return 1;
    }

    std::cout << "Tone3000AudioSearchTests passed\n";
    return 0;
}
