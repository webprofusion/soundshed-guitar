/**
 * LayoutEditing.cpp - The layout designer's edits on a layout's JSON (LayoutEditing.h), each
 * following the web UI's own (layoutDesigner.ts, layoutDesigner/layoutStore.ts, layoutTypes.ts,
 * layoutRequirements.ts) so a layout edited in either app reads the same in both. This file has
 * the whole-layout edits (new, copy, normalise, requirements), finding elements and the undo
 * history; LayoutEditingElements.cpp has the edits on one element.
 */

#include "uiclient/LayoutEditing.h"

#include "i18n/Strings.h"
#include "uiclient/LayoutEditingDetail.h"

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <random>
#include <set>

namespace guitarfx::uiclient::layout_edit
{
using namespace detail;

namespace
{
/// layoutRequirements.ts LAYOUT_FEATURES, in its order.
constexpr std::array<const char*, 11> kFeatures = {
    "large-canvas", "scaling",       "text-style",     "control-size",           "knob-image",  "image-toggle",
    "image-slider", "image-overlay", "control-shadow", "default-controls-style", "switch-image"};

bool FilmstripFrames(const json& value)
{
    if (!value.is_number())
    {
        return false;
    }

    const double frames = value.get<double>();
    return std::floor(frames) == frames && frames >= 2.0 && frames <= 1024.0;
}

/// layoutKnobImages.ts usableStrip.
bool UsableStrip(const json& strip)
{
    return strip.is_object() && HasText(strip, "imageId") && strip.contains("frames") &&
           FilmstripFrames(strip["frames"]);
}

/// layoutControlImages.ts usableKnobImage.
bool UsableKnobImage(const json& knob)
{
    if (!knob.is_object() || !HasText(knob, "imageId"))
    {
        return false;
    }

    const auto mode = StringOr(knob, "mode");

    if (mode == "filmstrip")
    {
        return knob.contains("frames") && FilmstripFrames(knob["frames"]);
    }

    return mode == "rotate";
}

/// layoutControlImages.ts usableToggleImage.
bool UsableToggleImage(const json& toggle)
{
    if (!toggle.is_object())
    {
        return false;
    }

    return (toggle.contains("strip") && UsableStrip(toggle["strip"])) ||
           (HasText(toggle, "onImageId") && HasText(toggle, "offImageId"));
}
} // namespace

int GridSize(const json& layout)
{
    if (layout.is_object())
    {
        const auto it = layout.find("gridSize");

        if (it != layout.end() && it->is_number())
        {
            const double size = it->get<double>();

            if (std::floor(size) == size && size >= 1.0 && size <= 64.0)
            {
                return static_cast<int>(size);
            }
        }
    }

    return kDefaultGridSize;
}

double Snap(double value, int grid)
{
    const double step = grid > 0 ? static_cast<double>(grid) : static_cast<double>(kDefaultGridSize);
    return std::round(value / step) * step;
}

std::string NewId(const std::string& prefix)
{
    static std::mt19937 random{std::random_device{}()};
    static constexpr char kDigits[] = "0123456789abcdefghijklmnopqrstuvwxyz";
    std::uniform_int_distribution<int> digit(0, 35);
    std::string tail;

    for (int i = 0; i < 6; ++i)
    {
        tail.push_back(kDigits[digit(random)]);
    }

    const auto ms =
        std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::system_clock::now().time_since_epoch())
            .count();
    return prefix + "-" + std::to_string(ms) + "-" + tail;
}

json NewLayout(const std::string& effectType, const std::string& blendId, const std::string& name,
               const std::vector<EffectParamInfo>& params, const std::string& nowIso)
{
    json layout = {{"effectType", effectType},
                   {"layoutId", NewId("layout")},
                   {"name", name},
                   {"version", 1},
                   {"dimensions", {{"width", kDefaultWidth}, {"height", kDefaultHeight}}},
                   {"backgrounds", json::array()},
                   {"controls", json::array()},
                   {"overlays", json::array()},
                   {"textLabels", json::array()},
                   {"createdAt", nowIso},
                   {"modifiedAt", nowIso}};

    if (!blendId.empty())
    {
        layout["blendId"] = blendId;
    }

    constexpr int kPerRow = 4;
    constexpr double kSpacing = 80.0, kStartX = 40.0, kStartY = 60.0;
    auto& controls = layout["controls"];

    for (std::size_t i = 0; i < params.size(); ++i)
    {
        const int row = static_cast<int>(i) / kPerRow;
        const int col = static_cast<int>(i) % kPerRow;
        controls.push_back(
            {{"paramKey", params[i].key},
             {"type", params[i].unit == "toggle" ? "toggle" : "knob"},
             {"position", Point(Snap(kStartX + col * kSpacing, kDefaultGridSize),
                                Snap(kStartY + row * kSpacing, kDefaultGridSize))},
             {"style",
              {{"labelPosition", "top"}, {"showValue", true}, {"valuePosition", "bottom"}, {"knobStyle", "default"}}}});
    }

    const int rows = static_cast<int>((params.size() + kPerRow - 1) / kPerRow);
    layout["dimensions"]["height"] = std::max(kDefaultHeight, Snap(kStartY + rows * kSpacing + 40.0, kDefaultGridSize));
    return layout;
}

json ResetLayout(const json& layout, const std::vector<EffectParamInfo>& params, const std::string& nowIso)
{
    json reset = NewLayout(StringOr(layout, "effectType"), StringOr(layout, "blendId"), StringOr(layout, "name"),
                           params, nowIso);

    for (const char* key : {"layoutId", "author", "createdAt"})
    {
        if (layout.is_object() && layout.contains(key))
        {
            reset[key] = layout[key];
        }
    }

    return reset;
}

json CopyOfLayout(const json& layout, const std::vector<std::string>& takenNames, const std::string& nowIso)
{
    json copy = layout.is_object() ? layout : json::object();
    copy["layoutId"] = NewId("layout");

    // The name without any " (copy)" or " (copy N)" it already ends in.
    std::string base = StringOr(layout, "name");
    const auto trim = [](std::string& s) {
        const auto first = s.find_first_not_of(" \t");
        const auto last = s.find_last_not_of(" \t");
        s = first == std::string::npos ? std::string() : s.substr(first, last - first + 1);
    };
    trim(base);

    if (!base.empty() && base.back() == ')')
    {
        const auto open = base.rfind(" (copy");

        if (open != std::string::npos)
        {
            const std::string inner = base.substr(open + 6, base.size() - open - 7); // after "(copy", before ')'
            const bool numbered = inner.empty() || (inner.size() > 1 && inner[0] == ' ' &&
                                                    std::all_of(inner.begin() + 1, inner.end(),
                                                                [](unsigned char c) { return std::isdigit(c) != 0; }));

            if (numbered)
            {
                base = base.substr(0, open);
                trim(base);
            }
        }
    }

    if (base.empty())
    {
        base = Tr("common.layout");
    }

    std::set<std::string> taken;

    for (auto name : takenNames)
    {
        trim(name);
        taken.insert(name);
    }

    std::string name = Tr("common.copy", {{"forkedFrom", base}});

    for (int n = 2; taken.count(name) != 0; ++n)
    {
        name = Tr("layouts.copy", {{"base", base}, {"value", n}});
    }

    copy["name"] = name;
    copy["createdAt"] = nowIso;
    copy.erase("modifiedAt");
    return copy;
}

void Normalize(json& layout)
{
    if (!layout.is_object())
    {
        layout = json::object();
    }

    for (const char* key : {"backgrounds", "controls", "overlays", "textLabels"})
    {
        ArrayAt(layout, key);
    }

    auto& dimensions = layout["dimensions"];

    if (!dimensions.is_object())
    {
        dimensions = json::object();
    }

    dimensions["width"] = std::clamp(NumberOr(dimensions, "width", kDefaultWidth), kMinWidth, kMaxWidth);
    dimensions["height"] = std::clamp(NumberOr(dimensions, "height", kDefaultHeight), kMinHeight, kMaxHeight);

    // Each background its own layer, their order kept (normalizeBackgroundLayers).
    auto& backgrounds = layout["backgrounds"];
    std::vector<double> indexes;
    bool valid = true;

    for (const auto& bg : backgrounds)
    {
        const double index = NumberOr(bg, "layerIndex", -1.0);
        valid = valid && std::floor(index) == index && index >= 0.0 && index < kMaxBackgroundLayers &&
                std::find(indexes.begin(), indexes.end(), index) == indexes.end();
        indexes.push_back(index);
    }

    if (!valid)
    {
        std::vector<json> sorted(backgrounds.begin(), backgrounds.end());
        std::stable_sort(sorted.begin(), sorted.end(), [](const json& a, const json& b) {
            return NumberOr(a, "layerIndex", 0.0) < NumberOr(b, "layerIndex", 0.0);
        });
        backgrounds = json::array();

        for (std::size_t i = 0; i < sorted.size() && i < static_cast<std::size_t>(kMaxBackgroundLayers); ++i)
        {
            auto bg = sorted[i].is_object() ? sorted[i] : json::object();
            bg["layerIndex"] = static_cast<int>(i);
            backgrounds.push_back(std::move(bg));
        }
    }

    // A label or rectangle without an id could be neither selected nor deleted.
    for (const auto& [list, prefix] : {std::pair{"textLabels", "label"}, std::pair{"overlays", "overlay"}})
    {
        for (auto& element : layout[list])
        {
            if (element.is_object() && StringOr(element, "id").empty())
            {
                element["id"] = NewId(prefix);
            }
        }
    }
}

std::vector<std::string> Requirements(const json& layout)
{
    std::set<std::string> used;

    if (Width(layout) > kLegacyMaxWidth || Height(layout) > kLegacyMaxHeight)
    {
        used.insert("large-canvas");
    }

    const auto& scaling = ObjectAt(layout, "scaling");

    if (!scaling.empty())
    {
        const auto mode = StringOr(scaling, "mode");
        const bool maxScale =
            scaling.contains("maxScale") && scaling["maxScale"].is_number() && scaling["maxScale"].get<double>() > 1.0;
        const bool minScale =
            scaling.contains("minScale") && scaling["minScale"].is_number() && scaling["minScale"].get<double>() > 0.0;

        if (mode == "fit" || mode == "fixed" || maxScale || minScale || StringOr(scaling, "align") == "start")
        {
            used.insert("scaling");
        }
    }

    const auto& controls = ArrayAt(layout, "controls");
    bool textStyle = IsSet(layout, "controlLabelFontSize") || IsSet(layout, "controlValueFontSize") ||
                     IsSet(layout, "controlFontFamily") || IsSet(layout, "controlLabelMaxWidth");

    if (layout.is_object() && layout.contains("knobImage") && UsableKnobImage(layout["knobImage"]))
    {
        used.insert("knob-image");
    }

    for (const auto& control : controls)
    {
        const auto& style = ObjectAt(control, "style");
        textStyle = textStyle || IsSet(style, "labelFontSize") || IsSet(style, "valueFontSize");

        if (IsSet(style, "knobDiameter") || IsSet(style, "sliderLength") || IsSet(style, "toggleWidth") ||
            IsSet(style, "toggleHeight"))
        {
            used.insert("control-size");
        }

        if (style.contains("knobImage") && UsableKnobImage(style["knobImage"]))
        {
            used.insert("knob-image");
        }

        const auto& toggle = ObjectAt(style, "toggleImage");

        if ((HasText(toggle, "onImageId") && HasText(toggle, "offImageId")) ||
            (toggle.contains("strip") && UsableStrip(toggle["strip"])))
        {
            used.insert("image-toggle");
        }

        const auto& slider = ObjectAt(style, "sliderImage");

        if (HasText(slider, "trackImageId") || HasText(slider, "thumbImageId") ||
            (slider.contains("strip") && UsableStrip(slider["strip"])))
        {
            used.insert("image-slider");
        }
    }

    if (textStyle)
    {
        used.insert("text-style");
    }

    for (const auto& overlay : ArrayAt(layout, "overlays"))
    {
        if (HasText(ObjectAt(overlay, "style"), "imageId"))
        {
            used.insert("image-overlay");
        }
    }

    if (layout.is_object() && layout.contains("controlShadow") && layout["controlShadow"].is_object())
    {
        used.insert("control-shadow");
    }

    if (layout.is_object() && layout.contains("switchImage") && UsableToggleImage(layout["switchImage"]))
    {
        used.insert("switch-image");
    }

    const bool backdrop = layout.is_object() && layout.value("useDefaultControls", false) == true;

    if (backdrop && ((layout.contains("defaultControlsMainOnly") && layout["defaultControlsMainOnly"] == true) ||
                     (layout.contains("defaultControlsPanels") && layout["defaultControlsPanels"] == false) ||
                     (layout.contains("defaultControlsArea") && UsableControlsArea(layout["defaultControlsArea"]))))
    {
        used.insert("default-controls-style");
    }

    std::vector<std::string> ordered;

    for (const char* feature : kFeatures)
    {
        if (used.count(feature) != 0)
        {
            ordered.emplace_back(feature);
        }
    }

    return ordered;
}

void StampRequirements(json& layout)
{
    if (!layout.is_object())
    {
        return;
    }

    // The older apps' knob: a turning face as a custom knob of that picture; a filmstrip as the
    // default knob (writeKnobImageFallbacks).
    for (auto& control : ArrayAt(layout, "controls"))
    {
        if (!control.is_object() || !control.contains("style") || !control["style"].is_object())
        {
            continue;
        }

        auto& style = control["style"];

        if (!style.contains("knobImage") || !UsableKnobImage(style["knobImage"]))
        {
            continue;
        }

        if (StringOr(style["knobImage"], "mode") == "rotate")
        {
            style["knobStyle"] = "custom";
            style["knobImageId"] = StringOr(style["knobImage"], "imageId");
        }
        else
        {
            if (StringOr(style, "knobStyle") == "custom")
            {
                style["knobStyle"] = "default";
            }

            style.erase("knobImageId");
        }
    }

    const auto required = Requirements(layout);

    if (required.empty())
    {
        layout["version"] = 1;
        layout.erase("requires");
    }
    else
    {
        layout["version"] = 2;
        layout["requires"] = required;
    }
}

std::optional<int> NextFreeBackgroundLayer(const json& layout)
{
    const auto& backgrounds = ArrayAt(layout, "backgrounds");

    for (int index = 0; index < kMaxBackgroundLayers; ++index)
    {
        const bool taken = std::any_of(backgrounds.begin(), backgrounds.end(), [index](const json& bg) {
            return NumberOr(bg, "layerIndex", -1.0) == static_cast<double>(index);
        });

        if (!taken)
        {
            return index;
        }
    }

    return std::nullopt;
}

json* Find(json& layout, const Ref& ref)
{
    if (!layout.is_object())
    {
        return nullptr;
    }

    if (ref.kind == Kind::DefaultControls)
    {
        return layout.value("useDefaultControls", false) == true ? &layout : nullptr;
    }

    const auto [list, key] = Home(ref.kind);

    if (list == nullptr || !layout.contains(list) || !layout[list].is_array())
    {
        return nullptr;
    }

    for (auto& element : layout[list])
    {
        if (Matches(element, ref))
        {
            return &element;
        }
    }

    return nullptr;
}

const json* Find(const json& layout, const Ref& ref)
{
    return Find(const_cast<json&>(layout), ref);
}

std::vector<Ref> Elements(const json& layout)
{
    std::vector<Ref> refs;
    std::vector<int> layers;

    for (const auto& bg : ArrayAt(layout, "backgrounds"))
    {
        layers.push_back(static_cast<int>(NumberOr(bg, "layerIndex", 0.0)));
    }

    std::sort(layers.begin(), layers.end());

    for (const int layer : layers)
    {
        refs.push_back(Ref::Background(layer));
    }

    for (const auto& overlay : ArrayAt(layout, "overlays"))
    {
        refs.push_back(Ref::Overlay(StringOr(overlay, "id")));
    }

    if (layout.is_object() && layout.value("useDefaultControls", false) == true)
    {
        refs.push_back(Ref::Controls());
    }
    else
    {
        for (const auto& control : ArrayAt(layout, "controls"))
        {
            refs.push_back(Ref::Control(StringOr(control, "paramKey")));
        }
    }

    for (const auto& label : ArrayAt(layout, "textLabels"))
    {
        refs.push_back(Ref::Label(StringOr(label, "id")));
    }

    return refs;
}

void EditHistory::Record(const json& before, const std::string& key, double now)
{
    if (!key.empty() && key == mLastKey && (key == mHeldKey || now - mLastTime < 1.0))
    {
        mLastTime = now;
        return;
    }

    mUndo.push_back(before.dump());

    if (mUndo.size() > kMaxSteps)
    {
        mUndo.erase(mUndo.begin());
    }

    mRedo.clear();
    mLastKey = key;
    mLastTime = now;
}

bool EditHistory::Undo(json& current)
{
    if (mUndo.empty())
    {
        return false;
    }

    mRedo.push_back(current.dump());
    current = json::parse(mUndo.back(), nullptr, false);
    mUndo.pop_back();
    mLastKey.clear();
    return true;
}

bool EditHistory::Redo(json& current)
{
    if (mRedo.empty())
    {
        return false;
    }

    mUndo.push_back(current.dump());
    current = json::parse(mRedo.back(), nullptr, false);
    mRedo.pop_back();
    mLastKey.clear();
    return true;
}

void EditHistory::Clear()
{
    mUndo.clear();
    mRedo.clear();
    mLastKey.clear();
    mHeldKey.clear();
    mLastTime = -1.0e9;
}
} // namespace guitarfx::uiclient::layout_edit
