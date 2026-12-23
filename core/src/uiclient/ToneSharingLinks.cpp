// ToneSharingLinks.cpp - The addresses half of ToneSharing.h: the service's paths, a tone's share
// link, and reading a link someone pasted.

#include "uiclient/ToneSharing.h"

#include "uiclient/ToneSharingDetail.h"

#include <algorithm>
#include <cctype>
#include <cstdio>
#include <optional>
#include <string>
#include <utility>

namespace guitarfx::uiclient::tones
{
using namespace detail;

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

std::string ItemPresetPath(const std::string& itemId)
{
    return ItemPath(itemId) + "/preset";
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
} // namespace guitarfx::uiclient::tones
