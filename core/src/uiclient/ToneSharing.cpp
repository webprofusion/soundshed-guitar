#include "uiclient/ToneSharing.h"

#include "dsp/EffectGuids.h"
#include "i18n/Strings.h"
#include "presets/PresetTypes.h"
#include "uiclient/ClientState.h"
#include "uiclient/NodeLabels.h"
#include "uiclient/UiShared.generated.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>
#include <queue>
#include <set>
#include <unordered_map>
#include <unordered_set>

namespace guitarfx::uiclient::tones
{
namespace
{
std::string Text(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_string() ? it->get<std::string>() : std::string{};
}

// The service's JSON is read field by field with its type checked: nlohmann's value() throws
// when a key is there with another type (a null), and one odd field must not lose a page.
bool Flag(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_boolean() && it->get<bool>();
}

int Integer(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_number() ? it->get<int>() : 0;
}

const nlohmann::json& Array(const nlohmann::json& object, const char* key)
{
    static const nlohmann::json empty = nlohmann::json::array();

    if (!object.is_object())
    {
        return empty;
    }

    const auto it = object.find(key);
    return it != object.end() && it->is_array() ? *it : empty;
}

std::string Trimmed(std::string value)
{
    const auto first = value.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return value.substr(first, value.find_last_not_of(" \t\r\n") - first + 1);
}

/// The download count under any of the names the service has used (format.ts).
std::int64_t Downloads(const nlohmann::json& object)
{
    for (const char* key : {"downloadCount", "downloadsCount", "downloads_count"})
    {
        const auto it = object.find(key);

        if (it != object.end() && it->is_number() && it->get<double>() >= 0.0)
        {
            return static_cast<std::int64_t>(std::floor(it->get<double>()));
        }
    }

    return -1;
}

std::string CreatorHandle(const nlohmann::json& object)
{
    for (const char* key : {"creatorProfileHandle", "creatorHandle", "profileHandle", "handle"})
    {
        if (auto handle = NormalizeHandle(Text(object, key)); !handle.empty())
        {
            return handle;
        }
    }

    const auto displayName = Trimmed(Text(object, "creatorDisplayName"));
    return displayName.rfind('@', 0) == 0 ? NormalizeHandle(displayName) : std::string{};
}

Tone ParseTone(const nlohmann::json& object, Tone::Kind kind)
{
    Tone tone;
    tone.kind = kind;
    tone.id = Text(object, "id");
    tone.title = Trimmed(Text(object, "title"));
    tone.type = kind == Tone::Kind::Pack ? std::string{} : Text(object, "type");
    tone.description = Trimmed(Text(object, "description"));
    tone.creatorId = Text(object, "creatorUserId");
    tone.creatorName = Trimmed(Text(object, "creatorDisplayName"));
    tone.creatorHandle = CreatorHandle(object);
    tone.creatorBio = Trimmed(Text(object, "creatorBio"));
    tone.moderationStatus = Text(object, "moderationStatus");

    if (const auto note = object.find("moderationNote"); note != object.end() && note->is_object())
    {
        tone.moderationNote = Trimmed(Text(*note, "notes"));
    }

    tone.sourcePresetId = Text(object, "sourcePresetId");
    tone.featured = Flag(object, "featured");
    tone.downloads = kind == Tone::Kind::Pack ? -1 : Downloads(object);

    if (const auto avg = object.find("averageRating"); avg != object.end() && avg->is_number())
    {
        tone.averageRating = avg->get<double>();
    }

    if (const auto rc = object.find("ratingCount"); rc != object.end() && rc->is_number())
    {
        tone.ratingCount = std::max(0, rc->get<int>());
    }

    for (const char* key : {"favoriteCount", "favoritesCount"})
    {
        if (const auto fc = object.find(key); fc != object.end() && fc->is_number())
        {
            tone.favoriteCount = std::max(0, fc->get<int>());
            break;
        }
    }

    for (const char* key : {"creatorAvatarUrl", "avatarUrl"})
    {
        if (const auto url = Trimmed(Text(object, key)); !url.empty())
        {
            tone.creatorAvatarUrl = ResolveUrl(url);
            break;
        }
    }

    if (const auto tags = object.find("tags"); tags != object.end() && tags->is_array())
    {
        for (const auto& tag : *tags)
        {
            // "preset" is the type, not a tag worth showing (getToneSharingDisplayTags).
            if (tag.is_string() && !tag.get<std::string>().empty() && tag.get<std::string>() != "preset")
            {
                tone.tags.push_back(tag.get<std::string>());
            }
        }
    }

    // A pack's picture: the URL the service gives, or the one every pack answers on.
    if (kind == Tone::Kind::Pack && !tone.id.empty())
    {
        const auto url = Text(object, "thumbnailUrl");
        const auto asset = object.find("thumbnailAssetId");
        const bool hasAsset = asset != object.end() && asset->is_string() && !asset->get<std::string>().empty();

        if (!url.empty())
        {
            tone.thumbnailUrl = ResolveUrl(url);
        }
        else if (hasAsset)
        {
            tone.thumbnailUrl = ResolveUrl("/packs/" + tone.id + "/thumbnail");
        }
    }

    return tone;
}

std::vector<Tone> ParseList(const nlohmann::json& data, const char* key, Tone::Kind kind)
{
    std::vector<Tone> tones;

    if (!data.is_object())
    {
        return tones;
    }

    const auto list = data.find(key);

    if (list == data.end() || !list->is_array())
    {
        return tones;
    }

    for (const auto& entry : *list)
    {
        if (entry.is_object())
        {
            auto tone = ParseTone(entry, kind);

            if (!tone.id.empty())
            {
                tones.push_back(std::move(tone));
            }
        }
    }

    return tones;
}
} // namespace

Response ParseResponse(int status, const std::string& body, const std::string& sessionHeader)
{
    Response response;
    response.status = status;
    const auto payload = nlohmann::json::parse(body, nullptr, false);

    if (payload.is_object())
    {
        if (const auto data = payload.find("data"); data != payload.end())
        {
            response.data = *data;
        }

        if (const auto error = payload.find("error"); error != payload.end() && error->is_object())
        {
            response.error = Trimmed(Text(*error, "message"));
        }
    }

    const auto okField = payload.is_object() ? payload.find("ok") : payload.end();
    const bool refused =
        payload.is_object() && okField != payload.end() && okField->is_boolean() && !okField->get<bool>();
    response.ok = status >= 200 && status < 300 && payload.is_object() && !refused;

    if (!response.ok && response.error.empty())
    {
        response.error = status == 0 ? Tr("toneSharing.couldNotReachSoundshedCheck")
                                     : Tr("common.requestFailed", {{"status", status}});
    }

    // Sign-in hands the session out in the body; the header takes precedence if both do.
    response.sessionId = Trimmed(sessionHeader);

    if (response.sessionId.empty() && payload.is_object())
    {
        response.sessionId = Trimmed(Text(payload, "sessionId"));

        if (response.sessionId.empty() && response.data.is_object())
        {
            response.sessionId = Trimmed(Text(response.data, "sessionId"));
        }
    }

    return response;
}

std::vector<HomeRow> ParseHome(const nlohmann::json& data)
{
    std::vector<HomeRow> rows;
    const auto list = data.is_object() ? data.find("rows") : data.end();

    if (!data.is_object() || list == data.end() || !list->is_array())
    {
        return rows;
    }

    for (const auto& row : *list)
    {
        if (!row.is_object())
        {
            continue;
        }

        HomeRow parsed;
        parsed.id = Text(row, "id");
        parsed.title = Trimmed(Text(row, "title"));

        for (const auto& entry : Array(row, "items"))
        {
            if (!entry.is_object())
            {
                continue;
            }

            auto tone = ParseTone(entry, Text(entry, "kind") == "pack" ? Tone::Kind::Pack : Tone::Kind::Preset);

            if (!tone.id.empty())
            {
                parsed.tones.push_back(std::move(tone));
            }
        }

        if (!parsed.tones.empty())
        {
            rows.push_back(std::move(parsed));
        }
    }

    return rows;
}

std::vector<Tone> ParseItems(const nlohmann::json& data)
{
    return ParseList(data, "items", Tone::Kind::Preset);
}

std::vector<Tone> ParsePacks(const nlohmann::json& data)
{
    return ParseList(data, "packs", Tone::Kind::Pack);
}

std::optional<Tone> ParseItem(const nlohmann::json& data)
{
    const auto item = data.is_object() ? data.find("item") : data.end();

    if (!data.is_object() || item == data.end() || !item->is_object())
    {
        return std::nullopt;
    }

    auto tone = ParseTone(*item, Tone::Kind::Preset);
    return tone.id.empty() ? std::nullopt : std::optional<Tone>(std::move(tone));
}

std::optional<PackDetail> ParsePackDetail(const nlohmann::json& data)
{
    const auto pack = data.is_object() ? data.find("pack") : data.end();

    if (!data.is_object() || pack == data.end() || !pack->is_object())
    {
        return std::nullopt;
    }

    PackDetail detail;
    detail.pack = ParseTone(*pack, Tone::Kind::Pack);

    if (detail.pack.id.empty())
    {
        return std::nullopt;
    }

    for (const auto& entry : Array(data, "items"))
    {
        if (!entry.is_object() || Text(entry, "itemId").empty())
        {
            continue;
        }

        PackDetail::Entry item{Text(entry, "itemId"),       Trimmed(Text(entry, "title")),       Text(entry, "type"),
                               Integer(entry, "sortOrder"), Trimmed(Text(entry, "description")), {}};

        for (const auto& tag : Array(entry, "tags"))
        {
            if (tag.is_string() && !tag.get<std::string>().empty() && tag.get<std::string>() != "preset")
            {
                item.tags.push_back(tag.get<std::string>());
            }
        }

        detail.items.push_back(std::move(item));
    }

    std::stable_sort(detail.items.begin(), detail.items.end(),
                     [](const auto& a, const auto& b) { return a.sortOrder < b.sortOrder; });
    return detail;
}

std::optional<User> ParseUser(const nlohmann::json& data)
{
    const auto user = data.is_object() ? data.find("user") : data.end();

    if (!data.is_object() || user == data.end() || !user->is_object() || Text(*user, "id").empty())
    {
        return std::nullopt;
    }

    User parsed;
    parsed.id = Text(*user, "id");
    parsed.email = Trimmed(Text(*user, "email"));
    parsed.displayName = Trimmed(Text(*user, "displayName"));
    parsed.handle = NormalizeHandle(Text(*user, "creatorProfileHandle"));
    parsed.role = Text(*user, "role");
    parsed.bio = Trimmed(Text(*user, "bio"));
    return parsed;
}

// ── Paths and links ─────────────────────────────────────────────────────────────

std::string EncodeQueryValue(const std::string& value)
{
    std::string encoded;

    for (const unsigned char ch : value)
    {
        if (std::isalnum(ch) || ch == '-' || ch == '_' || ch == '.' || ch == '~')
        {
            encoded += static_cast<char>(ch);
        }
        else
        {
            char escaped[4];
            std::snprintf(escaped, sizeof(escaped), "%%%02X", ch);
            encoded += escaped;
        }
    }

    return encoded;
}

std::string ItemsPath(int page, const std::string& query, const std::string& tag)
{
    std::string path =
        "/items?page=" + std::to_string(std::max(1, page)) + "&pageSize=" + std::to_string(kItemsPageSize);

    if (const auto q = Trimmed(query); !q.empty())
    {
        path += "&q=" + EncodeQueryValue(q);
    }

    if (!tag.empty())
    {
        path += "&tag=" + EncodeQueryValue(tag);
    }

    return path;
}

std::string PacksPath(int page)
{
    return "/packs?page=" + std::to_string(std::max(1, page)) + "&pageSize=" + std::to_string(kPacksPageSize);
}

std::string UploadPath(const std::string& uploadId)
{
    return "/uploads/" + EncodeQueryValue(uploadId);
}

std::string ItemPath(const std::string& itemId)
{
    return "/items/" + EncodeQueryValue(itemId);
}

std::string ItemPublishPath(const std::string& itemId)
{
    return ItemPath(itemId) + "/publish";
}

std::string ItemDownloadPath(const std::string& itemId)
{
    return ItemPath(itemId) + "/download";
}

std::string PackPath(const std::string& packId)
{
    return "/packs/" + EncodeQueryValue(packId);
}

std::string PackItemsPath(const std::string& packId)
{
    return PackPath(packId) + "/items";
}

std::string PackPublishPath(const std::string& packId)
{
    return PackPath(packId) + "/publish";
}

std::string PackDownloadPath(const std::string& packId)
{
    return PackPath(packId) + "/download";
}

std::string ResolveUrl(const std::string& pathOrUrl)
{
    if (pathOrUrl.rfind("http://", 0) == 0 || pathOrUrl.rfind("https://", 0) == 0)
    {
        return pathOrUrl;
    }

    const std::string path = pathOrUrl.empty() || pathOrUrl.front() != '/' ? "/" + pathOrUrl : pathOrUrl;

    // The service's own URLs already carry the version ("/v1/packs/..."): not twice.
    if (path == "/v1" || path.rfind("/v1/", 0) == 0)
    {
        return std::string(kApiOrigin) + path;
    }

    return std::string(kApiBase) + path;
}

std::string ShareLink(const Tone& tone)
{
    return std::string(kApiOrigin) + (tone.IsPack() ? "/share/pack/" : "/share/item/") + EncodeQueryValue(tone.id);
}

std::string ItemFavoritePath(const std::string& itemId)
{
    return ItemPath(itemId) + "/favorite";
}

std::string ItemRatingPath(const std::string& itemId)
{
    return ItemPath(itemId) + "/rating";
}

namespace
{
std::string PercentDecode(const std::string& text)
{
    std::string out;

    for (std::size_t i = 0; i < text.size(); ++i)
    {
        if (text[i] == '%' && i + 2 < text.size() && std::isxdigit(static_cast<unsigned char>(text[i + 1])) &&
            std::isxdigit(static_cast<unsigned char>(text[i + 2])))
        {
            out.push_back(static_cast<char>(std::stoi(text.substr(i + 1, 2), nullptr, 16)));
            i += 2;
        }
        else
        {
            out.push_back(text[i] == '+' ? ' ' : text[i]);
        }
    }

    return out;
}

/// Ids the service hands out: letters, digits, '_' and '-'.
bool IsLinkId(const std::string& id)
{
    return !id.empty() && id.size() <= 128 && std::all_of(id.begin(), id.end(), [](char c) {
        return std::isalnum(static_cast<unsigned char>(c)) || c == '_' || c == '-';
    });
}

/// The value of `key=` in a query, up to the next '&', '#', space or quote.
std::string QueryValue(const std::string& text, const std::string& key)
{
    for (std::size_t at = text.find(key + "="); at != std::string::npos; at = text.find(key + "=", at + 1))
    {
        // A whole parameter name, not the end of another ("xitemId").
        if (at > 0 && std::isalnum(static_cast<unsigned char>(text[at - 1])))
        {
            continue;
        }

        const auto start = at + key.size() + 1;
        const auto end = text.find_first_of("&# \"'", start);
        return text.substr(start, end == std::string::npos ? std::string::npos : end - start);
    }

    return {};
}
} // namespace

std::optional<LinkTarget> ParseLink(const std::string& raw)
{
    const auto text = PercentDecode(Trimmed(raw));

    for (const auto& [key, kind] : {std::pair{"itemId", Tone::Kind::Preset}, std::pair{"packId", Tone::Kind::Pack}})
    {
        if (const auto id = QueryValue(text, key); IsLinkId(id))
        {
            return LinkTarget{kind, id};
        }
    }

    for (const auto& [marker, kind] :
         {std::pair{"/share/item/", Tone::Kind::Preset}, std::pair{"/share/pack/", Tone::Kind::Pack}})
    {
        if (const auto at = text.find(marker); at != std::string::npos)
        {
            const auto start = at + std::string(marker).size();
            const auto end = text.find_first_of("/?#&\"' ", start);
            const auto id = text.substr(start, end == std::string::npos ? std::string::npos : end - start);

            if (IsLinkId(id))
            {
                return LinkTarget{kind, id};
            }
        }
    }

    return std::nullopt;
}

// ── What is installed ───────────────────────────────────────────────────────────

std::string ItemEntryId(const std::string& itemId)
{
    return "tone-sharing-api:item:" + itemId;
}

std::string PackEntryId(const std::string& packId)
{
    return "tone-sharing-api:" + packId;
}

std::string EntryIdFor(const Tone& tone)
{
    return tone.IsPack() ? PackEntryId(tone.id) : ItemEntryId(tone.id);
}

std::vector<InstalledEntry> InstalledEntries(const nlohmann::json& appSettings)
{
    std::vector<InstalledEntry> entries;

    if (!appSettings.is_object())
    {
        return entries;
    }

    const auto list = appSettings.find(kInstalledSettingKey);

    if (list == appSettings.end() || !list->is_array())
    {
        return entries;
    }

    for (const auto& value : *list)
    {
        if (!value.is_object() || Text(value, "id").empty())
        {
            continue;
        }

        InstalledEntry entry;
        entry.id = Text(value, "id");
        entry.title = Text(value, "title");
        entry.source = Text(value, "source");
        entry.importedAt = Text(value, "importedAt");
        entry.packId = Text(value, "packId");

        for (const auto& id : Array(value, "presetIds"))
        {
            if (id.is_string())
            {
                entry.presetIds.push_back(id.get<std::string>());
            }
        }

        entry.resourceCount = Array(value, "resources").size();
        entries.push_back(std::move(entry));
    }

    return entries;
}

std::optional<InstalledEntry> FindInstalled(const nlohmann::json& appSettings, const std::string& entryId)
{
    for (auto& entry : InstalledEntries(appSettings))
    {
        if (entry.id == entryId)
        {
            return entry;
        }
    }

    return std::nullopt;
}

std::string ItemIdForPreset(const nlohmann::json& appSettings, const std::string& presetId)
{
    const auto list = appSettings.is_object() ? appSettings.find(kInstalledSettingKey) : appSettings.end();

    if (presetId.empty() || !appSettings.is_object() || list == appSettings.end() || !list->is_array())
    {
        return {};
    }

    const std::string itemPrefix = ItemEntryId("");

    for (const auto& entry : *list)
    {
        if (!entry.is_object())
        {
            continue;
        }

        if (const auto items = entry.find("presetItems"); items != entry.end() && items->is_object())
        {
            if (const auto it = items->find(presetId); it != items->end() && it->is_string())
            {
                return it->get<std::string>();
            }
        }

        const auto id = Text(entry, "id");

        if (id.rfind(itemPrefix, 0) == 0)
        {
            for (const auto& value : Array(entry, "presetIds"))
            {
                if (value.is_string() && value.get<std::string>() == presetId)
                {
                    return id.substr(itemPrefix.size());
                }
            }
        }
    }

    return {};
}

// ── Display ─────────────────────────────────────────────────────────────────────

std::string FormatCount(std::int64_t count)
{
    if (count < 0)
    {
        return "0";
    }

    const auto scaled = [](double value, const char* suffix) {
        // Half up, as the web UI's toFixed does; printf may round a half to even.
        const bool whole = value >= 10.0;
        const double rounded = whole ? std::floor(value + 0.5) : std::floor(value * 10.0 + 0.5) / 10.0;
        char text[32];
        std::snprintf(text, sizeof(text), whole ? "%.0f" : "%.1f", rounded);
        std::string formatted = text;

        if (formatted.size() > 2 && formatted.compare(formatted.size() - 2, 2, ".0") == 0)
        {
            formatted.resize(formatted.size() - 2);
        }

        return formatted + suffix;
    };

    if (count >= 1'000'000)
    {
        return scaled(static_cast<double>(count) / 1'000'000.0, "M");
    }

    if (count >= 1'000)
    {
        return scaled(static_cast<double>(count) / 1'000.0, "K");
    }

    return std::to_string(count);
}

std::string NormalizeHandle(const std::string& handle)
{
    auto value = Trimmed(handle);
    value.erase(0, value.find_first_not_of('@') == std::string::npos ? value.size() : value.find_first_not_of('@'));

    if (value.size() < 2 || value.size() > 64)
    {
        return {};
    }

    for (const unsigned char ch : value)
    {
        if (!(std::isalnum(ch) || ch == '.' || ch == '_' || ch == '-'))
        {
            return {};
        }
    }

    return "@" + value;
}

const std::vector<std::string>& StandardTags()
{
    static const std::vector<std::string> tags(shared::kStandardPresetTags.begin(), shared::kStandardPresetTags.end());
    return tags;
}

std::string CreatorLine(const Tone& tone)
{
    const auto& name = tone.creatorName;
    const auto& handle = tone.creatorHandle;

    if (!name.empty() && !handle.empty() && name != handle)
    {
        return name + " (" + handle + ")";
    }

    return name.empty() ? handle : name;
}

std::string ModerationLabel(const std::string& status)
{
    std::string label;
    bool space = false;

    for (const char c : Trimmed(status))
    {
        if (c == ' ' || c == '_' || c == '	')
        {
            space = !label.empty();
            continue;
        }

        if (space)
        {
            label += ' ';
            space = false;
        }

        label += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return label == "approved" ? std::string() : label;
}

std::string NoMatchText(const std::string& query, const std::string& tag)
{
    const auto q = Trimmed(query);
    return Tr("toneSharing.noCommunityPresetsMatch",
              {{"searchQuery", (q.empty() ? std::string() : " \"" + q + "\"")},
               {"tagFilter", (tag.empty() ? std::string() : Tr("toneSharing.withTheTag", {{"tagFilter", tag}}))}});
}

std::string LoadedText(std::size_t loaded, bool more)
{
    if (loaded == 0)
    {
        return {};
    }

    return std::to_string(loaded) + " loaded" + (more ? "" : ", end of results");
}

std::string MissingModelsNotice(std::size_t presetCount, const std::vector<std::string>& missing)
{
    std::string names;

    for (const auto& name : missing)
    {
        names += (names.empty() ? "" : ", ") + name;
    }

    return Tr("presets.butTheseModelsCouldNot",
              {{"importedSummary", (presetCount == 1 ? std::string(Tr("toneSharing.thePresetWasImported"))
                                                     : Tr("common.presetsImported", {{"count", presetCount}}))},
               {"count", missing.size()},
               {"names", names}});
}

namespace
{
std::string LowerTrimmed(std::string s)
{
    s = Trimmed(std::move(s));
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

int TitleMatchRank(const std::string& status)
{
    if (status == "approved")
    {
        return 0;
    }

    if (status == "pending_review")
    {
        return 1;
    }

    if (status == "draft")
    {
        return 2;
    }

    if (status == "rejected")
    {
        return 3;
    }

    return 1;
}

std::string NormalizeNamGearCategory(std::string raw)
{
    raw = LowerTrimmed(std::move(raw));

    if (raw.empty())
    {
        return {};
    }

    if (raw == "full-rig" || raw == "full rig" || raw == "fullrig" || raw == "amp+cab" || raw == "amp-cab" ||
        raw == "amp_cab" || raw == "amp and cab" || raw == "rig" || raw == "combo")
    {
        return "full-rig";
    }

    if (raw == "pedal" || raw == "drive" || raw == "overdrive" || raw == "distortion" || raw == "fuzz" ||
        raw == "boost")
    {
        return "pedal";
    }

    if (raw == "preamp")
    {
        return "preamp";
    }

    if (raw == "amp" || raw == "head" || raw == "amplifier")
    {
        return "amp";
    }

    if (raw == "cab" || raw == "cabinet" || raw == "ir" || raw == "speaker")
    {
        return "cab";
    }

    return {};
}

bool IsNamEffectType(const std::string& type)
{
    return type == EffectGuids::kAmpNam || type == EffectGuids::kAmpNamOptimized || type == EffectGuids::kAmpNamBlend ||
           type == EffectGuids::kFxNam;
}

bool IsDriveOrAmpType(const std::string& type)
{
    return type == EffectGuids::kOverdrive || type == EffectGuids::kDistortion ||
           type == EffectGuids::kMultibandDistortion || type == EffectGuids::kFuzz || type == EffectGuids::kAmpBuiltin;
}

const LibraryResource* LookupResource(const ClientState& state, const std::string& type, const std::string& id)
{
    if (id.empty())
    {
        return nullptr;
    }

    const auto it = state.resources.find(type);

    if (it == state.resources.end())
    {
        return nullptr;
    }

    for (const auto& entry : it->second)
    {
        if (entry.id == id)
        {
            return &entry;
        }
    }

    return nullptr;
}

std::string MapString(const std::map<std::string, std::string>& map, const char* key)
{
    const auto it = map.find(key);
    return it != map.end() ? it->second : std::string{};
}

std::string ClassifyNamResource(const GraphNode& node, std::size_t index, const ClientState& state)
{
    if (index >= node.resources.size())
    {
        return {};
    }

    const auto& res = node.resources[index];

    if (res.resourceId.empty() && res.filePath.empty())
    {
        return {};
    }

    const LibraryResource* library = LookupResource(state, "nam", res.resourceId);
    const nlohmann::json emptyMeta = nlohmann::json::object();
    const nlohmann::json& meta = (library && library->metadata.is_object()) ? library->metadata : emptyMeta;

    std::string gearType =
        LowerTrimmed(!Text(meta, "gear_type").empty() ? Text(meta, "gear_type") : MapString(res.source, "gear_type"));

    for (char& ch : gearType)
    {
        if (ch == ' ' || ch == '-')
        {
            ch = '_';
        }
    }

    const std::string providerCategory =
        LowerTrimmed(!Text(meta, "tone3000Category").empty() ? Text(meta, "tone3000Category") : Text(meta, "gear"));

    if (gearType == "studio" || providerCategory == "outboard")
    {
        return "studio";
    }

    const std::string rawCategory =
        library && !library->category.empty()
            ? library->category
            : (!Text(meta, "gear").empty() ? Text(meta, "gear") : MapString(res.source, "category"));
    const std::string category = NormalizeNamGearCategory(rawCategory);

    if (category == "cab")
    {
        return {};
    }

    if (!category.empty())
    {
        return category;
    }

    if (gearType.find("cab") != std::string::npos)
    {
        return "full-rig";
    }

    if (gearType == "pedal")
    {
        return "pedal";
    }

    if (gearType == "preamp")
    {
        return "preamp";
    }

    if (gearType == "amp" || gearType == "pedal_amp")
    {
        return "amp";
    }

    return {};
}

std::vector<std::string> NamClasses(const GraphNode& node, const ClientState& state)
{
    const std::size_t count = std::max<std::size_t>(1, node.resources.size());
    std::vector<std::string> classes;
    classes.reserve(count);

    for (std::size_t i = 0; i < count; ++i)
    {
        classes.push_back(ClassifyNamResource(node, i, state));
    }

    return classes;
}

bool IsCabStageNode(const GraphNode& node, const ClientState& state)
{
    if (node.type == EffectGuids::kCabSimple)
    {
        return true;
    }

    if (node.type == EffectGuids::kCabIr)
    {
        if (node.resources.empty() || (node.resources[0].resourceId.empty() && node.resources[0].filePath.empty()))
        {
            return false;
        }

        const auto& res = node.resources[0];
        const LibraryResource* library = LookupResource(state, "ir", res.resourceId);
        const std::string category =
            LowerTrimmed(library && !library->category.empty() ? library->category : MapString(res.source, "category"));
        return category != "reverb";
    }

    if (IsNamEffectType(node.type))
    {
        const auto classes = NamClasses(node, state);
        return std::find(classes.begin(), classes.end(), "full-rig") != classes.end();
    }

    return false;
}

bool IsGainStageNode(const GraphNode& node, const ClientState& state)
{
    if (IsDriveOrAmpType(node.type))
    {
        return true;
    }

    if (IsNamEffectType(node.type))
    {
        for (const auto& cls : NamClasses(node, state))
        {
            if (cls == "pedal" || cls == "preamp" || cls == "amp" || cls == "full-rig")
            {
                return true;
            }
        }
    }

    return false;
}

std::string DescribeGainStage(const GraphNode& node, const ClientState& state)
{
    if (node.type == EffectGuids::kAmpBuiltin)
    {
        return Tr("effects.anAmp");
    }

    if (IsNamEffectType(node.type))
    {
        const auto classes = NamClasses(node, state);

        if (std::find(classes.begin(), classes.end(), "pedal") != classes.end())
        {
            return Tr("effects.aPedalModel");
        }

        if (std::find(classes.begin(), classes.end(), "full-rig") != classes.end())
        {
            return Tr("effects.aFullRigModel");
        }

        return Tr("effects.anAmpModel");
    }

    return Tr("effects.aDrive");
}

std::string DescribeCabStage(const GraphNode& node)
{
    return IsNamEffectType(node.type) ? Tr("effects.theFullRigModel") : Tr("effects.theCab");
}

std::vector<SignalChainIssue> FindIssuesInGraph(const SignalGraph& graph, const ClientState& state,
                                                const std::string& sceneTitle)
{
    std::unordered_map<std::string, const GraphNode*> nodeById;
    std::unordered_map<std::string, std::vector<std::string>> outgoing;

    for (const auto& node : graph.nodes)
    {
        nodeById[node.id] = &node;
    }

    for (const auto& edge : graph.edges)
    {
        if (!edge.from.empty() && !edge.to.empty())
        {
            outgoing[edge.from].push_back(edge.to);
        }
    }

    std::vector<SignalChainIssue> issues;
    std::unordered_set<std::string> reported;

    for (const auto& cab : graph.nodes)
    {
        if (!IsCabStageNode(cab, state))
        {
            continue;
        }

        std::unordered_set<std::string> visited{cab.id};
        std::queue<std::string> queue;
        queue.push(cab.id);

        while (!queue.empty())
        {
            const std::string current = std::move(queue.front());
            queue.pop();
            const auto outIt = outgoing.find(current);

            if (outIt == outgoing.end())
            {
                continue;
            }

            for (const auto& targetId : outIt->second)
            {
                if (!visited.insert(targetId).second)
                {
                    continue;
                }

                queue.push(targetId);
                const auto nodeIt = nodeById.find(targetId);

                if (nodeIt == nodeById.end() || reported.count(targetId) > 0 ||
                    !IsGainStageNode(*nodeIt->second, state))
                {
                    continue;
                }

                const GraphNode& node = *nodeIt->second;
                reported.insert(node.id);
                const std::string nodeName = NodeDisplayName(state, node);
                const std::string cabNodeName = NodeDisplayName(state, cab);
                const std::string where =
                    sceneTitle.empty() ? std::string{} : (Tr("common.inScene", {{"sceneTitle", sceneTitle}}));

                SignalChainIssue issue;
                issue.nodeId = node.id;
                issue.nodeName = nodeName;
                issue.cabNodeId = cab.id;
                issue.cabNodeName = cabNodeName;
                issue.sceneTitle = sceneTitle;
                issue.message = Tr("effects.isAfterDrivesAndAmps", {{"nodeName", nodeName},
                                                                    {"node", DescribeGainStage(node, state)},
                                                                    {"cab", DescribeCabStage(cab)},
                                                                    {"cabNodeName", cabNodeName},
                                                                    {"where", where}});
                issues.push_back(std::move(issue));
            }
        }
    }

    return issues;
}
} // namespace

std::optional<PublishedItemMatch> FindPublishedItemForPreset(const std::string& presetId, const std::string& presetName,
                                                             const std::vector<Tone>& myItems, bool includeRejected)
{
    if (!presetId.empty())
    {
        for (const auto& item : myItems)
        {
            if (item.sourcePresetId == presetId)
            {
                return PublishedItemMatch{item, PublishedItemMatch::Kind::Preset};
            }
        }
    }

    const std::string wanted = LowerTrimmed(!presetName.empty() ? presetName : presetId);

    if (wanted.empty())
    {
        return std::nullopt;
    }

    std::vector<const Tone*> candidates;

    for (const auto& item : myItems)
    {
        if (!item.sourcePresetId.empty() || LowerTrimmed(item.title) != wanted)
        {
            continue;
        }

        if (!includeRejected && item.moderationStatus == "rejected")
        {
            continue;
        }

        candidates.push_back(&item);
    }

    if (candidates.empty())
    {
        return std::nullopt;
    }

    std::stable_sort(candidates.begin(), candidates.end(), [](const Tone* a, const Tone* b) {
        return TitleMatchRank(a->moderationStatus) < TitleMatchRank(b->moderationStatus);
    });
    return PublishedItemMatch{*candidates.front(), PublishedItemMatch::Kind::Title};
}

std::optional<Tone> FindPackByTitle(const std::string& title, const std::vector<Tone>& myPacks)
{
    const std::string wanted = LowerTrimmed(title);

    if (wanted.empty())
    {
        return std::nullopt;
    }

    for (const auto& pack : myPacks)
    {
        if (LowerTrimmed(pack.title) == wanted)
        {
            return pack;
        }
    }

    return std::nullopt;
}

bool HasPublishableSignalChain(const Preset& preset)
{
    bool hasInput = false;
    bool hasOutput = false;
    bool hasEffect = false;

    for (const auto& node : preset.graph.nodes)
    {
        if (node.type == kNodeTypeInput)
        {
            hasInput = true;
        }
        else if (node.type == kNodeTypeOutput)
        {
            hasOutput = true;
        }
        else
        {
            hasEffect = true;
        }
    }

    return hasInput && hasOutput && hasEffect;
}

std::vector<SignalChainIssue> ValidatePresetSignalChain(const Preset& preset, const ClientState& state)
{
    std::vector<SignalChainIssue> issues;
    std::unordered_set<std::string> seen;

    const auto add = [&](std::vector<SignalChainIssue> found) {
        for (auto& issue : found)
        {
            const std::string key = issue.cabNodeId + ">" + issue.nodeId;

            if (seen.insert(key).second)
            {
                issues.push_back(std::move(issue));
            }
        }
    };

    add(FindIssuesInGraph(preset.graph, state, {}));

    for (const auto& scene : preset.scenes)
    {
        add(FindIssuesInGraph(scene.graph, state, !scene.title.empty() ? scene.title : scene.id));
    }

    return issues;
}

std::string SummarizeSignalChainIssues(const std::vector<SignalChainIssue>& issues)
{
    if (issues.empty())
    {
        return {};
    }

    if (issues.size() == 1)
    {
        return issues[0].message;
    }

    const std::size_t extra = issues.size() - 1;
    return Tr("toneSharing.moreChainProblems", {{"message", issues[0].message}, {"count", extra}});
}

std::optional<LocalPublishConsent> ReadLocalPublishConsent(const nlohmann::json& appSettings)
{
    if (!appSettings.is_object())
    {
        return std::nullopt;
    }

    const auto it = appSettings.find(kPublishConsentSettingKey);

    if (it == appSettings.end() || !it->is_object())
    {
        return std::nullopt;
    }

    LocalPublishConsent out;
    out.version = Integer(*it, "version");
    out.acceptedAt = Text(*it, "acceptedAt");
    out.userId = Text(*it, "userId");

    if (out.acceptedAt.empty() || out.version <= 0)
    {
        return std::nullopt;
    }

    return out;
}

bool IsPresetRepublishBlocked(const nlohmann::json& appSettings, const std::string& presetId)
{
    return !presetId.empty() && !ItemIdForPreset(appSettings, presetId).empty();
}
} // namespace guitarfx::uiclient::tones
