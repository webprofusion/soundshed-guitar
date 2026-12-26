#include "ui/effects/EqBandStrip.h"

#include "ui/effects/ResponsePlot.h"
#include "ui/widgets/Graphics.h"

#include <algorithm>
#include <cmath>
#include <utility>

namespace nanoq::ui
{
namespace
{
constexpr float kButtonHeight = 26.0f;
constexpr float kGap = 6.0f;
constexpr float kUnderline = 3.0f; // in the band's colour, as its handle is

class EqBandButton final : public Pressable
{
  public:
    EqBandButton(const Theme& theme, std::string label, int band, bool selected)
        : mTheme(theme), mLabel(std::move(label)), mBand(band), mSelected(selected)
    {
        mWidth = std::ceil(MeasureTextWidth(mLabel, LabelFont())) + 22.0f;
        mAccessName = mLabel;
    }

    [[nodiscard]] float Width() const
    {
        return mWidth;
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        auto info = Pressable::Describe();
        info.selected = mSelected;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mWidth, kButtonHeight}, {mWidth, kButtonHeight}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const auto colour = EqBandColour(mBand, 1.0f);
        cnv.fill_style(colour);
        cnv.fill_round_rect(b, 4.0f);
        const el::rect face{b.left, b.top, b.right, b.bottom - kUnderline};
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(face, 4.0f);
        cnv.stroke_style(mSelected ? colour : mHover || mDown ? mTheme.Accent() : mTheme.BorderStrong());
        cnv.line_width(mSelected ? 1.5f : 1.0f);
        cnv.stroke_round_rect(face.inset(0.5f, 0.5f), 4.0f);
        FillText(cnv, mLabel, LabelFont(), mSelected ? mTheme.Text() : mTheme.TextSecondary(), face, HAlign::Centre);
    }

  private:
    [[nodiscard]] static el::font_descr LabelFont()
    {
        return Font(Weight::SemiBold).size(11.0f);
    }

    const Theme& mTheme;
    std::string mLabel;
    int mBand;
    bool mSelected;
    float mWidth = 0.0f;
};
} // namespace

EqBandStrip BuildEqBandStrip(const Theme& theme, const std::vector<std::string>& labels, int selected, float room,
                             const std::function<void(int band)>& onPick)
{
    EqBandStrip strip;
    std::vector<Ptr> rows;
    std::vector<Ptr> row;
    float used = 0.0f;
    const auto endRow = [&] {
        row.insert(row.begin(), Stretch());
        row.push_back(Stretch());

        if (!rows.empty())
        {
            rows.push_back(VGap(kGap));
            strip.height += kGap;
        }

        rows.push_back(FixedHeight(kButtonHeight, Row(row)));
        strip.height += kButtonHeight;
        strip.width = std::max(strip.width, used);
        row.clear();
        used = 0.0f;
    };

    for (int band = 0; band < static_cast<int>(labels.size()); ++band)
    {
        auto button =
            std::make_shared<EqBandButton>(theme, labels[static_cast<std::size_t>(band)], band, band == selected);
        button->onClick = [onPick, band] { onPick(band); };

        if (!row.empty() && used + kGap + button->Width() > room)
        {
            endRow();
        }

        if (!row.empty())
        {
            row.push_back(HGap(kGap));
            used += kGap;
        }

        used += button->Width();
        row.push_back(button);
    }

    if (!row.empty())
    {
        endRow();
    }

    strip.element = Col(rows);
    return strip;
}
} // namespace nanoq::ui
