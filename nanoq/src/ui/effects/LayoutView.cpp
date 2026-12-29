// A custom effect layout drawn and played (see LayoutView.h). The web UI's layoutRenderer.ts
// builds it from positioned elements scaled by a CSS transform; here one canvas holds them, laid
// out at their design positions (PlacedLayer) and scaled as one piece (ScaledElement), so a
// control's drag, a click and a redraw all pass through the same transform.

#include "ui/effects/LayoutView.h"

#include "ui/effects/LayoutFonts.h"
#include "ui/effects/LayoutGeometry.h"
#include "ui/widgets/Scaled.h"
#include "ui/widgets/TextDraw.h"
#include "ui/widgets/Widgets.h"
#include "uiclient/ParamFormat.h"

#include <algorithm>
#include <cmath>
#include <optional>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using namespace layout_geometry;

namespace
{
constexpr float kCornerRadius = 8.0f;

/// Children at fixed rectangles from its top-left corner, drawn in the order added: the layout's
/// absolute positioning.
class PlacedLayer final : public el::vector_composite<el::layer_element>
{
  public:
    PlacedLayer(float w, float h) : mW(w), mH(h)
    {
    }

    void Add(Ptr child, el::rect at)
    {
        push_back(std::move(child));
        mRects.push_back(at);
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mW, mH}, {mW, mH}};
    }

    el::rect bounds_of(const el::context& ctx, std::size_t index) const override
    {
        const auto r = mRects[index];
        return {ctx.bounds.left + r.left, ctx.bounds.top + r.top, ctx.bounds.left + r.right, ctx.bounds.top + r.bottom};
    }

  private:
    float mW, mH;
    std::vector<el::rect> mRects;
};

el::color ToColour(const LayoutColour& c, double opacity = 1.0)
{
    const double a = std::clamp(c.a * opacity, 0.0, 1.0);
    return el::rgba(c.r, c.g, c.b, static_cast<std::uint8_t>(std::lround(a * 255.0)));
}

/// The text inks a layout's container theme gives, or the app theme's when it sets none.
struct Inks
{
    el::color label, value, text;
};

Inks InksFor(const Theme& theme, const std::string& containerTheme)
{
    if (containerTheme == "light")
    {
        return {el::rgba(70, 74, 86, 255), el::rgba(96, 100, 112, 255), el::rgba(24, 26, 32, 255)};
    }

    if (containerTheme == "dark" || containerTheme == "classic")
    {
        return {el::rgba(201, 209, 225, 210), el::rgba(160, 168, 186, 230), el::rgba(238, 242, 255, 255)};
    }

    // A layout's artwork is dark in every theme, so its writing is too light for the page.
    return {theme.TextOnDarkSecondary(), theme.TextMuted(), theme.TextOnDark()};
}

void DrawImageInto(artist::canvas& cnv, const artist::image& image, el::rect box, const std::string& fit)
{
    if (fit == "cover")
    {
        DrawImageCovering(cnv, image, box);
    }
    else if (fit == "stretch")
    {
        cnv.draw(image, box);
    }
    else
    {
        DrawImageFitted(cnv, image, box);
    }
}

/// How wide a background layer's picture is drawn on a canvas `w` by `h`, for a picture `size` big
/// (layoutRenditions.ts backgroundDrawnWidth): what chooses its copy.
float BackgroundDrawnWidth(const LayoutBackground& bg, el::extent size, float w, float h)
{
    if (size.x <= 0.0f || size.y <= 0.0f)
    {
        return w;
    }

    if (bg.size == "contain")
    {
        return size.x * std::min(w / size.x, h / size.y);
    }

    if (bg.size == "stretch")
    {
        return w;
    }

    if (bg.size == "custom")
    {
        return bg.scale && *bg.scale > 0.0 ? static_cast<float>(*bg.scale) * w : w;
    }

    if (bg.size == "tile")
    {
        return size.x;
    }

    return size.x * std::max(w / size.x, h / size.y);
}

/// `size` is the original picture's, which a smaller copy of it is drawn at.
void DrawBackgroundImage(artist::canvas& cnv, const artist::image& image, el::extent size, const LayoutBackground& bg,
                         el::rect canvasBox)
{
    if (size.x <= 0.0f || size.y <= 0.0f)
    {
        return;
    }

    const float w = canvasBox.width(), h = canvasBox.height();
    // CSS background-position: the top-left corner moved by the offsets, for every size mode.
    const float x = canvasBox.left + static_cast<float>(bg.offsetX);
    const float y = canvasBox.top + static_cast<float>(bg.offsetY);

    if (bg.size == "tile")
    {
        // Repeated both ways from the offset at the picture's own size, covering the canvas.
        const float startX = x - std::ceil((x - canvasBox.left) / size.x) * size.x;
        const float startY = y - std::ceil((y - canvasBox.top) / size.y) * size.y;

        for (float ty = startY; ty < canvasBox.bottom; ty += size.y)
        {
            for (float tx = startX; tx < canvasBox.right; tx += size.x)
            {
                cnv.draw(image, el::rect{tx, ty, tx + size.x, ty + size.y});
            }
        }

        return;
    }

    float dw = size.x, dh = size.y; // "auto": its own size, as CSS draws a size it cannot read

    if (bg.size == "cover" || bg.size == "contain")
    {
        const float s = bg.size == "cover" ? std::max(w / size.x, h / size.y) : std::min(w / size.x, h / size.y);
        dw = size.x * s;
        dh = size.y * s;
    }
    else if (bg.size == "stretch")
    {
        dw = w;
        dh = h;
    }
    else if (bg.size == "custom" && bg.scale)
    {
        // A percentage of the canvas's width, the height keeping the picture's aspect.
        dw = static_cast<float>(*bg.scale) * w;
        dh = dw * size.y / size.x;
    }

    cnv.draw(image, el::rect{x, y, x + dw, y + dh});
}

/// A rectangle overlay's paint: its fill (a hex colour takes the opacity, as colorWithAlpha
/// applies it), its picture, and its border inside the edge.
void DrawOverlay(artist::canvas& cnv, LayoutImages& images, const LayoutOverlay& overlay, el::rect r)
{
    const float radius = std::min(static_cast<float>(overlay.borderRadius), std::min(r.width(), r.height()) * 0.5f);
    auto state = cnv.new_state();
    // An unreadable colour falls back to black, which is hex, so it takes the opacity too.
    const auto parsed = ParseLayoutColour(overlay.backgroundColor);
    const auto first = overlay.backgroundColor.find_first_not_of(" \t");
    const bool hex = !parsed || (first != std::string::npos && overlay.backgroundColor[first] == '#');
    cnv.fill_style(ToColour(parsed.value_or(LayoutColour{}), hex ? overlay.backgroundOpacity : 1.0));
    cnv.begin_path();
    cnv.add_round_rect(r, radius);
    cnv.fill();

    if (!overlay.imageId.empty())
    {
        if (const auto image = images.Find(overlay.imageId, images.DevicePixels(cnv, r.width())))
        {
            auto clip = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(r, radius);
            cnv.clip();
            DrawImageInto(cnv, *image, r, overlay.imageFit);
        }
    }

    if (overlay.borderWidth > 0.0)
    {
        const float bw = static_cast<float>(overlay.borderWidth);
        cnv.stroke_style(ToColour(ParseLayoutColour(overlay.borderColor).value_or(LayoutColour{255, 255, 255, 1.0})));
        cnv.line_width(bw);
        cnv.begin_path();
        const el::rect inner{r.left + bw * 0.5f, r.top + bw * 0.5f, r.right - bw * 0.5f, r.bottom - bw * 0.5f};
        cnv.add_round_rect(inner, std::max(0.0f, radius - bw * 0.5f));
        cnv.stroke();
    }
}

/// The canvas under the controls: background layers, bottom first, and the rectangles that are
/// not bypass switches. It takes no events.
class LayoutBackdropView final : public el::element
{
  public:
    LayoutBackdropView(LayoutImages& images, std::shared_ptr<const EffectLayout> layout, bool bypassed)
        : mImages(images), mLayout(std::move(layout)), mBypassed(bypassed)
    {
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        for (const auto& bg : mLayout->backgrounds)
        {
            DrawLayer(cnv, bg, b);
        }

        for (const auto& overlay : mLayout->overlays)
        {
            if (!overlay.toggleBypassOnClick && LayoutOverlayVisible(overlay, mBypassed))
            {
                DrawOverlay(cnv, mImages, overlay, Place(b, overlay));
            }
        }
    }

    static el::rect Place(el::rect b, const LayoutOverlay& overlay)
    {
        const float x = b.left + std::round(static_cast<float>(overlay.position.x));
        const float y = b.top + std::round(static_cast<float>(overlay.position.y));
        return {x, y, x + std::round(static_cast<float>(overlay.size.width)),
                y + std::round(static_cast<float>(overlay.size.height))};
    }

  private:
    void DrawLayer(artist::canvas& cnv, const LayoutBackground& bg, el::rect b)
    {
        const double opacity = std::clamp(bg.opacity, 0.0, 1.0);
        auto state = cnv.new_state();

        if (bg.type == "image")
        {
            // A faded picture is drawn as one layer at its opacity, as the web UI fades the layer.
            if (opacity <= 0.01)
            {
                return;
            }

            // The original's size lays it out; the copy drawn has a pixel for each device pixel.
            const auto original = mImages.SourceSize(bg.value);
            const auto shown =
                original ? mImages.Find(bg.value, mImages.DevicePixels(
                                                      cnv, BackgroundDrawnWidth(bg, *original, b.width(), b.height())))
                         : mImages.Find(bg.value);

            if (shown)
            {
                const auto layout = original.value_or(shown->size());

                if (opacity < 1.0)
                {
                    auto group = cnv.new_group(static_cast<float>(opacity));
                    DrawBackgroundImage(cnv, *shown, layout, bg, b);
                }
                else
                {
                    DrawBackgroundImage(cnv, *shown, layout, bg, b);
                }
            }

            return;
        }

        const auto paint = ParseLayoutPaint(bg.value);

        if (paint.kind == LayoutPaint::Kind::Solid)
        {
            cnv.fill_style(ToColour(paint.colour, opacity));
            cnv.fill_rect(b);
        }
        else if (paint.kind == LayoutPaint::Kind::Linear && !paint.stops.empty())
        {
            double x0 = 0, y0 = 0, x1 = 0, y1 = 0;
            LinearGradientLine(paint.angleDegrees, b.width(), b.height(), x0, y0, x1, y1);
            artist::canvas::linear_gradient gradient{
                el::point{b.left + static_cast<float>(x0), b.top + static_cast<float>(y0)},
                el::point{b.left + static_cast<float>(x1), b.top + static_cast<float>(y1)}};

            for (const auto& stop : paint.stops)
            {
                gradient.add_color_stop(static_cast<float>(stop.offset), ToColour(stop.colour, opacity));
            }

            cnv.fill_style(gradient);
            cnv.fill_rect(b);
        }
    }

    LayoutImages& mImages;
    std::shared_ptr<const EffectLayout> mLayout;
    bool mBypassed;
};

/// The layout's own text, over the controls. It takes no events.
/// A layout says how large its text is and is then drawn at a scale, so 10 px at 0.7 was 7. Its names
/// and values keep 11 px on screen, at no more than 1.6 times the size it gives them, past which they
/// would run into their neighbours (ts/layoutTextFloor.ts). `drawnScale` is all it is drawn at, or 0
/// to keep the size given.
float LayoutTextSize(double size, double drawnScale)
{
    return static_cast<float>(drawnScale > 0.0 ? std::clamp(11.0 / drawnScale, size, 1.6 * size) : size);
}

class LayoutTextView final : public el::element
{
  public:
    LayoutTextView(std::shared_ptr<const EffectLayout> layout, el::color ink, double drawnScale)
        : mLayout(std::move(layout)), mInk(ink), mDrawnScale(drawnScale)
    {
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }

    void draw(const el::context& ctx) override
    {
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        for (const auto& label : mLayout->textLabels)
        {
            if (label.text.empty())
            {
                continue;
            }

            const float size = LayoutTextSize(std::clamp(label.fontSize, 1.0, 512.0), mDrawnScale);
            // Its own family and weight (renderTextLabels), else the theme's face.
            const auto font = LayoutFont(label.fontFamily, label.fontWeight).size(size);
            const float x = b.left + std::round(static_cast<float>(label.position.x));
            const float y = b.top + std::round(static_cast<float>(label.position.y));
            const auto colour = ParseLayoutColour(label.color);
            const auto ink = colour ? ToColour(*colour) : mInk;
            const float lineH = size * 1.25f;

            // Split lines so textAlign aligns multi-line labels inside their widest line (matching CSS span).
            std::vector<std::string> lines;
            std::size_t start = 0;

            while (start <= label.text.size())
            {
                const auto nl = label.text.find('\n', start);
                lines.push_back(nl == std::string::npos ? label.text.substr(start)
                                                        : label.text.substr(start, nl - start));

                if (nl == std::string::npos)
                {
                    break;
                }

                start = nl + 1;
            }

            float maxW = 0.0f;

            for (const auto& line : lines)
            {
                maxW = std::max(maxW, MeasureTextWidth(line, font));
            }

            const auto align = label.textAlign == "center"  ? HAlign::Centre
                               : label.textAlign == "right" ? HAlign::Right
                                                            : HAlign::Left;
            const float boxW = std::max(maxW + 2.0f, 8.0f);

            for (std::size_t i = 0; i < lines.size(); ++i)
            {
                const float ly = y + static_cast<float>(i) * lineH;
                FillText(cnv, lines[i], font, ink, el::rect{x, ly, x + boxW, ly + lineH}, align);
            }
        }
    }

  private:
    std::shared_ptr<const EffectLayout> mLayout;
    el::color mInk;
    double mDrawnScale;
};

/// A rectangle that switches the effect's bypass: always there to click, drawn only while its
/// visibility mode says so, over everything else.
class BypassHotspot final : public el::element
{
  public:
    BypassHotspot(LayoutImages& images, LayoutOverlay overlay, bool visible, std::function<void()> onClick)
        : mImages(images), mOverlay(std::move(overlay)), mVisible(visible), mOnClick(std::move(onClick))
    {
    }

    bool wants_control() const override
    {
        return true;
    }

    void draw(const el::context& ctx) override
    {
        if (mVisible)
        {
            DrawOverlay(ctx.canvas, mImages, mOverlay, ctx.bounds);
        }
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left)
        {
            return false;
        }

        if (btn.down)
        {
            mDown = true;
        }
        else
        {
            const bool wasDown = mDown;
            mDown = false;

            if (wasDown && !ReleasedAway(btn) && ctx.bounds.includes(btn.pos) && mOnClick)
            {
                mOnClick();
            }
        }

        return true;
    }

  private:
    LayoutImages& mImages;
    LayoutOverlay mOverlay;
    bool mVisible;
    std::function<void()> mOnClick;
    bool mDown = false;
};

/// The control itself, by kind: a knob's diameter, a switch's size, a slider's length and the
/// height its margins give it (layoutControlImages.ts).
el::extent ControlExtent(LayoutControlKind kind, const LayoutControlStyle& style, bool imageToggle, bool imageSlider)
{
    switch (kind)
    {
    case LayoutControlKind::Toggle:

        if (imageToggle)
        {
            const auto size = LayoutToggleSize(style);
            return {static_cast<float>(size.width), static_cast<float>(size.height)};
        }

        return {36.0f, 20.0f};
    case LayoutControlKind::Slider:
        return {static_cast<float>(LayoutSliderLength(style)), imageSlider ? 32.0f : 20.0f};
    default: {
        const float d = static_cast<float>(LayoutKnobDiameter(style));
        return {d, d};
    }
    }
}
} // namespace

// ── LayoutImages ───────────────────────────────────────────────────────────────────────

std::shared_ptr<artist::image> LayoutImages::Find(const std::string& imageId)
{
    if (imageId.empty())
    {
        return nullptr;
    }

    if (const auto it = mImages.find(imageId); it != mImages.end())
    {
        return it->second;
    }

    auto image = Load(mResolve ? mResolve(imageId) : std::nullopt);
    mImages[imageId] = image;
    return image;
}

std::shared_ptr<artist::image> LayoutImages::Find(const std::string& imageId, float devicePixels)
{
    const auto* info = !imageId.empty() && mInfo && mRendition ? mInfo(imageId) : nullptr;
    const int edge = info != nullptr ? ChooseLayoutRendition(*info, devicePixels, 1.0) : 0;

    if (edge <= 0)
    {
        return Find(imageId);
    }

    const auto key = imageId + "\n" + std::to_string(edge); // no id holds a line break
    auto it = mImages.find(key);

    if (it == mImages.end())
    {
        it = mImages.emplace(key, Load(mRendition(imageId, edge))).first;
    }

    // A copy listed but gone (or undecodable) leaves the original to draw.
    return it->second ? it->second : Find(imageId);
}

std::optional<el::extent> LayoutImages::SourceSize(const std::string& imageId) const
{
    const auto* info = mInfo ? mInfo(imageId) : nullptr;

    if (info == nullptr || info->width <= 0 || info->height <= 0)
    {
        return std::nullopt;
    }

    return el::extent{static_cast<float>(info->width), static_cast<float>(info->height)};
}

float LayoutImages::DevicePixels(artist::canvas& cnv, float width) const
{
    const auto a = cnv.user_to_device(el::point{0.0f, 0.0f});
    const auto b = cnv.user_to_device(el::point{width, 0.0f});
    const float ratio = mPixelRatio ? mPixelRatio() : 1.0f;
    return std::hypot(b.x - a.x, b.y - a.y) * (std::isfinite(ratio) && ratio > 0.0f ? ratio : 1.0f);
}

std::shared_ptr<artist::image> LayoutImages::Load(const std::optional<std::filesystem::path>& file)
{
    if (!file)
    {
        return nullptr;
    }

    try
    {
        auto image = std::make_shared<artist::image>(*file);
        return image->size().x > 0.0f && image->size().y > 0.0f ? image : nullptr;
    }
    catch (...)
    {
        return nullptr; // a format the backend cannot decode (an SVG) draws nothing
    }
}

// ── Building ───────────────────────────────────────────────────────────────────────────

/// How a control's label is written: its text, ink, size and side, as the control and the layout
/// have them.
void SetLabelLook(LayoutControlView::Look& look, const EffectLayout& layout, const LayoutControl& control,
                  std::string label, const Inks& inks, double drawnScale)
{
    const auto& side = control.style.labelPosition;
    const bool shown = !control.style.hideLabel;
    look.label = std::move(label);
    look.labelTop = shown && side == "top";
    look.labelBottom = shown && side == "bottom";
    look.labelLeft = shown && side == "left";
    look.labelRight = shown && side == "right";
    look.labelSize = LayoutTextSize(LayoutLabelFontSize(layout, control), drawnScale);
    look.labelMaxWidth = static_cast<float>(LayoutLabelMaxWidth(layout));
    look.fontFamily = layout.controlFontFamily;
    const auto colour = LayoutLabelColour(layout, control);
    look.labelInk = colour ? ToColour(*colour) : inks.label;
}

/// The label's width as it is drawn.
float LabelWidth(const LayoutControlView::Look& look)
{
    return std::min(look.labelMaxWidth,
                    std::ceil(MeasureTextWidth(look.label, LayoutFont(look.fontFamily, 600).size(look.labelSize))));
}

/// The label of a model or IR slot, which has no LayoutControlView to write it.
class SlotLabelView final : public el::element
{
  public:
    explicit SlotLabelView(LayoutControlView::Look look) : mLook(std::move(look))
    {
    }

    void draw(const el::context& ctx) override
    {
        const auto font = LayoutFont(mLook.fontFamily, 600).size(mLook.labelSize);
        FillText(ctx.canvas, Ellipsize(ctx.canvas, mLook.label, font, ctx.bounds.width() + 0.5f), font, mLook.labelInk,
                 ctx.bounds, HAlign::Centre);
    }

    el::element* hit_test(const el::context&, el::point, bool, bool) override
    {
        return nullptr;
    }

  private:
    LayoutControlView::Look mLook;
};

/// Places a slot's row and its label; answers with the room they take together.
el::rect PlaceSlot(PlacedLayer& placed, const EffectLayout& layout, const LayoutControl& control, LayoutSlotRow made,
                   const Inks& inks, double drawnScale)
{
    constexpr float kRow = 26.0f, kNarrowest = 160.0f; // the arrows, Clear and a few letters
    LayoutControlView::Look look;
    SetLabelLook(look, layout, control, control.labelOverride.empty() ? made.name : control.labelOverride, inks,
                 drawnScale);
    const float x = std::round(static_cast<float>(control.position.x));
    const float y = std::round(static_cast<float>(control.position.y));
    const bool beside = look.labelLeft || look.labelRight;
    const float label = beside || look.labelTop || look.labelBottom ? LabelWidth(look) : 0.0f;
    const float side = beside ? label + layout_geometry::kSideLabelGap : 0.0f;
    const float line = layout_geometry::LabelLine(look.labelSize);
    const float room = std::round(static_cast<float>(layout.dimensions.width)) - x;

    // As wide as the layout says, else as the name is; held to the layout's right edge.
    const float wanted = control.size && control.size->width > 0.0 ? std::round(static_cast<float>(control.size->width))
                                                                   : made.width + side;
    const float width = std::max(std::min(wanted, room), kNarrowest + side);
    const float top = look.labelTop ? y + line + 4.0f : y;
    const float left = look.labelLeft ? x + side : x;
    placed.Add(std::move(made.row), el::rect{left, top, left + width - side, top + kRow});
    const float bottom = top + kRow + (look.labelBottom ? 4.0f + line : 0.0f);

    if (label > 0.0f)
    {
        const float at = look.labelLeft ? x : look.labelRight ? x + width - label : x + (width - label) * 0.5f;
        const float from = look.labelBottom ? bottom - line : beside ? y + (kRow - line) * 0.5f : y;
        placed.Add(std::make_shared<SlotLabelView>(look), el::rect{at, from, at + label, from + line});
    }

    return {x, y, x + width, bottom};
}

namespace
{
LayoutControlView::Look MakeLook(const Theme& theme, const EffectLayout& layout, const LayoutControl& control,
                                 const EffectParamInfo& param, const Inks& inks, double drawnScale)
{
    LayoutControlView::Look look;
    look.kind = ClassifyLayoutControl(control, &param);
    look.style = control.style;
    SetLabelLook(look, layout, control, LayoutControlLabel(control, &param), inks, drawnScale);
    look.valueSize = LayoutTextSize(LayoutValueFontSize(layout, control), drawnScale);
    const auto valueColour = LayoutValueColour(layout, control);
    look.valueInk = valueColour ? ToColour(*valueColour) : inks.value;
    look.accent = theme.Accent();

    const bool imageToggle = UsableToggleImage(control.style);
    const bool imageSlider = !control.style.sliderTrackImageId.empty() || !control.style.sliderThumbImageId.empty();
    look.control = ControlExtent(look.kind, control.style, imageToggle, imageSlider);

    // A filmstrip slider is drawn at its frame's shape (stripSliderSize).
    if (look.kind == LayoutControlKind::Slider && control.style.sliderStrip)
    {
        const auto size = StripSliderSize(control.style, *control.style.sliderStrip);
        look.control = {static_cast<float>(size.width), static_cast<float>(size.height)};
    }

    // Knobs and toggles cast the layout's shadow unless they opt out (castShadow: false).
    if (layout.controlShadow && control.style.castShadow &&
        (look.kind == LayoutControlKind::Knob || look.kind == LayoutControlKind::Toggle))
    {
        look.shadow = layout.controlShadow;
    }

    // The wrapper: its own width when the layout gives one, else at least 80 and as wide as
    // what it holds (the web UI's column of centred items, or its row).
    const bool beside = look.labelLeft || look.labelRight;
    const float value = control.style.showValue
                            ? std::ceil(MeasureTextWidth(FormatParamValue(param, param.maxValue),
                                                         LayoutFont(look.fontFamily, 600).size(look.valueSize)))
                            : 0.0f;
    look.sideValueWidth = beside && value > 0.0f ? value + layout_geometry::kSideLabelGap : 0.0f;

    if (control.size && control.size->width > 0.0)
    {
        look.width = std::round(static_cast<float>(control.size->width));
    }
    else if (beside)
    {
        look.width =
            std::max(80.0f, LabelWidth(look) + layout_geometry::kSideLabelGap + look.control.x + look.sideValueWidth);
    }
    else
    {
        look.width = std::max(
            {80.0f, std::ceil(look.control.x), value, look.labelTop || look.labelBottom ? LabelWidth(look) : 0.0f});
    }

    return look;
}
} // namespace

LayoutViewParts BuildLayoutView(const Theme& theme, LayoutImages& images, const LayoutViewInput& input,
                                const LayoutActions& actions)
{
    LayoutViewParts parts;

    if (input.layout == nullptr || input.node == nullptr)
    {
        return parts;
    }

    const auto layout = std::make_shared<const EffectLayout>(*input.layout);
    const auto& node = *input.node;
    const float w = std::round(static_cast<float>(layout->dimensions.width));
    const float h = std::round(static_cast<float>(layout->dimensions.height));
    const auto inks = InksFor(theme, layout->containerTheme);
    const bool bypassed = !node.enabled;

    auto placed = std::make_shared<PlacedLayer>(w, h);
    placed->Add(std::make_shared<LayoutBackdropView>(images, layout, bypassed), el::rect{0.0f, 0.0f, w, h});

    if (layout->useDefaultControls)
    {
        // The standard controls on the backdrop, moved and scaled as one block.
        if (input.defaultControls)
        {
            const auto finite = [](double v) { return std::isfinite(v) && v > 0.0 ? static_cast<float>(v) : 1.0f; };
            const float fit = input.defaultControlsFit > 0.0f ? input.defaultControlsFit : 1.0f;
            const float sx = finite(layout->defaultControlsScale.x) * fit;
            const float sy = finite(layout->defaultControlsScale.y) * fit;
            const float x = std::round(static_cast<float>(layout->defaultControlsOffset.x));
            const float y = std::round(static_cast<float>(layout->defaultControlsOffset.y));
            placed->Add(Scaled(input.defaultControls, sx, sy, 0.0f),
                        el::rect{x, y, x + input.defaultControlsSize.x * sx, y + input.defaultControlsSize.y * sy});
        }
    }
    else
    {
        for (const auto& control : layout->controls)
        {
            const float x = std::round(static_cast<float>(control.position.x));
            const float y = std::round(static_cast<float>(control.position.y));

            if (IsLayoutResourceControl(control))
            {
                const auto slot = LayoutControlResourceSlot(control);

                if (!slot || !input.resourceSlot)
                {
                    continue;
                }

                if (auto made = input.resourceSlot(*slot); made.row)
                {
                    parts.placed[control.paramKey] =
                        PlaceSlot(*placed, *layout, control, std::move(made), inks, input.drawnScale);
                }

                continue;
            }

            const auto* param = input.type != nullptr ? input.type->FindParam(control.paramKey) : nullptr;

            if (param == nullptr)
            {
                continue; // a parameter this effect no longer has
            }

            auto view = std::make_shared<LayoutControlView>(
                theme, images, *param, MakeLook(theme, *layout, control, *param, inks, input.drawnScale), actions);
            view->Update(node);
            const auto size = view->Size();
            placed->Add(view, el::rect{x, y, x + size.x, y + size.y});
            parts.controls.push_back(view);
            parts.placed[control.paramKey] = el::rect{x, y, x + size.x, y + size.y};
        }
    }

    placed->Add(std::make_shared<LayoutTextView>(layout, inks.text, input.drawnScale), el::rect{0.0f, 0.0f, w, h});

    for (const auto& overlay : layout->overlays)
    {
        if (overlay.toggleBypassOnClick)
        {
            placed->Add(std::make_shared<BypassHotspot>(images, overlay, LayoutOverlayVisible(overlay, bypassed),
                                                        actions.toggleBypass),
                        LayoutBackdropView::Place(el::rect{0.0f, 0.0f, w, h}, overlay));
        }
    }

    const float scale = static_cast<float>(input.scale > 0.0 ? input.scale : 1.0);
    parts.element = Scaled(placed, scale, scale, kCornerRadius);
    parts.size = {w * scale, h * scale};
    return parts;
}
} // namespace nanoq::ui
