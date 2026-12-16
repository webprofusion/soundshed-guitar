#include "i18n/Strings.h"

#include <algorithm>
#include <atomic>
#include <deque>
#include <memory>
#include <mutex>
#include <unordered_map>
#include <vector>

namespace guitarfx
{
constexpr const char* kTestLanguage = "qps";

/// Strings.generated.cpp.
extern const StringEntry kEnglishStrings[];
extern const std::size_t kEnglishStringCount;
extern const StringEntry kDataStrings[];
extern const std::size_t kDataStringCount;
extern const Translation kTranslations[];
extern const std::size_t kTranslationCount;
extern const LanguageInfo kLanguages[];
extern const std::size_t kLanguageCount;

namespace
{
/// A language other than English. Never freed: the text in it is handed out as pointers.
struct Table
{
    const char* code;
    std::unordered_map<std::string_view, StringEntry> byKey;
    std::unordered_map<std::string_view, const char*> byEnglish;
    std::deque<std::string> made; // the test language's text
};

/// Null for English.
std::atomic<const Table*> gTable{nullptr};

const StringEntry* FindEnglish(std::string_view key)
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

const StringEntry* FindString(std::string_view key)
{
    if (const auto* table = gTable.load(std::memory_order_acquire))
    {
        if (const auto it = table->byKey.find(key); it != table->byKey.end())
        {
            return &it->second;
        }
    }

    return FindEnglish(key);
}

/// Keeps `text` for as long as the app runs, once.
const char* Keep(std::string_view text)
{
    static std::mutex mutex;
    static std::unordered_map<std::string, int> kept;
    const std::lock_guard<std::mutex> lock(mutex);
    return kept.try_emplace(std::string(text)).first->first.c_str();
}

std::unique_ptr<Table> MakeTestTable()
{
    auto table = std::make_unique<Table>();
    table->code = kTestLanguage;
    const auto make = [&table](const char* text) -> const char* {
        return text ? table->made.emplace_back(TestLanguageText(text)).c_str() : nullptr;
    };

    for (std::size_t i = 0; i < kEnglishStringCount; ++i)
    {
        const auto& entry = kEnglishStrings[i];
        table->byKey.emplace(entry.key, StringEntry{entry.key, make(entry.one), make(entry.other)});
    }

    for (std::size_t i = 0; i < kDataStringCount; ++i)
    {
        table->byEnglish.emplace(kDataStrings[i].other, make(kDataStrings[i].other));
    }

    return table;
}

std::unique_ptr<Table> MakeTable(const Translation& translation)
{
    auto table = std::make_unique<Table>();
    table->code = translation.code;

    for (std::size_t i = 0; i < translation.count; ++i)
    {
        table->byKey.emplace(translation.strings[i].key, translation.strings[i]);
    }

    for (std::size_t i = 0; i < kDataStringCount; ++i)
    {
        if (const auto it = table->byKey.find(kDataStrings[i].key); it != table->byKey.end())
        {
            table->byEnglish.emplace(kDataStrings[i].other, it->second.other);
        }
    }

    return table;
}
} // namespace

std::span<const LanguageInfo> Languages()
{
    return {kLanguages, kLanguageCount};
}

void SetLanguage(std::string_view code)
{
    static std::mutex mutex;
    static std::vector<std::unique_ptr<Table>> tables;
    const std::lock_guard<std::mutex> lock(mutex);
    const auto made = std::find_if(tables.begin(), tables.end(), [code](const auto& t) { return code == t->code; });
    const Table* table = made != tables.end() ? made->get() : nullptr;

    if (!table)
    {
        const auto* end = kTranslations + kTranslationCount;
        const auto* it = std::find_if(kTranslations, end, [code](const Translation& t) { return code == t.code; });

        if (code == kTestLanguage || it != end)
        {
            table = tables.emplace_back(it != end ? MakeTable(*it) : MakeTestTable()).get();
        }
    }

    gTable.store(table, std::memory_order_release);
}

const char* CurrentLanguage()
{
    const auto* table = gTable.load(std::memory_order_acquire);
    return table ? table->code : kLanguages[0].code;
}

const char* Tr(std::string_view key)
{
    if (const auto* entry = FindString(key))
    {
        return entry->other;
    }

    // Every key in the code is in the catalogue (npm run check:strings), so this is one made at run time.
    return Keep(key);
}

std::string Tr(std::string_view key, std::initializer_list<TrArg> args)
{
    const auto* entry = FindString(key);
    return entry ? FormatString(*entry, args) : std::string(key);
}

const char* TrText(const char* english)
{
    if (const auto* table = gTable.load(std::memory_order_acquire))
    {
        if (const auto it = table->byEnglish.find(english); it != table->byEnglish.end())
        {
            return it->second;
        }
    }

    return english;
}

std::string TestLanguageText(std::string_view text)
{
    static constexpr std::string_view kPlain = "AaCcEeIiLlNnOoSsUuYyZz";
    static constexpr const char* kMarked[] = {"\xC4\x84", "\xC4\x85", "\xC4\x8C", "\xC4\x8D", "\xC4\x98", "\xC4\x99",
                                              "\xC4\xAE", "\xC4\xAF", "\xC5\x81", "\xC5\x82", "\xC5\x87", "\xC5\x88",
                                              "\xC5\x90", "\xC5\x91", "\xC5\xA0", "\xC5\xA1", "\xC5\xAE", "\xC5\xAF",
                                              "\xC5\xB8", "\xC3\xBF", "\xC5\xBD", "\xC5\xBE"};
    static constexpr std::string_view kPadding = "one two three four five six seven eight nine ten ";
    const auto first = text.find_first_not_of(" \n");
    const auto last = text.find_last_not_of(" \n");
    std::string marked;
    std::size_t length = 0;
    std::size_t letters = 0;
    bool placeholder = false;

    for (std::size_t i = first; i != std::string_view::npos && i <= last; ++i)
    {
        const char c = text[i];
        placeholder = placeholder || c == '{';
        const auto at = placeholder ? std::string_view::npos : kPlain.find(c);
        marked += at == std::string_view::npos ? std::string_view(&text[i], 1) : std::string_view(kMarked[at]);

        if (!placeholder && (c & 0xC0) != 0x80)
        {
            ++length;
            letters += (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') ? 1 : 0;
        }

        placeholder = placeholder && c != '}';
    }

    if (letters == 0)
    {
        return std::string(text);
    }

    std::string padding;

    for (std::size_t i = 0; i < std::max<std::size_t>(1, (length * 35 + 99) / 100); ++i)
    {
        padding += kPadding[i % kPadding.size()];
    }

    padding.erase(padding.find_last_not_of(' ') + 1);
    return std::string(text.substr(0, first)) + "[" + marked + " " + padding + "]" + std::string(text.substr(last + 1));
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
    const std::string text = Tr(key);
    const auto [it, added] = capitals.try_emplace(text);

    if (added)
    {
        it->second = UpperCase(text);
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
} // namespace guitarfx
