#pragma once

// The rows the layout designer's properties are made of: a titled group that folds, a text field,
// a number (alone, or beside a slider), a choice, a switch, a colour, a picture and a button. Each
// reads its value from the layout's JSON and writes it back through the designer's one way to edit
// it, so a field is a name, a reader and a writer and nothing else.
//
// A number or a colour is typed, then takes effect on Enter or on leaving the field. Until then it
// is the designer's typing (LayoutFormHost::typing), which saving, copying, exporting, selecting
// something else and closing all finish first, so nothing typed is lost.

#include "ui/effects/LayoutEditor.h"
#include "ui/shell/Shell.h"

#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <utility>
#include <vector>

namespace nanoq::ui
{
/// What a field's reader is given and what it answers: the layout, and the value it now has.
using LayoutJson = nlohmann::json;
using ReadNumber = std::function<std::optional<double>(const LayoutJson&)>;
using ReadText = std::function<std::string(const LayoutJson&)>;
/// Changes the layout and says whether it did. No number is "the default", where there is one.
using WriteNumber = std::function<bool(LayoutJson&, std::optional<double>)>;
using WriteText = std::function<bool(LayoutJson&, const std::string&)>;

/// What the rows need of the designer, which stays the shell's.
struct LayoutFormHost
{
    std::function<const LayoutJson&()> layout;
    std::function<void(const std::string& key, const std::function<bool(LayoutJson&)>& edit, bool structural)> edit;
    std::function<void(LayoutTyping)> typing;
    /// Everything done to `key` until the call with "" is one undo step (a slider's drag).
    std::function<void(const std::string& key)> hold;
    std::function<void(el::rect anchor, std::vector<MenuItem> items, float width)> dropdown;
    std::function<void(el::rect anchor, const std::string& label, const std::string& key, ReadText read,
                       WriteText write)>
        colours;
    std::function<Ptr(const std::string& label, const std::string& purpose, const std::string& imageId,
                      std::function<void(const std::string&)> pick, bool allowClear)>
        imageRow;
    std::function<bool(const std::string& title)> folded;
    std::function<void(const std::string& title)> fold;
};

/// A slider of a panel's row, 0 to 1, with nothing beside it: the row has its name and number.
class RowSlider final : public el::element, public Drawn, public Focusable
{
  public:
    RowSlider(const Theme& theme, std::string name, std::function<double()> read);

    std::function<void(double position)> onChange;
    /// A drag began (true) or ended.
    std::function<void(bool dragging)> onDrag;
    /// Where the track has colours of its own (the colour picker's): the colour at a position.
    std::function<el::color(double position)> track;

    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;
    void drag(const el::context& ctx, el::mouse_button btn) override;
    bool key(const el::context& ctx, el::key_info k) override;
    [[nodiscard]] AccessInfo Describe() const override;
    bool SetPosition(double position) override;

    bool wants_control() const override
    {
        return true;
    }

    bool wants_focus() const override
    {
        return FocusWanted(true);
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

  private:
    void MoveTo(const el::context& ctx, float x);

    const Theme& mTheme;
    std::function<double()> mRead;
    bool mDragging = false;
};

/// A square of a colour, or a stroke through an empty one. `marked`: it is the one in use, among
/// several.
class ColourSwatch final : public Pressable
{
  public:
    ColourSwatch(const Theme& theme, std::function<std::string()> colour, std::function<bool()> marked = {});

    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;

  private:
    const Theme& mTheme;
    std::function<std::string()> mColour;
    std::function<bool()> mMarked;
};

class LayoutForm
{
  public:
    LayoutForm(const Theme& theme, Icons& icons, LayoutFormHost host, float width);

    /// Starts a group under `title`, which a press folds. What is added next is left out while it
    /// is folded; false says so.
    bool Group(const std::string& title);
    /// Ends the last group: what follows is always there.
    void EndGroup();
    void Note(const std::string& text, bool warning = false);
    void Gap(float height);
    /// A row of the panel's own making.
    void Add(Ptr row, float height);
    /// `label`, and `control` in the rest of the row.
    void Line(const std::string& label, Ptr control);
    /// A label and what it says, which cannot be changed.
    void Fact(const std::string& label, const std::string& value);

    struct TextField
    {
        std::string label, key;
        ReadText read;
        WriteText write;
        std::string hint, tooltip;
        /// What the field has once it is left empty, where it cannot be.
        std::string blank;
    };

    void TextRow(TextField field);

    struct NumberField
    {
        std::string label, key;
        ReadNumber read;
        WriteNumber write;
        std::string hint, tooltip;
        /// Where the panel's rows depend on the number, so it is built again.
        bool structural = false;
    };

    void Number(NumberField field);
    /// Two numbers in one row (X and Y, width and height).
    void Numbers(NumberField first, NumberField second);
    /// A slider from `lo` to `hi` with the number beside it, in per cent of what is stored.
    void Percent(NumberField field, double lo, double hi);

    using Options = std::vector<std::pair<std::string, std::string>>; // value, name
    void Choice(const std::string& label, const Options& options, const std::string& current, WriteText write,
                const std::string& tooltip = {});
    /// `beside`: what the switch does, written next to it.
    void Toggle(const std::string& label, bool on, std::function<bool(LayoutJson&, bool)> write,
                const std::string& tooltip = {}, const std::string& beside = {});
    /// A colour: its swatch, its hex, and where it can be handed back (`reset`) a button to.
    void Colour(const std::string& label, const std::string& key, ReadText read, WriteText write,
                const std::string& reset = {}, const std::string& resetTooltip = {});
    /// A typeface: the common ones from a list, or any typed.
    void FontRow(const std::string& label, const std::string& key, ReadText read, WriteText write,
                 const std::string& hint, const std::string& tooltip = {});
    /// A picture, chosen in the image picker; `write` is given "" when it is cleared.
    void Image(const std::string& label, const std::string& purpose, const std::string& imageId, WriteText write,
               bool allowClear = true);
    void Action(const std::string& label, std::function<void()> run, bool danger = false,
                const std::string& tooltip = {});
    /// The six ways to line an element up with the layout.
    void AlignBar(std::function<void(guitarfx::uiclient::layout_edit::AlignEdge)> align);

    struct Typed
    {
        std::string label, hint;
        std::function<std::string()> shown;
        /// What was typed, on Enter or on leaving the field.
        std::function<void(const std::string&)> enter;
        /// Every change as it is typed, where the layout follows at once.
        std::function<void(const std::string&)> follow;
    };

    /// A text box that takes effect as `typed` says; `made` is given the box.
    [[nodiscard]] Ptr TypedBox(Typed typed, std::weak_ptr<el::basic_input_box>* made = nullptr,
                               const std::string& tooltip = {}) const;

    [[nodiscard]] float Width() const
    {
        return mWidth;
    }

    [[nodiscard]] const LayoutFormHost& Host() const
    {
        return mHost;
    }

    [[nodiscard]] std::vector<Ptr> TakeRows()
    {
        return std::move(mRows);
    }

  private:
    [[nodiscard]] Ptr Label(const std::string& label) const;
    [[nodiscard]] Ptr Boxed(Ptr field) const;
    [[nodiscard]] Ptr NumberBox(const NumberField& field, std::weak_ptr<el::basic_input_box>* made = nullptr) const;

    const Theme& mTheme;
    Icons& mIcons;
    LayoutFormHost mHost;
    float mWidth;
    std::vector<Ptr> mRows;
    bool mOpen = true;
};

// ── Where a field's value is ────────────────────────────────────────────────────────────

/// An object of the layout: an element (none: the layout itself), or one inside it ("style", then
/// "knobImage").
struct LayoutFieldOwner
{
    guitarfx::uiclient::layout_edit::Ref ref;
    std::vector<std::string> path;

    /// It as it is, or an empty object where there is none.
    [[nodiscard]] const LayoutJson& In(const LayoutJson& layout) const;
    /// It to be changed, made on the way there; null when the element has gone.
    [[nodiscard]] LayoutJson* Edit(LayoutJson& layout) const;
    [[nodiscard]] LayoutFieldOwner Inner(const std::string& name) const;
    /// What tells a field here from the same one elsewhere, for undo.
    [[nodiscard]] std::string Key(const std::string& field) const;
};

struct LayoutNumberRange
{
    double lo = 0.0, hi = 0.0;
    /// What it is when the layout does not say. None: it is optional, and an empty field takes it away.
    std::optional<double> fallback;
    double per = 1.0; // a stored 1 is shown as this: 100 for a percentage
    bool whole = true;
};

/// A number at `field` of `owner`, held to `range`.
[[nodiscard]] LayoutForm::NumberField NumberFieldOf(const std::string& label, const LayoutFieldOwner& owner,
                                                    const std::string& field, const LayoutNumberRange& range,
                                                    const std::string& hint = {}, const std::string& tooltip = {});
[[nodiscard]] ReadText TextOf(const LayoutFieldOwner& owner, const std::string& field,
                              const std::string& fallback = {});
/// Sets the text at `field`, or takes it away when it is empty or `unset`, what it is without one.
[[nodiscard]] WriteText SetTextOf(const LayoutFieldOwner& owner, const std::string& field,
                                  const std::string& unset = {});
/// Sets the text at `field` whatever it is: for a choice older readers expect to find.
[[nodiscard]] WriteText PutTextOf(const LayoutFieldOwner& owner, const std::string& field);
/// Sets the switch at `field`, which is left out of the layout when it is `unset`.
[[nodiscard]] std::function<bool(LayoutJson&, bool)> SetFlagOf(const LayoutFieldOwner& owner, const std::string& field,
                                                               bool unset);
/// Sets the switch at `field`, on or off.
[[nodiscard]] std::function<bool(LayoutJson&, bool)> PutFlagOf(const LayoutFieldOwner& owner, const std::string& field);

// ── Reading a layout's JSON ─────────────────────────────────────────────────────────────

[[nodiscard]] std::string JsonText(const LayoutJson& object, const std::string& key, const std::string& fallback = {});
[[nodiscard]] double JsonNumber(const LayoutJson& object, const std::string& key, double fallback);
[[nodiscard]] std::optional<double> JsonOptional(const LayoutJson& object, const std::string& key);
[[nodiscard]] bool JsonFlag(const LayoutJson& object, const std::string& key, bool fallback);
/// The object at `key`, or an empty one.
[[nodiscard]] const LayoutJson& JsonObject(const LayoutJson& object, const std::string& key);
[[nodiscard]] std::string NumberText(double value);
/// A layout's colour as the canvas draws it, or nothing for one that cannot be read.
[[nodiscard]] std::optional<el::color> LayoutInk(const std::string& colour);
} // namespace nanoq::ui
