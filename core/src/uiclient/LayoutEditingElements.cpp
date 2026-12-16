/**
 * LayoutEditingElements.cpp - The layout designer's edits on one element of a layout's JSON
 * (LayoutEditing.h): moving and sizing it, adding, removing, copying and restacking it, where a
 * new one goes, and what it is called, as the web UI's layoutDesigner.ts does them.
 */

#include "uiclient/LayoutEditing.h"

#include "uiclient/LayoutEditingDetail.h"
#include "uiclient/Strings.h"

#include <algorithm>
#include <cmath>

namespace guitarfx::uiclient::layout_edit
{
using namespace detail;

std::optional<LayoutPoint> PositionOf(const json& layout, const Ref& ref)
{
    const auto* element = Find(layout, ref);

    if (element == nullptr || ref.kind == Kind::Background)
    {
        return std::nullopt;
    }

    const auto& at = ObjectAt(*element, ref.kind == Kind::DefaultControls ? "defaultControlsOffset" : "position");
    return LayoutPoint{NumberOr(at, "x", 0.0), NumberOr(at, "y", 0.0)};
}

bool SetPosition(json& layout, const Ref& ref, double x, double y)
{
    auto* element = Find(layout, ref);

    if (element == nullptr || ref.kind == Kind::Background || !std::isfinite(x) || !std::isfinite(y))
    {
        return false;
    }

    // On the canvas: a rectangle wholly, anything else by its corner and a little more.
    double maxX = Width(layout) - 8.0, maxY = Height(layout) - 8.0;

    if (ref.kind == Kind::Overlay)
    {
        const auto& size = ObjectAt(*element, "size");
        maxX = Width(layout) - NumberOr(size, "width", kMinOverlaySize);
        maxY = Height(layout) - NumberOr(size, "height", kMinOverlaySize);
    }

    x = std::round(std::clamp(x, 0.0, std::max(0.0, maxX)));
    y = std::round(std::clamp(y, 0.0, std::max(0.0, maxY)));
    (*element)[ref.kind == Kind::DefaultControls ? "defaultControlsOffset" : "position"] = Point(x, y);
    return true;
}

std::optional<LayoutSize> SizeOf(const json& layout, const Ref& ref)
{
    const auto* element = Find(layout, ref);

    if (element == nullptr)
    {
        return std::nullopt;
    }

    if (ref.kind == Kind::Overlay)
    {
        const auto& size = ObjectAt(*element, "size");
        return LayoutSize{NumberOr(size, "width", 160.0), NumberOr(size, "height", 100.0)};
    }

    if (ref.kind == Kind::Control && element->contains("size") && (*element)["size"].is_object())
    {
        const auto& size = (*element)["size"];
        return LayoutSize{NumberOr(size, "width", 180.0), NumberOr(size, "height", 36.0)};
    }

    if (ref.kind == Kind::DefaultControls && element->contains("defaultControlsArea") &&
        UsableControlsArea((*element)["defaultControlsArea"]))
    {
        const auto& area = (*element)["defaultControlsArea"];
        return LayoutSize{std::round(NumberOr(area, "width", 1.0)), std::round(NumberOr(area, "height", 1.0))};
    }

    return std::nullopt;
}

bool SetSize(json& layout, const Ref& ref, double width, double height)
{
    auto* element = Find(layout, ref);

    if (element == nullptr || !std::isfinite(width) || !std::isfinite(height))
    {
        return false;
    }

    if (ref.kind == Kind::Overlay)
    {
        const auto& at = ObjectAt(*element, "position");
        const double maxW = std::max(kMinOverlaySize, Width(layout) - NumberOr(at, "x", 0.0));
        const double maxH = std::max(kMinOverlaySize, Height(layout) - NumberOr(at, "y", 0.0));
        (*element)["size"] = {{"width", std::round(std::clamp(width, kMinOverlaySize, maxW))},
                              {"height", std::round(std::clamp(height, kMinOverlaySize, maxH))}};
        return true;
    }

    if (ref.kind == Kind::Control)
    {
        const double h = SizeOf(layout, ref).value_or(LayoutSize{180.0, 36.0}).height;
        (*element)["size"] = {{"width", std::round(std::clamp(width, 60.0, Width(layout)))}, {"height", h}};
        return true;
    }

    if (ref.kind == Kind::DefaultControls)
    {
        (*element)["defaultControlsArea"] = {{"width", std::round(std::max(1.0, width))},
                                             {"height", std::round(std::max(1.0, height))}};
        return true;
    }

    return false;
}

bool Remove(json& layout, const Ref& ref)
{
    const auto [list, key] = Home(ref.kind);

    if (list == nullptr || !layout.is_object() || !layout.contains(list) || !layout[list].is_array())
    {
        return false;
    }

    auto& items = layout[list];
    const auto before = items.size();
    json kept = json::array();

    for (auto& element : items)
    {
        if (!Matches(element, ref))
        {
            kept.push_back(std::move(element));
        }
    }

    items = std::move(kept);
    return items.size() != before;
}

Ref AddLabel(json& layout, LayoutPoint at, const std::string& text)
{
    const int grid = GridSize(layout);
    const auto id = NewId("label");
    ArrayAt(layout, "textLabels")
        .push_back({{"id", id},
                    {"text", text},
                    {"position", Point(std::max(0.0, Snap(at.x, grid)), std::max(0.0, Snap(at.y, grid)))},
                    {"fontSize", 14},
                    {"fontWeight", "normal"},
                    {"color", "#ffffff"},
                    {"textAlign", "center"}});
    return Ref::Label(id);
}

Ref AddOverlay(json& layout, LayoutPoint at)
{
    const int grid = GridSize(layout);
    const auto id = NewId("overlay");
    ArrayAt(layout, "overlays")
        .push_back({{"id", id},
                    {"position", Point(std::max(0.0, Snap(at.x, grid)), std::max(0.0, Snap(at.y, grid)))},
                    {"size", {{"width", 160}, {"height", 100}}},
                    {"style",
                     {{"visibilityMode", "always"},
                      {"toggleBypassOnClick", false},
                      {"backgroundColor", "#000000"},
                      {"backgroundOpacity", 0.25},
                      {"borderColor", "#ffffff"},
                      {"borderWidth", 1},
                      {"borderRadius", 0}}}});
    return Ref::Overlay(id);
}

Ref AddColourBackground(json& layout, const std::string& colour)
{
    const auto layer = NextFreeBackgroundLayer(layout);

    if (!layer)
    {
        return {};
    }

    ArrayAt(layout, "backgrounds")
        .push_back({{"layerIndex", *layer}, {"type", "color"}, {"value", colour}, {"opacity", 1}});
    return Ref::Background(*layer);
}

Ref SetImageBackground(json& layout, int layer, const std::string& imageId)
{
    if (layer < 0 || layer >= kMaxBackgroundLayers || imageId.empty())
    {
        return {};
    }

    const json bg = {{"layerIndex", layer}, {"type", "image"}, {"value", imageId}, {"opacity", 1}, {"size", "contain"}};

    if (auto* existing = Find(layout, Ref::Background(layer)))
    {
        *existing = bg;
    }
    else
    {
        ArrayAt(layout, "backgrounds").push_back(bg);
    }

    return Ref::Background(layer);
}

std::vector<ResourceCandidate> ResourceCandidates(const EffectTypeInfo* type,
                                                  const std::vector<ExposedResourceInfo>& exposed)
{
    std::vector<ResourceCandidate> candidates;
    const auto& slots = !exposed.empty() || type == nullptr ? exposed : type->exposedResources;

    for (const auto& slot : slots)
    {
        ResourceCandidate c;
        c.controlKey = "__resource__:" + slot.resourceId + ":" + std::to_string(slot.resourceIndex);
        c.displayName = slot.displayName.empty() ? slot.resourceId : slot.displayName;
        c.resourceType = slot.resourceType;
        c.resourceIndex = slot.resourceIndex;
        c.exposedResourceId = slot.resourceId;
        c.allowBrowseFile = slot.allowBrowseFile;
        candidates.push_back(std::move(c));
    }

    if (candidates.empty() && type != nullptr && type->requiresResource && !type->resourceType.empty())
    {
        ResourceCandidate c;
        c.controlKey = "__resource__:primary:0";
        c.displayName = type->resourceType == "nam"  ? Tr("common.model")
                        : type->resourceType == "ir" ? Tr("common.ir")
                                                     : Tr("common.resource");
        c.resourceType = type->resourceType;
        candidates.push_back(std::move(c));
    }

    return candidates;
}

std::vector<std::string> UsedControlKeys(const json& layout)
{
    std::vector<std::string> keys;

    for (const auto& control : ArrayAt(layout, "controls"))
    {
        keys.push_back(StringOr(control, "paramKey"));
    }

    return keys;
}

Ref AddParamControl(json& layout, const EffectParamInfo& param, LayoutPoint at)
{
    if (Find(layout, Ref::Control(param.key)) != nullptr)
    {
        return {};
    }

    const int grid = GridSize(layout);
    ArrayAt(layout, "controls")
        .push_back(
            {{"paramKey", param.key},
             {"bindingType", "parameter"},
             {"type", param.unit == "toggle" ? "toggle" : "knob"},
             {"position", Point(std::max(0.0, Snap(at.x, grid)), std::max(0.0, Snap(at.y, grid)))},
             {"style",
              {{"labelPosition", "top"}, {"showValue", true}, {"valuePosition", "bottom"}, {"knobStyle", "default"}}}});
    return Ref::Control(param.key);
}

Ref AddResourceControl(json& layout, const ResourceCandidate& slot, LayoutPoint at)
{
    if (Find(layout, Ref::Control(slot.controlKey)) != nullptr)
    {
        return {};
    }

    const int grid = GridSize(layout);
    json control = {{"paramKey", slot.controlKey},
                    {"bindingType", "resource"},
                    {"type", "dropdown"},
                    {"resourceType", slot.resourceType},
                    {"resourceIndex", slot.resourceIndex},
                    {"allowBrowseFile", slot.allowBrowseFile},
                    {"position", Point(std::max(0.0, Snap(at.x, grid)), std::max(0.0, Snap(at.y, grid)))},
                    {"size", {{"width", 180}, {"height", 36}}},
                    {"style", {{"labelPosition", "top"}, {"showValue", false}, {"valuePosition", "bottom"}}},
                    {"labelOverride", slot.displayName}};

    if (!slot.exposedResourceId.empty())
    {
        control["exposedResourceId"] = slot.exposedResourceId;
    }

    ArrayAt(layout, "controls").push_back(std::move(control));
    return Ref::Control(slot.controlKey);
}

json CopyElement(const json& layout, const Ref& ref)
{
    if (ref.kind != Kind::Control && ref.kind != Kind::Label && ref.kind != Kind::Overlay)
    {
        return nullptr;
    }

    const auto* element = Find(layout, ref);
    return element != nullptr ? json{{"kind", KindName(ref.kind)}, {"element", *element}} : json(nullptr);
}

Ref Paste(json& layout, const json& clipboard, double dx, double dy)
{
    if (!clipboard.is_object() || !clipboard.contains("element") || !clipboard["element"].is_object())
    {
        return {};
    }

    const auto kind = StringOr(clipboard, "kind");
    json element = clipboard["element"];
    Ref ref;

    if (kind == "label")
    {
        ref = Ref::Label(NewId("label"));
        element["id"] = ref.id;
    }
    else if (kind == "overlay")
    {
        ref = Ref::Overlay(NewId("overlay"));
        element["id"] = ref.id;
    }
    else if (kind == "control")
    {
        ref = Ref::Control(StringOr(element, "paramKey"));

        if (ref.id.empty() || Find(layout, ref) != nullptr)
        {
            return {};
        }
    }
    else
    {
        return {};
    }

    const auto& at = ObjectAt(element, "position");
    element["position"] = Point(NumberOr(at, "x", 0.0), NumberOr(at, "y", 0.0));
    const auto [list, key] = Home(ref.kind);
    ArrayAt(layout, list).push_back(std::move(element));
    SetPosition(layout, ref, NumberOr(at, "x", 0.0) + dx, NumberOr(at, "y", 0.0) + dy);
    return ref;
}

bool Restack(json& layout, const Ref& ref, int delta)
{
    if (delta == 0)
    {
        return false;
    }

    if (ref.kind == Kind::Background)
    {
        const int target = ref.layer + (delta > 0 ? 1 : -1);
        auto* element = Find(layout, ref);

        if (element == nullptr || target < 0 || target >= kMaxBackgroundLayers)
        {
            return false;
        }

        if (auto* other = Find(layout, Ref::Background(target)))
        {
            (*other)["layerIndex"] = ref.layer;
        }

        (*element)["layerIndex"] = target;
        return true;
    }

    const auto [list, key] = Home(ref.kind);

    if (list == nullptr || !layout.is_object() || !layout.contains(list) || !layout[list].is_array())
    {
        return false;
    }

    auto& items = layout[list];

    for (std::size_t i = 0; i < items.size(); ++i)
    {
        if (!Matches(items[i], ref))
        {
            continue;
        }

        const auto j = static_cast<std::ptrdiff_t>(i) + (delta > 0 ? 1 : -1);

        if (j < 0 || j >= static_cast<std::ptrdiff_t>(items.size()))
        {
            return false;
        }

        std::swap(items[i], items[static_cast<std::size_t>(j)]);
        return true;
    }

    return false;
}

LayoutPoint FreeSpot(const json& layout, double width, double height, const std::vector<Box>& taken)
{
    const int grid = GridSize(layout);
    const double w = Width(layout), h = Height(layout);
    const double margin = Snap(16.0, grid);
    constexpr double kClearance = 8.0;

    for (double y = margin; y + height <= h - margin + 0.5; y += grid)
    {
        for (double x = margin; x + width <= w - margin + 0.5; x += grid)
        {
            const Box spot{x - kClearance, y - kClearance, width + 2.0 * kClearance, height + 2.0 * kClearance};

            if (std::none_of(taken.begin(), taken.end(), [&spot](const Box& b) { return b.Overlaps(spot); }))
            {
                return {x, y};
            }
        }
    }

    return {std::max(0.0, Snap(w / 2.0 - width / 2.0, grid)), std::max(0.0, Snap(h / 2.0 - height / 2.0, grid))};
}

ElementName NameOf(const json& layout, const Ref& ref, const EffectTypeInfo* type)
{
    const auto* element = Find(layout, ref);

    if (element == nullptr)
    {
        return {};
    }

    switch (ref.kind)
    {
    case Kind::Control: {
        const bool slot = StringOr(*element, "bindingType") == "resource" || ref.id.rfind("__resource__:", 0) == 0;
        const auto controlType = StringOr(*element, "type", "knob");
        const auto* param = type != nullptr ? type->FindParam(ref.id) : nullptr;
        std::string name = StringOr(*element, "labelOverride");

        if (name.empty())
        {
            name = param != nullptr && !param->name.empty() ? param->name : ref.id;
        }

        const char* kind = slot                      ? Tr("common.slot")
                           : param == nullptr        ? Tr("common.missing")
                           : controlType == "toggle" ? Tr("layouts.switch")
                           : controlType == "slider" ? Tr("common.slider")
                                                     : Tr("common.knob");
        return {kind, name};
    }
    case Kind::Label:
        return {Tr("layouts.text"), StringOr(*element, "text")};
    case Kind::Overlay: {
        const auto& style = ObjectAt(*element, "style");
        const auto mode = StringOr(style, "visibilityMode", "always");
        const auto& size = ObjectAt(*element, "size");
        const auto dims = std::to_string(static_cast<int>(std::round(NumberOr(size, "width", 0.0)))) + "\xC3\x97" +
                          std::to_string(static_cast<int>(std::round(NumberOr(size, "height", 0.0))));

        if (style.value("toggleBypassOnClick", false) == true)
        {
            return {Tr("layouts.footswitch"), dims};
        }

        return {mode == "enabled"    ? Tr("layouts.lightOn")
                : mode == "bypassed" ? Tr("layouts.lightOff")
                                     : Tr("layouts.rectangle2"),
                dims};
    }
    case Kind::Background: {
        const auto bgType = StringOr(*element, "type");
        const std::string what = bgType == "image"      ? Tr("common.image")
                                 : bgType == "gradient" ? Tr("common.gradient")
                                                        : Tr("layouts.colour");
        return {Tr("layouts.background"), Tr("layouts.layer", {{"layer", ref.layer + 1}, {"what", what}})};
    }
    case Kind::DefaultControls:
        return {Tr("common.controls"), Tr("common.standardControls")};
    default:
        return {};
    }
}
} // namespace guitarfx::uiclient::layout_edit
