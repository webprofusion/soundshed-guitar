#pragma once

/**
 * LocalResourceIndexInternal.h — helpers shared by the LocalResourceIndex translation units
 * (LocalResourceIndex.cpp, LocalResourceIndexEdits.cpp, LocalResourceIndexQuery.cpp,
 * LocalResourceIndexSearch.cpp, LocalResourceIndexText.cpp). Not part of the index's public interface.
 */

#include "storage/LocalResourceIndex.h"

#include <sqlite3.h>

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdint>
#include <nlohmann/json.hpp>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

namespace guitarfx::storage::index_detail
{
inline std::int64_t NowEpochSeconds()
{
    return std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch())
        .count();
}

/// A text column as a view into SQLite's own buffer: valid until the statement is stepped,
/// reset or finalised.
inline std::string_view ColumnView(sqlite3_stmt* stmt, int col)
{
    const unsigned char* text = sqlite3_column_text(stmt, col);
    const int bytes = sqlite3_column_bytes(stmt, col);
    return text != nullptr && bytes > 0
               ? std::string_view(reinterpret_cast<const char*>(text), static_cast<std::size_t>(bytes))
               : std::string_view();
}

inline std::string ColumnText(sqlite3_stmt* stmt, int col)
{
    return std::string(ColumnView(stmt, col));
}

inline void BindText(sqlite3_stmt* stmt, int index, std::string_view text)
{
    sqlite3_bind_text(stmt, index, text.data(), static_cast<int>(text.size()), SQLITE_TRANSIENT);
}

inline nlohmann::json ParseJsonObject(const std::string& raw)
{
    if (raw.empty())
    {
        return nlohmann::json::object();
    }

    auto parsed = nlohmann::json::parse(raw, nullptr, false);
    return parsed.is_object() ? std::move(parsed) : nlohmann::json::object();
}

inline std::vector<std::string> ParseStringArray(const std::string& raw)
{
    std::vector<std::string> out;

    if (raw.empty())
    {
        return out;
    }

    auto parsed = nlohmann::json::parse(raw, nullptr, false);

    if (!parsed.is_array())
    {
        return out;
    }

    for (const auto& v : parsed)
    {
        if (v.is_string())
        {
            auto s = v.get<std::string>();

            if (!s.empty())
            {
                out.push_back(std::move(s));
            }
        }
    }

    return out;
}

inline std::string SafeDump(const nlohmann::json& j)
{
    return j.dump(-1, ' ', false, nlohmann::json::error_handler_t::replace);
}

inline std::string LowerAsciiStr(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

/// Lower case, with each run of whitespace as one space and none at either end.
inline std::string NormalizeTagStr(const std::string& raw)
{
    std::string out;
    bool inSpace = false;

    for (const char c : raw)
    {
        if (std::isspace(static_cast<unsigned char>(c)))
        {
            inSpace = true;
            continue;
        }

        if (inSpace && !out.empty())
        {
            out += ' ';
        }

        inSpace = false;
        out += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    }

    return out;
}

inline std::string TrimStr(const std::string& raw)
{
    const auto first = raw.find_first_not_of(" \t\r\n");

    if (first == std::string::npos)
    {
        return {};
    }

    return raw.substr(first, raw.find_last_not_of(" \t\r\n") - first + 1);
}

/// Canonical comparison key for a resource category ("amp", "Amps", "Amplifier" -> "amps";
/// "cab", "Cabinet IR" -> "cabs"; custom categories -> trimmed lowercase). Mirrors
/// `models_irs::SameCategory` and `resourceRow.ts::kindName`.
inline std::string CanonicalCategoryKey(const std::string& raw)
{
    const std::string trimmed = TrimStr(raw);

    if (trimmed.empty())
    {
        return {};
    }

    std::string alnum;
    alnum.reserve(trimmed.size());

    for (const unsigned char c : trimmed)
    {
        if (std::isalnum(c) != 0)
        {
            alnum += static_cast<char>(std::tolower(c));
        }
    }

    if (alnum == "amp" || alnum == "amps" || alnum == "amplifier" || alnum == "amplifiers")
    {
        return "amps";
    }

    if (alnum == "pedal" || alnum == "pedals")
    {
        return "pedals";
    }

    if (alnum == "preamp" || alnum == "preamps" || alnum == "preamplifier" || alnum == "preamplifiers" ||
        alnum == "outboard")
    {
        return "preamps";
    }

    if (alnum == "fullrig" || alnum == "fullrigs")
    {
        return "full rigs";
    }

    if (alnum == "cab" || alnum == "cabs" || alnum == "cabinet" || alnum == "cabinets" || alnum == "cabir" ||
        alnum == "cabirs" || alnum == "cabinetir" || alnum == "cabinetirs")
    {
        return "cabs";
    }

    if (alnum == "reverb" || alnum == "reverbs" || alnum == "reverbir" || alnum == "reverbirs")
    {
        return "reverbs";
    }

    return LowerAsciiStr(trimmed);
}

/// Escapes `%`, `_` and `\` for a SQLite `LIKE ... ESCAPE '\'` pattern.
inline std::string EscapeSqlLike(std::string_view raw)
{
    std::string out;
    out.reserve(raw.size());

    for (const char c : raw)
    {
        if (c == '\\' || c == '%' || c == '_')
        {
            out += '\\';
        }

        out += c;
    }

    return out;
}

/// True when the location is `normPrefix` itself or anything below it. An empty prefix takes all.
inline bool LocationMatchesPrefix(std::string_view normLocPath, std::string_view normPrefix)
{
    if (normPrefix.empty())
    {
        return true;
    }

    if (normPrefix == "/")
    {
        return !normLocPath.empty() && normLocPath.front() == '/';
    }

    return normLocPath == normPrefix ||
           (normLocPath.size() > normPrefix.size() && normLocPath.substr(0, normPrefix.size()) == normPrefix &&
            normLocPath[normPrefix.size()] == '/');
}

/// Where a location sorts among its entry's locations: the ones on disk first.
inline int LocationStatusRank(std::string_view status)
{
    return status == "present" ? 0 : status == "offline" ? 1 : 2;
}

/// The entries with these rowids in full, keyed by rowid, each with its locations in listing
/// order: two statements however many are asked for. The only place a search parses metadata.
std::unordered_map<std::int64_t, LocalIndexEntry> ReadEntriesByRowId(sqlite3* db,
                                                                     const std::vector<std::int64_t>& rowIds);
} // namespace guitarfx::storage::index_detail
