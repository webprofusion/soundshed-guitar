#pragma once

/**
 * Strings.h - The UI's text, by key.
 *
 * The English is in core/ui/data/strings/en.json, which the web UI and Rune use too;
 * tools/gen-ui-strings.mjs builds it in (Strings.generated.cpp). A placeholder is {name}. An entry
 * with "one" and "other" picks by its "count". core/ui/data/strings/cases.json holds this, the web
 * UI's i18n.ts and Rune's i18n.rs to the same answers.
 *
 * A translation is core/ui/data/strings/<code>.json, named in languages.json; what it lacks is
 * English. The test language is made from the English as it is read: accented and a third longer, in
 * brackets, so that text which is typed in, cut off or in a font without its letters shows.
 */

#include <cstddef>
#include <initializer_list>
#include <span>
#include <string>
#include <string_view>
#include <type_traits>

namespace guitarfx
{
/// A placeholder's name and what goes in it.
struct TrArg
{
    TrArg(const char* argName, std::string_view text) : name(argName), value(text)
    {
    }

    TrArg(const char* argName, const char* text) : name(argName), value(text)
    {
    }

    TrArg(const char* argName, const std::string& text) : name(argName), value(text)
    {
    }

    TrArg(const char* argName, char letter) : name(argName), value(1, letter)
    {
    }

    template <typename T>
        requires(std::is_integral_v<T> && !std::is_same_v<T, bool>)
    TrArg(const char* argName, T number) : name(argName), value(std::to_string(number))
    {
    }

    const char* name;
    std::string value;
};

/// One string as the catalogue has it; `one` is null when it does not depend on a count.
struct StringEntry
{
    const char* key;
    const char* one;
    const char* other;
};

/// A language the app can be in. The test language is for finding faults, not for users.
struct LanguageInfo
{
    const char* code;
    const char* name;
    bool test;
};

[[nodiscard]] std::span<const LanguageInfo> Languages();

/// Chooses the language by its code; one the app does not have is English. Call it before the UI is
/// built: text handed out already stays, and tables are filled once.
void SetLanguage(std::string_view code);
[[nodiscard]] const char* CurrentLanguage();

/// One language's strings, as Strings.generated.cpp has them.
struct Translation
{
    const char* code;
    const StringEntry* strings;
    std::size_t count;
};

/// The text for a key: itself when the catalogue has none. The pointer lives as long as the app.
[[nodiscard]] const char* Tr(std::string_view key);
[[nodiscard]] std::string Tr(std::string_view key, std::initializer_list<TrArg> args);

/// Text from the shared data files (a help topic, a feature's name) in the app's language, found by
/// its English.
[[nodiscard]] const char* TrText(const char* english);

/// The text for a key in capitals, for a heading or badge drawn that way. Lives as long as the app.
[[nodiscard]] const char* TrUpper(std::string_view key);

/// UTF-8 text in capitals: Latin, Greek and Cyrillic letters.
[[nodiscard]] std::string UpperCase(std::string_view text);

/// `text` in the test language.
[[nodiscard]] std::string TestLanguageText(std::string_view text);

/// `entry` with its placeholders filled in; one that `args` does not have stays as it is.
[[nodiscard]] std::string FormatString(const StringEntry& entry, std::initializer_list<TrArg> args);
[[nodiscard]] std::string FormatString(const StringEntry& entry, const TrArg* args, std::size_t count);

/// Cuts `text` at `maxCodePoints` UTF-8 code points without splitting a multi-byte sequence.
[[nodiscard]] inline std::string TruncateUtf8(std::string_view text, std::size_t maxCodePoints)
{
    std::size_t end = 0;

    for (std::size_t count = 0; end < text.size() && count < maxCodePoints; ++count)
    {
        ++end;

        while (end < text.size() && (static_cast<unsigned char>(text[end]) & 0xC0) == 0x80)
        {
            ++end;
        }
    }

    return std::string(text.substr(0, end));
}
} // namespace guitarfx
