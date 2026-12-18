// ToneServicePublish.cpp - Publishing presets and authoring packs on Soundshed's tone sharing
// service (core/ui/ts/toneSharingPanel/ itemUpload.ts, consent.ts, publish.ts, packEditor.ts).

#include "i18n/Strings.h"
#include "uiclient/ToneService.h"

#include <chrono>
#include <ctime>
#include <iomanip>
#include <sstream>

namespace guitarfx::uiclient
{
namespace
{
constexpr int kUploadTimeoutMs = 60000;

std::string NowIsoUtc()
{
    const auto now = std::chrono::system_clock::now();
    const auto tt = std::chrono::system_clock::to_time_t(now);
    std::tm utc{};
#ifdef _WIN32
    gmtime_s(&utc, &tt);
#else
    gmtime_r(&tt, &utc);
#endif
    std::ostringstream oss;
    oss << std::put_time(&utc, "%Y-%m-%dT%H:%M:%SZ");
    return oss.str();
}

ToneService::ConsentStatus ParseConsent(const nlohmann::json& data)
{
    ToneService::ConsentStatus out;

    if (!data.is_object())
    {
        return out;
    }

    if (const auto it = data.find("accepted"); it != data.end() && it->is_boolean())
    {
        out.accepted = it->get<bool>();
    }

    if (const auto it = data.find("version"); it != data.end() && it->is_number())
    {
        out.version = it->get<int>();
    }

    if (const auto it = data.find("acceptedAt"); it != data.end() && it->is_string())
    {
        out.acceptedAt = it->get<std::string>();
    }

    return out;
}

bool IsLiveModeration(const nlohmann::json& data)
{
    if (!data.is_object())
    {
        return true;
    }

    const auto it = data.find("moderationStatus");

    if (it == data.end() || !it->is_string() || it->get<std::string>().empty())
    {
        return true;
    }

    return it->get<std::string>() == "approved";
}
} // namespace

void ToneService::PutBinary(const std::string& path, const std::string& mimeType, const std::string& bytes,
                            Callback callback)
{
    const auto session = SessionId();
    const std::string url = tones::ResolveUrl(path);
    const std::string contentType = mimeType.empty() ? std::string("application/octet-stream") : mimeType;
    auto alive = mAlive;
    auto* workers = mWorkers.get();
    auto post = mHost.post;

    mWorkers->Run([alive, workers, post, url, contentType, bytes, session, cb = std::move(callback)] {
        net::HttpRequest request;
        request.method = "PUT";
        request.url = url;
        request.timeoutMs = kUploadTimeoutMs;
        request.body = bytes;
        request.headers.emplace_back("Accept", "application/json");
        request.headers.emplace_back("Content-Type", contentType);

        if (!session.empty())
        {
            request.headers.emplace_back("x-session-id", session);
        }

        const auto response = workers->Perform(request);

        if (response.cancelled || !alive->load())
        {
            return;
        }

        auto parsed = tones::ParseResponse(response.status, response.body, response.Header("x-session-id"));

        if (!response.error.empty() && parsed.status == 0)
        {
            parsed.error = response.error;
        }

        post([alive, parsed = std::move(parsed), cb] {
            if (alive->load() && cb)
            {
                cb(parsed);
            }
        });
    });
}

void ToneService::UploadAsset(const std::string& kind, const std::string& mimeType, const std::string& bytes,
                              std::function<void(const std::string& assetId, const std::string& error)> callback)
{
    const std::string resolvedMime = mimeType.empty() ? std::string("application/octet-stream") : mimeType;
    const nlohmann::json initBody = {
        {"kind", kind},
        {"mimeType", resolvedMime},
        {"byteSize", bytes.size()},
    };

    Post(tones::kUploadsInitPath, initBody,
         [this, resolvedMime, bytes, cb = std::move(callback)](const Response& initResp) {
             if (!initResp.ok)
             {
                 cb({}, initResp.error.empty() ? Tr("toneSharing.uploadInitFailed") : initResp.error);
                 return;
             }

             const std::string uploadId = initResp.data.is_object() && initResp.data.contains("uploadId") &&
                                                  initResp.data["uploadId"].is_string()
                                              ? initResp.data["uploadId"].get<std::string>()
                                              : std::string{};

             if (uploadId.empty())
             {
                 cb({}, Tr("toneSharing.uploadInitReturnedNoUploadid"));
                 return;
             }

             PutBinary(tones::UploadPath(uploadId), resolvedMime, bytes, [this, uploadId, cb](const Response& putResp) {
                 if (!putResp.ok)
                 {
                     cb({}, putResp.error.empty() ? Tr("toneSharing.uploadFailed2") : putResp.error);
                     return;
                 }

                 Post(tones::kUploadsCompletePath, nlohmann::json{{"uploadId", uploadId}},
                      [cb](const Response& completeResp) {
                          if (!completeResp.ok)
                          {
                              cb({}, completeResp.error.empty() ? Tr("toneSharing.uploadCompleteFailed")
                                                                : completeResp.error);
                              return;
                          }

                          const std::string assetId = completeResp.data.is_object() &&
                                                              completeResp.data.contains("assetId") &&
                                                              completeResp.data["assetId"].is_string()
                                                          ? completeResp.data["assetId"].get<std::string>()
                                                          : std::string{};

                          if (assetId.empty())
                          {
                              cb({}, Tr("toneSharing.uploadCompleteReturnedNoAssetid"));
                              return;
                          }

                          cb(assetId, {});
                      });
             });
         });
}

void ToneService::CheckPublishConsent(
    std::function<void(const std::optional<ConsentStatus>& status, const std::string& error)> callback)
{
    if (!HasSession())
    {
        callback(std::nullopt, Tr("toneSharing.signInFirst"));
        return;
    }

    Get(tones::kConsentStatusPath, [this, cb = std::move(callback)](const Response& r) {
        if (!r.ok)
        {
            cb(std::nullopt, r.error.empty() ? Tr("toneSharing.couldNotCheckPublishingTerms") : r.error);
            return;
        }

        const auto status = ParseConsent(r.data);

        if (status.accepted)
        {
            const auto local = tones::ReadLocalPublishConsent(mClient.State().appSettings);
            const std::string userId = mAccount ? mAccount->id : std::string{};
            const bool localValid = local && local->version >= status.version &&
                                    (local->userId.empty() || userId.empty() || local->userId == userId);

            if (!localValid)
            {
                mCommands.SetSetting(
                    tones::kPublishConsentSettingKey,
                    nlohmann::json{{"version", status.version},
                                   {"acceptedAt", status.acceptedAt.empty() ? NowIsoUtc() : status.acceptedAt},
                                   {"userId", userId}});
            }
        }

        cb(status, {});
    });
}

void ToneService::AcceptPublishConsent(
    std::function<void(const std::optional<ConsentStatus>& status, const std::string& error)> callback)
{
    if (!HasSession())
    {
        callback(std::nullopt, Tr("toneSharing.signInFirst"));
        return;
    }

    Post(tones::kConsentAcceptPath, nlohmann::json{{"version", tones::kPublishConsentVersion}},
         [this, cb = std::move(callback)](const Response& r) {
             if (!r.ok)
             {
                 cb(std::nullopt, r.error.empty() ? Tr("toneSharing.couldNotRecordPublishingConsent") : r.error);
                 return;
             }

             const auto status = ParseConsent(r.data);
             const std::string userId = mAccount ? mAccount->id : std::string{};
             mCommands.SetSetting(
                 tones::kPublishConsentSettingKey,
                 nlohmann::json{{"version", status.version > 0 ? status.version : tones::kPublishConsentVersion},
                                {"acceptedAt", status.acceptedAt.empty() ? NowIsoUtc() : status.acceptedAt},
                                {"userId", userId}});
             cb(status, {});
         });
}

void ToneService::CreatePresetItem(
    const std::string& presetId, const PresetPublishMeta& meta,
    std::function<void(const std::optional<tones::Tone>& item, bool updatedExisting, const std::string& error)>
        callback)
{
    mClient.RequestToneSharingPresetArchives(
        presetId, [this, presetId, meta, cb = std::move(callback)](std::string publicZip, std::string privateZip,
                                                                   std::string archiveErr) {
            if (!archiveErr.empty())
            {
                cb(std::nullopt, false, archiveErr);
                return;
            }

            UploadAsset("item_payload", "application/zip", publicZip,
                        [this, presetId, meta, privateZip = std::move(privateZip), cb](const std::string& payloadId,
                                                                                       const std::string& pubErr) {
                            if (!pubErr.empty())
                            {
                                cb(std::nullopt, false, pubErr);
                                return;
                            }

                            UploadAsset("item_payload", "application/zip", privateZip,
                                        [this, presetId, meta, payloadId, cb](const std::string& privateId,
                                                                              const std::string& privErr) {
                                            if (!privErr.empty())
                                            {
                                                cb(std::nullopt, false, privErr);
                                                return;
                                            }

                                            nlohmann::json body = {{"type", "preset"},
                                                                   {"title", meta.title},
                                                                   {"description", meta.description},
                                                                   {"payloadAssetId", payloadId},
                                                                   {"privatePayloadAssetId", privateId},
                                                                   {"sourcePresetId", presetId}};

                                            if (!meta.tags.empty())
                                            {
                                                body["tags"] = meta.tags;
                                            }

                                            Post(tones::kItemsPath, body, [cb](const Response& r) {
                                                if (!r.ok)
                                                {
                                                    cb(std::nullopt, false,
                                                       r.error.empty() ? Tr("toneSharing.failedToCreatePresetItem")
                                                                       : r.error);
                                                    return;
                                                }

                                                const auto item = tones::ParseItem(r.data);
                                                const bool updated = r.data.is_object() && r.data.contains("updated") &&
                                                                     r.data["updated"].is_boolean() &&
                                                                     r.data["updated"].get<bool>();

                                                if (!item)
                                                {
                                                    cb(std::nullopt, false, Tr("toneSharing.serverReturnedNoItem"));
                                                    return;
                                                }

                                                cb(item, updated, {});
                                            });
                                        });
                        });
        });
}

void ToneService::UpdatePresetItem(
    const std::string& itemId, const std::string& presetId, const PresetPublishMeta& meta,
    std::function<void(const std::optional<tones::Tone>& item, const std::string& error)> callback)
{
    mClient.RequestToneSharingPresetArchives(
        presetId, [this, itemId, presetId, meta,
                   cb = std::move(callback)](std::string publicZip, std::string privateZip, std::string archiveErr) {
            if (!archiveErr.empty())
            {
                cb(std::nullopt, archiveErr);
                return;
            }

            UploadAsset("item_payload", "application/zip", publicZip,
                        [this, itemId, presetId, meta, privateZip = std::move(privateZip),
                         cb](const std::string& payloadId, const std::string& pubErr) {
                            if (!pubErr.empty())
                            {
                                cb(std::nullopt, pubErr);
                                return;
                            }

                            UploadAsset("item_payload", "application/zip", privateZip,
                                        [this, itemId, presetId, meta, payloadId, cb](const std::string& privateId,
                                                                                      const std::string& privErr) {
                                            if (!privErr.empty())
                                            {
                                                cb(std::nullopt, privErr);
                                                return;
                                            }

                                            nlohmann::json body = {{"title", meta.title},
                                                                   {"description", meta.description},
                                                                   {"tags", meta.tags},
                                                                   {"payloadAssetId", payloadId},
                                                                   {"privatePayloadAssetId", privateId},
                                                                   {"sourcePresetId", presetId}};

                                            Patch(tones::ItemPath(itemId), body, [cb](const Response& r) {
                                                if (!r.ok)
                                                {
                                                    cb(std::nullopt, r.error.empty()
                                                                         ? Tr("toneSharing.failedToUpdatePresetItem")
                                                                         : r.error);
                                                    return;
                                                }

                                                const auto item = tones::ParseItem(r.data);

                                                if (!item)
                                                {
                                                    cb(std::nullopt, Tr("toneSharing.serverReturnedNoItem"));
                                                    return;
                                                }

                                                cb(item, {});
                                            });
                                        });
                        });
        });
}

void ToneService::PublishItem(const std::string& itemId,
                              std::function<void(bool ok, bool live, const std::string& error)> cb)
{
    Post(tones::ItemPublishPath(itemId), nlohmann::json::object(), [cb = std::move(cb)](const Response& r) {
        if (!r.ok)
        {
            cb(false, false, r.error.empty() ? Tr("toneSharing.publishFailed2") : r.error);
            return;
        }

        cb(true, IsLiveModeration(r.data), {});
    });
}

void ToneService::AddItemToExistingPack(const std::string& packId, const std::string& itemId,
                                        std::function<void(bool ok, const std::string& error)> callback)
{
    Get(tones::PackPath(packId), [this, packId, itemId, cb = std::move(callback)](const Response& r) {
        if (!r.ok)
        {
            cb(false, r.error.empty() ? Tr("toneSharing.couldNotLoadPack") : r.error);
            return;
        }

        const auto detail = tones::ParsePackDetail(r.data);

        if (!detail)
        {
            cb(false, Tr("toneSharing.invalidPackResponse"));
            return;
        }

        std::vector<std::string> ids;
        bool present = false;

        for (const auto& entry : detail->items)
        {
            ids.push_back(entry.itemId);

            if (entry.itemId == itemId)
            {
                present = true;
            }
        }

        if (!present)
        {
            ids.push_back(itemId);
        }

        Post(tones::PackItemsPath(packId), nlohmann::json{{"itemIds", ids}}, [cb](const Response& setResp) {
            if (!setResp.ok)
            {
                cb(false, setResp.error.empty() ? Tr("toneSharing.failedToUpdatePackItems") : setResp.error);
                return;
            }

            cb(true, {});
        });
    });
}

void ToneService::SavePack(const PackSaveRequest& request, std::function<void(const PackSaveResult& result)> callback)
{
    auto sharedCb = std::make_shared<std::function<void(const PackSaveResult& result)>>(std::move(callback));
    auto cb = [sharedCb](const PackSaveResult& result) {
        if (*sharedCb)
        {
            (*sharedCb)(result);
        }
    };

    auto afterThumbnail = [this, request, cb](const std::string& thumbnailAssetId) {
        auto afterPackRecord = [this, request, cb](const std::string& packId) {
            Post(tones::PackItemsPath(packId), nlohmann::json{{"itemIds", request.itemIds}},
                 [this, request, packId, cb](const Response& itemsResp) {
                     if (!itemsResp.ok)
                     {
                         cb({false,
                             packId,
                             false,
                             {},
                             itemsResp.error.empty() ? Tr("toneSharing.failedToSetPackItems") : itemsResp.error});
                         return;
                     }

                     if (!request.publish)
                     {
                         cb({true, packId, false, {}, {}});
                         return;
                     }

                     // Publish any draft items included in the pack before publishing the pack itself.
                     auto drafts = std::make_shared<std::vector<std::string>>(request.draftItemIds);
                     auto idx = std::make_shared<std::size_t>(0);
                     auto step = std::make_shared<std::function<void()>>();
                     *step = [this, packId, drafts, idx, step, cb]() {
                         if (*idx < drafts->size())
                         {
                             const std::string draftId = (*drafts)[(*idx)++];
                             PublishItem(draftId, [step, cb, packId](bool ok, bool, const std::string& err) {
                                 if (!ok)
                                 {
                                     *step = nullptr;
                                     cb({false, packId, false, {}, err});
                                     return;
                                 }

                                 (*step)();
                             });
                             return;
                         }

                         auto* self = this;
                         auto id = packId;
                         auto done = cb;
                         *step = nullptr;
                         self->Post(tones::PackPublishPath(id), nlohmann::json::object(),
                                    [id, done](const Response& pubResp) {
                                        if (!pubResp.ok)
                                        {
                                            done({false,
                                                  id,
                                                  false,
                                                  {},
                                                  pubResp.error.empty() ? Tr("toneSharing.failedToPublishPack")
                                                                        : pubResp.error});
                                            return;
                                        }

                                        done({true, id, IsLiveModeration(pubResp.data), {}, {}});
                                    });
                     };
                     (*step)();
                 });
        };

        if (!request.editingPackId.empty())
        {
            nlohmann::json body = {{"title", request.title}, {"description", request.description}};

            if (!thumbnailAssetId.empty())
            {
                body["thumbnailAssetId"] = thumbnailAssetId;
            }

            Patch(tones::PackPath(request.editingPackId), body,
                  [afterPackRecord, packId = request.editingPackId, cb](const Response& r) {
                      if (!r.ok)
                      {
                          cb({false,
                              packId,
                              false,
                              {},
                              r.error.empty() ? Tr("toneSharing.failedToUpdatePack") : r.error});
                          return;
                      }

                      afterPackRecord(packId);
                  });
        }
        else
        {
            nlohmann::json body = {{"title", request.title}, {"description", request.description}};

            if (!thumbnailAssetId.empty())
            {
                body["thumbnailAssetId"] = thumbnailAssetId;
            }

            Post(tones::kPacksPath, body, [afterPackRecord, cb](const Response& r) {
                if (!r.ok)
                {
                    std::string conflictId;

                    if (r.data.is_object() && r.data.contains("packId") && r.data["packId"].is_string())
                    {
                        conflictId = r.data["packId"].get<std::string>();
                    }

                    cb({false,
                        {},
                        false,
                        conflictId,
                        r.error.empty() ? Tr("toneSharing.failedToCreatePack") : r.error});
                    return;
                }

                std::string packId;

                if (r.data.is_object() && r.data.contains("pack") && r.data["pack"].is_object() &&
                    r.data["pack"].contains("id") && r.data["pack"]["id"].is_string())
                {
                    packId = r.data["pack"]["id"].get<std::string>();
                }

                if (packId.empty())
                {
                    cb({false, {}, false, {}, Tr("toneSharing.serverReturnedNoPackId")});
                    return;
                }

                afterPackRecord(packId);
            });
        }
    };

    if (!request.thumbnailBytes.empty())
    {
        UploadAsset("thumbnail", request.thumbnailMimeType, request.thumbnailBytes,
                    [afterThumbnail, cb](const std::string& assetId, const std::string& err) {
                        if (!err.empty())
                        {
                            cb({false, {}, false, {}, err});
                            return;
                        }

                        afterThumbnail(assetId);
                    });
    }
    else
    {
        afterThumbnail({});
    }
}
} // namespace guitarfx::uiclient
