// What the Tone 3000 tab's Discover view and tone pages read from Tone3000 and work out from it
// (Tone3000.h's listing fields, creators and paths; TonesBrowse.h's Discover and tone page model),
// as the web UI's tone3000Api.ts, tone3000DiscoverModel.ts and tone3000TonePageModel.ts.

#include "uiclient/Tone3000.h"
#include "uiclient/ToneSharing.h"
#include "uiclient/TonesBrowse.h"

#include <algorithm>
#include <array>
#include <cctype>
#include <regex>
#include <set>

namespace guitarfx::uiclient
{
namespace
{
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

    return {};
}

std::int64_t Number(const nlohmann::json& object, const char* key)
{
    const auto it = object.find(key);
    return it != object.end() && it->is_number() ? it->get<std::int64_t>() : 0;
}

std::string Trim(const std::string& text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    return first == std::string::npos ? std::string()
                                      : text.substr(first, text.find_last_not_of(" \t\r\n") - first + 1);
}

std::string Lower(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

std::string Upper(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::toupper(c)); });
    return text;
}

/// An http(s) picture URL, or nothing: no other scheme is drawn.
std::string PictureUrl(const std::string& value)
{
    const auto url = Trim(value);
    return url.rfind("https://", 0) == 0 || url.rfind("http://", 0) == 0 ? url : std::string();
}

std::string StripAt(std::string name)
{
    name = Trim(name);
    name.erase(0, name.find_first_not_of('@'));
    return Trim(name);
}

/// "1,234 models", "1 model".
std::string Plural(std::int64_t count, const std::string& noun)
{
    return tone3000::FormatCount(count) + " " + noun + (count == 1 ? "" : "s");
}

std::string FormatOf(const tone3000::Tone& tone)
{
    return Lower(!tone.format.empty() ? tone.format : tone.platform);
}

/// The days since 1970-01-01 as a year and the day of that year (0 the first), by the civil
/// calendar (H. Hinnant's days_from_civil, inverted).
std::pair<int, int> YearAndDay(long long days)
{
    const auto daysFromCivil = [](long long y, unsigned m, unsigned d) {
        y -= m <= 2 ? 1 : 0;
        const long long era = (y >= 0 ? y : y - 399) / 400;
        const auto yoe = static_cast<unsigned>(y - era * 400);
        const unsigned doy = (153 * (m > 2 ? m - 3 : m + 9) + 2) / 5 + d - 1;
        const unsigned doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        return era * 146097 + static_cast<long long>(doe) - 719468;
    };

    const long long z = days + 719468;
    const long long era = (z >= 0 ? z : z - 146096) / 146097;
    const auto doe = static_cast<unsigned>(z - era * 146097);
    const unsigned yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    const unsigned doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    const unsigned mp = (5 * doy + 2) / 153;
    const unsigned m = mp < 10 ? mp + 3 : mp - 9;
    const long long y = static_cast<long long>(yoe) + era * 400 + (m <= 2 ? 1 : 0);
    return {static_cast<int>(y), static_cast<int>(days - daysFromCivil(y, 1, 1))};
}
} // namespace

// ── Tone3000.h: listings, creators and paths ─────────────────────────────────────

namespace tone3000
{
std::string TonesSearchPath(const SearchQuery& search)
{
    auto path =
        TonesSearchPath(search.query, search.gear, search.sort, search.architecture, search.page, search.pageSize);

    if (!search.creators.empty())
    {
        path += "&creators=" + tones::EncodeQueryValue(search.creators);
    }

    return path;
}

std::string TrendingPath(const std::string& gear)
{
    return gear.empty() ? std::string("/tones/trending") : "/tones/trending?gear=" + tones::EncodeQueryValue(gear);
}

std::string UsersPath(const std::string& sort, int pageSize)
{
    return "/users?sort=" + tones::EncodeQueryValue(sort) + "&page=1&page_size=" + std::to_string(pageSize);
}

void ParseToneListing(const nlohmann::json& t, Tone& tone)
{
    tone.format = Text(t, "format");

    // Listings name the format rather than the platform; the rest of the UI reads the platform.
    if (tone.platform.empty())
    {
        tone.platform = tone.format;
    }

    tone.url = PictureUrl(Text(t, "url"));
    tone.publishedAt = Text(t, "published_at");

    if (tone.publishedAt.empty())
    {
        tone.publishedAt = Text(t, "created_at");
    }

    tone.a1ModelsCount = static_cast<int>(Number(t, "a1_models_count"));
    tone.a2ModelsCount = static_cast<int>(Number(t, "a2_models_count"));
    tone.favorites = std::max<std::int64_t>(0, Number(t, "favorites_count"));

    if (const auto user = t.find("user"); user != t.end() && user->is_object())
    {
        tone.creatorAvatarUrl = PictureUrl(Text(*user, "avatar_url"));
        const auto verified = user->find("is_verified");
        tone.creatorVerified = verified != user->end() && verified->is_boolean() && verified->get<bool>();
    }

    if (const auto makes = t.find("makes"); makes != t.end() && makes->is_array())
    {
        for (const auto& make : *makes)
        {
            if (auto name = make.is_object() ? Trim(Text(make, "name")) : std::string(); !name.empty())
            {
                tone.makes.push_back(std::move(name));
            }
        }
    }
}

Page<User> ParseUsers(const nlohmann::json& body)
{
    Page<User> page;
    const nlohmann::json* list = &body;

    if (body.is_object())
    {
        const auto it = body.find("data");
        list = it != body.end() ? &*it : &body;
    }

    if (!list->is_array())
    {
        return page;
    }

    for (const auto& u : *list)
    {
        if (!u.is_object() || !u.contains("username") || !u["username"].is_string())
        {
            continue;
        }

        User user;
        user.id = Text(u, "id");
        user.username = Text(u, "username");
        user.displayName = Trim(Text(u, "display_name"));

        if (user.displayName.empty())
        {
            user.displayName = Trim(Text(u, "name"));
        }

        user.avatarUrl = PictureUrl(Text(u, "avatar_url"));
        user.bio = Text(u, "bio");
        const auto verified = u.find("is_verified");
        user.verified = verified != u.end() && verified->is_boolean() && verified->get<bool>();
        user.tonesCount = static_cast<int>(Number(u, "tones_count"));
        user.downloads = std::max<std::int64_t>(0, Number(u, "downloads_count"));
        page.items.push_back(std::move(user));
    }

    return page;
}
} // namespace tone3000

// ── TonesBrowse.h: Discover ──────────────────────────────────────────────────────

Tone3000DiscoverData BuildTone3000Discover(const Tone3000DiscoverAnswers& answers, const std::string& suggestionGear,
                                           std::chrono::system_clock::time_point now)
{
    Tone3000DiscoverData data;
    data.suggestionGear = suggestionGear;
    data.fetchedAt = now;

    if (answers.trending)
    {
        for (const auto& tone : *answers.trending)
        {
            if (IsLoadableTone3000Tone(tone) && data.trending.size() < 10)
            {
                data.trending.push_back(tone);
            }
        }
    }

    if (answers.suggestions)
    {
        std::copy_if(answers.suggestions->begin(), answers.suggestions->end(), std::back_inserter(data.suggestions),
                     IsLoadableTone3000Tone);
    }

    data.creatorsFailed = !answers.creators;

    if (answers.creators)
    {
        std::copy_if(answers.creators->begin(), answers.creators->end(), std::back_inserter(data.creators),
                     [](const tone3000::User& user) { return !StripAt(user.username).empty(); });
    }

    return data;
}

const std::vector<std::string>& Tone3000SuggestionGears()
{
    static const std::vector<std::string> gears{"cab", "pedal", "outboard", "space", "amp"};
    return gears;
}

std::string PickTone3000SuggestionGear(std::chrono::system_clock::time_point now)
{
    using Days = std::chrono::duration<long long, std::ratio<86400>>;
    const long long day = std::chrono::floor<Days>(now.time_since_epoch()).count();
    const auto& gears = Tone3000SuggestionGears();
    const auto size = static_cast<int>(gears.size());
    return gears[static_cast<std::size_t>(((YearAndDay(day).second % size) + size) % size)];
}

bool IsLoadableTone3000Tone(const tone3000::Tone& tone)
{
    const auto format = FormatOf(tone);
    return format.empty() || format == "nam" || format == "ir";
}

bool IsTone3000IrTone(const tone3000::Tone& tone)
{
    return FormatOf(tone) == "ir" || tone.gear == "cab" || tone.gear == "space";
}

std::vector<tone3000::Tone> OrderTone3000Suggestions(const std::vector<tone3000::Tone>& suggestions,
                                                     const std::function<bool(const tone3000::Tone&)>& isInLibrary,
                                                     const std::vector<tone3000::Tone>& exclude)
{
    std::set<std::string> excluded;

    for (const auto& tone : exclude)
    {
        excluded.insert(tone.id);
    }

    std::vector<tone3000::Tone> fresh, owned;

    for (const auto& tone : suggestions)
    {
        if (excluded.count(tone.id) == 0)
        {
            (isInLibrary(tone) ? owned : fresh).push_back(tone);
        }
    }

    fresh.insert(fresh.end(), owned.begin(), owned.end());
    return fresh;
}

std::string DescribeTone3000Gear(const std::string& gear)
{
    static const std::array<std::pair<const char*, const char*>, 9> kLabels{{
        {"amp", "Amp"},
        {"amp-cab", "Full rig"},
        {"full-rig", "Full rig"},
        {"pedal", "Pedal"},
        {"outboard", "Preamp"},
        {"cab", "Cab IR"},
        {"space", "Room IR"},
        {"ir", "IR"},
        {"experimental", "Experimental"},
    }};
    const auto key = Lower(gear);

    for (const auto& [id, label] : kLabels)
    {
        if (key == id)
        {
            return label;
        }
    }

    if (key.empty())
    {
        return "Tone";
    }

    auto label = key;
    label[0] = static_cast<char>(std::toupper(static_cast<unsigned char>(label[0])));
    return label;
}

std::string DescribeTone3000GearPlural(const std::string& gear)
{
    if (gear == "cab")
    {
        return "cab IRs";
    }

    if (gear == "space")
    {
        return "room IRs";
    }

    if (gear == "outboard")
    {
        return "preamps";
    }

    if (gear == "amp-cab" || gear == "full-rig")
    {
        return "full rigs";
    }

    return Lower(DescribeTone3000Gear(gear)) + "s";
}

std::string DescribeTone3000Contents(const tone3000::Tone& tone)
{
    const int models = std::max(0, tone.modelsCount);

    if (IsTone3000IrTone(tone))
    {
        return Plural(tone.irsCount > 0 ? tone.irsCount : models, "IR");
    }

    auto text = Plural(models, "model");

    if (tone.a2ModelsCount > 0)
    {
        text += " \xC2\xB7 A2";
    }
    else if (tone.a1ModelsCount > 0)
    {
        text += " \xC2\xB7 A1";
    }

    return text;
}

std::string Tone3000CreatorLabel(const tone3000::Tone& tone)
{
    // ParseTone falls back to the username for the name, so a leading @ is stripped here too.
    auto name = StripAt(tone.creatorName);

    if (name.empty())
    {
        name = StripAt(tone.creatorUsername);
    }

    return name.empty() ? std::string("community") : name;
}

std::string Tone3000CreatorLabel(const tone3000::User& user)
{
    if (!Trim(user.displayName).empty())
    {
        return Trim(user.displayName);
    }

    const auto name = StripAt(user.username);
    return name.empty() ? std::string("community") : name;
}

std::string Tone3000CreatorUsername(const tone3000::Tone& tone)
{
    return StripAt(tone.creatorUsername);
}

std::string Tone3000BackLabel(const tone3000::Tone* previous, Tone3000Mode mode, const std::string& creatorLabel)
{
    if (previous)
    {
        const auto title = Trim(previous->title);
        return "Back to " + (title.empty() ? std::string("the last tone") : title);
    }

    switch (mode)
    {
    case Tone3000Mode::Discover:
        return "Back to Discover";
    case Tone3000Mode::Favourites:
        return "Back to favourites";
    default:
        return creatorLabel.empty() ? std::string("Back to results") : "Back to " + creatorLabel;
    }
}

// ── TonesBrowse.h: a tone's page ─────────────────────────────────────────────────

std::optional<Tone3000SimilarSearch> PickTone3000SimilarSearch(const tone3000::Tone& tone)
{
    for (const auto& make : tone.makes)
    {
        if (const auto name = Trim(make); !name.empty())
        {
            return Tone3000SimilarSearch{name, {}, name};
        }
    }

    // Tags that say nothing about the sound: formats, architectures, sizes.
    static const std::set<std::string> kGeneric{"nam",      "ir",   "irs",     "a1",   "a2",      "aida-x",  "aidax",
                                                "standard", "lite", "feather", "nano", "capture", "captures"};

    for (const auto& tag : tone.tags)
    {
        if (const auto name = Trim(tag); !name.empty() && kGeneric.count(Lower(name)) == 0)
        {
            // Searches take full-rig for what listings call amp-cab.
            return Tone3000SimilarSearch{name, tone.gear == "amp-cab" ? std::string("full-rig") : tone.gear, name};
        }
    }

    return std::nullopt;
}

std::vector<std::vector<Tone3000TextRun>> Tone3000DescriptionParagraphs(const std::string& text)
{
    std::string normalised;
    normalised.reserve(text.size());

    for (std::size_t i = 0; i < text.size(); ++i)
    {
        if (text[i] == '\r')
        {
            normalised += '\n';

            if (i + 1 < text.size() && text[i + 1] == '\n')
            {
                ++i;
            }
        }
        else
        {
            normalised += text[i];
        }
    }

    normalised = Trim(normalised);
    std::vector<std::vector<Tone3000TextRun>> paragraphs;

    if (normalised.empty())
    {
        return paragraphs;
    }

    static const std::regex kBlankLines("\\n{2,}");
    static const std::regex kUrl(R"(\bhttps?://[^\s<>"']+[^\s<>"'.,;:!?)\]])");

    for (std::sregex_token_iterator it(normalised.begin(), normalised.end(), kBlankLines, -1), end; it != end; ++it)
    {
        const std::string paragraph = *it;
        std::vector<Tone3000TextRun> runs;

        // Plain text with its line breaks as runs of their own.
        const auto addText = [&runs](const std::string& plain) {
            std::size_t start = 0;

            for (auto nl = plain.find('\n');; nl = plain.find('\n', start))
            {
                const auto piece = plain.substr(start, nl == std::string::npos ? std::string::npos : nl - start);

                if (!piece.empty())
                {
                    runs.push_back({piece});
                }

                if (nl == std::string::npos)
                {
                    break;
                }

                runs.push_back({{}, false, true});
                start = nl + 1;
            }
        };

        std::size_t last = 0;

        for (std::sregex_iterator m(paragraph.begin(), paragraph.end(), kUrl), mEnd; m != mEnd; ++m)
        {
            addText(paragraph.substr(last, static_cast<std::size_t>(m->position()) - last));
            runs.push_back({m->str(), true});
            last = static_cast<std::size_t>(m->position() + m->length());
        }

        addText(paragraph.substr(last));

        if (!runs.empty())
        {
            paragraphs.push_back(std::move(runs));
        }
    }

    return paragraphs;
}

std::string NormaliseTone3000Licence(const std::string& licence)
{
    std::string id;
    bool gap = false;

    for (const char c : Lower(Trim(licence)))
    {
        if (c == ' ' || c == '\t' || c == '_' || c == '\n' || c == '\r')
        {
            gap = true;
            continue;
        }

        if (gap && !id.empty())
        {
            id += '-';
        }

        gap = false;
        id += c;
    }

    return id == "cco" || id == "cc-0" ? std::string("cc0") : id;
}

std::string DescribeTone3000Licence(const std::string& licence)
{
    const auto id = NormaliseTone3000Licence(licence);

    if (id.empty())
    {
        return {};
    }

    if (id == "t3k")
    {
        return "Tone3000 licence";
    }

    if (id == "cc0")
    {
        return "CC0";
    }

    if (id.rfind("cc-", 0) == 0)
    {
        return "CC " + Upper(id.substr(3));
    }

    return Upper(id);
}

std::string Tone3000LicenceUrl(const std::string& licence)
{
    static const std::array<std::pair<const char*, const char*>, 7> kCreativeCommons{{
        {"cc0", "https://creativecommons.org/publicdomain/zero/1.0/"},
        {"cc-by", "https://creativecommons.org/licenses/by/4.0/"},
        {"cc-by-sa", "https://creativecommons.org/licenses/by-sa/4.0/"},
        {"cc-by-nd", "https://creativecommons.org/licenses/by-nd/4.0/"},
        {"cc-by-nc", "https://creativecommons.org/licenses/by-nc/4.0/"},
        {"cc-by-nc-sa", "https://creativecommons.org/licenses/by-nc-sa/4.0/"},
        {"cc-by-nc-nd", "https://creativecommons.org/licenses/by-nc-nd/4.0/"},
    }};
    const auto id = NormaliseTone3000Licence(licence);

    for (const auto& [key, url] : kCreativeCommons)
    {
        if (id == key)
        {
            return url;
        }
    }

    return {};
}

std::string DescribeTone3000Published(const tone3000::Tone& tone)
{
    // The date part of an ISO 8601 stamp, "2026-09-01T...".
    const auto& raw = tone.publishedAt;

    if (raw.size() < 10 || raw[4] != '-' || raw[7] != '-')
    {
        return {};
    }

    const auto digits = [&raw](std::size_t at, std::size_t count) {
        int value = 0;

        for (std::size_t i = at; i < at + count; ++i)
        {
            if (!std::isdigit(static_cast<unsigned char>(raw[i])))
            {
                return -1;
            }

            value = value * 10 + (raw[i] - '0');
        }

        return value;
    };

    const int year = digits(0, 4), month = digits(5, 2), day = digits(8, 2);

    if (year < 0 || month < 1 || month > 12 || day < 1 || day > 31)
    {
        return {};
    }

    static const std::array<const char*, 12> kMonths{"Jan", "Feb", "Mar", "Apr", "May", "Jun",
                                                     "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"};
    return std::to_string(day) + " " + kMonths[static_cast<std::size_t>(month - 1)] + " " + std::to_string(year);
}

std::string DescribeTone3000ModelFacts(const tone3000::Model& model)
{
    std::string facts = model.architecture == "2" ? "A2" : model.architecture == "1" ? "A1" : "";

    // The web's text-transform: capitalize.
    if (!model.size.empty() && Lower(model.size) != "custom")
    {
        auto size = model.size;
        bool start = true;

        for (auto& c : size)
        {
            c = start ? static_cast<char>(std::toupper(static_cast<unsigned char>(c))) : c;
            start = c == ' ' || c == '-';
        }

        facts += (facts.empty() ? "" : " \xC2\xB7 ") + size;
    }

    return facts;
}

std::set<std::string> InitialTone3000ModelSelection(const std::vector<tone3000::Model>& models,
                                                    const std::set<std::string>& imported)
{
    std::set<std::string> missing, all;

    for (const auto& model : models)
    {
        all.insert(model.id);

        if (imported.count(model.id) == 0)
        {
            missing.insert(model.id);
        }
    }

    return missing.empty() ? all : missing;
}

std::optional<Tone3000RowRequest> Tone3000RowRequestFor(Tone3000RowKind kind, const tone3000::Tone& tone)
{
    Tone3000RowRequest request;
    request.search.page = 1;
    request.search.pageSize = kTone3000RowSize + 1;
    request.search.sort = "downloads-all-time";

    if (kind == Tone3000RowKind::Creator)
    {
        const auto username = Tone3000CreatorUsername(tone);

        if (username.empty())
        {
            return std::nullopt;
        }

        request.search.creators = username;
        request.key = "creator:" + Lower(username);
        return request;
    }

    const auto similar = PickTone3000SimilarSearch(tone);

    if (!similar)
    {
        return std::nullopt;
    }

    request.search.query = similar->query;
    request.search.gear = similar->gear;
    request.key = "similar:" + Lower(similar->query) + "|" + similar->gear;
    return request;
}

std::vector<tone3000::Tone> Tone3000RowTones(const std::vector<tone3000::Tone>& tones, const std::string& toneId)
{
    std::vector<tone3000::Tone> shown;

    for (const auto& tone : tones)
    {
        if (tone.id != toneId && IsLoadableTone3000Tone(tone) && shown.size() < kTone3000RowSize)
        {
            shown.push_back(tone);
        }
    }

    return shown;
}

std::optional<std::vector<tone3000::Tone>> Tone3000RowCache::Find(const std::string& key,
                                                                  std::chrono::system_clock::time_point now)
{
    const auto it = std::find_if(mEntries.begin(), mEntries.end(), [&key](const Entry& e) { return e.key == key; });

    if (it == mEntries.end())
    {
        return std::nullopt;
    }

    if (!Tone3000ResultsCache::IsFresh(it->fetchedAt, now))
    {
        mEntries.erase(it);
        return std::nullopt;
    }

    return it->tones;
}

void Tone3000RowCache::Store(const std::string& key, std::vector<tone3000::Tone> tones,
                             std::chrono::system_clock::time_point now)
{
    std::erase_if(mEntries, [&key](const Entry& e) { return e.key == key; });
    mEntries.push_back({key, std::move(tones), now});

    while (mEntries.size() > kMaxEntries)
    {
        mEntries.pop_front();
    }
}

void Tone3000RowCache::Clear()
{
    mEntries.clear();
}
} // namespace guitarfx::uiclient
