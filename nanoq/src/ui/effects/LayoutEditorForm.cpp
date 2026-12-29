// The rows of the layout designer's properties (LayoutEditorForm.h).

#include "ui/effects/LayoutEditorForm.h"

#include "ui/UiText.h"
#include "ui/widgets/HoverTip.h"
#include "uiclient/EffectLayouts.h"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <cstdio>
#include <cstdlib>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
constexpr float kLabelWidth = 92.0f;
constexpr float kTextSize = 11.0f;

float RowHeight()
{
    return metrics::Touch() ? 38.0f : 30.0f;
}

std::optional<double> ParseNumber(const std::string& text)
{
    char* end = nullptr;
    const double v = std::strtod(text.c_str(), &end);
    return end != text.c_str() && std::isfinite(v) ? std::optional<double>(v) : std::nullopt;
}

bool SameWord(const std::string& a, const std::string& b)
{
    return a.size() == b.size() && std::equal(a.begin(), a.end(), b.begin(), [](unsigned char x, unsigned char y) {
               return std::tolower(x) == std::tolower(y);
           });
}

bool Blank(const std::string& text)
{
    return text.find_first_not_of(" \t") == std::string::npos;
}

/// A group's name over its rows, with the mark of whether it is folded; a press folds it.
class GroupTitle final : public Pressable
{
  public:
    GroupTitle(const Theme& theme, Icons& icons, std::string title, bool folded)
        : mTheme(theme), mIcons(icons), mTitle(std::move(title)), mFolded(folded)
    {
        AccessName(mTitle);
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.expanded = mFolded ? 0 : 1;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        const float h = metrics::Hit(24.0f, 36.0f);
        return {{60.0f, h}, {el::full_extent, h}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        const float mid = b.top + b.height() * 0.5f;
        const auto ink = mHover ? mTheme.ModalText() : mTheme.ModalTextSecondary();
        mIcons.Draw(cnv, mFolded ? "ui-chevron-right" : "ui-chevron-down",
                    el::rect{b.left - 1.0f, mid - 5.0f, b.left + 9.0f, mid + 5.0f}, ink);
        const auto font = Font(Weight::SemiBold).size(kTextSize);
        const el::rect text{b.left + 14.0f, b.top, b.right, b.bottom};
        FillText(cnv, Ellipsize(cnv, mTitle, font, text.width()), font, ink, text, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    std::string mTitle;
    bool mFolded;
};

/// What it holds, saying `text` under a resting pointer.
class TipArea final : public el::proxy_base
{
  public:
    TipArea(std::string text, Ptr content) : mText(std::move(text)), mContent(std::move(content))
    {
    }

    el::element& subject() override
    {
        return *mContent;
    }

    const el::element& subject() const override
    {
        return *mContent;
    }

    bool cursor(const el::context& ctx, el::point p, el::cursor_tracking status) override
    {
        HoverTip(this, ctx, status, mText);
        return proxy_base::cursor(ctx, p, status);
    }

  private:
    std::string mText;
    Ptr mContent;
};

Ptr WithTip(const std::string& text, Ptr content)
{
    return text.empty() ? std::move(content) : std::make_shared<TipArea>(text, std::move(content));
}

/// The typefaces a text can be given from a list, as the web designer stores them.
const std::vector<std::pair<std::string, std::string>>& Typefaces()
{
    static const std::vector<std::pair<std::string, std::string>> faces = {
        {"Arial, sans-serif", "Arial"},
        {"'Helvetica Neue', Helvetica, sans-serif", "Helvetica"},
        {"'Segoe UI', Tahoma, sans-serif", "Segoe UI"},
        {"Georgia, serif", "Georgia"},
        {"'Times New Roman', Times, serif", Tr("layouts.timesNewRoman")},
        {"'Courier New', Courier, monospace", "Courier New"},
        {"Impact, sans-serif", Tr("layouts.impact")},
        {"'Comic Sans MS', cursive", Tr("layouts.comicSans")},
    };
    return faces;
}
} // namespace

// ── Where a field's value is ────────────────────────────────────────────────────────────

const LayoutJson& LayoutFieldOwner::In(const LayoutJson& layout) const
{
    static const LayoutJson kEmpty = LayoutJson::object();
    const auto* at = ref.Empty() ? &layout : layout_edit::Find(layout, ref);

    for (const auto& name : path)
    {
        if (at == nullptr)
        {
            break;
        }

        at = &JsonObject(*at, name);
    }

    return at != nullptr ? *at : kEmpty;
}

LayoutJson* LayoutFieldOwner::Edit(LayoutJson& layout) const
{
    auto* at = ref.Empty() ? &layout : layout_edit::Find(layout, ref);

    for (const auto& name : path)
    {
        if (at == nullptr)
        {
            break;
        }

        at = &(*at)[name];

        if (!at->is_object())
        {
            *at = LayoutJson::object();
        }
    }

    return at;
}

LayoutFieldOwner LayoutFieldOwner::Inner(const std::string& name) const
{
    auto inner = *this;
    inner.path.push_back(name);
    return inner;
}

std::string LayoutFieldOwner::Key(const std::string& field) const
{
    std::string key = std::to_string(static_cast<int>(ref.kind)) + ref.id + "#" + std::to_string(ref.layer);

    for (const auto& name : path)
    {
        key += "/" + name;
    }

    return key + "/" + field;
}

LayoutForm::NumberField NumberFieldOf(const std::string& label, const LayoutFieldOwner& owner, const std::string& field,
                                      const LayoutNumberRange& range, const std::string& hint,
                                      const std::string& tooltip)
{
    LayoutForm::NumberField number;
    number.label = label;
    number.key = owner.Key(field);
    number.hint = hint;
    number.tooltip = tooltip;
    number.read = [owner, field, range](const LayoutJson& layout) -> std::optional<double> {
        const auto value = JsonOptional(owner.In(layout), field);
        return value ? std::optional<double>(*value * range.per) : range.fallback;
    };
    number.write = [owner, field, range](LayoutJson& layout, std::optional<double> v) {
        const auto now = JsonOptional(owner.In(layout), field);

        if (!v)
        {
            return !range.fallback && now && owner.Edit(layout)->erase(field) > 0;
        }

        const double held = std::clamp(range.whole ? std::round(*v) : *v, range.lo, range.hi) / range.per;

        // The default, left as it is, stays unsaid.
        if (now == held || (!now && range.fallback && *range.fallback == held * range.per))
        {
            return false;
        }

        auto* object = owner.Edit(layout);

        if (object == nullptr)
        {
            return false;
        }

        (*object)[field] = held;
        return true;
    };
    return number;
}

ReadText TextOf(const LayoutFieldOwner& owner, const std::string& field, const std::string& fallback)
{
    return [owner, field, fallback](const LayoutJson& layout) { return JsonText(owner.In(layout), field, fallback); };
}

WriteText SetTextOf(const LayoutFieldOwner& owner, const std::string& field, const std::string& unset)
{
    return [owner, field, unset](LayoutJson& layout, const std::string& text) {
        if (JsonText(owner.In(layout), field, unset) == text)
        {
            return false;
        }

        auto* object = owner.Edit(layout);

        if (object == nullptr)
        {
            return false;
        }

        if (text.empty() || text == unset)
        {
            object->erase(field);
        }
        else
        {
            (*object)[field] = text;
        }

        return true;
    };
}

WriteText PutTextOf(const LayoutFieldOwner& owner, const std::string& field)
{
    return [owner, field](LayoutJson& layout, const std::string& text) {
        auto* object = owner.Edit(layout);

        if (object != nullptr)
        {
            (*object)[field] = text;
        }

        return object != nullptr;
    };
}

std::function<bool(LayoutJson&, bool)> SetFlagOf(const LayoutFieldOwner& owner, const std::string& field, bool unset)
{
    return [owner, field, unset](LayoutJson& layout, bool on) {
        auto* object = owner.Edit(layout);

        if (object != nullptr && on == unset)
        {
            object->erase(field);
        }
        else if (object != nullptr)
        {
            (*object)[field] = on;
        }

        return object != nullptr;
    };
}

std::function<bool(LayoutJson&, bool)> PutFlagOf(const LayoutFieldOwner& owner, const std::string& field)
{
    return [owner, field](LayoutJson& layout, bool on) {
        auto* object = owner.Edit(layout);

        if (object != nullptr)
        {
            (*object)[field] = on;
        }

        return object != nullptr;
    };
}

// ── Reading a layout's JSON ─────────────────────────────────────────────────────────────

std::string JsonText(const LayoutJson& object, const std::string& key, const std::string& fallback)
{
    return object.is_object() && object.contains(key) && object[key].is_string() ? object[key].get<std::string>()
                                                                                 : fallback;
}

std::optional<double> JsonOptional(const LayoutJson& object, const std::string& key)
{
    return object.is_object() && object.contains(key) && object[key].is_number()
               ? std::optional<double>(object[key].get<double>())
               : std::nullopt;
}

double JsonNumber(const LayoutJson& object, const std::string& key, double fallback)
{
    return JsonOptional(object, key).value_or(fallback);
}

bool JsonFlag(const LayoutJson& object, const std::string& key, bool fallback)
{
    return object.is_object() && object.contains(key) && object[key].is_boolean() ? object[key].get<bool>() : fallback;
}

const LayoutJson& JsonObject(const LayoutJson& object, const std::string& key)
{
    static const LayoutJson kEmpty = LayoutJson::object();
    return object.is_object() && object.contains(key) && object[key].is_object() ? object[key] : kEmpty;
}

std::string NumberText(double value)
{
    char text[32];
    std::snprintf(text, sizeof(text), "%g", std::round(value * 100.0) / 100.0);
    return text;
}

std::optional<el::color> LayoutInk(const std::string& colour)
{
    const auto parsed = ParseLayoutColour(colour);

    if (!parsed)
    {
        return std::nullopt;
    }

    return el::rgba(parsed->r, parsed->g, parsed->b,
                    static_cast<std::uint8_t>(std::clamp(parsed->a, 0.0, 1.0) * 255.0));
}

// ── The slider and the swatch ───────────────────────────────────────────────────────────

RowSlider::RowSlider(const Theme& theme, std::string name, std::function<double()> read)
    : mTheme(theme), mRead(std::move(read))
{
    AccessName(std::move(name));
}

el::view_limits RowSlider::limits(const el::basic_context&) const
{
    return {{60.0f, 26.0f}, {el::full_extent, metrics::Hit(26.0f, 36.0f)}};
}

void RowSlider::draw(const el::context& ctx)
{
    NoteDrawn(ctx);
    auto& cnv = ctx.canvas;
    const auto b = ctx.bounds;
    const float mid = b.top + b.height() * 0.5f;
    const float left = b.left + 7.0f, right = b.right - 7.0f;
    const float x = left + (right - left) * static_cast<float>(std::clamp(mRead(), 0.0, 1.0));

    if (track)
    {
        // Its colours, close enough together to be straight between them.
        artist::canvas::linear_gradient paint{el::point{left, mid}, el::point{right, mid}};

        for (int i = 0; i <= 12; ++i)
        {
            const float at = static_cast<float>(i) / 12.0f;
            paint.add_color_stop(at, track(at));
        }

        cnv.fill_style(paint);
        cnv.fill_round_rect(el::rect{left - 4.0f, mid - 5.0f, right + 4.0f, mid + 5.0f}, 5.0f);
    }
    else
    {
        cnv.fill_style(mTheme.BorderStrong());
        cnv.fill_round_rect(el::rect{left, mid - 2.0f, right, mid + 2.0f}, 2.0f);
        cnv.fill_style(mTheme.Accent());
        cnv.fill_round_rect(el::rect{left, mid - 2.0f, std::max(x, left + 1.0f), mid + 2.0f}, 2.0f);
    }

    cnv.fill_style(track ? el::rgba(255, 255, 255, 255) : mTheme.Accent());
    cnv.add_circle(el::circle{x, mid, 6.0f});
    cnv.fill();
    cnv.stroke_style(track ? el::rgba(0, 0, 0, 170) : mTheme.ModalBg());
    cnv.line_width(1.5f);
    cnv.add_circle(el::circle{x, mid, 6.0f});
    cnv.stroke();
}

void RowSlider::MoveTo(const el::context& ctx, float x)
{
    const float left = ctx.bounds.left + 7.0f, right = ctx.bounds.right - 7.0f;

    if (onChange)
    {
        onChange(std::clamp((x - left) / std::max(1.0f, right - left), 0.0f, 1.0f));
    }

    ctx.view.refresh(ctx);
}

bool RowSlider::click(const el::context& ctx, el::mouse_button btn)
{
    if (btn.state != el::mouse_button::left)
    {
        return false;
    }

    if (btn.down != mDragging)
    {
        mDragging = btn.down;

        if (btn.down && onDrag)
        {
            onDrag(true);
        }

        if (btn.down)
        {
            MoveTo(ctx, btn.pos.x);
        }
        else if (onDrag)
        {
            onDrag(false);
        }
    }

    return true;
}

void RowSlider::drag(const el::context& ctx, el::mouse_button btn)
{
    if (mDragging)
    {
        MoveTo(ctx, btn.pos.x);
    }
}

bool RowSlider::key(const el::context& ctx, el::key_info k)
{
    if (k.action != el::key_action::press && k.action != el::key_action::repeat)
    {
        return false;
    }

    const auto to = KeyedPosition(k, mRead(), 0);

    if (!to || !onChange)
    {
        return false;
    }

    onChange(*to);
    ctx.view.refresh(ctx);
    return true;
}

AccessInfo RowSlider::Describe() const
{
    AccessInfo info;
    info.role = AccessRole::Slider;
    info.name = NameOr({});
    info.position = std::clamp(mRead(), 0.0, 1.0);
    info.value = NumberText(info.position * 100.0) + "%";
    return info;
}

bool RowSlider::SetPosition(double position)
{
    if (onChange)
    {
        onChange(std::clamp(position, 0.0, 1.0));
    }

    return true;
}

ColourSwatch::ColourSwatch(const Theme& theme, std::function<std::string()> colour, std::function<bool()> marked)
    : mTheme(theme), mColour(std::move(colour)), mMarked(std::move(marked))
{
}

el::view_limits ColourSwatch::limits(const el::basic_context&) const
{
    return {{26.0f, 26.0f}, {26.0f, 26.0f}};
}

void ColourSwatch::draw(const el::context& ctx)
{
    NoteDrawn(ctx);
    auto& cnv = ctx.canvas;
    const auto b = ctx.bounds.inset(2.0f, 2.0f);

    if (const auto ink = LayoutInk(mColour()))
    {
        cnv.fill_style(*ink);
        cnv.fill_round_rect(b, 4.0f);
    }
    else
    {
        cnv.stroke_style(mTheme.TextMuted());
        cnv.line_width(1.0f);
        cnv.begin_path();
        cnv.move_to({b.left + 4.0f, b.bottom - 4.0f});
        cnv.line_to({b.right - 4.0f, b.top + 4.0f});
        cnv.stroke();
    }

    const bool marked = mMarked && mMarked();
    cnv.stroke_style(mHover || marked ? mTheme.Accent() : mTheme.BorderStrong());
    cnv.line_width(marked ? 2.0f : 1.0f);
    cnv.stroke_round_rect(b, 4.0f);
}

// ── The form ────────────────────────────────────────────────────────────────────────────

LayoutForm::LayoutForm(const Theme& theme, Icons& icons, LayoutFormHost host, float width)
    : mTheme(theme), mIcons(icons), mHost(std::move(host)), mWidth(width)
{
}

Ptr LayoutForm::Label(const std::string& label) const
{
    auto l = std::make_shared<Text>(mTheme, label, kTextSize);
    l->Colour(mTheme.ModalTextSecondary());
    return Middle(l);
}

Ptr LayoutForm::Boxed(Ptr field) const
{
    return FixedHeight(
        26, Over(PadXY(8, 0, Middle(std::move(field))), el::share(Surface(mTheme.Input(), mTheme.Border(), 5.0f))));
}

bool LayoutForm::Group(const std::string& title)
{
    const bool folded = mHost.folded(title);
    auto head = std::make_shared<GroupTitle>(mTheme, mIcons, title, folded);
    head->onClick = [fold = mHost.fold, title] { fold(title); };
    mRows.push_back(VGap(8));
    mRows.push_back(head);
    mRows.push_back(VGap(folded ? 0.0f : 2.0f));
    mOpen = !folded;
    return mOpen;
}

void LayoutForm::Add(Ptr row, float height)
{
    if (mOpen)
    {
        mRows.push_back(FixedHeight(height, std::move(row)));
    }
}

void LayoutForm::Gap(float height)
{
    Add(std::make_shared<el::element>(), height);
}

void LayoutForm::EndGroup()
{
    mOpen = true;
}

void LayoutForm::Note(const std::string& text, bool warning)
{
    auto p = std::make_shared<Paragraph>(mTheme, text, mWidth, kTextSize);
    p->Colour(warning ? mTheme.Warning() : mTheme.ModalTextMuted());
    Add(p, std::max(p->Height(), 16.0f));
    Gap(4);
}

void LayoutForm::Line(const std::string& label, Ptr control)
{
    Add(Row({FixedWidth(kLabelWidth, Label(label)), Stretch(Middle(std::move(control)))}), RowHeight());
}

void LayoutForm::Fact(const std::string& label, const std::string& value)
{
    auto t = std::make_shared<Text>(mTheme, value, 12.0f);
    t->Colour(mTheme.ModalText());
    Line(label, t);
}

Ptr LayoutForm::TypedBox(Typed typed, std::weak_ptr<el::basic_input_box>* made, const std::string& tooltip) const
{
    struct Entry
    {
        bool changed = false;
        std::string text, before;
    };

    auto [element, box] = el::input_box(typed.hint, Font(Weight::Regular).size(12.0f), 1.0f);
    box->set_text(typed.shown());
    const std::weak_ptr<el::basic_input_box> weak = box;
    const auto entry = std::make_shared<Entry>();
    entry->before = typed.shown();

    if (made != nullptr)
    {
        *made = weak;
    }

    // Takes what was typed, and shows what the layout then has: a number held to its limits.
    const auto finish = [weak, entry, enter = typed.enter, shown = typed.shown](bool keep) {
        if (std::exchange(entry->changed, false))
        {
            enter(keep ? entry->text : entry->before);
        }

        entry->before = shown();

        if (const auto b = weak.lock())
        {
            b->set_text(entry->before);
        }
    };
    box->on_text = [entry, finish, typing = mHost.typing, follow = typed.follow](std::string_view text) {
        entry->changed = true;
        entry->text = std::string(text);
        typing({[finish] { finish(true); }, [finish] { finish(false); }});

        if (follow)
        {
            follow(entry->text);
        }
    };
    box->on_enter = [finish, typing = mHost.typing](std::string_view) {
        finish(true);
        typing({});
        return true;
    };
    box->on_end_focus = box->on_enter;
    box->on_escape = [finish, typing = mHost.typing] {
        finish(false);
        typing({});
    };
    return WithTip(tooltip, Boxed(Labelled(typed.label, el::share(std::move(element)))));
}

void LayoutForm::TextRow(TextField field)
{
    const auto write = [edit = mHost.edit, field](const std::string& text) {
        edit(field.key, [&](LayoutJson& layout) { return field.write(layout, text); }, false);
    };
    Typed typed{field.label, field.hint, [layout = mHost.layout, read = field.read] { return read(layout()); }, {}, {}};
    typed.enter = [write, blank = field.blank](const std::string& text) { write(Blank(text) ? blank : text); };
    typed.follow = [write, blank = field.blank](const std::string& text) {
        if (!Blank(text) || blank.empty())
        {
            write(text);
        }
    };
    const auto tooltip = field.tooltip;
    Line(field.label, TypedBox(std::move(typed), nullptr, tooltip));
}

Ptr LayoutForm::NumberBox(const NumberField& field, std::weak_ptr<el::basic_input_box>* made) const
{
    Typed typed{field.label,
                field.hint,
                [layout = mHost.layout, read = field.read] {
                    const auto v = read(layout());
                    return v ? NumberText(*v) : std::string();
                },
                {},
                {}};
    typed.enter = [edit = mHost.edit, field](const std::string& text) {
        const auto v = ParseNumber(text);

        // Empty is "the default" where the field has one; anything else unreadable is dropped.
        if (v || Blank(text))
        {
            edit(field.key, [&](LayoutJson& layout) { return field.write(layout, v); }, field.structural);
        }
    };
    return TypedBox(std::move(typed), made, field.tooltip);
}

void LayoutForm::Number(NumberField field)
{
    Line(field.label, NumberBox(field));
}

void LayoutForm::Numbers(NumberField first, NumberField second)
{
    const auto font = Font(Weight::Regular).size(kTextSize);
    const float label =
        std::clamp(std::max(MeasureTextWidth(first.label, font), MeasureTextWidth(second.label, font)) + 8.0f, 18.0f,
                   mWidth * 0.26f);
    Add(Row({FixedWidth(label, Label(first.label)), Stretch(Middle(NumberBox(first))), HGap(10),
             FixedWidth(label, Label(second.label)), Stretch(Middle(NumberBox(second)))}),
        RowHeight());
}

void LayoutForm::Percent(NumberField field, double lo, double hi)
{
    std::weak_ptr<el::basic_input_box> box;
    auto number = NumberBox(field, &box);
    auto slider = std::make_shared<RowSlider>(mTheme, field.label, [layout = mHost.layout, read = field.read, lo, hi] {
        return (read(layout()).value_or(lo) - lo) / std::max(1.0e-9, hi - lo);
    });
    slider->onChange = [host = mHost, field, box, lo, hi](double position) {
        const double value = std::round(lo + position * (hi - lo));
        host.edit(field.key, [&](LayoutJson& layout) { return field.write(layout, value); }, false);

        if (const auto b = box.lock())
        {
            b->set_text(NumberText(field.read(host.layout()).value_or(value)));
        }
    };
    slider->onDrag = [hold = mHost.hold, key = field.key](bool dragging) { hold(dragging ? key : std::string()); };
    Add(Row({FixedWidth(kLabelWidth, Label(field.label)), Stretch(Middle(slider)), HGap(6),
             FixedWidth(54, Middle(number)), HGap(4), FixedWidth(12, Label("%"))}),
        RowHeight());
}

void LayoutForm::Choice(const std::string& label, const Options& options, const std::string& current, WriteText write,
                        const std::string& tooltip)
{
    std::string shown = current;

    for (const auto& [value, name] : options)
    {
        if (value == current)
        {
            shown = name;
        }
    }

    auto field = std::make_shared<SelectField>(mTheme, mIcons, shown, false, false);
    field->AccessName(label);
    field->Tooltip(tooltip);
    field->onClick = [host = mHost, options, current, write, weak = std::weak_ptr<SelectField>(field)] {
        const auto self = weak.lock();

        if (!self)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& [value, name] : options)
        {
            MenuItem item;
            item.label = name;
            item.selected = value == current;
            item.onChoose = [host, write, value] {
                host.edit({}, [&](LayoutJson& layout) { return write(layout, value); }, true);
            };
            items.push_back(std::move(item));
        }

        host.dropdown(self->Bounds(), std::move(items), std::max(180.0f, self->Bounds().width()));
    };
    Line(label, field);
}

void LayoutForm::Toggle(const std::string& label, bool on, std::function<bool(LayoutJson&, bool)> write,
                        const std::string& tooltip, const std::string& beside)
{
    auto sw = std::make_shared<MiniSwitch>(mTheme, on);
    sw->AccessName(label);
    sw->Tooltip(tooltip);
    sw->onClick = [edit = mHost.edit, on, write] {
        edit({}, [&](LayoutJson& layout) { return write(layout, !on); }, true);
    };

    if (beside.empty())
    {
        Line(label, Row({Middle(sw), Stretch()}));
        return;
    }

    auto what = std::make_shared<Text>(mTheme, beside, 12.0f);
    what->Colour(mTheme.ModalText());
    Line(label, Row({Middle(sw), HGap(8), Stretch(Middle(what))}));
}

void LayoutForm::Colour(const std::string& label, const std::string& key, ReadText read, WriteText write,
                        const std::string& reset, const std::string& resetTooltip)
{
    const auto shown = [layout = mHost.layout, read] { return read(layout()); };
    std::weak_ptr<el::basic_input_box> box;
    const bool structural = !reset.empty();
    Typed typed{label, reset.empty() ? std::string("#rrggbb") : reset, shown, {}, {}};
    typed.enter = [edit = mHost.edit, key, write, structural](const std::string& text) {
        // A colour written another way (an rgba() from an older layout) is kept as it was typed.
        const auto hex = layout_edit::ParseHexColour(text);

        if (hex || LayoutInk(text) || (structural && Blank(text)))
        {
            edit(
                key, [&](LayoutJson& layout) { return write(layout, hex           ? *hex
                                                                    : Blank(text) ? std::string()
                                                                                  : text); },
                structural);
        }
    };
    auto hexBox = TypedBox(std::move(typed), &box);

    auto swatch = std::make_shared<ColourSwatch>(mTheme, shown);
    swatch->AccessName(Tr("layouts.swatches", {{"label", label}}));
    swatch->Tooltip(Tr("layouts.pickAColour"));
    swatch->onClick = [colours = mHost.colours, label, key, read, box, weak = std::weak_ptr<ColourSwatch>(swatch),
                       write] {
        if (const auto self = weak.lock())
        {
            // The hex follows the picker as the layout does.
            colours(self->Bounds(), label, key, read, [write, read, box](LayoutJson& layout, const std::string& hex) {
                const bool changed = write(layout, hex);

                if (const auto b = box.lock())
                {
                    b->set_text(read(layout));
                }

                return changed;
            });
        }
    };

    std::vector<Ptr> row{FixedWidth(26, Middle(swatch)), HGap(6), Stretch(Middle(hexBox))};

    if (!reset.empty() && !shown().empty())
    {
        auto back = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        back->Size(MeasureTextWidth(reset, Font(Weight::Medium).size(11.0f)) + 14.0f, 26.0f).Label(reset, 11.0f);
        back->Tooltip(resetTooltip);
        back->onClick = [edit = mHost.edit, write] {
            edit({}, [&](LayoutJson& layout) { return write(layout, {}); }, true);
        };
        row.push_back(HGap(6));
        row.push_back(Middle(back));
    }

    Line(label, Row(row));
}

void LayoutForm::FontRow(const std::string& label, const std::string& key, ReadText read, WriteText write,
                         const std::string& hint, const std::string& tooltip)
{
    const auto shown = [layout = mHost.layout, read] {
        const auto family = read(layout());

        for (const auto& [value, name] : Typefaces())
        {
            if (value == family)
            {
                return name;
            }
        }

        return family;
    };
    Typed typed{label, hint, shown, {}, {}};
    typed.enter = [edit = mHost.edit, key, write](const std::string& text) {
        std::string family = Blank(text) ? std::string() : text;

        for (const auto& [value, name] : Typefaces())
        {
            if (SameWord(name, text))
            {
                family = value;
            }
        }

        edit(key, [&](LayoutJson& layout) { return write(layout, family); }, false);
    };
    auto pick = std::make_shared<IconButton>(mTheme, mIcons, "ui-caret", IconButton::Look::Boxed);
    pick->Size(26, 26).IconSize(11);
    pick->AccessName(label);
    pick->onClick = [host = mHost, read, write, hint, weak = std::weak_ptr<IconButton>(pick)] {
        const auto self = weak.lock();

        if (!self)
        {
            return;
        }

        const auto now = read(host.layout());
        std::vector<MenuItem> items;
        const auto add = [&](const std::string& value, const std::string& name) {
            MenuItem item;
            item.label = name;
            item.selected = value == now;
            item.onChoose = [host, write, value] {
                host.edit({}, [&](LayoutJson& layout) { return write(layout, value); }, true);
            };
            items.push_back(std::move(item));
        };
        add({}, hint);

        for (const auto& [value, name] : Typefaces())
        {
            add(value, name);
        }

        host.dropdown(self->Bounds(), std::move(items), 180.0f);
    };
    Line(label, Row({Stretch(Middle(TypedBox(std::move(typed), nullptr, tooltip))), HGap(4), Middle(pick)}));
}

void LayoutForm::Image(const std::string& label, const std::string& purpose, const std::string& imageId,
                       WriteText write, bool allowClear)
{
    if (mOpen)
    {
        const auto pick = [edit = mHost.edit, write](const std::string& picked) {
            edit({}, [&](LayoutJson& layout) { return write(layout, picked); }, true);
        };
        Add(mHost.imageRow(label, purpose, imageId, pick, allowClear), RowHeight());
    }
}

void LayoutForm::Action(const std::string& label, std::function<void()> run, bool danger, const std::string& tooltip)
{
    auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    b->Size(mWidth, 28).Label(label, 11.5f);
    b->Tooltip(tooltip);

    if (danger)
    {
        b->Ink(mTheme.Error());
    }

    b->onClick = std::move(run);
    Gap(4);
    Add(Middle(b), 28);
    Gap(2);
}

void LayoutForm::AlignBar(std::function<void(layout_edit::AlignEdge)> align)
{
    using layout_edit::AlignEdge;

    if (!Group(Tr("layouts.alignToCanvas")))
    {
        return;
    }

    struct Way
    {
        const char* icon;
        const char* name;
        AlignEdge edge;
    };

    const Way ways[] = {
        {"ui-align-left", Tr("layouts.alignLeft"), AlignEdge::Left},
        {"ui-align-centre", Tr("layouts.alignCentreHorizontally"), AlignEdge::Center},
        {"ui-align-right", Tr("layouts.alignRight"), AlignEdge::Right},
        {"ui-align-top", Tr("layouts.alignTop"), AlignEdge::Top},
        {"ui-align-middle", Tr("layouts.alignMiddleVertically"), AlignEdge::Middle},
        {"ui-align-bottom", Tr("layouts.alignBottom"), AlignEdge::Bottom},
    };
    std::vector<Ptr> buttons;
    const float each = std::floor((mWidth - 5.0f * 6.0f) / 6.0f);

    for (const auto& way : ways)
    {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, way.icon, IconButton::Look::Boxed);
        b->Size(each, 28.0f).IconSize(16);
        b->AccessName(way.name);
        b->Tooltip(way.name);
        b->onClick = [align, edge = way.edge] { align(edge); };

        if (!buttons.empty())
        {
            buttons.push_back(HGap(6));
        }

        buttons.push_back(Middle(b));
    }

    buttons.push_back(Stretch());
    Add(Row(buttons), RowHeight());
}
} // namespace nanoq::ui
