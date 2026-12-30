// The one line over a page in a phone-sized window: a menu of the pages beside this one, what the
// page is searched and narrowed with, and a "..." for the rest. What takes a row or a pane of its own
// in a larger window opens from a button here, as a panel (ShowPanel) or a menu. Held upright, the
// search goes on a second line. Rune's page_bar.rs has the same parts in the same order.

#include "ui/dialogs/DialogChrome.h"
#include "ui/library/ResourceRow.h"
#include "ui/shell/Shell.h"

#include "ui/UiText.h"

#include <algorithm>
#include <utility>

namespace nanoq::ui
{
namespace
{
constexpr float kBarPadX = 10.0f;
constexpr float kBarHit = 36.0f; // how tall a control on a bar is hit over
constexpr float kBarGap = 6.0f;
constexpr float kPanelPad = 12.0f;
constexpr float kPanelGap = 10.0f;

/// The page on show, by its name (or TONE3000's wordmark), and a chevron.
class PageMenuButton final : public Pressable
{
  public:
    PageMenuButton(const Theme& theme, Icons& icons, std::string name, std::string wordmark)
        : mTheme(theme), mIcons(icons), mName(std::move(name)), mWordmark(std::move(wordmark))
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ComboBox;
        info.name = NameOr(mName);
        info.value = mName;
        info.expanded = 0;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float name = mWordmark.empty() ? MeasureTextWidth(mName, NameFont()) + 1.0f : kWordmarkWidth;
        const float w = 11.0f + name + 8.0f + 10.0f + 11.0f;
        return {{w, kBarControl}, {w, metrics::Hit(kBarControl)}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = metrics::Face(ctx.bounds, ctx.bounds.width(), kBarControl);
        cnv.fill_style(mTheme.ButtonBg());
        cnv.fill_round_rect(b, 8.0f);
        cnv.stroke_style(mHover ? mTheme.Accent() : mTheme.BorderStrong());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 8.0f);
        const float cy = b.top + b.height() * 0.5f;
        const float left = b.left + 11.0f, right = b.right - 29.0f;

        if (const auto* mark = mWordmark.empty() ? nullptr : mIcons.Find(mWordmark))
        {
            DrawColourIcon(cnv, *mark, el::rect{left, cy - 7.5f, right, cy + 7.5f}, mTheme.Text());
        }
        else
        {
            FillText(cnv, mName, NameFont(), mTheme.Text(), el::rect{left, b.top, right + 2.0f, b.bottom},
                     HAlign::Left);
        }

        mIcons.Draw(cnv, "ui-chevron-down", el::rect{b.right - 21.0f, cy - 5.0f, b.right - 11.0f, cy + 5.0f},
                    mTheme.TextSecondary());
    }

  private:
    static constexpr float kWordmarkWidth = 98.0f;

    static el::font_descr NameFont()
    {
        return Font(Weight::SemiBold).size(13.0f);
    }

    const Theme& mTheme;
    Icons& mIcons;
    std::string mName, mWordmark;
};

/// One of a few to choose from in a panel.
class PanelChip final : public Pressable
{
  public:
    PanelChip(const Theme& theme, std::string label, bool on) : mTheme(theme), mLabel(std::move(label)), mOn(on)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.name = NameOr(mLabel);
        info.toggled = mOn ? 1 : 0;
        return info;
    }

    [[nodiscard]] static float Height()
    {
        return metrics::Touch() ? 34.0f : 26.0f;
    }

    [[nodiscard]] float Width() const
    {
        return MeasureTextWidth(mLabel, LabelFont()) + 21.0f;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{Width(), Height()}, {Width(), Height()}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;

        if (mOn)
        {
            cnv.fill_style(mTheme.AccentTint());
            cnv.fill_round_rect(ctx.bounds, 6.0f);
        }

        cnv.stroke_style(mOn || mHover ? mTheme.Accent() : mTheme.ModalBorder());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(ctx.bounds.inset(0.5f, 0.5f), 6.0f);
        FillText(cnv, mLabel, LabelFont(), mTheme.ModalText(), ctx.bounds, HAlign::Centre);
    }

  private:
    static el::font_descr LabelFont()
    {
        return Font(Weight::Medium).size(11.5f);
    }

    const Theme& mTheme;
    std::string mLabel;
    bool mOn;
};
} // namespace

/// The panel that is open: what it is built from, and where, for a choice in it to show.
struct Shell::BarPanel
{
    el::rect anchor;
    float width = 0.0f;
    float height = 0.0f;
    PanelBuilder build;
    bool refills = true;
    SlotPtr slot = MakeSlot();
    std::weak_ptr<el::port_base> scroll;
};

bool Shell::Phone() const
{
    const auto size = ViewSize();
    return !mWide && (size.x <= metrics::kPhoneMaxWidth || size.y < metrics::kCompactSplitMinHeight);
}

bool Shell::PhoneUpright() const
{
    return !mWide && ViewSize().x <= metrics::kPhoneMaxWidth;
}

float Shell::PageBarHeight(bool search) const
{
    return (PhoneUpright() && search ? 2.0f * (kBarControl + 5.0f) + 5.0f : kBarControl + 10.0f) + 1.0f;
}

Ptr Shell::BuildPageBar(PageBar bar)
{
    // A control's hit area takes the bar's padding as well: its face is drawn in the middle.
    const auto line = [](std::initializer_list<std::vector<Ptr>*> parts, bool spread, float height) {
        std::vector<Ptr> row{HGap(kBarPadX)};
        bool first = true;
        std::size_t part = 0;

        for (auto* nodes : parts)
        {
            // The room left goes before the last part, unless the search takes it.
            if (spread && ++part == parts.size())
            {
                row.push_back(Stretch());
            }

            for (auto& node : *nodes)
            {
                if (!first)
                {
                    row.push_back(HGap(kBarGap));
                }

                first = false;
                // Each in the middle by itself, so the least tall one does not set the bar's height.
                row.push_back(Middle(FixedHeight(std::min(height, kBarHit), std::move(node))));
            }
        }

        row.push_back(HGap(kBarPadX));
        return FixedHeight(height, Row(std::move(row)));
    };
    const auto rule = FixedHeight(1, Fill(mTheme.Border(), std::make_shared<el::element>()));

    if (PhoneUpright() && !bar.find.empty())
    {
        const auto top = line({&bar.lead, &bar.tail}, true, kBarControl + 5.0f);
        const auto below = line({&bar.find}, false, kBarControl + 5.0f);
        return Col({VGap(2.5f), top, below, VGap(2.5f), rule});
    }

    const bool spread = bar.find.empty();
    return Col({line({&bar.lead, &bar.find, &bar.tail}, spread, kBarControl + 10.0f), rule});
}

Ptr Shell::PageMenu(const std::string& name, const std::string& wordmark, const std::string& help,
                    std::function<std::vector<MenuItem>()> items)
{
    auto button = std::make_shared<PageMenuButton>(mTheme, mIcons, name, wordmark);
    button->Tooltip(help);
    button->AccessName(help);
    button->onClick = [this, b = button.get(), items = std::move(items)] {
        const auto at = b->Bounds();
        OpenDropdown(at, items(), std::max(170.0f, at.width()));
    };
    return button;
}

Ptr Shell::BarSelect(const std::string& label, std::function<void(el::rect anchor)> onOpen, const std::string& help,
                     int count, float least)
{
    auto button = std::make_shared<resource_browser::DropButton>(mTheme, mIcons, label, count > 0);
    button->count = count;
    button->face = kBarControl;
    button->Tooltip(help);
    button->AccessName(help);
    button->onClick = [onOpen = std::move(onOpen), b = button.get()] { onOpen(b->Bounds()); };

    if (least <= 0.0f)
    {
        return button;
    }

    // Gives way down to `least`, its words cut short.
    const float whole = button->Width();
    button->yields = true;
    return WidthRange(std::min(least, whole), whole, button);
}

std::shared_ptr<IconButton> Shell::BarIcon(const std::string& icon, const std::string& name)
{
    auto button = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Boxed);
    button->Size(kBarControl, kBarControl).IconSize(15).TouchTarget(kBarHit);
    button->Tooltip(name);
    button->AccessName(name);
    return button;
}

std::shared_ptr<IconButton> Shell::BackToChain()
{
    auto button = BarIcon("ui-chevron-left", Tr("app.backToSignalChain"));

    if (const float width = BackToChainWidth(); width > kBarControl)
    {
        button->Size(width, kBarControl).Label(Tr("app.chain"), 12.0f);
    }

    button->onClick = [this] { ShowPage(Page::Chain); };
    return button;
}

Ptr Shell::BarMore(std::function<std::vector<MenuItem>()> items)
{
    auto button = BarIcon("ui-more", Tr("common.options"));
    button->onClick = [this, b = button.get(), items = std::move(items)] {
        OpenDropdown(b->Bounds(), items(), 200.0f);
    };
    return button;
}

Ptr Shell::BarField(Ptr input, std::function<void()> clear)
{
    if (clear)
    {
        auto button = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Ghost);
        button->Size(24, 24).IconSize(11);
        button->Tooltip(Tr("common.clear"));
        button->AccessName(Tr("common.clear"));
        button->onClick = std::move(clear);
        input = Row({std::move(input), HGap(4), Middle(button)});
    }

    return WidthRange(90.0f, el::full_extent, Middle(FixedHeight(kBarControl, FramedField(mTheme, std::move(input)))));
}

void Shell::ShowPanel(el::rect anchor, float width, PanelBuilder build, bool refills)
{
    auto panel = std::make_shared<BarPanel>();
    panel->anchor = anchor;
    panel->width = std::min(width, ViewSize().x - 16.0f);
    panel->build = std::move(build);
    panel->refills = refills;
    FillPanel(*panel);
    // As tall as what is in it, down to the window's foot; more than that scrolls.
    const float room = std::max(160.0f, ViewSize().y - anchor.bottom - 14.0f);
    ShowPopover(panel->slot, anchor, panel->width, std::min(panel->height, room));
    mPanel = std::move(panel); // after ShowPopover, which closes the one before
    mOnOverlayClosed = [this] { mPanel.reset(); };
}

void Shell::FillPanel(BarPanel& panel)
{
    auto parts = panel.build(panel.width - 2.0f * kPanelPad);
    std::vector<Ptr> body;
    float height = 2.0f * kPanelPad;

    for (auto& part : parts)
    {
        if (!body.empty())
        {
            body.push_back(VGap(kPanelGap));
            height += kPanelGap;
        }

        body.push_back(FixedHeight(part.height, std::move(part.content)));
        height += part.height;
    }

    panel.height = height;
    Fill(*panel.slot, KeptVScroll(Pad(kPanelPad, kPanelPad, kPanelPad, kPanelPad, Col(std::move(body))), panel.scroll));
}

void Shell::RefillPanel()
{
    // Once the click that asked for it is done, as it replaces what was clicked.
    mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive)] {
        if (!alive.lock() || !mPanel || !mPanel->refills)
        {
            return;
        }

        const auto panel = mPanel;
        const float was = panel->height;
        FillPanel(*panel);

        if (panel->height != was)
        {
            ShowPanel(panel->anchor, panel->width, panel->build, panel->refills);
        }

        mSession.View().layout();
        mSession.View().refresh();
    });
}

Shell::PanelPart Shell::PanelLegend(const std::string& legend)
{
    auto text = std::make_shared<Text>(mTheme, legend, 10.5f, Weight::SemiBold);
    text->Colour(mTheme.ModalTextMuted());
    return {text, 14.0f};
}

Shell::PanelPart Shell::PanelChoices(float width, const std::string& legend, const std::vector<std::string>& labels,
                                     int picked, std::function<void(int index)> pick)
{
    constexpr float kGap = 5.0f;
    auto head = PanelLegend(legend);
    std::vector<Ptr> body{FixedHeight(head.height, head.content)};
    float height = head.height;
    std::vector<Ptr> row;
    float used = 0.0f;
    const auto wrap = [&] {
        row.push_back(Stretch());
        body.push_back(VGap(kGap));
        body.push_back(FixedHeight(PanelChip::Height(), Row(std::move(row))));
        height += kGap + PanelChip::Height();
        row.clear();
        used = 0.0f;
    };

    for (std::size_t i = 0; i < labels.size(); ++i)
    {
        auto chip = std::make_shared<PanelChip>(mTheme, labels[i], static_cast<int>(i) == picked);
        chip->onClick = [this, pick, i] {
            pick(static_cast<int>(i));
            RefillPanel();
        };

        if (!row.empty() && used + kGap + chip->Width() > width)
        {
            wrap();
        }

        if (!row.empty())
        {
            row.push_back(HGap(kGap));
            used += kGap;
        }

        used += chip->Width();
        row.push_back(chip);
    }

    if (!row.empty())
    {
        wrap();
    }

    return {Col(std::move(body)), height};
}

Shell::PanelPart Shell::PanelCheck(const std::string& label, bool on, const std::string& help,
                                   std::function<void()> toggle)
{
    auto box = std::make_shared<CheckBox>(mTheme, label, 12.0f);
    box->Set(on);
    box->Tooltip(help);
    box->onClick = [this, toggle = std::move(toggle)] {
        toggle();
        RefillPanel();
    };
    return {Row({Middle(box), Stretch()}), PanelChip::Height()};
}

Shell::PanelPart Shell::PanelRow(Ptr control)
{
    return {Row({Middle(std::move(control)), Stretch()}), metrics::Hit(26.0f, 36.0f)};
}
} // namespace nanoq::ui
