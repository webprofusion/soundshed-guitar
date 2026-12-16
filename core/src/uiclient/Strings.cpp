#include "uiclient/Strings.h"

#include <mutex>
#include <unordered_map>

namespace guitarfx::uiclient
{
/// Strings.generated.cpp.
extern const StringEntry kEnglishStrings[];
extern const std::size_t kEnglishStringCount;

namespace
{
const StringEntry* FindString(std::string_view key)
{
    static const auto byKey = [] {
        std::unordered_map<std::string_view, const StringEntry*> map;
        map.reserve(kEnglishStringCount);

        for (std::size_t i = 0; i < kEnglishStringCount; ++i)
        {
            map.emplace(kEnglishStrings[i].key, &kEnglishStrings[i]);
        }

        return map;
    }();
    const auto it = byKey.find(key);
    return it == byKey.end() ? nullptr : it->second;
}
} // namespace

const char* Tr(std::string_view key)
{
    if (const auto* entry = FindString(key))
    {
        return entry->other;
    }

    // Every key in the code is in the catalogue (npm run check:strings), so this is a key made at
    // run time; keep it, as callers hold the pointer.
    static std::mutex mutex;
    static std::unordered_map<std::string, int> unknown;
    const std::lock_guard<std::mutex> lock(mutex);
    return unknown.try_emplace(std::string(key)).first->first.c_str();
}

std::string Tr(std::string_view key, std::initializer_list<TrArg> args)
{
    const auto* entry = FindString(key);
    return entry ? FormatString(*entry, args) : std::string(key);
}

std::string UpperCase(std::string_view text)
{
    const auto upper = [](char32_t c) -> char32_t {
        if ((c >= U'a' && c <= U'z') || (c >= 0xE0 && c <= 0xFE && c != 0xF7) ||
            (c >= 0x3B1 && c <= 0x3C9 && c != 0x3C2) || (c >= 0x430 && c <= 0x44F))
        {
            return c - 0x20;
        }

        if (c == 0xFF)
        {
            return 0x178;
        }

        if (c >= 0x3AC && c <= 0x3CE && (c <= 0x3AF || c >= 0x3CC)) // Greek letters with an accent
        {
            return c == 0x3AC ? 0x386 : c <= 0x3AF ? c - 0x25 : c == 0x3CC ? 0x38C : c - 0x3F;
        }

        if (c == 0x131)
        {
            return U'I';
        }

        if (c == 0x3C2)
        {
            return 0x3A3;
        }

        if (c >= 0x450 && c <= 0x45F)
        {
            return c - 0x50;
        }

        // Latin Extended-A goes in pairs, the capital first; which of the two is even changes twice.
        const bool oddIsSmall = (c >= 0x100 && c <= 0x137 && c != 0x130) || (c >= 0x14A && c <= 0x177);
        const bool evenIsSmall = (c >= 0x139 && c <= 0x148) || (c >= 0x179 && c <= 0x17E);
        return (oddIsSmall && (c & 1) == 1) || (evenIsSmall && (c & 1) == 0) ? c - 1 : c;
    };
    std::string out;
    out.reserve(text.size());

    for (std::size_t i = 0; i < text.size(); ++i)
    {
        const auto lead = static_cast<unsigned char>(text[i]);

        if (lead < 0x80)
        {
            out += static_cast<char>(upper(lead));
        }
        else if ((lead & 0xE0) == 0xC0 && i + 1 < text.size()) // every letter above is one or two bytes
        {
            const auto c =
                upper(static_cast<char32_t>((lead & 0x1F) << 6 | (static_cast<unsigned char>(text[i + 1]) & 0x3F)));
            ++i;

            if (c < 0x80)
            {
                out += static_cast<char>(c);
            }
            else
            {
                out += static_cast<char>(0xC0 | (c >> 6));
                out += static_cast<char>(0x80 | (c & 0x3F));
            }
        }
        else
        {
            out += text[i];
        }
    }

    return out;
}

const char* TrUpper(std::string_view key)
{
    static std::mutex mutex;
    static std::unordered_map<std::string, std::string> capitals;
    const std::lock_guard<std::mutex> lock(mutex);
    const auto [it, added] = capitals.try_emplace(std::string(key));

    if (added)
    {
        it->second = UpperCase(Tr(key));
    }

    return it->second.c_str();
}

std::string FormatString(const StringEntry& entry, std::initializer_list<TrArg> args)
{
    return FormatString(entry, args.begin(), args.size());
}

std::string FormatString(const StringEntry& entry, const TrArg* args, std::size_t count)
{
    const auto find = [args, count](std::string_view name) -> const std::string* {
        for (std::size_t i = 0; i < count; ++i)
        {
            if (name == args[i].name)
            {
                return &args[i].value;
            }
        }

        return nullptr;
    };
    const auto* number = entry.one ? find("count") : nullptr;
    const std::string_view text = number && *number == "1" ? entry.one : entry.other;
    std::string out;
    std::size_t at = 0;

    while (at < text.size())
    {
        const auto open = text.find('{', at);
        const auto close = open == std::string_view::npos ? open : text.find('}', open);

        if (close == std::string_view::npos)
        {
            break;
        }

        const auto* value = find(text.substr(open + 1, close - open - 1));
        out += text.substr(at, open - at);
        out += value ? std::string_view(*value) : text.substr(open, close + 1 - open);
        at = close + 1;
    }

    out += text.substr(at);
    return out;
}
} // namespace guitarfx::uiclient
