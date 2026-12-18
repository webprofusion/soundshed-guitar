// See TextDraw.h.

#include "ui/widgets/TextDraw.h"

#include "i18n/Strings.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <vector>

namespace nanoq::ui
{
namespace artist = cycfi::artist;

std::string Ellipsize(artist::canvas& cnv, const std::string& text, const el::font_descr& font, float width)
{
    // A box sized to the text's own width comes back from layout as right - left, which can
    // round below the measured width (7.758 becomes 7.7579994), so a hair over still fits.
    width += 0.01f;

    if (text.empty() || el::measure_text(cnv, text, font).x <= width)
    {
        return text;
    }

    static const std::string kEllipsis = "\xE2\x80\xA6";
    std::string cut = text;

    while (!cut.empty())
    {
        // Drop one whole UTF-8 character from the end: its continuation bytes, then the byte
        // that leads them. A lead byte left behind makes the string invalid, and Quartz's text
        // measuring crashes on one.
        while (!cut.empty() && (static_cast<unsigned char>(cut.back()) & 0xC0) == 0x80)
        {
            cut.pop_back();
        }

        if (!cut.empty())
        {
            cut.pop_back();
        }

        if (el::measure_text(cnv, cut + kEllipsis, font).x <= width)
        {
            return cut + kEllipsis;
        }
    }

    return kEllipsis;
}

std::vector<std::string> WrapLines(artist::canvas& cnv, const std::string& text, const el::font_descr& font,
                                   float width, int maxLines)
{
    std::vector<std::string> lines;
    std::string line;
    std::size_t i = 0;
    bool truncated = false;

    while (i < text.size() && static_cast<int>(lines.size()) < maxLines)
    {
        auto end = text.find(' ', i);

        if (end == std::string::npos)
        {
            end = text.size();
        }

        const auto word = text.substr(i, end - i);
        const auto candidate = line.empty() ? word : line + " " + word;

        if (!line.empty() && el::measure_text(cnv, candidate, font).x > width)
        {
            lines.push_back(line);
            line = word;
        }
        else
        {
            line = candidate;
        }

        i = end + 1;
    }

    if (static_cast<int>(lines.size()) < maxLines && !line.empty())
    {
        lines.push_back(line);
    }
    else if (!line.empty())
    {
        truncated = true;
    }

    if (i < text.size())
    {
        truncated = true;
    }

    if (!lines.empty() && (truncated || el::measure_text(cnv, lines.back(), font).x > width))
    {
        static const std::string kEllipsis = "\xE2\x80\xA6";
        const auto& last = lines.back();

        if (truncated && el::measure_text(cnv, last + kEllipsis, font).x <= width)
        {
            lines.back() = last + kEllipsis;
        }
        else
        {
            lines.back() = Ellipsize(cnv, last, font, width);

            if (truncated &&
                (lines.back().size() < kEllipsis.size() ||
                 lines.back().compare(lines.back().size() - kEllipsis.size(), kEllipsis.size(), kEllipsis) != 0))
            {
                lines.back() = Ellipsize(cnv, last + " ", font, width);
            }
        }
    }

    return lines;
}

float LineHeight(artist::canvas& cnv, const el::font_descr& font)
{
    return el::measure_text(cnv, "Ag", font).y;
}

void FillText(artist::canvas& cnv, const std::string& text, const el::font_descr& font, el::color colour,
              el::rect bounds, HAlign align)
{
    auto state = cnv.new_state();
    cnv.font(font);
    cnv.fill_style(colour);

    float x = bounds.left;
    int flags = artist::canvas::left;

    if (align == HAlign::Centre)
    {
        x = bounds.left + bounds.width() * 0.5f;
        flags = artist::canvas::center;
    }
    else if (align == HAlign::Right)
    {
        x = bounds.right;
        flags = artist::canvas::right;
    }

    cnv.text_align(flags | artist::canvas::middle);
    cnv.fill_text(text, el::point{x, bounds.top + bounds.height() * 0.5f});
}

namespace
{
/// `text` cut into its UTF-8 characters.
std::vector<std::string> Characters(const std::string& text)
{
    std::vector<std::string> out;

    for (std::size_t i = 0; i < text.size();)
    {
        const auto lead = static_cast<unsigned char>(text[i]);
        const std::size_t n = lead < 0x80           ? 1
                              : (lead >> 5) == 0x6  ? 2
                              : (lead >> 4) == 0xE  ? 3
                              : (lead >> 3) == 0x1E ? 4
                                                    : 1;
        out.push_back(text.substr(i, n));
        i += n;
    }

    return out;
}
} // namespace

float TrackedWidth(artist::canvas& cnv, const std::string& text, const el::font_descr& font, float tracking)
{
    const auto characters = Characters(text);
    const float spacing = tracking * font._size;
    // The whole line's advance, kerning and all, plus the spacing between the characters.
    return el::measure_text(cnv, text, font).x +
           spacing * static_cast<float>(characters.empty() ? 0 : characters.size() - 1);
}

void FillTrackedText(artist::canvas& cnv, const std::string& text, const el::font_descr& font, el::color colour,
                     el::rect bounds, HAlign align, float tracking)
{
    if (tracking <= 0.0f)
    {
        FillText(cnv, text, font, colour, bounds, align);
        return;
    }

    const float total = TrackedWidth(cnv, text, font, tracking);
    float x = align == HAlign::Centre  ? bounds.left + (bounds.width() - total) * 0.5f
              : align == HAlign::Right ? bounds.right - total
                                       : bounds.left;
    const float spacing = tracking * font._size;

    auto state = cnv.new_state();
    cnv.font(font);
    cnv.fill_style(colour);
    cnv.text_align(artist::canvas::left | artist::canvas::middle);
    const float y = bounds.top + bounds.height() * 0.5f;
    std::string drawn;

    // Each character where the line so far ends, so the font's own advances (and kerning) hold.
    for (const auto& c : Characters(text))
    {
        cnv.fill_text(c, el::point{x + el::measure_text(cnv, drawn, font).x, y});
        drawn += c;
        x += spacing;
    }
}

std::string Lower(std::string text)
{
    std::transform(text.begin(), text.end(), text.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return text;
}

std::string Upper(std::string text)
{
    return guitarfx::UpperCase(text);
}
} // namespace nanoq::ui
