/**
 * RemoteContentServiceCommunity.cpp - Previewing and installing shared tones and packs: the
 * downloads, handed to the controller as archives.
 */

#include "controller/RemoteContentService.h"

#include "controller/internal/RemoteContentSupport.h"
#include "i18n/Strings.h"
#include "util/Base64.h"

#include <miniz.h>

#include <atomic>
#include <cstdint>
#include <memory>
#include <string>
#include <utility>
#include <vector>

namespace guitarfx
{
using namespace controller_detail;

namespace
{
bool IsZipBytes(const std::string& bytes)
{
    return bytes.size() >= 4 && static_cast<unsigned char>(bytes[0]) == 0x50 &&
           static_cast<unsigned char>(bytes[1]) == 0x4B && static_cast<unsigned char>(bytes[2]) == 0x03 &&
           static_cast<unsigned char>(bytes[3]) == 0x04;
}

/// Wraps a bare preset JSON payload into a valid `.soundshed.preset` ZIP containing `preset.json`.
std::vector<std::uint8_t> EnsureArchiveZipBytes(const std::string& rawBody)
{
    if (IsZipBytes(rawBody))
    {
        return std::vector<std::uint8_t>(rawBody.begin(), rawBody.end());
    }

    // Wrap bare preset JSON as { formatVersion: 1, preset, resources: [], blends: [] }
    std::string presetJsonText;
    try
    {
        auto parsed = nlohmann::json::parse(rawBody);

        if (parsed.is_object() && (parsed.contains("preset") || parsed.contains("presets")))
        {
            presetJsonText = parsed.dump();
        }
        else
        {
            nlohmann::json envelope = {
                {"formatVersion", 1},
                {"preset", std::move(parsed)},
                {"resources", nlohmann::json::array()},
                {"blends", nlohmann::json::array()},
            };
            presetJsonText = envelope.dump();
        }
    }
    catch (...)
    {
        return {};
    }

    mz_zip_archive zip{};

    if (!mz_zip_writer_init_heap(&zip, 0, presetJsonText.size() + 256))
    {
        return {};
    }

    const mz_bool added = mz_zip_writer_add_mem(&zip, "preset.json", presetJsonText.data(), presetJsonText.size(),
                                                MZ_DEFAULT_COMPRESSION);
    void* buf = nullptr;
    std::size_t size = 0;
    const mz_bool finalized = added && mz_zip_writer_finalize_heap_archive(&zip, &buf, &size);
    mz_zip_writer_end(&zip);

    std::vector<std::uint8_t> out;

    if (finalized && buf != nullptr && size > 0)
    {
        const auto* ptr = static_cast<const std::uint8_t*>(buf);
        out.assign(ptr, ptr + size);
    }

    if (buf != nullptr)
    {
        mz_free(buf);
    }

    return out;
}
} // namespace

void RemoteContentService::HandlePreviewCommunityItem(const nlohmann::json& msg)
{
    const std::string itemId = Trim(msg.contains("itemId") ? msg.value("itemId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", itemId);
    const std::string reqId = msg.value("requestId", "tone-preview-" + std::to_string(mNextReqId.fetch_add(1)));

    if (itemId.empty())
    {
        return;
    }

    // One still loading would otherwise play over this one when its models arrive.
    if (mPreviewCancel)
    {
        mPreviewCancel->Cancel();
    }

    mPreviewCancel = std::make_shared<net::CancelToken>();
    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, cancel = mPreviewCancel, itemId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        net::HttpRequest req;
        req.method = "GET";
        req.url = std::string(kDefaultApiBaseUrl) + "/items/" + itemId + "/download";
        req.timeoutMs = 20000;

        if (!sessionId.empty())
        {
            req.headers.emplace_back("x-session-id", sessionId);
        }

        auto res = mWorkers->Perform(req);

        if (res.status == 401 && !sessionId.empty())
        {
            req.headers.clear();
            res = mWorkers->Perform(req);
        }

        if (!alive->load(std::memory_order_acquire) || res.cancelled)
        {
            return;
        }

        MaybeRotateSession(res.Header("x-session-id"));

        auto failOnMain = [this, alive, reqId, itemId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivePreviewFailed"},  {"requestId", reqId}, {"itemId", itemId},
                    {"message", Tr("common.previewFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        if (res.status < 200 || res.status >= 300)
        {
            failOnMain(res.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", res.status}})) : res.error);
            return;
        }

        const auto zipBytes = EnsureArchiveZipBytes(res.body);

        if (zipBytes.empty())
        {
            failOnMain(Tr("engine.downloadedItemWasNotA"));
            return;
        }

        nlohmann::json archivePayload = {
            {"type", "previewPresetArchive"},
            {"requestId", reqId},
            {"itemId", itemId},
            {"presetId", "preview-" + itemId},
            {"title", title},
            {"data", util::EncodeBase64(zipBytes)},
            {"fetchedResources", nlohmann::json::array()},
        };

        if (mCallbacks.runOnMainThread && mCallbacks.previewPresetArchive)
        {
            mCallbacks.runOnMainThread([this, alive, cancel,
                                        payload = std::make_shared<nlohmann::json>(std::move(archivePayload)),
                                        references = ReadRemoteReferences(zipBytes)]() {
                if (!alive->load(std::memory_order_acquire) || cancel->IsCancelled())
                {
                    return;
                }

                FetchMissingModels(references, cancel, [this, payload](std::vector<FetchedModel> models) {
                    for (auto& model : models)
                    {
                        (*payload)["fetchedResources"].push_back({{"resourceType", model.reference.value("type", "")},
                                                                  {"resourceId", model.reference.value("id", "")},
                                                                  {"name", model.reference.value("name", "")},
                                                                  {"data", std::move(model.base64)}});
                    }

                    mCallbacks.previewPresetArchive(*payload);
                });
            });
        }
    });
}

void RemoteContentService::InstallWithModels(nlohmann::json installPayload, nlohmann::json references)
{
    if (!mCallbacks.runOnMainThread || !mCallbacks.installPresetArchives)
    {
        return;
    }

    mCallbacks.runOnMainThread([this, alive = mAlive,
                                payload = std::make_shared<nlohmann::json>(std::move(installPayload)),
                                references = std::move(references)]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        FetchMissingModels(references, {}, [this, payload](std::vector<FetchedModel> models) {
            for (const auto& model : models)
            {
                if (mCallbacks.importRemoteResource)
                {
                    mCallbacks.importRemoteResource(ModelImportPayload(model));
                    // So that uninstalling the tone takes them out again.
                    (*payload)["fetchedResources"].push_back(
                        {{"type", model.reference.value("type", "")}, {"id", model.reference.value("id", "")}});
                }
            }

            mCallbacks.installPresetArchives(*payload);
        });
    });
}

void RemoteContentService::HandleInstallCommunityItem(const nlohmann::json& msg)
{
    const std::string itemId = Trim(msg.contains("itemId") ? msg.value("itemId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", itemId);
    const std::string reqId = msg.value("requestId", "tone-install-" + std::to_string(mNextReqId.fetch_add(1)));

    if (itemId.empty())
    {
        return;
    }

    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, itemId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        const std::string entryId = "tone-sharing-api:item:" + itemId;
        net::HttpRequest req;
        req.method = "GET";
        req.url = std::string(kDefaultApiBaseUrl) + "/items/" + itemId + "/download";
        req.timeoutMs = 20000;

        if (!sessionId.empty())
        {
            req.headers.emplace_back("x-session-id", sessionId);
        }

        auto res = mWorkers->Perform(req);

        if (res.status == 401 && !sessionId.empty())
        {
            req.headers.clear();
            res = mWorkers->Perform(req);
        }

        if (!alive->load(std::memory_order_acquire) || res.cancelled)
        {
            return;
        }

        MaybeRotateSession(res.Header("x-session-id"));

        auto failOnMain = [this, alive, reqId, entryId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivesInstallFailed"},      {"requestId", reqId}, {"entryId", entryId},
                    {"message", Tr("toneSharing.installFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        if (res.status < 200 || res.status >= 300)
        {
            failOnMain(res.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", res.status}})) : res.error);
            return;
        }

        const auto zipBytes = EnsureArchiveZipBytes(res.body);

        if (zipBytes.empty())
        {
            failOnMain(Tr("engine.downloadedItemWasNotA"));
            return;
        }

        auto references = ReadRemoteReferences(zipBytes);
        nlohmann::json installPayload = {
            {"type", "installPresetArchives"},
            {"requestId", reqId},
            {"entry",
             {
                 {"id", entryId},
                 {"title", title},
                 {"source", "toneSharingApi"},
             }},
            {"archives", nlohmann::json::array({
                             {{"title", title}, {"data", util::EncodeBase64(zipBytes)}, {"itemId", itemId}},
                         })},
            {"allowMissingRemote", true},
            {"fetchedResources", nlohmann::json::array()},
        };

        InstallWithModels(std::move(installPayload), std::move(references));
    });
}

void RemoteContentService::HandleInstallCommunityPack(const nlohmann::json& msg)
{
    const std::string packId = Trim(msg.contains("packId") ? msg.value("packId", "") : msg.value("id", ""));
    const std::string title = msg.value("title", packId);
    const std::string reqId = msg.value("requestId", "tone-pack-install-" + std::to_string(mNextReqId.fetch_add(1)));

    if (packId.empty())
    {
        return;
    }

    const std::string sessionId = ReadStringSetting(kToneSharingSessionKey);
    EnsureWorkers();
    auto alive = mAlive;
    mWorkers->Run([this, alive, packId, title, reqId, sessionId]() {
        if (!alive->load(std::memory_order_acquire))
        {
            return;
        }

        const std::string entryId = "tone-sharing-api:" + packId;
        auto doGet = [&](const std::string& url) {
            net::HttpRequest req;
            req.method = "GET";
            req.url = url;
            req.timeoutMs = 25000;

            if (!sessionId.empty())
            {
                req.headers.emplace_back("x-session-id", sessionId);
            }

            auto res = mWorkers->Perform(req);

            if (res.status == 401 && !sessionId.empty())
            {
                req.headers.clear();
                res = mWorkers->Perform(req);
            }

            MaybeRotateSession(res.Header("x-session-id"));
            return res;
        };

        auto failOnMain = [this, alive, reqId, entryId](const std::string& detail) {
            if (!mCallbacks.runOnMainThread || !mCallbacks.sendToUI)
            {
                return;
            }

            const std::string dumped =
                nlohmann::json{
                    {"type", "presetArchivesInstallFailed"},     {"requestId", reqId}, {"entryId", entryId},
                    {"message", Tr("engine.packInstallFailed")}, {"detail", detail},
                }
                    .dump();
            mCallbacks.runOnMainThread([this, alive, dumped]() {
                if (alive->load(std::memory_order_acquire))
                {
                    mCallbacks.sendToUI(dumped);
                }
            });
        };

        nlohmann::json archives = nlohmann::json::array();
        nlohmann::json references = nlohmann::json::array();
        nlohmann::json missingItems = nlohmann::json::array(); // titles of those that did not arrive
        const auto addReferences = [&references](const std::vector<std::uint8_t>& archive) {
            for (auto& reference : ReadRemoteReferences(archive))
            {
                references.push_back(std::move(reference));
            }
        };
        const auto packRes = doGet(std::string(kDefaultApiBaseUrl) + "/packs/" + packId + "/download");

        if (!alive->load(std::memory_order_acquire) || packRes.cancelled)
        {
            return;
        }

        if (packRes.status >= 200 && packRes.status < 300)
        {
            const auto zipBytes = EnsureArchiveZipBytes(packRes.body);

            if (!zipBytes.empty())
            {
                archives.push_back({{"title", title}, {"data", util::EncodeBase64(zipBytes)}});
                addReferences(zipBytes);
            }
        }
        else if (packRes.status == 409)
        {
            // Pack has no single combined archive — fetch pack manifest and download each item in sort order.
            const auto metaRes = doGet(std::string(kDefaultApiBaseUrl) + "/packs/" + packId);

            if (!alive->load(std::memory_order_acquire) || metaRes.cancelled)
            {
                return;
            }

            if (metaRes.status < 200 || metaRes.status >= 300)
            {
                failOnMain(Tr("engine.failedToLoadPackDetails", {{"status", metaRes.status}}));
                return;
            }

            try
            {
                const auto parsed = nlohmann::json::parse(metaRes.body);
                const auto& data = parsed.contains("data") ? parsed["data"] : parsed;
                struct ItemRef
                {
                    std::string id;
                    std::string title;
                    int order = 0;
                };
                std::vector<ItemRef> items;

                if (data.contains("items") && data["items"].is_array())
                {
                    for (const auto& it : data["items"])
                    {
                        const std::string iid = it.value("itemId", it.value("id", ""));

                        if (!iid.empty())
                        {
                            items.push_back({iid, it.value("title", iid), it.value("sortOrder", 0)});
                        }
                    }
                }

                std::sort(items.begin(), items.end(),
                          [](const ItemRef& a, const ItemRef& b) { return a.order < b.order; });

                for (const auto& it : items)
                {
                    if (!alive->load(std::memory_order_acquire))
                    {
                        return;
                    }

                    const auto itemRes = doGet(std::string(kDefaultApiBaseUrl) + "/items/" + it.id + "/download");
                    const bool arrived = itemRes.status >= 200 && itemRes.status < 300;
                    const auto zb = arrived ? EnsureArchiveZipBytes(itemRes.body) : std::vector<std::uint8_t>{};

                    if (zb.empty())
                    {
                        missingItems.push_back(it.title);
                        continue;
                    }

                    archives.push_back({{"title", it.title}, {"data", util::EncodeBase64(zb)}, {"itemId", it.id}});
                    addReferences(zb);
                }
            }
            catch (...)
            {
                failOnMain(Tr("engine.invalidPackMetadataResponse"));
                return;
            }
        }
        else
        {
            failOnMain(packRes.error.empty() ? (Tr("engine.downloadFailedHttp", {{"status", packRes.status}}))
                                             : packRes.error);
            return;
        }

        if (archives.empty())
        {
            failOnMain(Tr("engine.noDownloadablePresetsFoundIn"));
            return;
        }

        nlohmann::json installPayload = {
            {"type", "installPresetArchives"},
            {"requestId", reqId},
            {"entry",
             {
                 {"id", entryId},
                 {"title", title},
                 {"source", "toneSharingApi"},
                 {"packId", packId},
             }},
            {"folder", title},
            {"archives", std::move(archives)},
            {"missingItems", std::move(missingItems)},
            {"allowMissingRemote", true},
            {"fetchedResources", nlohmann::json::array()},
        };

        InstallWithModels(std::move(installPayload), std::move(references));
    });
}
} // namespace guitarfx
