// IrAlignment.cpp - the IR Cabinet's Alignment section (the web UI's
// signalPath/paramsPanel/irAlignmentPanel.ts and irAlignment.ts): where IR B sits in time against
// IR A.
//
// Two blended IRs sum like two mics on one speaker. Lined up they reinforce; a fraction of a
// millisecond apart they comb-filter, which can be a fault to fix or a tone to choose, so any
// offset in reach can be set. The section draws the start of both IRs with B moved by the offset
// (drag it), how alike the two are at every offset (click or drag along it), and the two summed
// against the two added as if they could not interfere, so a cancellation shows as a dip. Auto
// Align moves B, and flips it if it lines up inverted, to where the engine finds the best fit.
//
// The engine answers both questions: analyzeIrAlignment once per pair of IRs (the waveforms and
// how alike they are at each offset), and getIrAlignmentResponse on every offset or parameter
// change (the summed curve, from the cab's own designs). With one IR loaded there is nothing to
// align, and the section shows that IR's response alone.

#include "ui/Drawn.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "dsp/EffectGuids.h"
#include "presets/PresetTypesJson.h"
#include "ui/UiText.h"
#include "ui/widgets/ControlSkin.h"
#include "ui/widgets/TextDraw.h"
#include "ui/widgets/HoverTip.h"
#include "uiclient/Analysis.h"
#include "uiclient/ParamFormat.h"
#include "util/PathEncoding.h"

#include <algorithm>
#include <cmath>
#include <cstdio>

namespace nanoq::ui
{
using guitarfx::uiclient::IrAlignment;
using guitarfx::uiclient::IrAlignmentResponse;
using guitarfx::uiclient::ResponseCurve;

namespace
{
using cycfi::artist::canvas;

/// slotBOffset's reach either way, in ms (IrSlotAlignment::kMaxOffsetMs).
constexpr double kMaxOffsetMs = 10.0;
/// Sound travels about 34.3 cm in a millisecond: how far a mic moves for an offset.
constexpr double kCmPerMs = 34.3;

// The section's rows, top to bottom (ir-alignment.css), 8 px apart; the group box's padding
// round them, under its title.
constexpr float kHeaderH = 16.0f, kWavesH = 120.0f, kStripH = 40.0f, kControlsH = 28.0f, kReadoutH = 20.0f,
                kPlotH = 140.0f, kNoteH = 14.0f, kGap = 8.0f, kPadX = 14.0f, kPadTop = 28.0f, kPadBottom = 12.0f;

/// IR A's and IR B's colours (--ir-alignment-a, --ir-alignment-b), darker on the light themes.
el::color ColourA(const Theme& theme)
{
    return theme.IsLight() ? el::rgba(40, 104, 160, 242) : el::rgba(72, 168, 224, 242);
}

el::color ColourB(const Theme& theme)
{
    return theme.IsLight() ? el::rgba(190, 96, 20, 242) : el::rgba(240, 160, 64, 242);
}

/// The match strip's fill (--ir-alignment-match-fill).
el::color MatchFill(const Theme& theme)
{
    return theme.IsLight() ? el::rgba(40, 104, 160, 77) : el::rgba(72, 168, 224, 102);
}

/// The theme's --radius-sm: 4, and 2 in the square-cut Stage and Eleven themes.
float RadiusSm(const Theme& theme)
{
    return theme.Name() == "stage" || theme.Name() == "high-gain" ? 2.0f : 4.0f;
}

/// One of the section's buttons (.ir-alignment-controls button): an input-coloured box with a
/// medium border and the label in secondary text, lit with the accent under the pointer; Auto
/// Align outlined in the accent. Half faded while it cannot be used.
class AlignButton final : public Pressable
{
  public:
    AlignButton(const Theme& theme, std::string label, bool accent = false)
        : mTheme(theme), mLabel(std::move(label)), mAccent(accent)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mLabel);
        return info;
    }

    el::view_limits limits(const el::basic_context& ctx) const override
    {
        // 10 px either side of the label, inside a 1 px border.
        const float w = el::measure_text(ctx.canvas, mLabel, Font(Weight::SemiBold).size(11.0f)).x + 22.0f;
        return {{w, kControlsH}, {w, kControlsH}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float fade = mEnabled ? 1.0f : 0.5f;
        const auto faded = [fade](el::color c) { return c.opacity(c.alpha * fade); };
        const bool lit = mAccent || (mHover && mEnabled);
        const float radius = RadiusSm(mTheme);
        cnv.fill_style(faded(mTheme.Input()));
        cnv.fill_round_rect(b, radius);
        cnv.stroke_style(faded(lit ? mTheme.Accent() : mTheme.BorderStrong()));
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);
        FillText(cnv, mLabel, Font(Weight::SemiBold).size(11.0f), faded(lit ? mTheme.Text() : mTheme.TextSecondary()),
                 b, HAlign::Centre);
    }

  private:
    const Theme& mTheme;
    std::string mLabel;
    bool mAccent;
};

/// The offset typed in ms (.ir-alignment-offset-input): a click or, with focus, Enter or a digit
/// opens it for typing; with focus the up and down arrows step it 0.01 ms.
class OffsetField final : public el::element, public Drawn, public Focusable
{
  public:
    explicit OffsetField(const Theme& theme) : mTheme(theme)
    {
    }

    std::function<void(int direction)> onStep;
    std::function<void(const std::string& typed)> onTyped;

    void Set(std::string text)
    {
        mText = std::move(text);
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = mEdit.Active() ? AccessRole::Edit : AccessRole::Slider;
        info.name = NameOr(Tr("effects.irBOffsetInMs"));
        info.value = mEdit.Active() ? mEdit.Value() : mText;
        return info;
    }

    [[nodiscard]] bool Editing() const override
    {
        return mEdit.Active();
    }

    bool wants_focus() const override
    {
        return FocusWanted(onTyped != nullptr) || mEdit.Active();
    }

    void begin_focus(focus_request) override
    {
        NoteFocus(true);
    }

    bool end_focus() override
    {
        InlineEdit::Leave(mEdit, onTyped, [this] { RepaintSoon(DrawnArea()); });
        NoteFocus(false);
        return true;
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        bool changed = false;
        const bool used = InlineEdit::FieldKey(mEdit, k, [this] { return mText; }, onTyped, changed);

        if (changed)
        {
            ctx.view.refresh(ctx);
        }

        if (used || mEdit.Active())
        {
            return used;
        }

        if ((k.action == el::key_action::press || k.action == el::key_action::repeat) && onStep &&
            (k.key == el::key_code::up || k.key == el::key_code::down))
        {
            onStep(k.key == el::key_code::up ? 1 : -1);
            return true;
        }

        return false;
    }

    bool text(const el::context& ctx, el::text_info info) override
    {
        if (!mEdit.Char(info))
        {
            return false;
        }

        ctx.view.refresh(ctx);
        return true;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{kWidth, kHeight}, {kWidth, kHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const auto font = Font(Weight::Regular).size(12.0f);

        if (mEdit.Active())
        {
            mEdit.Draw(cnv, b, mTheme, font);
            return;
        }

        const float radius = RadiusSm(mTheme);
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(b, radius);
        cnv.stroke_style(mHover ? mTheme.Accent() : mTheme.BorderStrong());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), radius);
        FillText(cnv, mText, font, mTheme.Text(), el::rect{b.left + 7.0f, b.top, b.right - 7.0f, b.bottom},
                 HAlign::Left);
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (!btn.down || btn.state != el::mouse_button::left || mEdit.Active() || !onTyped)
        {
            return true;
        }

        // The number turns into a field where it is, which takes focus for the keys once this
        // click is done with.
        mEdit.Begin(mText);
        ctx.view.refresh(ctx);
        ctx.view.post([self = weak_from_this(), &view = ctx.view] {
            if (const auto field = self.lock())
            {
                FocusInView(view, *field);
            }
        });
        return true;
    }

    bool cursor(const el::context& ctx, el::point, el::cursor_tracking status) override
    {
        const bool hover = status != el::cursor_tracking::leaving;
        HoverTip(*this, ctx, status);

        if (hover != mHover)
        {
            mHover = hover;
            ctx.view.refresh(ctx);
        }

        if (hover)
        {
            el::set_cursor(el::cursor_type::ibeam);
        }

        return hover;
    }

    bool wants_control() const override
    {
        return true;
    }

    // 72 across, as tall as the buttons beside it.
    static constexpr float kWidth = 72.0f, kHeight = kControlsH;

  private:
    const Theme& mTheme;
    std::string mText;
    bool mHover = false;
    InlineEdit mEdit;
};

/// "IR A" with its colour's swatch before it (.ir-alignment-key): 14 by 3, 6 px from the name.
Ptr LegendKey(const Theme& theme, const std::string& name, el::color colour)
{
    auto text = std::make_shared<Text>(theme, name, 11.0f, Weight::SemiBold);
    text->Colour(theme.Text()).Fixed(true);
    auto swatch = Rounded(colour, 1.5f, std::make_shared<el::element>());
    return Row({Middle(FixedWidth(14, FixedHeight(3, swatch))), HGap(6), text});
}

/// The slot's ref as the node holds it, or null for an empty slot (irAlignmentPanel.ts slotRef).
const guitarfx::ResourceRef* SlotRef(const guitarfx::GraphNode& node, std::size_t index)
{
    if (index >= node.resources.size())
    {
        return nullptr;
    }

    const auto& ref = node.resources[index];
    return !ref.resourceId.empty() || !ref.filePath.empty() || !ref.embeddedId.empty() ? &ref : nullptr;
}

nlohmann::json RefJson(const guitarfx::ResourceRef* ref)
{
    return ref != nullptr ? guitarfx::SerializeResourceRef(*ref) : nlohmann::json();
}

/// Which IRs an analysis is for: a new one in either slot needs a new analysis.
std::string PairKey(const guitarfx::ResourceRef* a, const guitarfx::ResourceRef* b)
{
    const auto one = [](const guitarfx::ResourceRef* ref) {
        return ref != nullptr
                   ? ref->resourceId + "|" + guitarfx::util::PathToUtf8(ref->filePath) + "|" + ref->embeddedId
                   : std::string("-");
    };
    return one(a) + "::" + one(b);
}

double Param(const guitarfx::GraphNode& node, const char* key, double fallback)
{
    const auto it = node.params.find(key);
    return it != node.params.end() && std::isfinite(it->second) ? it->second : fallback;
}

double OffsetOf(const guitarfx::GraphNode& node)
{
    return std::clamp(Param(node, "slotBOffset", 0.0), -kMaxOffsetMs, kMaxOffsetMs);
}

/// Each slot's polarity as the node's params set it: +1 or -1.
double PolarityA(const guitarfx::GraphNode& node)
{
    return Param(node, "slotAPolarity", 0.0) >= 0.5 ? -1.0 : 1.0;
}

double PolarityB(const guitarfx::GraphNode& node)
{
    return Param(node, "slotBPolarity", 0.0) >= 0.5 ? -1.0 : 1.0;
}

/// The signed match with B moved by `offsetMs`, between whole samples by straight line, held at
/// the ends beyond the analysis's reach (irAlignment.ts matchAtOffset).
double MatchAtOffset(const IrAlignment& analysis, double offsetMs)
{
    const auto& curve = analysis.matchByOffset;

    if (curve.empty())
    {
        return 0.0;
    }

    const double position = std::clamp(offsetMs * analysis.sampleRate / 1000.0 + analysis.maxOffsetSamples, 0.0,
                                       static_cast<double>(curve.size() - 1));
    const auto below = static_cast<std::size_t>(std::floor(position));
    const std::size_t above = std::min(curve.size() - 1, below + 1);
    return curve[below] + (position - static_cast<double>(below)) * (curve[above] - curve[below]);
}

/// "+0.42 ms", to the microsecond when it is that fine.
std::string FormatOffset(double ms)
{
    char text[32];
    std::snprintf(text, sizeof(text), std::abs(ms) < 0.1 && ms != 0.0 ? "%+.3f ms" : "%+.2f ms", ms);
    return ms == 0.0 ? std::string(text + 1) : std::string(text);
}

/// What the offset means as a mic move: "B 14.4 cm closer".
std::string DescribeDistance(double ms)
{
    const double cm = std::abs(ms) * kCmPerMs;

    if (cm < 0.05)
    {
        return Tr("effects.bWhereItWasCaptured");
    }

    char text[48];

    if (cm < 10.0)
    {
        std::snprintf(text, sizeof(text), "B %.1f cm %s", cm,
                      ms < 0.0 ? Tr("effects.closer") : Tr("effects.furtherAway"));
    }
    else
    {
        std::snprintf(text, sizeof(text), "B %ld cm %s", std::lround(cm),
                      ms < 0.0 ? Tr("effects.closer") : Tr("effects.furtherAway"));
    }

    return text;
}

/// Blend at one end, or L/R Split, changes what the offset does: say so.
std::string NoteFor(const guitarfx::GraphNode& node)
{
    if (Param(node, "lrSplit", 0.0) >= 0.5)
    {
        return Tr("effects.lRSplitIsOn");
    }

    const double blend = Param(node, "irBlend", 0.0);

    if (blend <= 0.01 || blend >= 0.99)
    {
        return Tr("effects.irBlendIsAllSo", {{"blend", (blend <= 0.01 ? "A" : "B")}});
    }

    return {};
}

/// What the waveforms and the match strip draw, shared with the section.
struct DrawState
{
    std::optional<IrAlignment> analysis;
    double offsetMs = 0.0;
    double polarityA = 1.0, polarityB = 1.0;
    /// While B is dragged the view holds still, so the waveform does not slide from under the pointer.
    std::optional<std::pair<double, double>> heldView; // start, span (ms)
    std::function<void(double offsetMs, bool commit)> onOffset;
};

/// The stretch of time the waveforms show, in ms of A's time (irAlignmentPanel.ts waveViewFor).
std::pair<double, double> WaveView(const IrAlignment& analysis, double offsetMs)
{
    const double startB = analysis.onsetBMs + offsetMs;
    return {std::min(analysis.onsetAMs, startB) - 0.5, std::max(4.0, std::abs(startB - analysis.onsetAMs) + 3.5)};
}

// The plot's well, as the theme draws it (.eq-curve-canvas).
void Well(canvas& cnv, const Theme& theme, const el::rect& b)
{
    DrawControlBox(cnv, b, theme.Controls().plot);
}

void DashedVLine(canvas& cnv, float x, float top, float bottom)
{
    for (float y = top; y < bottom; y += 6.0f)
    {
        cnv.begin_path();
        cnv.move_to(x, y);
        cnv.line_to(x, std::min(bottom, y + 3.0f));
        cnv.stroke();
    }
}

/// The start of both IRs, B moved by the offset, each drawn to its own peak: the shapes and their
/// timing are what line up, not their levels. Dragging moves B; with focus the left and right
/// arrows nudge it 0.01 ms, 0.1 ms with Shift.
class AlignmentWaves final : public el::element, public Drawn, public Focusable
{
  public:
    AlignmentWaves(const Theme& theme, std::shared_ptr<DrawState> state) : mTheme(theme), mState(std::move(state))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{200.0f, 40.0f}, {el::full_extent, el::full_extent}};
    }

    bool wants_control() const override
    {
        return true;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info;
        info.role = AccessRole::Slider;
        info.name = NameOr(Tr("effects.irBOffsetDragTo"));
        info.value = FormatOffset(mState->offsetMs);
        return info;
    }

    bool wants_focus() const override
    {
        return FocusWanted(mState->analysis.has_value());
    }

    void begin_focus(focus_request) override
    {
        NoteFocus(true);
    }

    bool end_focus() override
    {
        NoteFocus(false);
        return true;
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        if ((k.action != el::key_action::press && k.action != el::key_action::repeat) || !mState->analysis ||
            !mState->onOffset)
        {
            return false;
        }

        const double step = (k.modifiers & el::mod_shift) != 0 ? 0.1 : 0.01;

        if (k.key == el::key_code::left || k.key == el::key_code::down)
        {
            mState->onOffset(mState->offsetMs - step, true);
        }
        else if (k.key == el::key_code::right || k.key == el::key_code::up)
        {
            mState->onOffset(mState->offsetMs + step, true);
        }
        else
        {
            return false;
        }

        ctx.view.refresh(ctx);
        return true;
    }

    bool cursor(const el::context& ctx, el::point, el::cursor_tracking status) override
    {
        HoverTip(*this, ctx, status);

        // The web UI's ew-resize, grabbing while dragged (Elements has no grabbing hand).
        if (status != el::cursor_tracking::leaving && mState->analysis)
        {
            el::set_cursor(el::cursor_type::h_resize);
            return true;
        }

        return false;
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        Well(cnv, mTheme, b);

        if (!mState->analysis)
        {
            return;
        }

        const auto& analysis = *mState->analysis;
        const auto [startMs, spanMs] = mState->heldView.value_or(WaveView(analysis, mState->offsetMs));
        const float middle = (b.top + b.bottom) * 0.5f;
        const auto toX = [&](double ms) { return b.left + static_cast<float>((ms - startMs) / spanMs) * b.width(); };

        auto clip = cnv.new_state();
        cnv.add_round_rect(b, 6.0f);
        cnv.clip();

        cnv.stroke_style(mTheme.PlotGrid());
        cnv.line_width(1.0f);
        cnv.begin_path();
        cnv.move_to(b.left, middle);
        cnv.line_to(b.right, middle);

        for (double ms = std::ceil(startMs); ms <= startMs + spanMs; ms += 1.0)
        {
            cnv.move_to(toX(ms), b.top);
            cnv.line_to(toX(ms), b.bottom);
        }

        cnv.stroke();

        const auto trace = [&](const std::vector<float>& samples, double shiftMs, double sign, el::color colour) {
            float peak = 0.0f;

            for (const float s : samples)
            {
                peak = std::max(peak, std::abs(s));
            }

            if (peak <= 0.0f)
            {
                return;
            }

            const float scale = static_cast<float>(sign) * b.height() * 0.44f / peak;
            const double msPerSample = 1000.0 / analysis.sampleRate;
            cnv.stroke_style(colour);
            cnv.line_width(1.5f);
            cnv.begin_path();
            bool penDown = false;

            for (float px = b.left; px < b.right; px += 1.0f)
            {
                const double ms = startMs + (px - b.left) / b.width() * spanMs - shiftMs;
                const double position = ms / msPerSample;
                const auto index = static_cast<long>(std::floor(position));

                if (index < 0 || index + 1 >= static_cast<long>(samples.size()))
                {
                    penDown = false;
                    continue;
                }

                const auto i = static_cast<std::size_t>(index);
                const float value = samples[i] + static_cast<float>(position - static_cast<double>(index)) *
                                                     (samples[i + 1] - samples[i]);
                const float y = middle - value * scale;

                if (penDown)
                {
                    cnv.line_to(px, y);
                }
                else
                {
                    cnv.move_to(px, y);
                }

                penDown = true;
            }

            cnv.stroke();
        };
        trace(analysis.waveformA, 0.0, mState->polarityA, ColourA(mTheme));
        trace(analysis.waveformB, mState->offsetMs, mState->polarityB, ColourB(mTheme));
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left || !mState->analysis)
        {
            return false;
        }

        if (btn.down)
        {
            mStartX = btn.pos.x;
            mStartOffset = mState->offsetMs;
            mState->heldView = WaveView(*mState->analysis, mState->offsetMs);
            mDragging = true;
            return true;
        }

        if (mDragging)
        {
            mDragging = false;
            mState->heldView.reset();

            if (mState->onOffset)
            {
                mState->onOffset(mState->offsetMs, true);
            }

            ctx.view.refresh(ctx);
        }

        return true;
    }

    void drag(const el::context& ctx, el::mouse_button btn) override
    {
        if (!mDragging || !mState->heldView)
        {
            return;
        }

        // Shift for fine moves, a tenth of the pointer's travel.
        const double msPerPixel = mState->heldView->second / std::max(1.0f, ctx.bounds.width()) *
                                  ((btn.modifiers & el::mod_shift) != 0 ? 0.1 : 1.0);

        if (mState->onOffset)
        {
            mState->onOffset(mStartOffset + (btn.pos.x - mStartX) * msPerPixel, false);
        }

        ctx.view.refresh(ctx);
    }

  private:
    const Theme& mTheme;
    std::shared_ptr<DrawState> mState;
    bool mDragging = false;
    float mStartX = 0.0f;
    double mStartOffset = 0.0;
};

/// How alike A and B are at every offset in reach, above the line where they reinforce and below
/// where they cancel, as the polarities stand; the aligned offset dashed, the current one solid.
/// A click or a drag along it moves B there.
class AlignmentStrip final : public el::element, public Drawn
{
  public:
    AlignmentStrip(const Theme& theme, std::shared_ptr<DrawState> state) : mTheme(theme), mState(std::move(state))
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{200.0f, 20.0f}, {el::full_extent, el::full_extent}};
    }

    bool wants_control() const override
    {
        return true;
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        Well(cnv, mTheme, b);
        const float middle = (b.top + b.bottom) * 0.5f;
        const auto toX = [&](double ms) {
            return b.left + static_cast<float>((ms + kMaxOffsetMs) / (2.0 * kMaxOffsetMs)) * b.width();
        };

        cnv.stroke_style(mTheme.PlotGrid());
        cnv.line_width(1.0f);
        cnv.begin_path();
        cnv.move_to(b.left, middle);
        cnv.line_to(b.right, middle);

        for (double ms = -kMaxOffsetMs; ms <= kMaxOffsetMs; ms += 2.0)
        {
            cnv.move_to(toX(ms), middle - 3.0f);
            cnv.line_to(toX(ms), middle + 3.0f);
        }

        cnv.stroke();

        if (!mState->analysis)
        {
            return;
        }

        const double sign = mState->polarityA * mState->polarityB;
        cnv.fill_style(MatchFill(mTheme));
        cnv.begin_path();
        cnv.move_to(b.left, middle);

        for (float px = b.left; px <= b.right; px += 1.0f)
        {
            const double ms = (px - b.left) / b.width() * 2.0 * kMaxOffsetMs - kMaxOffsetMs;
            cnv.line_to(px, middle - static_cast<float>(sign * MatchAtOffset(*mState->analysis, ms)) *
                                         (middle - b.top - 2.0f));
        }

        cnv.line_to(b.right, middle);
        cnv.close_path();
        cnv.fill();

        cnv.stroke_style(mTheme.TextSecondary());
        cnv.line_width(1.0f);
        DashedVLine(cnv, std::round(toX(mState->analysis->alignedOffsetMs)) + 0.5f, b.top, b.bottom);
        cnv.stroke_style(ColourB(mTheme));
        cnv.line_width(2.0f);
        cnv.begin_path();
        const float x = std::round(toX(mState->offsetMs)) + 0.5f;
        cnv.move_to(x, b.top);
        cnv.line_to(x, b.bottom);
        cnv.stroke();
    }

    bool click(const el::context& ctx, el::mouse_button btn) override
    {
        if (btn.state != el::mouse_button::left || !mState->analysis)
        {
            return false;
        }

        mDragging = btn.down;

        if (mState->onOffset)
        {
            mState->onOffset(OffsetAt(ctx, btn.pos.x), !btn.down);
        }

        ctx.view.refresh(ctx);
        return true;
    }

    void drag(const el::context& ctx, el::mouse_button btn) override
    {
        if (!mDragging)
        {
            return;
        }

        if (mState->onOffset)
        {
            mState->onOffset(OffsetAt(ctx, btn.pos.x), false);
        }

        ctx.view.refresh(ctx);
    }

    bool cursor(const el::context&, el::point, el::cursor_tracking status) override
    {
        if (status != el::cursor_tracking::leaving && mState->analysis)
        {
            el::set_cursor(el::cursor_type::hand);
            return true;
        }

        return false;
    }

  private:
    static double OffsetAt(const el::context& ctx, float x)
    {
        return (x - ctx.bounds.left) / std::max(1.0f, ctx.bounds.width()) * 2.0 * kMaxOffsetMs - kMaxOffsetMs;
    }

    const Theme& mTheme;
    std::shared_ptr<DrawState> mState;
    bool mDragging = false;
};

std::optional<ResponseCurve> Curve(const std::vector<double>& frequencies, const std::vector<double>& db)
{
    if (frequencies.size() < 2 || db.size() != frequencies.size())
    {
        return std::nullopt;
    }

    ResponseCurve curve;
    curve.frequencies = frequencies;
    curve.magnitudesDb = db;
    return curve;
}
} // namespace

/// The section's state across rebuilds of the effect page: the last analysis and the pair it was
/// for, and the views of the section on screen now.
struct Shell::IrAlignmentPanel
{
    // The analysis, kept for the pair it was made from, as the web UI keeps `shown`.
    std::string shownKey;
    std::optional<IrAlignment> shown;
    std::string failedKey, failedError;
    std::string requestedKey;

    // The section on screen.
    std::string nodeId;
    std::string pairKey;
    bool single = false;
    nlohmann::json irA, irB;
    std::shared_ptr<DrawState> draw = std::make_shared<DrawState>();
    std::weak_ptr<el::element> waves, strip;
    std::weak_ptr<ResponsePlot> plot;
    std::string slotName;   // with one IR, the plot card's title: "IR A" or "IR B"
    std::string lastStatus; // with one IR, the status its card's header shows
    std::weak_ptr<Text> status, distance, match, note;
    std::weak_ptr<OffsetField> offset;
    std::weak_ptr<AlignButton> autoAlign;
    std::weak_ptr<ToggleSwitch> invertA, invertB;
    std::string lastQuery; // the response last asked for
};

namespace
{
/// The response plot's card (.eq-visualizer): ResponsePlot::CardHeight at the themes' 16 px card
/// padding, which IrAlignmentHeight, having no theme, cannot ask for.
constexpr float kResponseCardH = 2.0f * 16.0f + 12.0f + 6.0f + kPlotH;
} // namespace

float Shell::IrAlignmentHeight(const guitarfx::GraphNode& node)
{
    const bool hasA = SlotRef(node, 0) != nullptr;
    const bool hasB = SlotRef(node, 1) != nullptr;

    if (node.type != guitarfx::EffectGuids::kCabIr || (!hasA && !hasB))
    {
        return 0.0f;
    }

    // The group box with its title, round the rows.
    if (!hasA || !hasB)
    {
        return kPadTop + kResponseCardH + kPadBottom;
    }

    return kPadTop + kHeaderH + kGap + kWavesH + kGap + kStripH + kGap + kControlsH + kGap + kReadoutH + kGap +
           kResponseCardH + kGap + kNoteH + kPadBottom;
}

Ptr Shell::BuildIrAlignment(const guitarfx::GraphNode& node, bool inverts)
{
    if (!mIrAlignment)
    {
        mIrAlignment = std::make_shared<IrAlignmentPanel>();
    }

    auto& panel = *mIrAlignment;
    const auto* refA = SlotRef(node, 0);
    const auto* refB = SlotRef(node, 1);
    panel.nodeId = node.id;
    panel.pairKey = PairKey(refA, refB);
    panel.single = refA == nullptr || refB == nullptr;
    panel.irA = RefJson(refA);
    panel.irB = RefJson(refB);
    panel.lastQuery.clear();
    // A pair whose analysis failed (a timeout, a file that was missing) is asked about again on
    // each rebuild, rather than showing the error, and Auto Align off, for the rest of the session.
    panel.failedKey.clear();
    panel.draw = std::make_shared<DrawState>();
    panel.invertA.reset();
    panel.invertB.reset();
    const std::string nodeId = node.id;

    const auto text = [this](float size, el::color colour) {
        auto t = std::make_shared<Text>(mTheme, "", size);
        t->Colour(colour);
        return t;
    };
    // The section is a group box (.node-param-group-block) under its title, its rows inside.
    const auto boxed = [this](const char* title, Ptr rows) {
        return Over(Pad(kPadX, kPadTop, kPadX, kPadBottom, std::move(rows)), std::make_shared<InsetBox>(mTheme, title));
    };
    auto status = text(11.0f, mTheme.TextSecondary());
    status->Alignment(Text::Align::Right);
    panel.status = status;

    // The response in its plot card: with one IR, that IR's, the status in the header's range.
    auto plot = std::make_shared<ResponsePlot>(mTheme);
    plot->Range(-36.0, 18.0, 12.0); // the web UI's: a cabinet rolls the top off by far more than it lifts
    panel.slotName = refA != nullptr ? Tr("common.irA") : Tr("common.irB");
    panel.lastStatus.clear();
    plot->Card(panel.single ? panel.slotName : Tr("effects.aBResponse"),
               panel.single ? std::string() : Tr("effects.dashedWithoutInterference"));
    panel.plot = plot;

    if (panel.single)
    {
        panel.status.reset();
        SyncIrAlignment();
        return boxed(Tr("effects.irResponse2"), Col({FixedHeight(kResponseCardH, plot)}));
    }

    // ── Both IRs: the alignment controls ──
    panel.draw->onOffset = [this, nodeId](double offsetMs, bool commit) {
        // Rounded to the microsecond, which keeps a saved preset readable.
        const double value = std::round(std::clamp(offsetMs, -kMaxOffsetMs, kMaxOffsetMs) * 1000.0) / 1000.0;
        mSession.Commands().SetNodeParam(nodeId, "slotBOffset", value);
        NoteChainEdit();

        if (commit)
        {
            Mark(kValues);
        }

        SyncIrAlignment();
    };
    const auto setOffset = [this](double offsetMs) {
        if (mIrAlignment && mIrAlignment->draw->onOffset)
        {
            mIrAlignment->draw->onOffset(offsetMs, true);
        }
    };
    const auto setParam = [this, nodeId](const char* key, double value) {
        mSession.Commands().SetNodeParam(nodeId, key, value);
        NoteChainEdit();
        Mark(kValues);
        SyncIrAlignment();
    };
    const auto offsetNow = [this, nodeId] {
        const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
        return n != nullptr ? OffsetOf(*n) : 0.0;
    };

    auto waves = std::make_shared<AlignmentWaves>(mTheme, panel.draw);
    auto strip = std::make_shared<AlignmentStrip>(mTheme, panel.draw);
    panel.waves = waves;
    panel.strip = strip;

    // The controls (.ir-alignment-controls), 12 px apart: the offset typed in ms, the nudges 4 px
    // apart, Auto Align and Zero.
    const auto caption = [this](const char* value) {
        auto t = std::make_shared<Text>(mTheme, value, 11.0f, Weight::SemiBold);
        t->Colour(mTheme.TextSecondary()).Fixed(true);
        return t;
    };
    auto offsetField = std::make_shared<OffsetField>(mTheme);
    offsetField->onStep = [setOffset, offsetNow](int direction) { setOffset(offsetNow() + 0.01 * direction); };
    offsetField->onTyped = [this, setOffset](const std::string& typed) {
        const auto value = guitarfx::uiclient::ParseTypedNumber(typed);

        if (!value || !std::isfinite(*value))
        {
            SyncIrAlignment();
            return;
        }

        setOffset(*value);
    };
    panel.offset = offsetField;
    std::vector<Ptr> controls{Middle(caption(Tr("effects.offset"))),
                              HGap(6),
                              FixedWidth(OffsetField::kWidth, offsetField),
                              HGap(6),
                              Middle(caption("ms")),
                              HGap(12)};

    for (const auto& [label, step] : std::vector<std::pair<const char*, double>>{{"\xE2\x88\x92"
                                                                                  "0.1",
                                                                                  -0.1},
                                                                                 {"\xE2\x88\x92"
                                                                                  ".01",
                                                                                  -0.01},
                                                                                 {"+.01", 0.01},
                                                                                 {"+0.1", 0.1}})
    {
        auto nudge = std::make_shared<AlignButton>(mTheme, label);
        nudge->AccessName(std::abs(step) == 0.1 ? (step < 0 ? "0.1 ms earlier" : "0.1 ms later")
                                                : (step < 0 ? "0.01 ms earlier" : "0.01 ms later"));
        nudge->onClick = [setOffset, offsetNow, step = step] { setOffset(offsetNow() + step); };
        controls.push_back(nudge);
        controls.push_back(HGap(step < 0.1 ? 4.0f : 12.0f));
    }

    auto autoAlign = std::make_shared<AlignButton>(mTheme, Tr("common.autoAlign"), true);
    autoAlign->onClick = [this, nodeId, setOffset, setParam] {
        if (!mIrAlignment || !mIrAlignment->shown || mIrAlignment->shownKey != mIrAlignment->pairKey)
        {
            return;
        }

        const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;

        if (n == nullptr)
        {
            return;
        }

        // B's polarity is set against A's as it stands, so A is never flipped behind the user's back.
        const bool invertA = PolarityA(*n) < 0.0;
        const bool invertB = invertA != mIrAlignment->shown->invertB;
        const double aligned = mIrAlignment->shown->alignedOffsetMs;

        if ((PolarityB(*n) < 0.0) != invertB)
        {
            setParam("slotBPolarity", invertB ? 1.0 : 0.0);
        }

        setOffset(aligned);
    };
    autoAlign->AccessName(Tr("effects.moveIrBAndFlip"));
    panel.autoAlign = autoAlign;
    auto zero = std::make_shared<AlignButton>(mTheme, Tr("common.zero"));
    zero->AccessName(Tr("effects.putIrBBackWhere"));
    zero->onClick = [setOffset] { setOffset(0.0); };
    controls.push_back(autoAlign);
    controls.push_back(HGap(12));
    controls.push_back(zero);
    controls.push_back(Stretch());

    // Invert A and Invert B as labelled switches (.ir-alignment-invert).
    const auto invert = [this, nodeId, setParam, caption](const char* label, const char* key,
                                                          std::weak_ptr<ToggleSwitch>& kept) -> Ptr {
        auto toggle = std::make_shared<ToggleSwitch>(mTheme);
        toggle->AccessName(label);
        toggle->onClick = [this, nodeId, setParam, key] {
            const auto* n = mState.activePreset ? mState.activePreset->graph.FindNode(nodeId) : nullptr;
            setParam(key, n != nullptr && Param(*n, key, 0.0) >= 0.5 ? 0.0 : 1.0);
        };
        kept = toggle;
        return Row({Middle(FixedWidth(36, FixedHeight(20, toggle))), HGap(6), Middle(caption(label))});
    };
    auto distance = text(11.0f, mTheme.TextSecondary());
    auto match = std::make_shared<Text>(mTheme, "", 11.0f, Weight::SemiBold);
    match->Colour(mTheme.TextSecondary()).Alignment(Text::Align::Right);
    panel.distance = distance;
    panel.match = match;
    std::vector<Ptr> readouts;

    // In the cards above (irAbPanel.ts), each IR's Invert is there already.
    if (inverts)
    {
        readouts = {invert(Tr("effects.invertA"), "slotAPolarity", panel.invertA), HGap(12),
                    invert(Tr("effects.invertB"), "slotBPolarity", panel.invertB), HGap(12)};
    }

    readouts.push_back(distance);
    readouts.push_back(HGap(12));
    readouts.push_back(match);

    auto note = text(11.0f, mTheme.TextSecondary());
    panel.note = note;

    // The legend: each IR's colour and name, 12 px apart, over the waveforms.
    auto legend = Row({LegendKey(mTheme, Tr("common.irA"), ColourA(mTheme)), HGap(12),
                       LegendKey(mTheme, Tr("common.irB"), ColourB(mTheme))});

    SyncIrAlignment();
    return boxed(Tr("effects.alignment"),
                 Col({FixedHeight(kHeaderH, Row({legend, HGap(12), status})), VGap(kGap), FixedHeight(kWavesH, waves),
                      VGap(kGap), FixedHeight(kStripH, strip), VGap(kGap), FixedHeight(kControlsH, Row(controls)),
                      VGap(kGap), FixedHeight(kReadoutH, Row(readouts)), VGap(kGap), FixedHeight(kResponseCardH, plot),
                      VGap(kGap), FixedHeight(kNoteH, note)}));
}

void Shell::SyncIrAlignment()
{
    if (!mIrAlignment)
    {
        return;
    }

    auto& panel = *mIrAlignment;
    const auto plot = panel.plot.lock();

    if (!plot)
    {
        return; // the section is not on screen
    }

    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(panel.nodeId) : nullptr;

    if (node == nullptr)
    {
        return;
    }

    // A pair not analysed yet is asked about once per build of the page (one that failed is asked
    // about again on the next); a new IR in either slot rebuilds the page with a new pair, which is
    // asked about in turn.
    if (panel.shownKey != panel.pairKey && panel.failedKey != panel.pairKey && panel.requestedKey != panel.pairKey)
    {
        panel.requestedKey = panel.pairKey;
        mSession.Client().GetAnalysis().AnalyzeIrAlignment(
            panel.irA, panel.irB,
            [this, alive = std::weak_ptr<bool>(mAlive), key = panel.pairKey](const std::optional<IrAlignment>& result,
                                                                             const std::string& error) {
                if (!alive.lock() || !mIrAlignment)
                {
                    return;
                }

                auto& p = *mIrAlignment;

                if (p.requestedKey == key)
                {
                    p.requestedKey.clear();
                }

                if (p.pairKey != key)
                {
                    return;
                }

                if (result)
                {
                    p.shownKey = key;
                    p.shown = result;
                }
                else
                {
                    p.failedKey = key;
                    p.failedError = error;
                }

                SyncIrAlignment();
            });
    }

    const double offset = OffsetOf(*node);
    const bool ready = panel.shownKey == panel.pairKey && panel.shown;
    auto& draw = *panel.draw;
    draw.analysis = ready ? panel.shown : std::nullopt;
    draw.offsetMs = offset;
    draw.polarityA = PolarityA(*node);
    draw.polarityB = PolarityB(*node);

    const auto setText = [this](const std::weak_ptr<Text>& weak, const std::string& value) {
        if (const auto t = weak.lock(); t && t->Value() != value)
        {
            t->Set(value);
            mSession.Repaint(*t);
        }
    };

    std::string status;

    if (!ready)
    {
        status = panel.failedKey == panel.pairKey ? panel.failedError : Tr("effects.analysing");
    }
    else if (!panel.single)
    {
        const bool lined = std::abs(offset - panel.shown->alignedOffsetMs) < 0.02 &&
                           ((draw.polarityA * draw.polarityB < 0.0) == panel.shown->invertB);
        status = lined ? Tr("effects.linedUp")
                       : Tr("effects.linesUpAt", {{"alignedOffsetMs", FormatOffset(panel.shown->alignedOffsetMs)},
                                                  {"polarity", (panel.shown->invertB ? ", B inverted" : "")}});
    }

    setText(panel.status, status);

    // With one IR the status sits in the plot card's header, where its range would be.
    if (panel.single && panel.lastStatus != status)
    {
        panel.lastStatus = status;
        plot->Card(panel.slotName, status);
        mSession.Repaint(*plot);
    }

    if (!panel.single)
    {
        setText(panel.distance, FormatOffset(offset) + " \xC2\xB7 " + DescribeDistance(offset));
        std::string matchText;
        bool cancelling = false;

        if (ready)
        {
            const double m = MatchAtOffset(*panel.shown, offset) * draw.polarityA * draw.polarityB;
            const long percent = std::lround(std::abs(m) * 100.0);
            cancelling = m < 0.0 && percent > 0; // not "-0%"
            char text[64];
            std::snprintf(text, sizeof(text), "Match %s%ld%%%s", cancelling ? "\xE2\x88\x92" : "+", percent,
                          cancelling ? " (cancelling)" : "");
            matchText = text;
        }

        setText(panel.match, matchText);

        // Cancelling reads in the warning colour (.ir-alignment-match-readout.is-cancelling).
        if (const auto t = panel.match.lock())
        {
            t->Colour(cancelling ? mTheme.Warning() : mTheme.TextSecondary());
            mSession.Repaint(*t);
        }

        setText(panel.note, NoteFor(*node));

        // The typed offset, as the web UI shows it: to the microsecond, without trailing zeros.
        if (const auto field = panel.offset.lock(); field && !field->Editing())
        {
            char text[32];
            std::snprintf(text, sizeof(text), "%.3f", offset);
            std::string value = text;
            value.erase(value.find_last_not_of('0') + 1);

            if (!value.empty() && value.back() == '.')
            {
                value.pop_back();
            }

            field->Set(value == "-0" ? std::string("0") : value);
            mSession.Repaint(*field);
        }

        if (const auto b = panel.autoAlign.lock())
        {
            b->Enabled(ready);
            mSession.Repaint(*b);
        }

        for (const auto& [weak, on] :
             {std::pair{panel.invertA, draw.polarityA < 0.0}, std::pair{panel.invertB, draw.polarityB < 0.0}})
        {
            if (const auto toggle = weak.lock())
            {
                toggle->Set(on);
                mSession.Repaint(*toggle);
            }
        }

        for (const auto& weak : {panel.waves, panel.strip})
        {
            if (const auto e = weak.lock())
            {
                mSession.Repaint(*e);
            }
        }
    }

    // The summed response, asked for only when the IRs, the parameters or the offset changed.
    nlohmann::json params = nlohmann::json::object();

    for (const auto& [key, value] : node->params)
    {
        if (std::isfinite(value))
        {
            params[key] = value;
        }
    }

    auto query = nlohmann::json{panel.pairKey, params, offset}.dump();

    if (query == panel.lastQuery)
    {
        return;
    }

    panel.lastQuery = query;
    std::weak_ptr<ResponsePlot> weak = plot;
    mSession.Client().GetAnalysis().RequestIrAlignmentResponse(
        panel.irA, panel.irB, params, offset,
        [this, alive = std::weak_ptr<bool>(mAlive), weak,
         query = std::move(query)](const std::optional<IrAlignmentResponse>& response, const std::string&) {
            if (!alive.lock())
            {
                return;
            }

            // A failure keeps the last curve on screen, and forgets it asked: the next sync asks again,
            // even for the same values.
            if (!response)
            {
                if (mIrAlignment && mIrAlignment->lastQuery == query)
                {
                    mIrAlignment->lastQuery.clear();
                }

                return;
            }

            if (!mIrAlignment || mIrAlignment->lastQuery != query)
            {
                return;
            }

            const auto target = weak.lock();

            if (!target)
            {
                return;
            }

            target->SetCurve(Curve(response->frequencies, response->summedDb));
            target->SetReference(Curve(response->frequencies, response->unrelatedDb));
            mSession.Repaint(*target);
        });
}
} // namespace nanoq::ui
