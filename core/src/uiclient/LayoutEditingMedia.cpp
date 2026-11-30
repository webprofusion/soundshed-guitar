/**
 * LayoutEditingMedia.cpp - Image controls, layout switches, shadows, canvas alignment,
 * layout asset inspection/replacement, image categories/credits, and import retargeting
 * (mirrors core/ui/ts/layoutDesigner/ alignTools, controlImageProperties, switchProperties,
 * shadowProperties, layoutAssets, layoutImport, layoutKnobImages, layoutImageCategories,
 * layoutImageCredits).
 */

#include "uiclient/LayoutEditing.h"
#include "uiclient/LayoutEditingDetail.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <functional>
#include <set>
#include <unordered_map>

namespace guitarfx::uiclient::layout_edit
{
using namespace detail;

namespace
{
constexpr int kMaxFrames = 1024;
constexpr int kMaxTextureEdge = 16384;
constexpr std::uint64_t kLargeDecodeBytes = 64ULL * 1024ULL * 1024ULL;
constexpr int kRenditionMinSourceEdge = 2048;

int ValidFrames(int frames)
{
    return (frames >= 2 && frames <= kMaxFrames) ? frames : 0;
}

std::pair<int, int> ImageDimensions(const std::string& imageId, const std::map<std::string, LayoutImageRef>& images)
{
    if (const auto it = images.find(imageId); it != images.end())
    {
        return {it->second.width, it->second.height};
    }

    return {0, 0};
}

double Round4(double value)
{
    return std::round(value * 10000.0) / 10000.0;
}

void FitFramesToImage(json& knobImage, const std::map<std::string, LayoutImageRef>& images)
{
    if (!knobImage.is_object() || StringOr(knobImage, "mode") != "filmstrip")
    {
        return;
    }

    const auto [w, h] = ImageDimensions(StringOr(knobImage, "imageId"), images);
    const auto strip = SquareFrameStrip(w, h);

    if (!strip)
    {
        return;
    }

    knobImage["frames"] = strip->frames;

    if (strip->columns > 1)
    {
        knobImage["columns"] = strip->columns;
    }
    else
    {
        knobImage.erase("columns");
    }
}

void PruneIfEmpty(json& parent, const char* key)
{
    if (const auto it = parent.find(key); it != parent.end() && it->is_object() && it->empty())
    {
        parent.erase(it);
    }
}

/// Visits every image id reference in `layout` in the exact order of layoutTypes.ts visitLayoutImageRefs.
void VisitImageRefs(json& layout,
                    const std::function<void(const std::string& id, const std::function<void(const std::string&)>& set,
                                             const std::string& where)>& fn)
{
    if (!layout.is_object())
    {
        return;
    }

    const auto visitField = [&](json& obj, const char* key, const std::string& where) {
        if (!obj.is_object())
        {
            return;
        }

        const auto it = obj.find(key);

        if (it != obj.end() && it->is_string() && !it->get<std::string>().empty())
        {
            const std::string current = it->get<std::string>();
            fn(current, [&](const std::string& next) { obj[key] = next; }, where);
        }
    };

    const auto visitKnobObj = [&](json& obj, const std::string& prefix) {
        if (!obj.is_object())
        {
            return;
        }

        visitField(obj, "imageId", prefix + " face");
        visitField(obj, "baseImageId", prefix + " base");
        visitField(obj, "glareImageId", prefix + " glare");
    };

    if (auto it = layout.find("backgrounds"); it != layout.end() && it->is_array())
    {
        for (std::size_t i = 0; i < it->size(); ++i)
        {
            auto& bg = (*it)[i];

            if (bg.is_object() && StringOr(bg, "type") == "image")
            {
                const int layer = static_cast<int>(NumberOr(bg, "layerIndex", static_cast<double>(i)));
                visitField(bg, "value", "Background " + std::to_string(layer + 1));
            }
        }
    }

    if (auto it = layout.find("knobImage"); it != layout.end() && it->is_object())
    {
        visitKnobObj(*it, "Layout knob");
    }

    if (auto it = layout.find("switchImage"); it != layout.end() && it->is_object())
    {
        visitField(*it, "offImageId", "Layout switch off");
        visitField(*it, "onImageId", "Layout switch on");

        if (auto sit = it->find("strip"); sit != it->end() && sit->is_object())
        {
            visitField(*sit, "imageId", "Layout switch strip");
        }
    }

    if (auto it = layout.find("controls"); it != layout.end() && it->is_array())
    {
        for (auto& control : *it)
        {
            if (!control.is_object())
            {
                continue;
            }

            auto sit = control.find("style");

            if (sit == control.end() || !sit->is_object())
            {
                continue;
            }

            const std::string label = HasText(control, "labelOverride") ? StringOr(control, "labelOverride")
                                                                        : StringOr(control, "paramKey", "Control");
            visitField(*sit, "knobImageId", label + " knob");

            if (auto kit = sit->find("knobImage"); kit != sit->end() && kit->is_object())
            {
                visitKnobObj(*kit, label);
            }

            if (auto tit = sit->find("toggleImage"); tit != sit->end() && tit->is_object())
            {
                visitField(*tit, "offImageId", label + " off");
                visitField(*tit, "onImageId", label + " on");

                if (auto stripIt = tit->find("strip"); stripIt != tit->end() && stripIt->is_object())
                {
                    visitField(*stripIt, "imageId", label + " strip");
                }
            }

            if (auto slit = sit->find("sliderImage"); slit != sit->end() && slit->is_object())
            {
                visitField(*slit, "trackImageId", label + " track");
                visitField(*slit, "thumbImageId", label + " thumb");

                if (auto stripIt = slit->find("strip"); stripIt != slit->end() && stripIt->is_object())
                {
                    visitField(*stripIt, "imageId", label + " strip");
                }
            }
        }
    }

    if (auto it = layout.find("overlays"); it != layout.end() && it->is_array())
    {
        for (std::size_t i = 0; i < it->size(); ++i)
        {
            auto& overlay = (*it)[i];

            if (!overlay.is_object())
            {
                continue;
            }

            if (auto sit = overlay.find("style"); sit != overlay.end() && sit->is_object())
            {
                visitField(*sit, "imageId", "Rectangle " + std::to_string(i + 1));
            }
        }
    }
}
} // namespace

// ── Align to Canvas ─────────────────────────────────────────────────────────────────────

bool AlignElement(json& layout, const Ref& ref, LayoutSize elementSize, AlignEdge edge)
{
    if (ref.kind != Kind::Control && ref.kind != Kind::Label && ref.kind != Kind::Overlay)
    {
        return false;
    }

    const auto current = PositionOf(layout, ref);

    if (!current)
    {
        return false;
    }

    const double canvasW = Width(layout);
    const double canvasH = Height(layout);
    const double elemW = std::max(0.0, elementSize.width);
    const double elemH = std::max(0.0, elementSize.height);
    double x = current->x;
    double y = current->y;

    switch (edge)
    {
    case AlignEdge::Left:
        x = 0.0;
        break;
    case AlignEdge::Center:
        x = std::round((canvasW - elemW) * 0.5);
        break;
    case AlignEdge::Right:
        x = std::round(canvasW - elemW);
        break;
    case AlignEdge::Top:
        y = 0.0;
        break;
    case AlignEdge::Middle:
        y = std::round((canvasH - elemH) * 0.5);
        break;
    case AlignEdge::Bottom:
        y = std::round(canvasH - elemH);
        break;
    }

    x = std::max(0.0, x);
    y = std::max(0.0, y);
    return SetPosition(layout, ref, x, y);
}

// ── Shadows ─────────────────────────────────────────────────────────────────────────────

json ControlShadowDefaults()
{
    return json{{"angle", 315.0}, {"elevation", 45.0}, {"softness", 0.4}, {"opacity", 0.5}};
}

void SetControlShadowEnabled(json& layout, bool enabled)
{
    if (!layout.is_object())
    {
        return;
    }

    if (enabled)
    {
        if (!layout.contains("controlShadow") || !layout["controlShadow"].is_object())
        {
            layout["controlShadow"] = ControlShadowDefaults();
        }
    }
    else
    {
        layout.erase("controlShadow");
    }
}

void SetControlShadowField(json& layout, const std::string& field, double value)
{
    if (!layout.is_object() || !std::isfinite(value))
    {
        return;
    }

    if (!layout.contains("controlShadow") || !layout["controlShadow"].is_object())
    {
        layout["controlShadow"] = ControlShadowDefaults();
    }

    auto& shadow = layout["controlShadow"];

    if (field == "angle")
    {
        double a = std::fmod(std::clamp(value, -3600.0, 3600.0), 360.0);

        if (a < 0.0)
        {
            a += 360.0;
        }

        shadow["angle"] = std::round(a);
    }
    else if (field == "elevation")
    {
        shadow["elevation"] = std::round(std::clamp(value, 15.0, 80.0));
    }
    else if (field == "softness")
    {
        shadow["softness"] = Round4(std::clamp(value, 0.0, 1.0));
    }
    else if (field == "opacity")
    {
        shadow["opacity"] = Round4(std::clamp(value, 0.0, 1.0));
    }
}

void SetControlCastShadow(json& layout, const std::string& paramKey, bool cast)
{
    auto* control = Find(layout, Ref::Control(paramKey));

    if (control == nullptr)
    {
        return;
    }

    auto& style = (*control)["style"];

    if (!style.is_object())
    {
        style = json::object();
    }

    if (cast)
    {
        style.erase("castShadow");
    }
    else
    {
        style["castShadow"] = false;
    }
}

// ── Image knobs, switches & sliders ─────────────────────────────────────────────────────

std::optional<StripGrid> SquareFrameStrip(int width, int height)
{
    if (width <= 0 || height <= 0)
    {
        return std::nullopt;
    }

    if (height > width && height % width == 0)
    {
        if (const int frames = ValidFrames(height / width); frames > 0)
        {
            return StripGrid{frames, 1};
        }
    }

    if (width > height && width % height == 0)
    {
        if (const int frames = ValidFrames(width / height); frames > 0)
        {
            return StripGrid{frames, frames};
        }
    }

    return std::nullopt;
}

json StripFor(const std::string& imageId, int width, int height, int frames)
{
    const int count = ValidFrames(frames) > 0 ? ValidFrames(frames) : 2;
    const int columns = (width > 0 && height > 0 && width > height) ? count : 1;
    const int rows = (count + columns - 1) / columns;
    json strip = {{"imageId", imageId}, {"frames", count}};

    if (columns > 1)
    {
        strip["columns"] = columns;
    }

    if (width > 0 && height > 0 && rows > 0)
    {
        const double aspect = (static_cast<double>(height) / rows) / (static_cast<double>(width) / columns);

        if (std::isfinite(aspect) && aspect > 0.0)
        {
            strip["aspect"] = Round4(aspect);
        }
    }

    return strip;
}

void SetKnobImageMode(json& owner, const std::string& mode, const std::map<std::string, LayoutImageRef>& images)
{
    if (!owner.is_object())
    {
        return;
    }

    if (mode != "rotate" && mode != "filmstrip")
    {
        owner.erase("knobImage");
        return;
    }

    json existing = owner.contains("knobImage") && owner["knobImage"].is_object() ? owner["knobImage"] : json::object();
    std::string imageId = StringOr(existing, "imageId");

    if (imageId.empty())
    {
        imageId = StringOr(owner, "knobImageId");
    }

    existing["mode"] = mode;
    existing["imageId"] = imageId;

    if (mode == "filmstrip" && !existing.contains("frames"))
    {
        existing["frames"] = 64;
    }

    FitFramesToImage(existing, images);
    owner["knobImage"] = std::move(existing);
}

void SetKnobImageId(json& owner, const std::string& imageId, const std::map<std::string, LayoutImageRef>& images)
{
    if (!owner.is_object() || !owner.contains("knobImage") || !owner["knobImage"].is_object())
    {
        return;
    }

    auto& knob = owner["knobImage"];
    knob["imageId"] = imageId;
    FitFramesToImage(knob, images);
}

void SetSwitchImageField(json& owner, const char* key, const std::string& field, const std::string& imageId,
                         const std::map<std::string, LayoutImageRef>& images, int defaultFrames)
{
    if (!owner.is_object())
    {
        return;
    }

    if (imageId.empty())
    {
        if (auto it = owner.find(key); it != owner.end() && it->is_object())
        {
            it->erase(field);

            if (field == "offImageId")
            {
                it->erase("aspect");
            }

            PruneIfEmpty(owner, key);
        }

        return;
    }

    if (!owner.contains(key) || !owner[key].is_object())
    {
        owner[key] = json::object();
    }

    auto& sw = owner[key];
    const auto [w, h] = ImageDimensions(imageId, images);

    if (field == "strip")
    {
        const int frames = (sw.contains("strip") && sw["strip"].is_object())
                               ? static_cast<int>(NumberOr(sw["strip"], "frames", static_cast<double>(defaultFrames)))
                               : defaultFrames;
        sw["strip"] = StripFor(imageId, w, h, frames);
    }
    else
    {
        sw[field] = imageId;

        if (field == "offImageId" && w > 0 && h > 0)
        {
            sw["aspect"] = Round4(static_cast<double>(h) / static_cast<double>(w));
        }
    }
}

void SetSwitchStripFrames(json& owner, const char* key, int frames, const std::map<std::string, LayoutImageRef>& images)
{
    if (!owner.is_object() || !owner.contains(key) || !owner[key].is_object())
    {
        return;
    }

    auto& sw = owner[key];

    if (!sw.contains("strip") || !sw["strip"].is_object())
    {
        return;
    }

    const std::string imageId = StringOr(sw["strip"], "imageId");

    if (imageId.empty())
    {
        return;
    }

    const auto [w, h] = ImageDimensions(imageId, images);
    sw["strip"] = StripFor(imageId, w, h, std::clamp(frames, 2, kMaxFrames));
}

void SetSliderImageField(json& style, const std::string& field, const std::string& imageId,
                         const std::map<std::string, LayoutImageRef>& images, int defaultFrames)
{
    SetSwitchImageField(style, "sliderImage", field, imageId, images, defaultFrames);
}

void SetSliderStripFrames(json& style, int frames, const std::map<std::string, LayoutImageRef>& images)
{
    SetSwitchStripFrames(style, "sliderImage", frames, images);
}

// ── Licences, credits, categories & layout assets ───────────────────────────────────────

const std::vector<ImageLicenseOption>& ImageLicenses()
{
    static const std::vector<ImageLicenseOption> kLicenses = {
        {"CC0-1.0", "CC0 1.0 (Public Domain)"},
        {"CC-BY-4.0", "CC BY 4.0"},
        {"CC-BY-SA-4.0", "CC BY-SA 4.0"},
        {"CC-BY-ND-4.0", "CC BY-ND 4.0"},
        {"CC-BY-NC-4.0", "CC BY-NC 4.0"},
        {"CC-BY-NC-SA-4.0", "CC BY-NC-SA 4.0"},
        {"CC-BY-NC-ND-4.0", "CC BY-NC-ND 4.0"},
        {"own", "Own work"},
        {"other", "Other"},
    };
    return kLicenses;
}

bool IsValidImageLicense(const std::string& id)
{
    for (const auto& opt : ImageLicenses())
    {
        if (id == opt.id)
        {
            return true;
        }
    }

    return false;
}

std::string CleanCredit(const std::string& text)
{
    std::string out;
    out.reserve(std::min<std::size_t>(text.size(), 300));
    bool prevSpace = true;

    for (unsigned char c : text)
    {
        if (c < 0x20 || c == 0x7F || c == ' ')
        {
            if (!prevSpace)
            {
                out.push_back(' ');
                prevSpace = true;
            }
        }
        else
        {
            out.push_back(static_cast<char>(c));
            prevSpace = false;
        }
    }

    if (!out.empty() && out.back() == ' ')
    {
        out.pop_back();
    }

    if (out.size() > 300)
    {
        std::size_t cut = 300;

        // Do not slice in the middle of a multi-byte UTF-8 sequence.
        while (cut > 0 && (static_cast<unsigned char>(out[cut]) & 0xC0) == 0x80)
        {
            --cut;
        }

        out.resize(cut);

        while (!out.empty() && out.back() == ' ')
        {
            out.pop_back();
        }
    }

    return out;
}

std::string InferImageCategory(const LayoutImageRef& image, const std::map<std::string, json>& rawLayouts)
{
    if (image.category == "background" || image.category == "knob" || image.category == "switch" ||
        image.category == "general")
    {
        return image.category;
    }

    bool usedAsBackground = false;
    bool usedAsKnob = false;
    bool usedAsSwitch = false;

    for (const auto& [id, layout] : rawLayouts)
    {
        if (!layout.is_object())
        {
            continue;
        }

        for (const auto& bg : ArrayAt(layout, "backgrounds"))
        {
            if (StringOr(bg, "type") == "image" && StringOr(bg, "value") == image.imageId)
            {
                usedAsBackground = true;
            }
        }

        const auto& layoutKnob = ObjectAt(layout, "knobImage");

        if (StringOr(layoutKnob, "imageId") == image.imageId || StringOr(layoutKnob, "baseImageId") == image.imageId ||
            StringOr(layoutKnob, "glareImageId") == image.imageId)
        {
            usedAsKnob = true;
        }

        const auto& layoutSw = ObjectAt(layout, "switchImage");

        if (StringOr(layoutSw, "offImageId") == image.imageId || StringOr(layoutSw, "onImageId") == image.imageId ||
            StringOr(ObjectAt(layoutSw, "strip"), "imageId") == image.imageId)
        {
            usedAsSwitch = true;
        }

        for (const auto& control : ArrayAt(layout, "controls"))
        {
            const auto& style = ObjectAt(control, "style");

            if (StringOr(style, "knobImageId") == image.imageId)
            {
                usedAsKnob = true;
            }

            const auto& ki = ObjectAt(style, "knobImage");

            if (StringOr(ki, "imageId") == image.imageId || StringOr(ki, "baseImageId") == image.imageId ||
                StringOr(ki, "glareImageId") == image.imageId)
            {
                usedAsKnob = true;
            }

            const auto& ti = ObjectAt(style, "toggleImage");

            if (StringOr(ti, "offImageId") == image.imageId || StringOr(ti, "onImageId") == image.imageId ||
                StringOr(ObjectAt(ti, "strip"), "imageId") == image.imageId)
            {
                usedAsSwitch = true;
            }
        }
    }

    if (usedAsBackground)
    {
        return "background";
    }

    if (usedAsKnob)
    {
        return "knob";
    }

    if (usedAsSwitch)
    {
        return "switch";
    }

    return "general";
}

std::string FormatByteSize(std::uint64_t bytes)
{
    char buf[32];

    if (bytes >= 1024ULL * 1024ULL)
    {
        std::snprintf(buf, sizeof(buf), "%.1f MB", static_cast<double>(bytes) / (1024.0 * 1024.0));
    }
    else
    {
        const auto kb = std::max<std::uint64_t>(1, (bytes + 512) / 1024);
        std::snprintf(buf, sizeof(buf), "%llu KB", static_cast<unsigned long long>(kb));
    }

    return buf;
}

std::vector<LayoutAssetEntry> CollectLayoutAssets(const json& layout,
                                                  const std::map<std::string, LayoutImageRef>& images)
{
    std::vector<LayoutAssetEntry> entries;
    std::unordered_map<std::string, std::size_t> indexById;
    json copy = layout;

    VisitImageRefs(copy, [&](const std::string& imageId, const std::function<void(const std::string&)>&,
                             const std::string& where) {
        auto it = indexById.find(imageId);

        if (it == indexById.end())
        {
            indexById[imageId] = entries.size();
            LayoutAssetEntry entry;
            entry.imageId = imageId;

            if (const auto imgIt = images.find(imageId);
                imgIt != images.end() && imgIt->second.width > 0 && imgIt->second.height > 0)
            {
                entry.decodedBytes = static_cast<std::uint64_t>(imgIt->second.width) *
                                     static_cast<std::uint64_t>(imgIt->second.height) * 4ULL;
            }

            entries.push_back(std::move(entry));
            it = indexById.find(imageId);
        }

        auto& uses = entries[it->second].uses;

        if (std::find(uses.begin(), uses.end(), where) == uses.end())
        {
            uses.push_back(where);
        }
    });

    std::set<std::string> filmstrips;

    if (const auto& lk = ObjectAt(layout, "knobImage"); StringOr(lk, "mode") == "filmstrip" && HasText(lk, "imageId"))
    {
        filmstrips.insert(StringOr(lk, "imageId"));
    }

    for (const auto& control : ArrayAt(layout, "controls"))
    {
        const auto& ki = ObjectAt(ObjectAt(control, "style"), "knobImage");

        if (StringOr(ki, "mode") == "filmstrip" && HasText(ki, "imageId"))
        {
            filmstrips.insert(StringOr(ki, "imageId"));
        }
    }

    for (auto& entry : entries)
    {
        const auto imgIt = images.find(entry.imageId);

        if (imgIt == images.end())
        {
            entry.warnings.push_back("Not in the image library, so nothing is drawn for it.");
            continue;
        }

        const auto& img = imgIt->second;
        const int longest = std::max(img.width, img.height);

        if (entry.decodedBytes > kLargeDecodeBytes)
        {
            std::string warn = "Decodes to " + FormatByteSize(entry.decodedBytes) + " at full size";

            if (longest > kRenditionMinSourceEdge)
            {
                warn += "; smaller copies are drawn where they are sharp enough";
            }

            warn += ".";
            entry.warnings.push_back(std::move(warn));
        }

        if (filmstrips.count(entry.imageId) > 0 && img.height > kMaxTextureEdge)
        {
            entry.warnings.push_back(
                "Taller than 16,384 px, which many GPUs cannot draw in one piece: lay the frames out in columns.");
        }
    }

    return entries;
}

int ReplaceImageId(json& layout, const std::string& fromId, const std::string& toId)
{
    if (fromId.empty() || toId.empty() || fromId == toId)
    {
        return 0;
    }

    int count = 0;
    VisitImageRefs(layout, [&](const std::string& imageId, const std::function<void(const std::string&)>& set,
                               const std::string&) {
        if (imageId == fromId)
        {
            set(toId);
            ++count;
        }
    });
    return count;
}

// ── Import normalization ────────────────────────────────────────────────────────────────

PreparedImport PrepareImportedLayout(const json& rawImported, const std::string& openEffectType,
                                     const std::string& openBlendId, const std::string& openLayoutId,
                                     const std::string& fallbackName, const std::vector<std::string>& validParamKeys,
                                     const std::vector<std::string>& validResourceKeys, const std::string& nowIso)
{
    PreparedImport out;
    out.layout = rawImported.is_object() ? rawImported : json::object();
    Normalize(out.layout);

    if (const auto theme = StringOr(out.layout, "containerTheme");
        !theme.empty() && theme != "dark" && theme != "light" && theme != "classic")
    {
        out.layout.erase("containerTheme");
    }

    out.layout["layoutId"] = openLayoutId;
    out.layout["effectType"] = openEffectType;

    if (!openBlendId.empty())
    {
        out.layout["blendId"] = openBlendId;
    }
    else
    {
        out.layout.erase("blendId");
    }

    if (StringOr(out.layout, "name").empty())
    {
        out.layout["name"] = fallbackName.empty() ? "Imported Layout" : fallbackName;
    }

    if (!HasText(out.layout, "createdAt"))
    {
        out.layout["createdAt"] = nowIso;
    }

    out.layout["modifiedAt"] = nowIso;
    out.layout.erase("thumbnailDataUrl");
    out.layout.erase("imageAssets");

    const std::set<std::string> params(validParamKeys.begin(), validParamKeys.end());
    const std::set<std::string> resources(validResourceKeys.begin(), validResourceKeys.end());

    if (!out.layout.value("useDefaultControls", false))
    {
        for (const auto& control : ArrayAt(out.layout, "controls"))
        {
            const std::string key = StringOr(control, "paramKey");
            const bool isResource = StringOr(control, "bindingType") == "resource";

            if (key.empty() || (isResource ? resources.count(key) == 0 : params.count(key) == 0))
            {
                ++out.unmatchedControls;
            }
        }
    }

    return out;
}
} // namespace guitarfx::uiclient::layout_edit
