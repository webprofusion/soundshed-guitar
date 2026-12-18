// The section list the Tones and Jam pages share, as the web UI's sidebars
// (.tone-sharing-nav-btn, .jam-nav-btn, .tab-btn-vertical): in the full layout a column at the
// left (the account, the sections, the page's tools, then a help card), and at the compact size a
// row of chips across the top (the account, the sections, the tools at the right), as the web
// UI's compact panels. Also the pointer to publishing, which stays in Soundshed Guitar.

#include "ui/dialogs/DialogChrome.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/FeatureFlags.h"

namespace nanoq::ui
{
namespace
{
/// One section's button: a row of the side list (outlined in the accent when chosen), a chip
/// across the top, or the account's pill.
class SectionTab final : public Pressable
{
  public:
    enum class Style
    {
        Side,
        Chip,
        Account
    };

    SectionTab(const Theme& theme, std::string label, bool active, Style style, std::string count = {}, int depth = 0)
        : mTheme(theme), mLabel(std::move(label)), mActive(active), mStyle(style), mCount(std::move(count)),
          mDepth(depth)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = mStyle == Style::Account ? AccessRole::Button : AccessRole::Tab;
        info.name = NameOr(mLabel);
        info.value = mCount;
        info.selected = mActive;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        if (mStyle == Style::Side)
        {
            return {{100.0f, 33.0f}, {el::full_extent, 33.0f}};
        }

        // Touch sizes: the chips and the account are hit over 40 px, drawn 30 tall in the middle.
        const float w = Width();
        const float h = metrics::Hit(30.0f, 40.0f);
        return {{w, h}, {w, h}};
    }

    /// A chip's or the account's width.
    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, LabelFont()) + (mStyle == Style::Chip ? 24.0f : 28.0f);
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = mStyle == Style::Side ? ctx.bounds : metrics::Face(ctx.bounds, ctx.bounds.width(), 30.0f);

        if (mStyle == Style::Account)
        {
            const auto pill = b.inset(0.0f, std::max(0.0f, (b.height() - 25.0f) * 0.5f));
            cnv.fill_style(mTheme.DarkOr(el::rgba(40, 40, 47, 255), mTheme.Card()).level(mHover ? 1.15f : 1.0f));
            cnv.fill_round_rect(pill, pill.height() * 0.5f);
            cnv.stroke_style(mTheme.Border());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(pill.inset(0.5f, 0.5f), pill.height() * 0.5f);
            FillText(cnv, mLabel, LabelFont(), mTheme.Ink(), pill, HAlign::Centre);
            return;
        }

        if (mActive || mHover)
        {
            cnv.fill_style(mActive ? mTheme.Card() : mTheme.Text().opacity(0.04f));
            cnv.fill_round_rect(b, 6.0f);
        }

        if (mActive)
        {
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(1.0f);
            cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 6.0f);
        }

        const auto ink = mActive ? mTheme.Ink() : mTheme.TextSecondary();

        if (mStyle == Style::Side)
        {
            // A count at the right (.tones-local-folder-count), the name cut short before it.
            float right = b.right - 8.0f;

            if (!mCount.empty())
            {
                const auto countFont = Font(Weight::Regular).size(10.0f);
                const float w = MeasureTextWidth(mCount, countFont);
                FillText(cnv, mCount, countFont, mTheme.TextMuted(), el::rect{right - w - 2.0f, b.top, right, b.bottom},
                         HAlign::Right);
                right -= w + 10.0f;
            }

            const float left = b.left + 12.0f + 14.0f * static_cast<float>(mDepth);
            FillText(cnv, Ellipsize(cnv, mLabel, LabelFont(), std::max(0.0f, right - left)), LabelFont(), ink,
                     el::rect{left, b.top, right, b.bottom}, HAlign::Left);
        }
        else
        {
            FillText(cnv, mLabel, LabelFont(), ink, b, HAlign::Centre);
        }
    }

  private:
    el::font_descr LabelFont() const
    {
        if (mStyle == Style::Chip)
        {
            return Font(Weight::Medium).size(13.0f);
        }

        return Font(mActive ? Weight::SemiBold : Weight::Medium).size(12.0f);
    }

    const Theme& mTheme;
    std::string mLabel;
    bool mActive;
    Style mStyle;
    std::string mCount;
    int mDepth;
};
} // namespace

Ptr Shell::WithSectionNav(SectionNav nav, Ptr content)
{
    const auto rule = [this](bool vertical) {
        auto line = Fill(mTheme.Text().opacity(0.06f), std::make_shared<el::element>());
        return vertical ? FixedWidth(1, line) : FixedHeight(1, line);
    };

    std::shared_ptr<SectionTab> account;

    if (!nav.account.empty())
    {
        account = std::make_shared<SectionTab>(mTheme, nav.account, false, SectionTab::Style::Account);
        account->onClick = [onAccount = nav.onAccount, a = account.get()] {
            if (onAccount)
            {
                onAccount(a->Bounds());
            }
        };
    }

    const bool sideLayout = mWide || (nav.alwaysTree && StageWidth() >= 480.0f);

    if (sideLayout)
    {
        const bool compactSide = !mWide;
        const float padLeft = compactSide ? 12.0f : 24.0f;
        const float padRight = compactSide ? 10.0f : 12.0f;
        const float totalWidth =
            compactSide ? (nav.sideWidth > 0.0f ? nav.sideWidth : (StageWidth() >= 760.0f ? 180.0f : 160.0f))
                        : (208.0f + 36.0f);
        const float kWidth = totalWidth - padLeft - padRight;
        std::vector<Ptr> column{VGap(nav.top)};

        if (account)
        {
            column.push_back(FixedHeight(25, account));
            column.push_back(VGap(9));
        }

        std::vector<Ptr> rows;

        for (auto& item : nav.items)
        {
            auto tab = std::make_shared<SectionTab>(mTheme, item.label, item.active, SectionTab::Style::Side,
                                                    item.count, item.depth);
            tab->onClick = std::move(item.onClick);
            rows.push_back(FixedHeight(33, tab));
            rows.push_back(VGap(6));
        }

        // A long list (a library's folders) scrolls in the column's height, its bar beside the
        // rows' counts rather than over them.
        if (nav.scrollItems)
        {
            column.push_back(VScroll(Pad(0, 0, 10, 0, Col(rows))));
        }
        else
        {
            column.insert(column.end(), rows.begin(), rows.end());
        }

        for (auto& tool : nav.tools)
        {
            column.push_back(VGap(6));
            column.push_back(std::move(tool));
        }

        if (!nav.help.empty())
        {
            auto text = std::make_shared<Paragraph>(mTheme, nav.help, kWidth - 20.0f, 12.0f);
            text->Colour(mTheme.Ink());
            column.push_back(VGap(12));
            column.push_back(Over(Pad(10, 10, 10, 10, text), el::share(Surface(mTheme.Card(), mTheme.Border(), 8.0f))));
        }

        // The room left goes under the list, or to the scrolling list itself, so it scrolls only
        // when its rows run past the column's foot.
        if (!nav.scrollItems)
        {
            column.push_back(std::make_shared<el::element>());
        }
        else
        {
            column.push_back(VGap(12));
        }

        return Row({FixedWidth(totalWidth, Pad(padLeft, 0, padRight, 0, Col(column))), rule(true), content});
    }

    // Very narrow (portrait phone) with alwaysTree: stack a vertical scrolling treeview above the
    // content rather than collapsing folders into a horizontal chip strip, keeping account/tools.
    if (nav.alwaysTree)
    {
        std::vector<Ptr> top;

        if (account)
        {
            top.push_back(account);
            top.push_back(HGap(8));
        }

        top.push_back(Stretch());

        for (auto& tool : nav.compactTools)
        {
            top.push_back(std::move(tool));
            top.push_back(HGap(6));
        }

        std::vector<Ptr> rows;

        for (auto& item : nav.items)
        {
            auto tab = std::make_shared<SectionTab>(mTheme, item.label, item.active, SectionTab::Style::Side,
                                                    item.count, item.depth);
            tab->onClick = std::move(item.onClick);
            rows.push_back(FixedHeight(33, tab));
            rows.push_back(VGap(4));
        }

        std::vector<Ptr> stacked;

        if (account || !nav.compactTools.empty())
        {
            stacked.push_back(FixedHeight(metrics::Touch() ? 46.0f : 38.0f, Pad(10, 4, 6, 4, Row(std::move(top)))));
            stacked.push_back(rule(false));
        }

        stacked.push_back(FixedHeight(150.0f, VScroll(Pad(10, 6, 10, 6, Col(rows)))));
        stacked.push_back(rule(false));
        stacked.push_back(content);
        return Col(std::move(stacked));
    }

    // At the compact size: the chips across the top, the tools at their right.
    std::vector<Ptr> chips;
    float chipsWidth = 0.0f;

    if (account)
    {
        chips.push_back(account);
        chips.push_back(HGap(8));
        chipsWidth += account->Width() + 8.0f;
    }

    for (auto& item : nav.items)
    {
        auto tab = std::make_shared<SectionTab>(mTheme, item.label, item.active, SectionTab::Style::Chip);
        tab->onClick = std::move(item.onClick);
        chipsWidth += tab->Width() + 4.0f;
        chips.push_back(tab);
        chips.push_back(HGap(4));
    }

    std::vector<Ptr> row{HGap(10)};
    const float toolsWidth = nav.compactToolsWidth + 6.0f * static_cast<float>(nav.compactTools.size()) +
                             (nav.compactTools.empty() ? 0.0f : 8.0f);

    // Where the chips and the tools do not fit across the stage (Tones at 640 wide needed about
    // 680), the chips scroll sideways and the tools keep their place at the right.
    if (10.0f + chipsWidth + toolsWidth + 4.0f > StageWidth())
    {
        // No bar: drawn over the chips it would cut through them.
        row.push_back(Expand(MakeScroller(FixedWidth(chipsWidth, Row(chips)), el::no_vscroll | el::no_scrollbars)));
        row.push_back(HGap(8));
    }
    else
    {
        row.insert(row.end(), chips.begin(), chips.end());
        row.push_back(Stretch());
    }

    for (auto& tool : nav.compactTools)
    {
        row.push_back(std::move(tool));
        row.push_back(HGap(6));
    }

    row.push_back(HGap(4));
    const float padY = metrics::Touch() ? 5.0f : 8.0f;
    return Col({FixedHeight(metrics::Touch() ? 50 : 46, Pad(0, padY, 0, padY, Row(row))), rule(false), content});
}

Ptr Shell::EmptyState(const std::string& title, const std::string& hint, float height)
{
    auto t = std::make_shared<Text>(mTheme, title, 16.0f, Weight::SemiBold);
    t->Alignment(Text::Align::Centre);
    auto h = std::make_shared<Text>(mTheme, hint, metrics::kSmallText);
    h->Colour(mTheme.TextMuted()).Alignment(Text::Align::Centre);
    auto block = Col({Stretch(), FixedHeight(24, t), VGap(6), FixedHeight(20, h), Stretch()});
    return height > 0.0f ? FixedHeight(height, block) : block;
}

void Shell::OpenPublishInfo(bool pack)
{
    // Nano Q installs and previews shared tones, but publishing them is Soundshed Guitar's (its
    // Publish button, its pack editor and the review they go through); what is published shows
    // here under Tones > My Content.
    auto text = std::make_shared<Paragraph>(
        mTheme, Tr(pack ? "toneSharing.howToPublishAPack" : "toneSharing.howToPublishAPreset"), 420.0f, 13.0f);
    text->Colour(mTheme.ModalText());
    const bool tones = guitarfx::uiclient::IsFeatureEnabled(mState, guitarfx::uiclient::Feature::ToneSharing);
    std::vector<Ptr> actions;

    if (tones)
    {
        actions.push_back(DialogButton(
            Tr("common.myContent"),
            [this] {
                CloseOverlay();
                OpenTonesCommunity(TonesTab::Mine);
            },
            false));
    }

    actions.push_back(DialogButton(Tr("common.ok"), [this] { CloseOverlay(); }, true));
    ShowDialog({.title = pack ? Tr("toneSharing.createANewPack") : Tr("common.publish"),
                .body = text,
                .actions = std::move(actions),
                .width = 480.0f,
                .height = 250.0f});
}
} // namespace nanoq::ui
