#pragma once

// An effect drawn with its custom layout, as the web UI's layoutRenderer.ts draws one: a canvas of
// the layout's own size, scaled as one piece, with its backgrounds, rectangles, controls and text
// placed in design pixels from its top-left corner. Which layout, how big, and the arithmetic of
// its colours and image knobs are the shared client's (core/src/uiclient/EffectLayouts.h); this
// is the drawing and the gestures. The layout editor (LayoutEditor*.cpp) draws its draft with it.

#include "ui/Drawn.h"
#include "ui/input/Focus.h"
#include "ui/widgets/Graphics.h"
#include "ui/widgets/Layout.h"
#include "ui/widgets/Theme.h"
#include "uiclient/ClientState.h"
#include "uiclient/EffectLayouts.h"

#include <elements.hpp>

#include <filesystem>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace nanoq::ui
{
/// The pictures layouts draw on, by image id, each loaded the first time it is drawn from the
/// file the engine resolves the id to. Cleared when the library or its image list changes.
///
/// A large image may have smaller copies (layoutRenditions.ts): WebPs with a longest edge of
/// 1024, 2048 or 4096 px that Soundshed Guitar's layout designer makes when the image is added and
/// the engine keeps beside it. Nano Q only reads copies the web UI made; it never makes one, so an
/// image added elsewhere without them is drawn from its original, as before.
class LayoutImages
{
  public:
    using Resolver = std::function<std::optional<std::filesystem::path>(const std::string& imageId)>;
    using RenditionResolver = std::function<std::optional<std::filesystem::path>(const std::string& imageId, int edge)>;
    using InfoLookup = std::function<const guitarfx::uiclient::LayoutImageRef*(const std::string& imageId)>;

    explicit LayoutImages(Resolver resolve) : mResolve(std::move(resolve))
    {
    }

    /// Where the copies come from: their files, the engine's list of them, and the window's
    /// device pixels per layout unit before any zoom.
    void UseRenditions(RenditionResolver renditions, InfoLookup info, std::function<float()> pixelRatio)
    {
        mRendition = std::move(renditions);
        mInfo = std::move(info);
        mPixelRatio = std::move(pixelRatio);
    }

    /// The picture, or null when the id names no file or the file cannot be decoded.
    [[nodiscard]] std::shared_ptr<artist::image> Find(const std::string& imageId);

    /// The picture to draw `devicePixels` device pixels across: the smallest copy with a pixel for
    /// each of them, else the original.
    [[nodiscard]] std::shared_ptr<artist::image> Find(const std::string& imageId, float devicePixels);

    /// The original's size in pixels as the engine read it, or nothing when it could not; a copy's
    /// own is smaller, so what is laid out by the picture's size uses this.
    [[nodiscard]] std::optional<el::extent> SourceSize(const std::string& imageId) const;

    /// How many device pixels `width` units across cover on `cnv` as it now draws: its transform
    /// (the layout's scale, the editor's zoom) and the window's DPI.
    [[nodiscard]] float DevicePixels(artist::canvas& cnv, float width) const;

    [[nodiscard]] float PixelRatio() const
    {
        const float r = mPixelRatio ? mPixelRatio() : 1.0f;
        return (std::isfinite(r) && r > 0.0f) ? r : 1.0f;
    }

    void Clear()
    {
        mImages.clear();
    }

  private:
    [[nodiscard]] std::shared_ptr<artist::image> Load(const std::optional<std::filesystem::path>& file);

    Resolver mResolve;
    RenditionResolver mRendition;
    InfoLookup mInfo;
    std::function<float()> mPixelRatio;
    // By id, a copy's by "<id>\n<edge>"; a null entry: tried, failed.
    std::map<std::string, std::shared_ptr<artist::image>> mImages;
};

/// What a layout's controls do when used: the shell sends the requests.
struct LayoutActions
{
    std::function<void(const guitarfx::uiclient::EffectParamInfo& param, double value)> setParam;
    std::function<void(const guitarfx::uiclient::EffectParamInfo& param)> editValue;          // typed entry
    std::function<void(const guitarfx::uiclient::EffectParamInfo& param, el::point at)> menu; // MIDI Learn
    std::function<void()> toggleBypass;
};

/// One placed control: a parameter's knob, switch or slider with its label and value. With
/// focus the arrows move it as a ParamKnob's do (a list by its choices), Space or Enter flips a
/// switch, Enter or F2 types a value, Delete resets it and the menu key opens MIDI Learn.
class LayoutControlView final : public el::element, public Drawn, public Focusable
{
  public:
    struct Look
    {
        guitarfx::uiclient::LayoutControlKind kind = guitarfx::uiclient::LayoutControlKind::Knob;
        guitarfx::uiclient::LayoutControlStyle style;
        std::string label;
        bool labelTop = false, labelBottom = false;
        bool labelLeft = false, labelRight = false; // beside the control, with the value after them
        float labelSize = 10.0f, valueSize = 9.0f, labelMaxWidth = 80.0f;
        float sideValueWidth = 0.0f; // the value's room, with a label beside the control
        std::string fontFamily;      // the layout's controlFontFamily (CSS), empty for the theme's face
        el::color labelInk, valueInk, accent;
        float width = 80.0f;              // the wrapper's
        el::extent control{38.0f, 38.0f}; // the knob, switch or slider itself
        /// The layout's light, when this knob or toggle casts a shadow under it.
        std::optional<guitarfx::uiclient::LayoutControlShadow> shadow;
    };

    LayoutControlView(const Theme& theme, LayoutImages& images, guitarfx::uiclient::EffectParamInfo param, Look look,
                      const LayoutActions& actions);

    /// The wrapper's size: label, control, label, value, each centred, or in a row with a label
    /// beside the control.
    [[nodiscard]] el::extent Size() const;

    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    el::element* hit_test(const el::context& ctx, el::point p, bool leaf, bool control) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;
    void drag(const el::context& ctx, el::mouse_button btn) override;
    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override;
    bool scroll(const el::context& ctx, el::point dir, el::point p) override;

    bool wants_control() const override
    {
        return true;
    }

    bool wants_focus() const override
    {
        return FocusWanted(true);
    }

    void begin_focus(focus_request req) override;
    bool end_focus() override;
    bool key(const el::context& ctx, el::key_info k) override;

    [[nodiscard]] AccessInfo Describe() const override;
    bool Activate(const el::rect& at) override;
    bool SetPosition(double position) override;

    /// Moves the control to the node's value, unless it is being dragged. True when it changed.
    bool Update(const guitarfx::GraphNode& node);

    [[nodiscard]] bool Dragging() const
    {
        return mDragging;
    }

  private:
    /// Where a label beside the control goes, in the row of label, control and value.
    [[nodiscard]] el::rect SideLabelBox(el::rect bounds) const;
    [[nodiscard]] el::rect ControlBox(el::rect bounds) const;
    [[nodiscard]] el::rect ValueBox(el::rect bounds) const;
    void SetPosition(double position, const el::context& ctx);
    /// Sets the value at `position` (snapped), telling the owner; true when it changed.
    bool ApplyPosition(double position);
    /// How many positions it has from the keyboard: a list's choices, a stepped range's steps.
    [[nodiscard]] int KeySteps() const;
    void DrawKnob(artist::canvas& cnv, el::rect box);
    void DrawToggle(artist::canvas& cnv, el::rect box);
    /// The knob's or toggle's shadow under the layout's light, behind it (layoutShadows.ts).
    void DrawShadow(artist::canvas& cnv, el::rect box);
    /// One frame of a strip, fitted to `box`.
    bool DrawStripFrame(artist::canvas& cnv, const guitarfx::uiclient::LayoutImageStrip& strip, int frame,
                        el::rect box);
    /// The slider's travel runs up its box (a tall filmstrip).
    [[nodiscard]] bool VerticalSlider() const;
    /// Where a press or drag at `p` puts the slider (0..1).
    [[nodiscard]] double SliderPositionAt(el::rect box, el::point p) const;
    void DrawSlider(artist::canvas& cnv, el::rect box);

    const Theme& mTheme;
    LayoutImages& mImages;
    guitarfx::uiclient::EffectParamInfo mParam;
    Look mLook;
    LayoutActions mActions;
    double mValue = 0.0;
    double mPosition = 0.0;
    double mDragStartPosition = 0.0;
    float mDragStartY = 0.0f;
    bool mDragging = false;
    bool mHover = false;
};

/// What BuildLayoutView makes.
struct LayoutViewParts
{
    Ptr element;     // drawn size: the layout's at `scale`
    el::extent size; // that size
    std::vector<std::shared_ptr<LayoutControlView>> controls;
    /// Where each control and slot row was put, in the layout's own pixels, by its paramKey; one
    /// the effect cannot draw (a parameter it no longer has) is not here. The layout editor's.
    std::map<std::string, el::rect> placed;
};

/// A model or IR slot's row as the effect panel has it, without its label.
struct LayoutSlotRow
{
    Ptr row;
    std::string name;   // what it is called, when the layout does not say
    float width = 0.0f; // with the whole name of the model or IR on it
};

struct LayoutViewInput
{
    const guitarfx::uiclient::EffectLayout* layout = nullptr;
    const guitarfx::GraphNode* node = nullptr;
    const guitarfx::uiclient::EffectTypeInfo* type = nullptr;
    double scale = 1.0;
    /// All it is drawn at, the play stage's zoom with it, to keep its text readable; 0 (the layout
    /// editor and its pictures) shows the text at the size the layout gives.
    double drawnScale = 0.0;
    /// A backdrop layout's standard controls, `defaultControlsSize` big at their own scale.
    Ptr defaultControls;
    el::extent defaultControlsSize{0.0f, 0.0f};
    /// How far they shrink to fit the layout's defaultControlsArea, on top of its scale.
    float defaultControlsFit = 1.0f;
    /// A model or IR slot placed by the layout; one with no row is left out.
    std::function<LayoutSlotRow(const guitarfx::uiclient::LayoutResourceSlot& slot)> resourceSlot;
};

[[nodiscard]] LayoutViewParts BuildLayoutView(const Theme& theme, LayoutImages& images, const LayoutViewInput& input,
                                              const LayoutActions& actions);
} // namespace nanoq::ui
