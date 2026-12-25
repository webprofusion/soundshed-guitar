// ToneServicePreview.cpp - auditioning a shared preset before installing it, and the favourites and
// ratings of installed ones followed back to the service. The rest of ToneService is in
// ToneService.cpp.
//
// A preview is read and played by the engine ("previewPresetArchive"), which writes nothing: no
// preset, model, IR or blend reaches the library. What only a UI can do stays here: downloading
// the item, and fetching the Tone3000 models it names that the library lacks, as the web UI's
// preview does. Those are found by their tone and model ids in Tone3000's own listing; a URL the
// archive carries is never followed, so a shared archive cannot choose where a request goes.

#include "uiclient/ToneService.h"

#include "controller/internal/PresetArchiveSupport.h"
#include "controller/internal/RemoteResourceRefs.h"
#include "i18n/Strings.h"
#include "presets/PresetStorage.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <array>
#include <span>
#include <string_view>

namespace guitarfx::uiclient
{
namespace
{
std::string PreviewPresetId(const std::string& itemId)
{
    return tones::kPreviewPresetPrefix + itemId;
}

std::string TextOf(const nlohmann::json& entry, const char* key)
{
    const auto it = entry.find(key);
    return it != entry.end() && it->is_string() ? it->get<std::string>() : std::string{};
}

/// What an item's archive says of itself, from the archive or its preset.json.
std::optional<ToneService::ItemArchiveDetail> ReadItemDetail(const std::string& body)
{
    const auto root = controller_detail::ReadPresetArchiveJson(body);

    if (!root)
    {
        return std::nullopt;
    }

    const auto listOf = [&root](const char* key) {
        const auto it = root->find(key);
        return it != root->end() && it->is_array() ? *it : nlohmann::json::array();
    };
    const auto presets = listOf("presets");
    const nlohmann::json& presetJson = root->contains("preset") ? (*root)["preset"]
                                       : !presets.empty()       ? presets.front()
                                                                : *root;
    auto preset = presetJson.is_object() ? PresetStorage::DeserializeFromJson(presetJson.dump()) : std::nullopt;

    if (!preset)
    {
        return std::nullopt;
    }

    controller_detail::SanitizeImportedPreset(*preset);
    ToneService::ItemArchiveDetail detail;
    detail.preset = std::move(*preset);

    for (const auto& entry : listOf("resources"))
    {
        const auto id = entry.is_object() ? TextOf(entry, "id") : std::string{};

        if (id.empty())
        {
            continue;
        }

        detail.bundledResourceIds.insert(id);
        const auto name = TextOf(entry, "name");
        const auto label = name.empty() ? TextOf(entry, "fileName") : name;

        if (!label.empty())
        {
            detail.resourceNames[id] = label;
        }
    }

    for (const auto& entry : listOf("blends"))
    {
        const auto id = entry.is_object() ? TextOf(entry, "id") : std::string{};

        if (const auto name = id.empty() ? std::string{} : TextOf(entry, "name"); !name.empty())
        {
            detail.blendNames[id] = name;
        }
    }

    for (const auto& entry : controller_detail::ReadArchiveRemoteResources(*root))
    {
        const auto id = entry.is_object() ? TextOf(entry, "id") : std::string{};

        if (!id.empty())
        {
            const auto name = TextOf(entry, "name");
            detail.remoteResourceNames[id] = name.empty() ? id : name;
            detail.resourceNames.try_emplace(id, detail.remoteResourceNames[id]);
        }
    }

    return detail;
}

std::string Base64Of(const std::string& bytes)
{
    return util::EncodeBase64(std::vector<std::uint8_t>(bytes.begin(), bytes.end()));
}

/// A provider's download: the file itself, or a zip holding it (its first model or IR file).
std::optional<std::string> ModelFile(const std::string& bytes, const std::string& resourceType)
{
    if (bytes.size() <= 4 || bytes[0] != 'P' || bytes[1] != 'K')
    {
        return bytes;
    }

    static constexpr std::array<std::string_view, 2> kNam{".nam", ".json"};
    static constexpr std::array<std::string_view, 2> kIr{".wav", ".ir"};
    const std::vector<std::uint8_t> zip(bytes.begin(), bytes.end());
    auto entry = controller_detail::ExtractFirstZipEntryWithExtension(
        zip, resourceType == "ir" ? std::span<const std::string_view>(kIr) : std::span<const std::string_view>(kNam));

    if (!entry)
    {
        return std::nullopt;
    }

    return std::string(entry->bytes.begin(), entry->bytes.end());
}

/// What the preview gathers while its models download.
struct PreviewFetch
{
    std::string archive;
    nlohmann::json fetched = nlohmann::json::array(); // {resourceType, resourceId, name, data}
    std::vector<std::string> unavailable;
    std::size_t remaining = 0;
};
} // namespace

void ToneService::Preview(const tones::Tone& item, std::string sceneId, std::function<void(bool ok)> onReady)
{
    if (item.id.empty() || item.IsPack())
    {
        if (onReady)
        {
            onReady(false);
        }

        return;
    }

    // Only the first preview remembers what was playing: a second one goes back to the same,
    // and keeps the currently playing preview so a failed second preview restores it cleanly.
    const bool wasPlayingPreview =
        !mPreviewItemId.empty() && mClient.State().activePresetId == PreviewPresetId(mPreviewItemId);

    if (wasPlayingPreview)
    {
        mPrevPreviewItemId = mPreviewItemId;
        mPrevPreviewTitle = mPreviewTitle;
    }
    else if (mPreviewItemId.empty())
    {
        mPrevPreviewItemId.clear();
        mPrevPreviewTitle.clear();
        mPriorPresetId = mClient.State().activePresetId;
    }

    mPreviewStartingPresetId = mClient.State().activePresetId;
    mPreviewItemId = item.id;
    mPreviewTitle = item.title;
    mPreviewSceneId = std::move(sceneId);
    mPreviewOnReady = std::move(onReady);
    mPreviewLoading = true;
    const int generation = ++mPreviewGeneration;
    Changed();

    Request("GET", tones::ResolveUrl(tones::ItemDownloadPath(item.id)), {}, false,
            [this, generation, item](const HttpResult& result) {
                if (generation != mPreviewGeneration)
                {
                    return;
                }

                if (result.status != 200 || result.body.empty())
                {
                    PreviewFailed(generation, result.status == 0
                                                  ? result.error
                                                  : tones::ParseResponse(result.status, result.body).error);
                    return;
                }

                // Read here first only to find what to fetch; the engine reads it again to play it.
                std::string error;
                const std::vector<std::uint8_t> bytes(result.body.begin(), result.body.end());

                if (!controller_detail::ParseFactoryPresetArchive(util::PathFromUtf8("preview"), bytes, error))
                {
                    PreviewFailed(generation, error.empty() ? std::string(Tr("tones.theDownloadIsNotA")) : error);
                    return;
                }

                std::vector<tone3000::RemoteRef> missing;
                auto pending = std::make_shared<PreviewFetch>();
                pending->archive = result.body;

                for (auto& ref : tone3000::MissingRemoteRefs(mClient.State(), result.body))
                {
                    if (ref.provider == "tone3000" && !ref.toneId.empty() && !ref.modelId.empty())
                    {
                        missing.push_back(std::move(ref));
                    }
                    else
                    {
                        pending->unavailable.push_back(ref.name.empty() ? ref.id : ref.name);
                    }
                }

                if (missing.empty())
                {
                    SendPreview(generation, item, pending->archive, pending->fetched);
                    return;
                }

                pending->remaining = missing.size();
                const auto finishOne = [this, generation, item, pending] {
                    if (--pending->remaining > 0 || generation != mPreviewGeneration)
                    {
                        return;
                    }

                    if (!pending->unavailable.empty() && mHost.toast)
                    {
                        std::string names;

                        for (const auto& name : pending->unavailable)
                        {
                            names += (names.empty() ? "" : ", ") + name;
                        }

                        mHost.toast(Tr("tones.thePreviewPlaysWithoutSome"),
                                    Tr("tones.couldNotBeFetchedInstalling", {{"names", names}}), true);
                    }

                    SendPreview(generation, item, pending->archive, pending->fetched);
                };

                for (const auto& ref : missing)
                {
                    Tone3000Models(ref.toneId, [this, ref, pending, finishOne](
                                                   const std::vector<tone3000::Model>& models, const std::string&) {
                        const auto name = ref.name.empty() ? ref.id : ref.name;
                        const auto model = std::find_if(models.begin(), models.end(), [&ref](const tone3000::Model& m) {
                            return m.id == ref.modelId && !m.modelUrl.empty();
                        });

                        if (model == models.end())
                        {
                            pending->unavailable.push_back(name);
                            finishOne();
                            return;
                        }

                        Tone3000Get(model->modelUrl, [ref, name, pending, finishOne](const HttpResult& download) {
                            const auto file = download.status == 200 && !download.body.empty()
                                                  ? ModelFile(download.body, ref.type)
                                                  : std::nullopt;

                            if (file)
                            {
                                pending->fetched.push_back({{"resourceType", ref.type},
                                                            {"resourceId", ref.id},
                                                            {"name", name},
                                                            {"data", Base64Of(*file)}});
                            }
                            else
                            {
                                pending->unavailable.push_back(name);
                            }

                            finishOne();
                        });
                    });
                }
            });
}

void ToneService::SendPreview(int generation, const tones::Tone& item, const std::string& archive,
                              const nlohmann::json& fetched)
{
    if (generation != mPreviewGeneration)
    {
        return;
    }

    // Answered by the preset loading under this id (OnActivePresetChanged), or by the engine's
    // error, which the UI shows as it shows every other.
    mClient.Send("previewPresetArchive", {{"requestId", "tone-preview-" + std::to_string(generation)},
                                          {"itemId", item.id},
                                          {"presetId", PreviewPresetId(item.id)},
                                          {"title", item.title},
                                          {"data", Base64Of(archive)},
                                          {"fetchedResources", fetched}});

    if (!mPreviewSceneId.empty())
    {
        const auto sceneId = std::exchange(mPreviewSceneId, {});
        mCommands.SelectScene(sceneId);
    }

    if (auto cb = std::exchange(mPreviewOnReady, nullptr))
    {
        cb(true);
    }
}

void ToneService::PreviewFailed(int generation, const std::string& reason)
{
    if (generation != mPreviewGeneration)
    {
        return;
    }

    const auto title = mPreviewTitle;
    const auto& active = mClient.State().activePresetId;

    // Back to what was there before: a preview already playing goes on playing.
    if (!mPrevPreviewItemId.empty() && active == PreviewPresetId(mPrevPreviewItemId))
    {
        mPreviewItemId = std::exchange(mPrevPreviewItemId, {});
        mPreviewTitle = std::exchange(mPrevPreviewTitle, {});
    }
    else if (active != PreviewPresetId(mPreviewItemId))
    {
        mPreviewItemId.clear();
        mPreviewTitle.clear();
        mPrevPreviewItemId.clear();
        mPrevPreviewTitle.clear();
        mPriorPresetId.clear();
    }

    mPreviewStartingPresetId.clear();
    mPreviewSceneId.clear();
    auto cb = std::exchange(mPreviewOnReady, nullptr);
    mPreviewLoading = false;
    Changed();

    if (cb)
    {
        cb(false);
    }

    if (mHost.toast)
    {
        mHost.toast(Tr("tones.couldNotPreview", {{"title", title}}), reason, true);
    }
}

void ToneService::FetchItemArchive(
    const std::string& itemId, std::function<void(std::optional<ItemArchiveDetail>, const std::string& error)> callback)
{
    if (itemId.empty() || !callback)
    {
        return;
    }

    if (const auto it = mItemArchiveCache.find(itemId); it != mItemArchiveCache.end())
    {
        callback(it->second, {});
        return;
    }

    const auto finish = [this, itemId, cb = std::move(callback)](const HttpResult& result) {
        if (result.status != 200 || result.body.empty())
        {
            const auto err = result.status == 0 ? result.error : tones::ParseResponse(result.status, result.body).error;
            cb(std::nullopt, err.empty() ? std::string(Tr("tones.failedToDownloadPresetArchive")) : err);
            return;
        }

        auto detail = ReadItemDetail(result.body);

        if (!detail)
        {
            cb(std::nullopt, Tr("tones.archiveDidNotContainA"));
            return;
        }

        mItemArchiveCache[itemId] = *detail;
        cb(std::move(detail), {});
    };

    Request("GET", tones::ResolveUrl(tones::ItemPresetPath(itemId)), {}, false,
            [this, itemId, finish](const HttpResult& result) {
                if (result.status == 200 && !result.body.empty())
                {
                    finish(result);
                    return;
                }

                Request("GET", tones::ResolveUrl(tones::ItemDownloadPath(itemId)), {}, false, finish);
            });
}

void ToneService::StopPreview()
{
    if (mPreviewItemId.empty())
    {
        return;
    }

    ++mPreviewGeneration;
    const auto prior = mPriorPresetId;
    const bool playing = mClient.State().activePresetId == PreviewPresetId(mPreviewItemId);
    mPreviewItemId.clear();
    mPreviewTitle.clear();
    mPrevPreviewItemId.clear();
    mPrevPreviewTitle.clear();
    mPreviewStartingPresetId.clear();
    mPreviewSceneId.clear();
    mPreviewOnReady = nullptr;
    mPriorPresetId.clear();
    mPreviewLoading = false;
    Changed();

    if (playing && !prior.empty())
    {
        mCommands.LoadPreset(prior);
    }
}

void ToneService::OnActivePresetChanged()
{
    if (mPreviewItemId.empty())
    {
        return;
    }

    const auto& active = mClient.State().activePresetId;

    if (active == PreviewPresetId(mPreviewItemId))
    {
        mPrevPreviewItemId.clear();
        mPrevPreviewTitle.clear();
        mPreviewStartingPresetId.clear();

        if (mPreviewLoading)
        {
            mPreviewLoading = false;
            Changed();
        }

        return;
    }

    // While a preview is downloading, edits/updates to the starting preset keep it in flight;
    // loading any other preset cancels the preview so it cannot later overwrite the user's pick.
    if (mPreviewLoading && active == mPreviewStartingPresetId)
    {
        return;
    }

    ++mPreviewGeneration;
    mPreviewItemId.clear();
    mPreviewTitle.clear();
    mPrevPreviewItemId.clear();
    mPrevPreviewTitle.clear();
    mPreviewStartingPresetId.clear();
    mPreviewSceneId.clear();
    mPriorPresetId.clear();
    mPreviewLoading = false;
    auto cb = std::exchange(mPreviewOnReady, nullptr);
    Changed();

    if (cb)
    {
        cb(false);
    }
}

// ── Favourites and ratings ──────────────────────────────────────────────────────

void ToneService::SyncFavorite(const std::string& presetId, bool favorite)
{
    const auto itemId = tones::ItemIdForPreset(mClient.State().appSettings, presetId);

    if (itemId.empty() || !HasSession())
    {
        return;
    }

    Request(favorite ? "PUT" : "DELETE", tones::ResolveUrl(tones::ItemFavoritePath(itemId)), {}, true,
            [](const HttpResult&) {});
}

void ToneService::SyncRating(const std::string& presetId, int rating)
{
    const auto itemId = tones::ItemIdForPreset(mClient.State().appSettings, presetId);

    if (itemId.empty() || !HasSession())
    {
        return;
    }

    if (rating <= 0)
    {
        Request("DELETE", tones::ResolveUrl(tones::ItemRatingPath(itemId)), {}, true, [](const HttpResult&) {});
    }
    else
    {
        Request("PUT", tones::ResolveUrl(tones::ItemRatingPath(itemId)),
                nlohmann::json{{"rating", std::min(rating, 5)}}.dump(), true, [](const HttpResult&) {});
    }
}
} // namespace guitarfx::uiclient
