#pragma once

// The order names are listed in, the same in both UIs (the web UI's is compareNames in
// core/ui/ts/resourceBrowser/nameOrder.ts; keep the two in step). Leading and trailing spaces
// do not count, ASCII letters compare without case, and a run of digits compares as a number,
// so "Amp 2" comes before "Amp 10". Everything else compares by character code, which puts
// punctuation and digits before letters.

#include <cstddef>
#include <string_view>

namespace guitarfx::uiclient
{
/// Negative when `a` lists before `b`, positive when after, zero when they list as one.
[[nodiscard]] inline int CompareNames(std::string_view a, std::string_view b)
{
    const auto isSpace = [](unsigned char c) { return c == ' ' || (c >= '\t' && c <= '\r'); };
    const auto isDigit = [](unsigned char c) { return c >= '0' && c <= '9'; };
    const auto lower = [](unsigned char c) { return c >= 'A' && c <= 'Z' ? static_cast<unsigned char>(c + 32) : c; };
    const auto trim = [&isSpace](std::string_view text) {
        while (!text.empty() && isSpace(static_cast<unsigned char>(text.front())))
        {
            text.remove_prefix(1);
        }

        while (!text.empty() && isSpace(static_cast<unsigned char>(text.back())))
        {
            text.remove_suffix(1);
        }

        return text;
    };

    a = trim(a);
    b = trim(b);
    std::size_t i = 0;
    std::size_t j = 0;

    while (i < a.size() && j < b.size())
    {
        const auto ca = static_cast<unsigned char>(a[i]);
        const auto cb = static_cast<unsigned char>(b[j]);

        if (isDigit(ca) && isDigit(cb))
        {
            while (i < a.size() && a[i] == '0')
            {
                ++i;
            }

            while (j < b.size() && b[j] == '0')
            {
                ++j;
            }

            const auto startA = i;
            const auto startB = j;

            while (i < a.size() && isDigit(static_cast<unsigned char>(a[i])))
            {
                ++i;
            }

            while (j < b.size() && isDigit(static_cast<unsigned char>(b[j])))
            {
                ++j;
            }

            const auto digitsA = a.substr(startA, i - startA);
            const auto digitsB = b.substr(startB, j - startB);

            if (digitsA.size() != digitsB.size())
            {
                return digitsA.size() < digitsB.size() ? -1 : 1;
            }

            if (const int order = digitsA.compare(digitsB); order != 0)
            {
                return order < 0 ? -1 : 1;
            }

            continue;
        }

        const auto la = lower(ca);
        const auto lb = lower(cb);

        if (la != lb)
        {
            return la < lb ? -1 : 1;
        }

        ++i;
        ++j;
    }

    const auto leftA = a.size() - i;
    const auto leftB = b.size() - j;
    return leftA == leftB ? 0 : (leftA < leftB ? -1 : 1);
}

[[nodiscard]] inline bool NameLess(std::string_view a, std::string_view b)
{
    return CompareNames(a, b) < 0;
}
} // namespace guitarfx::uiclient
