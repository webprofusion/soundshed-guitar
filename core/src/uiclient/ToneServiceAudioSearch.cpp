// ToneServiceAudioSearch.cpp - Tone3000 Tone2Vec (Search by Audio & Find Similar) network flow.
// Uses hybrid auth: user's Tone3000 OAuth Bearer token directly against Tone3000 when signed in,
// falling back to the Soundshed relay proxy when signed out. Raw WAV bytes are PUT directly to
// Tone3000's presigned upload URL with no Authorization header.

#include "uiclient/ToneService.h"

#include "util/PathSanitizer.h"

#include <algorithm>
#include <cctype>
#include <cstdint>

namespace guitarfx::uiclient
{
namespace
{
constexpr int kUploadPutTimeoutMs = 60000;

std::string SanitizeUploadWavFilename(const std::string& rawName)
{
    auto base = rawName;

    if (const auto slash = base.find_last_of("/\\"); slash != std::string::npos)
    {
        base = base.substr(slash + 1);
    }

    if (const auto dot = base.rfind('.'); dot != std::string::npos && dot > 0)
    {
        base = base.substr(0, dot);
    }

    auto clean = util::SanitizeFilename(base.empty() ? std::string("snippet") : base);

    if (clean.size() > 80)
    {
        clean.resize(80);
    }

    if (clean.empty())
    {
        clean = "snippet";
    }

    return clean + ".wav";
}

bool IsSafePresignedUrl(const std::string& url)
{
    if (url.rfind("https://", 0) == 0)
    {
        return true;
    }

    return url.rfind("http://localhost", 0) == 0 || url.rfind("http://127.0.0.1", 0) == 0;
}

std::string ExtractErrorDetail(const std::string& body, const std::string& fallback)
{
    const auto parsed = nlohmann::json::parse(body, nullptr, false);

    if (!parsed.is_object())
    {
        return fallback;
    }

    if (const auto it = parsed.find("error"); it != parsed.end())
    {
        if (it->is_string() && !it->get<std::string>().empty())
        {
            return it->get<std::string>();
        }

        if (it->is_object())
        {
            if (const auto msg = it->find("message");
                msg != it->end() && msg->is_string() && !msg->get<std::string>().empty())
            {
                return msg->get<std::string>();
            }
        }
    }

    for (const char* key : {"message", "detail"})
    {
        if (const auto it = parsed.find(key); it != parsed.end() && it->is_string() && !it->get<std::string>().empty())
        {
            return it->get<std::string>();
        }
    }

    return fallback;
}
} // namespace

void ToneService::Tone3000HybridPost(const std::string& officialUrl, const std::string& jsonBody, BytesCallback done)
{
    if (Tone3000SignedIn())
    {
        Tone3000OAuthToken(false, [this, officialUrl, jsonBody, done = std::move(done)](const std::string& token,
                                                                                        const std::string&) mutable {
            if (token.empty())
            {
                Request("POST", tone3000::ThroughRelay(officialUrl), jsonBody, false, std::move(done),
                        {{"Accept", "application/json"}});
                return;
            }

            Request("POST", officialUrl, jsonBody, false,
                    [this, officialUrl, jsonBody, done = std::move(done)](const HttpResult& first) mutable {
                        if (first.status != 401)
                        {
                            done(first);
                            return;
                        }

                        Tone3000OAuthToken(true, [this, officialUrl, jsonBody, first, done = std::move(done)](
                                                     const std::string& refreshed, const std::string&) mutable {
                            if (refreshed.empty())
                            {
                                done(first);
                                return;
                            }

                            Request("POST", officialUrl, jsonBody, false, std::move(done),
                                    {{"Accept", "application/json"}, {"Authorization", "Bearer " + refreshed}});
                        });
                    },
                    {{"Accept", "application/json"}, {"Authorization", "Bearer " + token}});
        });
        return;
    }

    Request("POST", tone3000::ThroughRelay(officialUrl), jsonBody, false, std::move(done),
            {{"Accept", "application/json"}});
}

void ToneService::Tone3000EmbedAudioWav(const std::string& wavBytes, const std::string& filename,
                                        std::function<void(const std::string& stage)> onStage,
                                        AudioEmbedCallback callback)
{
    if (wavBytes.size() <= 44)
    {
        callback(std::nullopt, "Audio snippet is empty.");
        return;
    }

    if (onStage)
    {
        onStage("uploading");
    }

    const nlohmann::json uploadReq = {
        {"kind", "audio"},
        {"filename", SanitizeUploadWavFilename(filename)},
        {"size_bytes", static_cast<std::int64_t>(wavBytes.size())},
    };

    Tone3000HybridPost(
        tone3000::OfficialUrl(tone3000::UploadsPath()), uploadReq.dump(),
        [this, wavBytes, onStage = std::move(onStage),
         callback = std::move(callback)](const HttpResult& uploadResult) mutable {
            if (uploadResult.status == 429)
            {
                callback(std::nullopt, "Too many audio searches right now — please wait a minute and try again.");
                return;
            }

            if (uploadResult.status < 200 || uploadResult.status >= 300)
            {
                const std::string fallback =
                    uploadResult.status == 0
                        ? (uploadResult.error.empty() ? "Could not reach Tone3000." : uploadResult.error)
                        : "Audio upload request failed (" + std::to_string(uploadResult.status) + ")";
                callback(std::nullopt, ExtractErrorDetail(uploadResult.body, fallback));
                return;
            }

            const auto payload = nlohmann::json::parse(uploadResult.body, nullptr, false);

            if (!payload.is_object())
            {
                callback(std::nullopt, "Tone3000 returned an invalid upload response.");
                return;
            }

            const std::string uploadId = payload.value("upload_id", std::string());
            const std::string putUrl = payload.value("url", std::string());
            const std::string putMethod = payload.value("method", std::string("PUT"));

            if (uploadId.empty() || !IsSafePresignedUrl(putUrl))
            {
                callback(std::nullopt, "Tone3000 returned an invalid upload target.");
                return;
            }

            Headers putHeaders;

            if (const auto hdrIt = payload.find("headers"); hdrIt != payload.end() && hdrIt->is_object())
            {
                for (const auto& [k, v] : hdrIt->items())
                {
                    if (v.is_string())
                    {
                        putHeaders.emplace_back(k, v.get<std::string>());
                    }
                }
            }

            // Step 2: PUT raw WAV bytes directly to the presigned URL (no auth/session headers).
            auto alive = mAlive;
            auto* workers = mWorkers.get();
            auto post = mHost.post;
            mWorkers->Run([this, alive, workers, post, putMethod, putUrl, putHeaders = std::move(putHeaders), wavBytes,
                           uploadId, onStage = std::move(onStage), callback = std::move(callback)]() mutable {
                net::HttpRequest req;
                req.method = putMethod.empty() ? "PUT" : putMethod;
                req.url = putUrl;
                req.headers = std::move(putHeaders);
                req.body = std::move(wavBytes);
                req.timeoutMs = kUploadPutTimeoutMs;
                const auto putResp = workers->Perform(req);

                if (putResp.cancelled || !alive->load())
                {
                    return;
                }

                post([this, alive, putResp, uploadId, onStage = std::move(onStage),
                      callback = std::move(callback)]() mutable {
                    if (!alive->load())
                    {
                        return;
                    }

                    if (putResp.status < 200 || putResp.status >= 300)
                    {
                        const std::string msg =
                            putResp.status == 0
                                ? (putResp.error.empty() ? "Audio upload failed." : putResp.error)
                                : "Audio upload failed (" + std::to_string(putResp.status) + "). Please try again.";
                        callback(std::nullopt, msg);
                        return;
                    }

                    // Step 3: POST /embeddings with the single-use upload_id.
                    if (onStage)
                    {
                        onStage("embedding");
                    }

                    const nlohmann::json embedReq = {{"audio", {{"upload_id", uploadId}}}};
                    Tone3000HybridPost(
                        tone3000::OfficialUrl(tone3000::EmbeddingsPath()), embedReq.dump(),
                        [callback = std::move(callback)](const HttpResult& embedRes) {
                            if (embedRes.status == 422)
                            {
                                callback(std::nullopt,
                                         "The selected snippet appears to be silent. Choose a louder section with "
                                         "clear guitar audio.");
                                return;
                            }

                            if (embedRes.status == 429)
                            {
                                callback(std::nullopt,
                                         "Too many audio searches right now — please wait a minute and try again.");
                                return;
                            }

                            if (embedRes.status == 503)
                            {
                                callback(std::nullopt,
                                         "Tone3000's audio matching service is busy right now. Please try again in a "
                                         "moment.");
                                return;
                            }

                            if (embedRes.status < 200 || embedRes.status >= 300)
                            {
                                const std::string fallback =
                                    embedRes.status == 0
                                        ? (embedRes.error.empty() ? "Could not reach Tone3000." : embedRes.error)
                                        : "Could not analyse audio snippet (" + std::to_string(embedRes.status) + ")";
                                callback(std::nullopt, ExtractErrorDetail(embedRes.body, fallback));
                                return;
                            }

                            const auto json = nlohmann::json::parse(embedRes.body, nullptr, false);
                            const auto parsed = tone3000::ParseAudioEmbedding(json);

                            if (!parsed)
                            {
                                callback(std::nullopt, "Tone3000 did not return an audio embedding vector.");
                                return;
                            }

                            callback(parsed, {});
                        });
                });
            });
        });
}

void ToneService::Tone3000FindSimilar(const tone3000::SimilarRequest& request, SimilarModelsCallback callback)
{
    nlohmann::json body = nlohmann::json::object();

    if (!request.embedding.empty())
    {
        body["embedding"] = request.embedding;
    }
    else if (!request.modelId.empty())
    {
        try
        {
            const auto numericId = std::stoll(request.modelId);

            if (numericId <= 0)
            {
                callback({}, "Invalid model ID for similarity search.");
                return;
            }

            body["model_id"] = numericId;
        }
        catch (...)
        {
            callback({}, "Invalid model ID for similarity search.");
            return;
        }
    }
    else
    {
        callback({}, "Provide an audio snippet or A2 model to search.");
        return;
    }

    if (request.limit > 0)
    {
        body["limit"] = std::clamp(request.limit, 1, 25);
    }

    if (request.minTrendingScore >= 0.0)
    {
        body["min_trending_score"] = request.minTrendingScore;
    }

    if (!request.gear.empty())
    {
        body["gear"] = request.gear;
    }

    if (request.verified)
    {
        body["verified"] = true;
    }

    Tone3000HybridPost(
        tone3000::OfficialUrl(tone3000::SimilarModelsPath()), body.dump(),
        [callback = std::move(callback)](const HttpResult& result) {
            if (result.status == 404)
            {
                callback({}, "This model does not have a Tone2Vec embedding yet (only indexed A2 NAM captures are "
                             "supported).");
                return;
            }

            if (result.status == 429)
            {
                callback({}, "Too many similarity searches right now — please wait a minute and try again.");
                return;
            }

            if (result.status < 200 || result.status >= 300)
            {
                const std::string fallback =
                    result.status == 0 ? (result.error.empty() ? "Could not reach Tone3000." : result.error)
                                       : "Similar model search failed (" + std::to_string(result.status) + ")";
                callback({}, ExtractErrorDetail(result.body, fallback));
                return;
            }

            const auto json = nlohmann::json::parse(result.body, nullptr, false);
            callback(tone3000::ParseSimilarModels(json), {});
        });
}
} // namespace guitarfx::uiclient
