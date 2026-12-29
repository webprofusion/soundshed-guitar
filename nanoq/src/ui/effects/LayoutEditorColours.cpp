// The layout designer's colour picker (LayoutEditorForm.h's colour rows open it): hue, saturation
// and lightness over a row of ready-made colours, as the web UI's layoutDesigner/colourField.ts.
// The layout follows as it is used, and everything until it closes is one undo step.

#include "ui/effects/LayoutEditorForm.h"

#include "ui/UiText.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Hsl;

namespace
{
constexpr float kPickerWidth = 250.0f;
constexpr float kSliderRow = 30.0f;

/// The ready-made colours, the same in every UI (colourField.ts READY_MADE_COLOURS).
constexpr const char* kReadyMade[] = {"#ffffff", "#d8d8d8", "#8a8a8a", "#3a3a3a", "#000000", "#1a1a2e", "#2b3a55",
                                      "#c0392b", "#e67e22", "#f1c40f", "#27ae60", "#16a085", "#2980b9", "#8e44ad"};
constexpr std::size_t kPerRow = 7;
} // namespace

void Shell::OpenLayoutColours(el::rect anchor, const std::string& label, const std::string& key,
                              const std::function<std::string(const nlohmann::json&)>& read,
                              const std::function<bool(nlohmann::json&, const std::string&)>& write)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();

    // The picker's own, so that a grey keeps the hue it was given. With no colour set it starts
    // on one that shows whichever slider is moved, which black would not.
    const auto colour = std::make_shared<Hsl>(Hsl{0.0, 1.0, 0.5});
    const auto now = [this, read] { return mLayoutEditor ? read(mLayoutEditor->draft) : std::string(); };
    const auto take = [colour](const std::string& text) {
        if (const auto parsed = ParseLayoutColour(text))
        {
            char hex[8];
            std::snprintf(hex, sizeof(hex), "#%02x%02x%02x", parsed->r, parsed->g, parsed->b);
            *colour = layout_edit::HexToHsl(hex);
        }
    };
    take(now());
    const auto set = [this, key, write](const std::string& hex) {
        EditLayoutDraft(key, [&](nlohmann::json& d) { return write(d, hex); });
        mSession.View().refresh();
    };

    struct Part
    {
        const char* name;
        double Hsl::* value;
        double most;
    };

    static const Part kParts[] = {{"layouts.hue", &Hsl::hue, 360.0},
                                  {"layouts.saturation", &Hsl::saturation, 1.0},
                                  {"layouts.lightness", &Hsl::lightness, 1.0}};

    auto title = std::make_shared<Text>(mTheme, label, 12.0f, Weight::SemiBold);
    title->Colour(mTheme.ModalText()).AccessHeading(2);
    std::vector<Ptr> rows{FixedHeight(20, Middle(title)), VGap(4)};
    float height = 24.0f;

    for (const auto& part : kParts)
    {
        const auto value = part.value;
        const double most = part.most;
        auto slider = std::make_shared<RowSlider>(mTheme, Tr(part.name),
                                                  [colour, value, most] { return (*colour).*value / most; });
        // Each track is what the slider would make of the colour as it is.
        slider->track = [colour, value, most](double position) {
            auto shown = *colour;

            if (value == &Hsl::hue)
            {
                shown = {0.0, 1.0, 0.5};
            }

            shown.*value = position * most;
            return LayoutInk(layout_edit::HslToHex(shown)).value_or(el::rgba(0, 0, 0, 255));
        };
        slider->onChange = [colour, value, most, set](double position) {
            (*colour).*value = position * most;
            set(layout_edit::HslToHex(*colour));
        };
        auto name = std::make_shared<Text>(mTheme, Tr(part.name), 11.0f);
        name->Colour(mTheme.ModalTextSecondary());
        rows.push_back(FixedHeight(kSliderRow, Row({FixedWidth(66, Middle(name)), Stretch(Middle(slider))})));
        height += kSliderRow;
    }

    auto ready = std::make_shared<Text>(mTheme, Tr("layouts.readyMadeColours"), 11.0f);
    ready->Colour(mTheme.ModalTextSecondary());
    rows.push_back(FixedHeight(22, Middle(ready)));
    height += 22.0f;
    std::vector<Ptr> across;

    for (std::size_t i = 0; i < std::size(kReadyMade); ++i)
    {
        const std::string hex = kReadyMade[i];
        auto swatch =
            std::make_shared<ColourSwatch>(mTheme, [hex] { return hex; }, [now, hex] { return now() == hex; });
        swatch->AccessName(hex);
        swatch->onClick = [take, set, hex] {
            take(hex);
            set(hex);
        };
        across.push_back(Middle(swatch));
        across.push_back(Stretch());

        if ((i + 1) % kPerRow == 0)
        {
            across.pop_back();
            rows.push_back(FixedHeight(30, Row(across)));
            across.clear();
            height += 30.0f;
        }
    }

    auto panel =
        Over(Pad(14, 12, 14, 12, Col(rows)), el::share(Surface(mTheme.ModalBg(), mTheme.BorderStrong(), 8.0f)));
    ShowPopover(panel, anchor, kPickerWidth, height + 24.0f, false);
    st->history.Hold(key);
    mOnOverlayClosed = [this] {
        if (mLayoutEditor)
        {
            // The row's button to hand the colour back comes and goes with there being one.
            mLayoutEditor->history.Release();
            mLayoutEditor->panelDirty = true;
        }
    };
}
} // namespace nanoq::ui
