#include "uiclient/Tone3000.h"
#include "config/AppConfig.generated.h"

#include "controller/internal/PresetArchiveSupport.h"
#include "dsp/FiniteCheck.h"
#include "models/ContentHash.h"
#include "uiclient/ToneSharing.h"
#include "util/PathEncoding.h"
#include "util/PathSanitizer.h"

#include <algorithm>
#include <cstdint>
#include <set>
#include <string_view>
#include <vector>

namespace guitarfx::uiclient::tone3000
{
namespace
{
/// A field as text whether the API sends it as a string or a number (ids are both).
std::string Text(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);

    if (it == object.end())
    {
        return {};
    }

    if (it->is_string())
    {
        return it->get<std::string>();
    }

    if (it->is_number_integer())
    {
        return std::to_string(it->get<std::int64_t>());
    }

    if (it->is_number())
    {
        return nlohmann::json(*it).dump();
    }

    return {};
}

int Int(const nlohmann::json& object, const char* key, int fallback = 0)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_number() ? it->get<int>() : fallback;
}

std::string Meta(const LibraryResource& resource, const char* key)
{
    return Text(resource.metadata, key);
}

template <typename T, typename Parse> Page<T> ParsePage(const nlohmann::json& body, Parse parse)
{
    Page<T> page;
    const nlohmann::json* list = &body;

    if (body.is_object())
    {
        if (const auto it = body.find("data"); it != body.end())
        {
            list = &*it;
        }

        page.page = std::max(1, Int(body, "page", 1));
        // The relay and older answers name the page count in more than one way.
        int pages = Int(body, "total_pages", Int(body, "totalPages", Int(body, "pages", 0)));

        if (pages <= 0)
        {
            const int total = Int(body, "total", Int(body, "total_count", Int(body, "count", 0)));
            const int size = std::max(1, Int(body, "page_size", 1));
            pages = total > 0 ? (total + size - 1) / size : 1;
        }

        page.totalPages = std::max(1, pages);
    }

    if (list->is_array())
    {
        for (const auto& item : *list)
        {
            if (item.is_object())
            {
                page.items.push_back(parse(item));
            }
        }
    }

    return page;
}

std::string Extension(const std::string& resourceType, const std::string& zipEntry)
{
    if (!zipEntry.empty())
    {
        if (const auto dot = zipEntry.rfind('.'); dot != std::string::npos)
        {
            return zipEntry.substr(dot);
        }
    }

    return resourceType == "ir" ? ".wav" : ".nam";
}
} // namespace

std::string TonesSearchPath(const std::string& query, const std::string& gear, const std::string& sort,
                            const std::string& architecture, int page, int pageSize)
{
    std::string path =
        "/tones/search?page=" + std::to_string(std::max(1, page)) + "&page_size=" + std::to_string(pageSize);

    if (!query.empty())
    {
        path += "&query=" + tones::EncodeQueryValue(query);
    }

    if (!gear.empty())
    {
        path += "&gear=" + tones::EncodeQueryValue(gear);
    }

    if (!sort.empty())
    {
        path += "&sort=" + tones::EncodeQueryValue(sort);
    }

    if (!architecture.empty())
    {
        path += "&architecture=" + tones::EncodeQueryValue(architecture);
    }

    return path;
}

std::string FavoritesPath(int page, int pageSize)
{
    return "/tones/favorited?page=" + std::to_string(std::max(1, page)) + "&page_size=" + std::to_string(pageSize);
}

std::string FavoritePath(const std::string& toneId)
{
    return "/tones/" + tones::EncodeQueryValue(toneId) + "/favorite";
}

std::string ModelEmbeddingPath(const std::string& modelId)
{
    return "/models/" + tones::EncodeQueryValue(modelId) + "/embedding";
}

std::string UploadsPath()
{
    return "/uploads";
}

std::string EmbeddingsPath()
{
    return "/embeddings";
}

std::string SimilarModelsPath()
{
    return "/models/similar";
}

std::string ModelsPath(const std::string& toneId, int page, const std::string& architecture, int pageSize)
{
    std::string path = "/models?tone_id=" + tones::EncodeQueryValue(toneId) +
                       "&page=" + std::to_string(std::max(1, page)) + "&page_size=" + std::to_string(pageSize);

    if (!architecture.empty())
    {
        path += "&architecture=" + tones::EncodeQueryValue(architecture);
    }

    return path;
}

std::string ModelLookupPath(const std::string& contentHash)
{
    return "/models/lookup?content_hash=" + tones::EncodeQueryValue(contentHash) + "&page=1&page_size=25";
}

std::string TonePath(const std::string& toneId)
{
    return "/tones/" + tones::EncodeQueryValue(toneId);
}

std::string Url(const std::string& path)
{
    return std::string(kProxyBase) + path;
}

std::string OfficialUrl(const std::string& path)
{
    return std::string(kOfficialBase) + path;
}

bool UsesRelay(const nlohmann::json&)
{
    return true;
}

std::string ApiKey(const nlohmann::json&)
{
    return {};
}

namespace
{
std::string TrimmedString(const nlohmann::json& appSettings, const char* key)
{
    const auto it = appSettings.find(key);

    if (it == appSettings.end() || !it->is_string())
    {
        return {};
    }

    const auto& raw = it->get_ref<const std::string&>();
    const auto first = raw.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string() : raw.substr(first, raw.find_last_not_of(" \t\r\n") - first + 1);
}
} // namespace

std::string OAuthAccessToken(const nlohmann::json& appSettings)
{
    return TrimmedString(appSettings, kOAuthAccessTokenSetting);
}

std::string OAuthRefreshToken(const nlohmann::json& appSettings)
{
    return TrimmedString(appSettings, kOAuthRefreshTokenSetting);
}

std::int64_t OAuthExpiresAtMs(const nlohmann::json& appSettings)
{
    const auto it = appSettings.find(kOAuthExpiresAtSetting);
    return (it != appSettings.end() && it->is_number()) ? static_cast<std::int64_t>(it->get<double>()) : 0;
}

std::string SignedInUsername(const nlohmann::json& appSettings)
{
    return TrimmedString(appSettings, kOAuthUsernameSetting);
}

bool IsSignedIn(const nlohmann::json& appSettings)
{
    return !OAuthAccessToken(appSettings).empty() || !OAuthRefreshToken(appSettings).empty();
}

bool IsUserScopedUrl(const std::string& url)
{
    static const std::string kOfficialApi = std::string(links::kTone3000Api) + "/";

    if (url.rfind(kOfficialApi, 0) != 0)
    {
        return false;
    }

    const std::string_view rest(url.data() + kOfficialApi.size(), url.size() - kOfficialApi.size());

    if (rest.rfind("tones/favorited", 0) == 0 || rest.rfind("tones/downloaded", 0) == 0 ||
        rest.rfind("tones/created", 0) == 0 || rest.rfind("users/me", 0) == 0)
    {
        return true;
    }

    // PUT/DELETE /tones/<id>/favorite
    if (rest.rfind("tones/", 0) == 0)
    {
        const auto afterTones = rest.substr(6);
        const auto slash = afterTones.find('/');

        if (slash != std::string_view::npos && slash > 0)
        {
            const auto tail = afterTones.substr(slash + 1);

            if (tail == "favorite" || tail.rfind("favorite?", 0) == 0 || tail.rfind("favorite/", 0) == 0)
            {
                return true;
            }
        }
    }

    return false;
}

std::string ThroughRelay(const std::string& url)
{
    static const std::string kOfficialApi = std::string(links::kTone3000Api) + "/";

    if (url.rfind(kOfficialApi, 0) != 0)
    {
        return url;
    }

    return std::string(kProxyBase) + "/" + url.substr(kOfficialApi.size());
}

Tone ParseTone(const nlohmann::json& t)
{
    Tone tone;
    tone.id = Text(t, "id");
    tone.title = Text(t, "title");

    if (tone.title.empty())
    {
        tone.title = Text(t, "name");
    }

    tone.slug = Text(t, "slug");
    tone.description = Text(t, "description");
    tone.gear = Text(t, "gear");
    tone.platform = Text(t, "platform");
    tone.license = Text(t, "license");
    tone.modelsCount = Int(t, "models_count");
    tone.irsCount = Int(t, "irs_count");
    const auto downloads = t.find("downloads_count");
    tone.downloads = downloads != t.end() && !downloads->is_null() ? Int(t, "downloads_count") : -1;

    // The picture: the first of the images, else whichever named field has one.
    if (const auto images = t.find("images");
        images != t.end() && images->is_array() && !images->empty() && images->front().is_string())
    {
        tone.imageUrl = images->front().get<std::string>();
    }

    for (const char* key : {"equipment_image_url", "equipment_image", "gear_image_url", "image_url", "thumbnail_url"})
    {
        if (tone.imageUrl.empty())
        {
            tone.imageUrl = Text(t, key);
        }
    }

    if (tone.imageUrl.rfind("http://", 0) != 0 && tone.imageUrl.rfind("https://", 0) != 0)
    {
        tone.imageUrl.clear();
    }

    if (const auto user = t.find("user"); user != t.end() && user->is_object())
    {
        tone.creatorId = Text(*user, "id");
        tone.creatorUsername = Text(*user, "username");
        tone.creatorUrl = Text(*user, "url");
        tone.creatorName = Text(*user, "display_name");

        if (tone.creatorName.empty())
        {
            tone.creatorName = Text(*user, "name");
        }

        if (tone.creatorName.empty())
        {
            tone.creatorName = tone.creatorUsername;
        }
    }

    if (const auto tags = t.find("tags"); tags != t.end() && tags->is_array())
    {
        for (const auto& tag : *tags)
        {
            if (const auto name = tag.is_object() ? Text(tag, "name") : std::string(); !name.empty())
            {
                tone.tags.push_back(name);
            }
        }
    }

    ParseToneListing(t, tone);
    return tone;
}

Page<Tone> ParseTones(const nlohmann::json& body)
{
    return ParsePage<Tone>(body, ParseTone);
}

namespace
{
Model ParseModelObject(const nlohmann::json& m)
{
    Model model;
    model.id = Text(m, "id");
    model.name = Text(m, "name");
    model.modelUrl = Text(m, "model_url");
    model.toneId = Text(m, "tone_id");
    model.architecture = Text(m, "architecture_version");
    model.contentHash = Text(m, "content_hash");
    model.size = Text(m, "size");
    return model;
}
} // namespace

Page<Model> ParseModels(const nlohmann::json& body)
{
    return ParsePage<Model>(body, ParseModelObject);
}

std::vector<SimilarModel> ParseSimilarModels(const nlohmann::json& body)
{
    std::vector<SimilarModel> results;
    const nlohmann::json* list = &body;

    if (body.is_object())
    {
        const auto it = body.find("data");

        if (it == body.end() || !it->is_array())
        {
            return results;
        }

        list = &*it;
    }

    if (!list->is_array())
    {
        return results;
    }

    for (const auto& entry : *list)
    {
        if (!entry.is_object())
        {
            continue;
        }

        const auto modelIt = entry.find("model");
        const auto toneIt = entry.find("tone");

        if (modelIt == entry.end() || !modelIt->is_object() || toneIt == entry.end() || !toneIt->is_object())
        {
            continue;
        }

        SimilarModel match;

        if (const auto simIt = entry.find("similarity"); simIt != entry.end() && simIt->is_number())
        {
            match.similarity = simIt->get<double>();
        }

        match.model = ParseModelObject(*modelIt);
        match.tone = ParseTone(*toneIt);
        results.push_back(std::move(match));
    }

    return results;
}

std::string CaptureScope(const std::string& gear)
{
    if (gear == "amp")
    {
        return "amp";
    }

    if (gear == "amp-cab" || gear == "full-rig")
    {
        return "amp+cab";
    }

    if (gear == "pedal" || gear == "outboard" || gear == "cab")
    {
        return gear;
    }

    if (gear == "space")
    {
        return "room";
    }

    return {};
}

std::string LibraryId(const Model& model, const std::string& zipEntry)
{
    return "tone3000:" + model.id + (zipEntry.empty() ? std::string() : ":" + util::SanitizeFilename(zipEntry));
}

std::string FormatCount(std::int64_t count)
{
    const bool negative = count < 0;
    auto digits = std::to_string(negative ? -count : count);

    for (auto at = static_cast<std::ptrdiff_t>(digits.size()) - 3; at > 0; at -= 3)
    {
        digits.insert(static_cast<std::size_t>(at), ",");
    }

    return negative ? "-" + digits : digits;
}

std::string ToneMetaLine(const Tone& tone, const std::string& resourceType, int modelCount, bool withGear)
{
    std::vector<std::string> parts;
    const auto add = [&parts](const std::string& text) {
        if (text.find_first_not_of(" \t") != std::string::npos)
        {
            parts.push_back(text);
        }
    };

    add(withGear ? tone.gear : std::string());
    const auto& user = tone.creatorUsername.empty() ? tone.creatorName : tone.creatorUsername;
    add(user.empty() ? std::string() : "by " + user);
    const bool ir = resourceType == "ir";
    const int count = modelCount >= 0 ? modelCount : (ir && tone.irsCount > 0 ? tone.irsCount : tone.modelsCount);
    add(std::to_string(count) + (ir ? " IR" : " model") + (count == 1 ? "" : "s"));
    add(tone.downloads >= 0 ? FormatCount(tone.downloads) + " downloads" : std::string());
    add(tone.platform);
    std::string line;

    for (const auto& p : parts)
    {
        line += (line.empty() ? "" : " \xC2\xB7 ") + p;
    }

    return line;
}

std::string ToneImportedBadge(const ClientState& state, const std::string& resourceType, const Tone& tone,
                              const std::vector<Model>* models)
{
    if (models != nullptr && !models->empty())
    {
        const auto imported = std::count_if(models->begin(), models->end(), [&](const Model& m) {
            return FindImported(state, resourceType, m) != nullptr;
        });

        if (imported == 0)
        {
            return {};
        }

        return static_cast<std::size_t>(imported) == models->size()
                   ? std::string("Imported")
                   : std::to_string(imported) + "/" + std::to_string(models->size()) + " imported";
    }

    std::set<std::string> modelIds;

    if (const auto it = state.resources.find(resourceType); it != state.resources.end())
    {
        for (const auto& r : it->second)
        {
            if (!r.fileMissing && Meta(r, "toneId") == tone.id)
            {
                const auto modelId = Meta(r, "modelId");
                modelIds.insert(modelId.empty() ? r.id : modelId);
            }
        }
    }

    return modelIds.empty() ? std::string() : std::to_string(modelIds.size()) + " imported";
}

const LibraryResource* FindImported(const ClientState& state, const std::string& resourceType, const Model& model)
{
    const auto it = state.resources.find(resourceType);

    if (it == state.resources.end())
    {
        return nullptr;
    }

    const auto id = LibraryId(model);

    for (const auto& resource : it->second)
    {
        if (resource.id == id || resource.id.rfind(id + ":", 0) == 0 ||
            (Meta(resource, "provider") == "tone3000" && Meta(resource, "modelId") == model.id))
        {
            return &resource;
        }
    }

    return nullptr;
}

std::optional<Tone> SourceToneOf(const LibraryResource& resource)
{
    if (Meta(resource, "provider") != "tone3000")
    {
        return std::nullopt;
    }

    const auto trimmed = [&resource](const char* key) {
        auto text = Meta(resource, key);
        const auto first = text.find_first_not_of(" \t\r\n");
        return first == std::string::npos ? std::string()
                                          : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
    };
    Tone tone;
    tone.id = trimmed("toneId");
    tone.id = tone.id.empty() ? trimmed("groupId") : tone.id;

    if (tone.id.empty())
    {
        return std::nullopt;
    }

    tone.title = trimmed("toneTitle");
    tone.title = tone.title.empty() ? trimmed("groupName") : tone.title;
    tone.title = tone.title.empty() ? "Tone3000 pack " + tone.id : tone.title;
    tone.description = resource.description;
    tone.gear = Meta(resource, "gear");
    tone.gear = tone.gear.empty() ? Meta(resource, "tone3000Category") : tone.gear;
    tone.platform = Meta(resource, "platform");
    tone.license = Meta(resource, "licence");
    tone.license = tone.license.empty() ? Meta(resource, "license") : tone.license;
    tone.imageUrl = Meta(resource, "imageUrl");
    tone.creatorId = Meta(resource, "creatorId");
    tone.creatorName = Meta(resource, "creatorName");
    tone.creatorUsername = Meta(resource, "authorUsername");
    tone.creatorUrl = Meta(resource, "creatorUrl");

    // The slug is what follows the tones path of its source URL.
    static constexpr std::string_view kSourcePrefix = links::kTone3000Tones;
    const auto source = Meta(resource, "sourceUrl");

    if (source.rfind(kSourcePrefix, 0) == 0)
    {
        tone.slug = source.substr(kSourcePrefix.size());
        tone.slug = tone.slug.substr(0, tone.slug.find_first_of("?#"));
    }

    return tone;
}

nlohmann::json ImportPayload(const Tone& tone, const Model& model, const std::string& resourceType,
                             const std::string& category, std::string base64Data, const std::string& zipEntry)
{
    const auto sourceUrl = links::kTone3000Tones + (tone.slug.empty() ? tone.id : tone.slug);
    nlohmann::json metadata = {
        {"provider", "tone3000"},
        {"providerKey", zipEntry.empty() ? model.id : model.id + ":" + util::SanitizeFilename(zipEntry)},
        {"tone3000Category", tone.gear},
        {"toneId", tone.id},
        {"toneTitle", tone.title},
        {"groupId", tone.id},
        {"groupName", tone.title},
        {"gear", tone.gear},
        {"platform", tone.platform},
        {"modelId", model.id},
        {"modelName", model.name},
        {"imageUrl", tone.imageUrl},
        {"architectureVersion", model.architecture},
        {"sourceUrl", sourceUrl},
        {"creatorId", tone.creatorId},
        {"creatorName", tone.creatorName},
        {"authorUsername", tone.creatorUsername}};

    if (!model.modelUrl.empty())
    {
        metadata["modelUrl"] = model.modelUrl;
    }

    if (!tone.license.empty())
    {
        metadata["licence"] = tone.license;
    }

    if (!tone.creatorUrl.empty())
    {
        metadata["creatorUrl"] = tone.creatorUrl;
    }

    if (const auto scope = CaptureScope(tone.gear); !scope.empty())
    {
        metadata["captureScope"] = scope;
    }

    if (!zipEntry.empty())
    {
        metadata["entryName"] = zipEntry;
    }

    const auto name = tone.title.empty() ? model.name : tone.title + " - " + model.name;
    return {
        {"provider", "tone3000"},
        {"resourceType", resourceType},
        {"resourceId", LibraryId(model, zipEntry)},
        {"name", name},
        {"description", tone.description},
        {"category", category.empty() ? tone.gear : category},
        {"subfolder", util::SanitizeFilename(tone.gear.empty() ? std::string("models") : tone.gear) + "/" +
                          util::SanitizeFilename(tone.title.empty() ? tone.id : tone.title)},
        {"fileName", util::SanitizeFilename(zipEntry.empty() ? model.name + Extension(resourceType, {}) : zipEntry)},
        {"metadata", std::move(metadata)},
        {"data", std::move(base64Data)}};
}

// ── A shared preset's models ────────────────────────────────────────────────────

std::vector<RemoteRef> MissingRemoteRefs(const ClientState& state, const std::string& archiveBytes)
{
    std::string error;
    const std::vector<std::uint8_t> bytes(archiveBytes.begin(), archiveBytes.end());
    const auto parsed = controller_detail::ParseFactoryPresetArchive(util::PathFromUtf8("archive"), bytes, error);

    if (!parsed)
    {
        return {};
    }

    std::vector<RemoteRef> missing;

    for (const auto& reference : parsed->remoteResources)
    {
        RemoteRef ref;
        ref.raw = reference;
        ref.id = Text(reference, "id");
        ref.type = Text(reference, "type").empty() ? std::string("nam") : Text(reference, "type");
        ref.name = Text(reference, "name");
        ref.category = Text(reference, "category");
        ref.provider = Text(reference, "provider");
        ref.providerKey = Text(reference, "providerKey");
        ref.hash = Text(reference, "hash");
        ref.contentHash =
            IsContentHash(Text(reference, "contentHash")) ? Text(reference, "contentHash") : std::string{};

        if (const auto data = reference.find("providerData"); data != reference.end() && data->is_object())
        {
            ref.toneId = Text(*data, "toneId");
            ref.modelId = Text(*data, "modelId");
            ref.modelUrl = Text(*data, "modelUrl");
        }

        if (ref.modelUrl.empty())
        {
            ref.modelUrl = Text(reference, "modelUrl");
        }

        // The engine's rules (FindRemoteResource): the same id; the same provider and key, or
        // the same Tone3000 tone and model; the same file hash; the same model content hash.
        bool found = false;

        if (const auto it = state.resources.find(ref.type); it != state.resources.end())
        {
            for (const auto& resource : it->second)
            {
                const bool sameProvider =
                    !ref.provider.empty() && Meta(resource, "provider") == ref.provider &&
                    ((!ref.providerKey.empty() && Meta(resource, "providerKey") == ref.providerKey) ||
                     (ref.provider == "tone3000" && !ref.toneId.empty() && Meta(resource, "toneId") == ref.toneId &&
                      Meta(resource, "modelId") == ref.modelId));

                if ((!ref.id.empty() && resource.id == ref.id) || sameProvider ||
                    (!ref.hash.empty() && resource.hash == ref.hash) ||
                    (!ref.contentHash.empty() && Meta(resource, kContentHashMetadataKey) == ref.contentHash))
                {
                    found = true;
                    break;
                }
            }
        }

        if (!found)
        {
            missing.push_back(std::move(ref));
        }
    }

    return missing;
}

nlohmann::json ImportPayloadForRef(const RemoteRef& ref, std::string base64Data)
{
    nlohmann::json metadata = {{"provider", ref.provider.empty() ? std::string("tone3000") : ref.provider},
                               {"providerKey", ref.providerKey.empty() ? ref.modelId : ref.providerKey},
                               {"toneId", ref.toneId},
                               {"modelId", ref.modelId}};

    for (const char* key : {"creatorName", "creatorUrl", "licence", "sourceUrl", "captureScope"})
    {
        if (const auto value = Text(ref.raw, key); !value.empty())
        {
            metadata[key] = value;
        }
    }

    if (!ref.modelUrl.empty())
    {
        metadata["modelUrl"] = ref.modelUrl;
    }

    const auto name = ref.name.empty() ? ref.id : ref.name;
    return {{"provider", "tone3000"},
            {"resourceType", ref.type},
            {"resourceId", ref.id},
            {"name", name},
            {"description", ""},
            {"category", ref.category},
            {"subfolder", "preset-imports"},
            {"fileName", util::SanitizeFilename(name) + (ref.type == "ir" ? ".wav" : ".nam")},
            {"metadata", std::move(metadata)},
            {"data", std::move(base64Data)}};
}

// ── A loaded preset's lost models ───────────────────────────────────────────────

namespace
{
std::string Trimmed(std::string value)
{
    const auto first = value.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    const auto last = value.find_last_not_of(" \t\r\n");
    return value.substr(first, last - first + 1);
}

std::string SourceText(const std::map<std::string, std::string>& source, const char* key)
{
    const auto it = source.find(key);
    return it == source.end() ? std::string{} : Trimmed(it->second);
}

/// A library copy, with its file, that a saved source describes (the web UI's findBySource).
bool LibraryHasSource(const ClientState& state, const std::string& type,
                      const std::map<std::string, std::string>& source)
{
    const auto it = state.resources.find(type);

    if (it == state.resources.end())
    {
        return false;
    }

    const auto provider = SourceText(source, "provider");
    const auto providerKey = SourceText(source, "providerKey");
    const auto hash = SourceText(source, "hash");
    const auto contentHash = SourceText(source, "contentHash");

    return std::any_of(it->second.begin(), it->second.end(), [&](const LibraryResource& resource) {
        if (resource.fileMissing)
        {
            return false;
        }

        return (!provider.empty() && !providerKey.empty() && Trimmed(Meta(resource, "provider")) == provider &&
                Trimmed(Meta(resource, "providerKey")) == providerKey) ||
               (!hash.empty() && resource.hash == hash) ||
               (!contentHash.empty() && Trimmed(Meta(resource, kContentHashMetadataKey)) == contentHash);
    });
}
} // namespace

std::vector<RemoteRef> MissingPresetRefs(const ClientState& state, const Preset& preset)
{
    std::vector<RemoteRef> missing;
    std::set<std::pair<std::string, std::string>> seen;

    const auto visit = [&](const SignalGraph& graph) {
        for (const auto& node : graph.nodes)
        {
            for (const auto& reference : node.resources)
            {
                const auto& type = reference.resourceType;
                const auto& id = reference.resourceId;

                if ((type != "nam" && type != "ir") || id.empty() || !reference.filePath.empty())
                {
                    continue;
                }

                const auto* existing = state.FindLibraryResource(type, id);

                if ((existing && !existing->fileMissing) || LibraryHasSource(state, type, reference.source) ||
                    !seen.insert({type, id}).second)
                {
                    continue;
                }

                RemoteRef ref;
                ref.raw = nlohmann::json::object();

                for (const auto& [key, value] : reference.source)
                {
                    ref.raw[key] = Trimmed(value);
                }

                ref.id = id;
                ref.type = type;
                ref.name = SourceText(reference.source, "name");

                if (ref.name.empty())
                {
                    ref.name = existing && !existing->name.empty() ? existing->name : id;
                }

                ref.category = SourceText(reference.source, "category");
                ref.provider = SourceText(reference.source, "provider");
                ref.toneId = SourceText(reference.source, "toneId");
                ref.modelId = SourceText(reference.source, "modelId");
                ref.providerKey = SourceText(reference.source, "providerKey");

                if (ref.providerKey.empty())
                {
                    ref.providerKey = ref.modelId;
                }

                ref.hash = SourceText(reference.source, "hash");
                const auto contentHash = SourceText(reference.source, "contentHash");
                ref.contentHash = IsContentHash(contentHash) ? contentHash : std::string{};
                missing.push_back(std::move(ref));
            }
        }
    };

    visit(preset.graph);

    for (const auto& scene : preset.scenes)
    {
        visit(scene.graph);
    }

    return missing;
}

bool CanFetchAgain(const RemoteRef& ref)
{
    return ref.provider == "tone3000" && ((!ref.toneId.empty() && !ref.modelId.empty()) || !ref.contentHash.empty());
}

std::string MissingModelsQuestion(const std::vector<std::string>& names)
{
    const bool one = names.size() == 1;
    std::string text = one ? "This tone uses a Tone3000 model that is no longer in your library:\n\n"
                           : "This tone uses " + std::to_string(names.size()) +
                                 " Tone3000 models that are no longer in your library:\n\n";
    const std::size_t shown = std::min<std::size_t>(names.size(), 6);

    for (std::size_t i = 0; i < shown; ++i)
    {
        text += "\xE2\x80\xA2 " + names[i] + "\n";
    }

    if (names.size() > shown)
    {
        text += "\xE2\x80\xA2 and " + std::to_string(names.size() - shown) + " more\n";
    }

    text += one ? "\nDownload it again from Tone3000?" : "\nDownload them again from Tone3000?";
    return text;
}
} // namespace guitarfx::uiclient::tone3000
