#pragma once

/**
 * Strings.h - The UI's text, by key.
 *
 * The English is in core/ui/data/strings/en.json, which the web UI and Rune use too;
 * tools/gen-ui-strings.mjs builds it in (Strings.generated.cpp). A placeholder is {name}. An entry
 * with "one" and "other" picks by its "count". core/ui/data/strings/cases.json holds this, the web
 * UI's i18n.ts and Rune's i18n.rs to the same answers.
 */

#include <cstddef>
#include <initializer_list>
#include <string>
#include <string_view>
#include <type_traits>

namespace guitarfx::uiclient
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

/// The text for a key: itself when the catalogue has none. The pointer lives as long as the app.
[[nodiscard]] const char* Tr(std::string_view key);
[[nodiscard]] std::string Tr(std::string_view key, std::initializer_list<TrArg> args);

/// The text for a key in capitals, for a heading or badge drawn that way. Lives as long as the app.
[[nodiscard]] const char* TrUpper(std::string_view key);

/// UTF-8 text in capitals: Latin, Greek and Cyrillic letters.
[[nodiscard]] std::string UpperCase(std::string_view text);

/// `entry` with its placeholders filled in; one that `args` does not have stays as it is.
[[nodiscard]] std::string FormatString(const StringEntry& entry, std::initializer_list<TrArg> args);
[[nodiscard]] std::string FormatString(const StringEntry& entry, const TrArg* args, std::size_t count);
} // namespace guitarfx::uiclient
