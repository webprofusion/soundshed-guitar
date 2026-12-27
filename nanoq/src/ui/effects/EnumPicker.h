#pragma once

// The enum picker (EnumPicker.cpp): the trigger an effect page shows in place of a knob for an enum
// with too many choices to turn through, and the pictures its choices are drawn with. The flyout
// itself is Shell::OpenEnumPicker.

#include "ui/widgets/Graphics.h"
#include "ui/widgets/Pressable.h"
#include "ui/widgets/Theme.h"

#include "uiclient/ClientState.h"

#include <string>
#include <vector>

namespace nanoq::ui
{
/// A choice's picture by its labelInfo icon name (images/icons/ui/ui-<name>.svg), fitted into `r`: the
/// pickups' covers and poles; a dashed outline for a name with no picture.
void DrawPickerIcon(artist::canvas& cnv, Icons& icons, el::rect r, const std::string& name, el::color colour);

/// The current choice (.enum-picker-trigger): its picture, its name over its kind, and a caret.
class EnumPickerTrigger final : public Pressable
{
  public:
    EnumPickerTrigger(const Theme& theme, Icons& icons, guitarfx::uiclient::EffectParamInfo info);

    static constexpr float kCompactHeight = 24.0f;
    /// How wide a compact one is for its longest label, so it does not move as the choice changes.
    [[nodiscard]] static float CompactWidthFor(const std::vector<std::string>& labels);

    /// One line high, for a row of a dialog: the picture and the name, `width` across.
    EnumPickerTrigger& Compact(float width)
    {
        mCompactWidth = width;
        return *this;
    }

    /// The label index chosen, or -1.
    void Set(int index)
    {
        mIndex = index;
    }

    [[nodiscard]] AccessInfo Describe() const override;
    el::view_limits limits(const el::basic_context&) const override;
    void draw(const el::context& ctx) override;

  private:
    [[nodiscard]] std::string Label() const;

    const Theme& mTheme;
    Icons& mIcons;
    guitarfx::uiclient::EffectParamInfo mInfo;
    int mIndex = -1;
    float mCompactWidth = 0.0f; // 0: the effect page's size
};
} // namespace nanoq::ui
