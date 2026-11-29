/**
 * LayoutEditingDetail.h - What LayoutEditing.cpp and LayoutEditingElements.cpp share: reading a
 * layout's JSON as the web UI's code reads it (a missing or mistyped field is its default), and
 * where each kind of element lives. Not part of the editing API (LayoutEditing.h).
 */

#pragma once

#include "uiclient/LayoutEditing.h"

#include <cmath>
#include <string>
#include <utility>

namespace guitarfx::uiclient::layout_edit::detail
{
using json = nlohmann::json;

inline double NumberOr(const json& object, const char* key, double fallback)
{
    if (!object.is_object())
    {
        return fallback;
    }

    const auto it = object.find(key);
    return it != object.end() && it->is_number() ? it->get<double>() : fallback;
}

inline std::string StringOr(const json& object, const char* key, const std::string& fallback = {})
{
    if (!object.is_object())
    {
        return fallback;
    }

    const auto it = object.find(key);
    return it != object.end() && it->is_string() ? it->get<std::string>() : fallback;
}

inline const json& ObjectAt(const json& object, const char* key)
{
    static const json kEmpty = json::object();

    if (!object.is_object())
    {
        return kEmpty;
    }

    const auto it = object.find(key);
    return it != object.end() && it->is_object() ? *it : kEmpty;
}

/// The web's isSet: present, and neither null nor "".
inline bool IsSet(const json& object, const char* key)
{
    if (!object.is_object())
    {
        return false;
    }

    const auto it = object.find(key);
    return it != object.end() && !it->is_null() && !(it->is_string() && it->get<std::string>().empty());
}

/// A JavaScript truthy string: present and not empty.
inline bool HasText(const json& object, const char* key)
{
    return !StringOr(object, key).empty();
}

inline json& ArrayAt(json& layout, const char* key)
{
    auto& value = layout[key];

    if (!value.is_array())
    {
        value = json::array();
    }

    return value;
}

inline const json& ArrayAt(const json& layout, const char* key)
{
    static const json kEmpty = json::array();

    if (!layout.is_object())
    {
        return kEmpty;
    }

    const auto it = layout.find(key);
    return it != layout.end() && it->is_array() ? *it : kEmpty;
}

inline double Width(const json& layout)
{
    return NumberOr(ObjectAt(layout, "dimensions"), "width", kDefaultWidth);
}

inline double Height(const json& layout)
{
    return NumberOr(ObjectAt(layout, "dimensions"), "height", kDefaultHeight);
}

/// layoutControlsArea.ts usableControlsArea.
inline bool UsableControlsArea(const json& area)
{
    if (!area.is_object())
    {
        return false;
    }

    const auto w = area.find("width");
    const auto h = area.find("height");

    if (w == area.end() || h == area.end() || !w->is_number() || !h->is_number())
    {
        return false;
    }

    const double width = w->get<double>();
    const double height = h->get<double>();
    return std::isfinite(width) && std::isfinite(height) && width >= 1.0 && height >= 1.0;
}

inline const char* KindName(Kind kind)
{
    switch (kind)
    {
    case Kind::Control:
        return "control";
    case Kind::Label:
        return "label";
    case Kind::Overlay:
        return "overlay";
    default:
        return "";
    }
}

/// The array and key an element of `kind` lives in.
inline std::pair<const char*, const char*> Home(Kind kind)
{
    switch (kind)
    {
    case Kind::Control:
        return {"controls", "paramKey"};
    case Kind::Label:
        return {"textLabels", "id"};
    case Kind::Overlay:
        return {"overlays", "id"};
    case Kind::Background:
        return {"backgrounds", "layerIndex"};
    default:
        return {nullptr, nullptr};
    }
}

inline bool Matches(const json& element, const Ref& ref)
{
    if (!element.is_object())
    {
        return false;
    }

    if (ref.kind == Kind::Background)
    {
        return NumberOr(element, "layerIndex", -1.0) == static_cast<double>(ref.layer);
    }

    const auto [list, key] = Home(ref.kind);
    return key != nullptr && StringOr(element, key) == ref.id;
}

inline json Point(double x, double y)
{
    return json{{"x", x}, {"y", y}};
}
} // namespace guitarfx::uiclient::layout_edit::detail
