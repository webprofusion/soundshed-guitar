/**
 * RemoteContentServiceModels.cpp - The models and IRs a shared tone names rather than carries,
 * fetched for a preview or an install.
 *
 * Tone3000's terms keep its files out of shared archives, so most community tones carry none at
 * all: each names its models by their Tone3000 tone and model ids. They are found in Tone3000's
 * own listing, and failing that by content hash. A URL the archive carries is never followed, so
 * a shared archive cannot choose where a request, or the player's Tone3000 token, goes.
 */

#include "controller/RemoteContentService.h"

#include "controller/internal/PresetArchiveSupport.h"
#include "controller/internal/RemoteContentSupport.h"
#include "controller/internal/RemoteResourceRefs.h"
#include "models/ContentHash.h"
#include "net/Tone3000OAuth.h"
#include "util/Base64.h"
#include "util/PathSanitizer.h"

#include <algorithm>
#include <array>
#include <iterator>
#include <map>
#include <mutex>
#include <optional>
#include <span>
#include <string_view>
#include <unordered_set>
#include <utility>

namespace guitarfx
{
using namespace controller_detail;

namespace
{
constexpr const char* kTone3000 = "tone3000";
constexpr int kListingPageSize = 100;
constexpr int kMaxListingPages = 50;

/// A string or a number (Tone3000 sends its ids as numbers) as text, else "".
std::string TextOf(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);

    if (it == object.end())
    {
        return {};
    }

    return it->is_string() ? it->get<std::string>() : it->is_number_integer() ? it->dump() : std::string{};
}

std::string ProviderText(const nlohmann::json& reference, const char* key)
{
    const auto data = reference.find("providerData");
    return data != reference.end() && data->is_object() ? TextOf(*data, key) : std::string{};
}

std::string ModelIdOf(const nlohmann::json& reference)
{
    const auto modelId = ProviderText(reference, "modelId");
    return modelId.empty() ? TextOf(reference, "providerKey") : modelId;
}

/// Whether Tone3000 can be asked for it: a model or IR, by its tone and model or its content.
bool CanFetch(const nlohmann::json& reference)
{
    const auto type = TextOf(reference, "type");
    return (type == "nam" || type == "ir") && TextOf(reference, "provider") == kTone3000 &&
           ((!ProviderText(reference, "toneId").empty() && !ModelIdOf(reference).empty()) ||
            IsContentHash(TextOf(reference, "contentHash")));
}

struct ListingPage
{
    std::vector<nlohmann::json> models;
    int pageCount = 1;
};

/// One page of a models listing; nothing when it cannot be read.
ListingPage ReadListing(const net::HttpResponse& response)
{
    ListingPage page;
    const auto body = response.status == 200 ? nlohmann::json::parse(response.body, nullptr, false) : nlohmann::json();
    const auto data = body.is_object() ? body.find("data") : body.end();

    if (!body.is_object() || data == body.end() || !data->is_array())
    {
        return page;
    }

    std::copy_if(data->begin(), data->end(), std::back_inserter(page.models),
                 [](const nlohmann::json& model) { return model.is_object(); });

    if (const auto pages = body.find("total_pages"); pages != body.end() && pages->is_number_integer())
    {
        page.pageCount = pages->get<int>();
    }

    return page;
}

/// A download's model or IR: the file itself, or the first one in a zip.
std::vector<std::uint8_t> ModelFile(const std::string& body, const std::string& type)
{
    std::vector<std::uint8_t> bytes(body.begin(), body.end());

    if (bytes.size() < 4 || bytes[0] != 'P' || bytes[1] != 'K')
    {
        return bytes;
    }

    static constexpr std::array<std::string_view, 2> kNam{".nam", ".json"};
    static constexpr std::array<std::string_view, 2> kIr{".wav", ".ir"};
    auto entry = ExtractFirstZipEntryWithExtension(bytes, type == "ir" ? std::span<const std::string_view>(kIr) : kNam);
    return entry ? std::move(entry->bytes) : std::vector<std::uint8_t>{};
}
} // namespace

struct RemoteContentService::ModelFetch
{
    std::mutex mutex;
    std::vector<FetchedModel> models;
    std::size_t remaining = 0;
};

nlohmann::json RemoteContentService::ReadRemoteReferences(const std::vector<std::uint8_t>& archive)
{
    const auto root = ReadPresetArchiveJson(std::string(archive.begin(), archive.end()));
    return root && root->is_object() ? ReadArchiveRemoteResources(*root) : nlohmann::json::array();
}

nlohmann::json RemoteContentService::ModelImportPayload(const FetchedModel& model)
{
    const auto& reference = model.reference;
    const auto type = TextOf(reference, "type");
    const auto id = TextOf(reference, "id");
    const auto name = TextOf(reference, "name").empty() ? id : TextOf(reference, "name");
    nlohmann::json metadata = {{"provider", kTone3000},
                               {"providerKey", TextOf(reference, "providerKey").empty()
                                                   ? ModelIdOf(reference)
                                                   : TextOf(reference, "providerKey")},
                               {"toneId", ProviderText(reference, "toneId")},
                               {"modelId", ModelIdOf(reference)}};

    for (const char* key : {"creatorName", "creatorUrl", "licence", "sourceUrl", "captureScope"})
    {
        if (const auto value = TextOf(reference, key); !value.empty())
        {
            metadata[key] = value;
        }
    }

    return {{"provider", kTone3000},
            {"resourceType", type},
            {"resourceId", id},
            {"name", name},
            {"category", TextOf(reference, "category")},
            {"subfolder", "preset-imports"},
            {"fileName", util::SanitizeFilename(name) + (type == "ir" ? ".wav" : ".nam")},
            {"metadata", std::move(metadata)},
            {"data", model.base64}};
}

std::string RemoteContentService::FindModelUrl(const nlohmann::json& reference, const Tone3000Access& access)
{
    const auto toneId = ProviderText(reference, "toneId");
    const auto modelId = ModelIdOf(reference);

    if (toneId.empty() || modelId.empty())
    {
        return {};
    }

    // The default listing leaves out a tone's A2 models, which have one of their own.
    for (const char* architecture : {"", "&architecture=2"})
    {
        for (int page = 1, pages = 1; page <= std::min(pages, kMaxListingPages); ++page)
        {
            const auto listing = ReadListing(
                GetFromTone3000("/models?tone_id=" + net::UrlEncode(toneId) + "&page=" + std::to_string(page) +
                                    "&page_size=" + std::to_string(kListingPageSize) + architecture,
                                access));
            pages = listing.models.empty() ? 0 : listing.pageCount;

            for (const auto& model : listing.models)
            {
                if (TextOf(model, "id") == modelId)
                {
                    return TextOf(model, "model_url");
                }
            }
        }
    }

    return {};
}

std::vector<std::uint8_t> RemoteContentService::DownloadModel(const nlohmann::json& reference,
                                                              const Tone3000Access& access)
{
    const auto download = [&](const std::string& url) {
        const auto response = url.empty() ? net::HttpResponse{} : GetFromTone3000(url, access);
        return response.status == 200 ? ModelFile(response.body, TextOf(reference, "type"))
                                      : std::vector<std::uint8_t>{};
    };

    auto bytes = download(FindModelUrl(reference, access));
    const auto contentHash = TextOf(reference, "contentHash");

    if (!bytes.empty() || !IsContentHash(contentHash))
    {
        return bytes;
    }

    // Uploaded again under a new id, or its tone moved or made private: the same content is the
    // same model, wherever it is now.
    const auto listing = ReadListing(
        GetFromTone3000("/models/lookup?content_hash=" + net::UrlEncode(contentHash) + "&page=1&page_size=25", access));

    for (const auto& model : listing.models)
    {
        if (const auto url = TextOf(model, "model_url"); !url.empty())
        {
            return download(url);
        }
    }

    return {};
}

void RemoteContentService::FetchMissingModels(const nlohmann::json& references,
                                              std::shared_ptr<net::CancelToken> cancel, ModelsCallback done)
{
    // Those of one tone go together, one after another; the tones side by side.
    std::map<std::string, std::vector<nlohmann::json>> byTone;
    std::unordered_set<std::string> seen;

    for (const auto& reference : references)
    {
        if (reference.is_object() && CanFetch(reference) && seen.insert(TextOf(reference, "id")).second &&
            !(mCallbacks.hasRemoteResource && mCallbacks.hasRemoteResource(reference)))
        {
            byTone[ProviderText(reference, "toneId")].push_back(reference);
        }
    }

    if (byTone.empty())
    {
        done({});
        return;
    }

    EnsureWorkers();
    const auto access = ReadTone3000Access();
    auto fetch = std::make_shared<ModelFetch>();
    fetch->remaining = byTone.size();
    auto alive = mAlive;

    for (auto& [toneId, wanted] : byTone)
    {
        mWorkers->Run([this, alive, cancel, access, fetch, wanted = std::move(wanted), done]() {
            std::vector<FetchedModel> fetched;

            for (const auto& reference : wanted)
            {
                if (!alive->load(std::memory_order_acquire) || (cancel && cancel->IsCancelled()))
                {
                    return;
                }

                if (const auto bytes = DownloadModel(reference, access); !bytes.empty())
                {
                    fetched.push_back({reference, util::EncodeBase64(bytes)});
                }
            }

            std::vector<FetchedModel> all;

            {
                const std::lock_guard<std::mutex> lock(fetch->mutex);
                std::move(fetched.begin(), fetched.end(), std::back_inserter(fetch->models));

                if (--fetch->remaining > 0)
                {
                    return;
                }

                all = std::move(fetch->models);
            }

            if (!mCallbacks.runOnMainThread)
            {
                return;
            }

            mCallbacks.runOnMainThread([alive, cancel, done, all = std::move(all)]() mutable {
                if (alive->load(std::memory_order_acquire) && !(cancel && cancel->IsCancelled()))
                {
                    done(std::move(all));
                }
            });
        });
    }
}
} // namespace guitarfx
