/**
 * LayoutEditingLists.cpp - What the layout designer shows about a layout (LayoutEditing.h): its
 * elements as the layers list groups them, the controls the effect no longer has, and a colour as
 * the colour picker's sliders and its hex field have it.
 */

#include "uiclient/LayoutEditing.h"

#include "uiclient/LayoutEditingDetail.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace guitarfx::uiclient::layout_edit
{
using namespace detail;

std::vector<LayerRows> LayerGroups(const json& layout)
{
    std::vector<LayerRows> groups{{LayerGroup::Labels, {}},
                                  {LayerGroup::Controls, {}},
                                  {LayerGroup::Rectangles, {}},
                                  {LayerGroup::Backgrounds, {}}};
    auto elements = Elements(layout);
    std::reverse(elements.begin(), elements.end());

    for (auto& ref : elements)
    {
        const auto group = ref.kind == Kind::Label        ? LayerGroup::Labels
                           : ref.kind == Kind::Overlay    ? LayerGroup::Rectangles
                           : ref.kind == Kind::Background ? LayerGroup::Backgrounds
                                                          : LayerGroup::Controls;
        groups[static_cast<std::size_t>(group)].refs.push_back(std::move(ref));
    }

    groups.erase(std::remove_if(groups.begin(), groups.end(), [](const LayerRows& rows) { return rows.refs.empty(); }),
                 groups.end());
    return groups;
}

bool IsMissingControl(const json& layout, const Ref& ref, const EffectTypeInfo* type,
                      const std::vector<ResourceCandidate>& slots)
{
    const auto* control = ref.kind == Kind::Control ? Find(layout, ref) : nullptr;

    if (control == nullptr)
    {
        return false;
    }

    if (StringOr(*control, "bindingType") == "resource" || ref.id.rfind("__resource__:", 0) == 0)
    {
        return std::none_of(slots.begin(), slots.end(),
                            [&ref](const ResourceCandidate& slot) { return slot.controlKey == ref.id; });
    }

    return type == nullptr || type->FindParam(ref.id) == nullptr;
}

std::optional<std::string> ParseHexColour(const std::string& text)
{
    std::string digits;

    for (const char c : text)
    {
        if (c == '#' && digits.empty())
        {
            continue;
        }

        if (c == ' ' || c == '\t')
        {
            continue;
        }

        if (std::string("0123456789abcdefABCDEF").find(c) == std::string::npos)
        {
            return std::nullopt;
        }

        digits.push_back(c >= 'A' && c <= 'F' ? static_cast<char>(c - 'A' + 'a') : c);
    }

    if (digits.size() == 3)
    {
        digits = {digits[0], digits[0], digits[1], digits[1], digits[2], digits[2]};
    }

    return digits.size() == 6 ? std::optional("#" + digits) : std::nullopt;
}

Hsl HexToHsl(const std::string& hex)
{
    const auto value = ParseHexColour(hex);

    if (!value)
    {
        return {};
    }

    const auto channel = [&value](std::size_t at) { return std::stoi(value->substr(at, 2), nullptr, 16) / 255.0; };
    const double r = channel(1), g = channel(3), b = channel(5);
    const double high = std::max({r, g, b}), low = std::min({r, g, b}), range = high - low;
    Hsl colour{0.0, 0.0, (high + low) / 2.0};

    if (range <= 0.0)
    {
        return colour;
    }

    colour.saturation = range / (1.0 - std::abs(2.0 * colour.lightness - 1.0));
    const double sixth = high == r   ? std::fmod((g - b) / range + 6.0, 6.0)
                         : high == g ? (b - r) / range + 2.0
                                     : (r - g) / range + 4.0;
    colour.hue = sixth * 60.0;
    return colour;
}

std::string HslToHex(const Hsl& colour)
{
    const double s = std::clamp(colour.saturation, 0.0, 1.0), l = std::clamp(colour.lightness, 0.0, 1.0);
    const double chroma = s * std::min(l, 1.0 - l);
    const auto channel = [&](double offset) {
        const double k = std::fmod(offset + colour.hue / 30.0, 12.0);
        const double value = l - chroma * std::max(-1.0, std::min({k - 3.0, 9.0 - k, 1.0}));
        return static_cast<int>(std::lround(std::clamp(value, 0.0, 1.0) * 255.0));
    };
    char text[8];
    std::snprintf(text, sizeof(text), "#%02x%02x%02x", channel(0.0), channel(8.0), channel(4.0));
    return text;
}
} // namespace guitarfx::uiclient::layout_edit
