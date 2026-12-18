#pragma once

// A text field of several lines, as the web UI's <textarea>: Enter starts a new line. Elements'
// basic_text_box has no placeholder and no length cap, and its input box, which has a
// placeholder, is one line; this adds both. The placeholder is drawn in Elements' muted text
// colour (the theme's inactive_font_color, as the input box draws its own) while the box is empty.

#include "ui/widgets/Theme.h"

#include <elements.hpp>

#include <algorithm>
#include <cstddef>
#include <string>
#include <string_view>
#include <utility>

namespace nanoq::ui
{
class TextArea : public el::basic_text_box
{
  public:
    /// `maxLength` caps the text in characters, as the web's maxlength; 0 is no cap.
    TextArea(std::string_view text, el::font_descr font, std::string placeholder, std::size_t maxLength = 0)
        : el::basic_text_box{text, font}, mPlaceholder(std::move(placeholder)), mMaxLength(maxLength)
    {
    }

    [[nodiscard]] std::size_t MaxLength() const
    {
        return mMaxLength;
    }

    void draw(const el::context& ctx) override
    {
        if (get_text().empty() && composition().text.empty() && !mPlaceholder.empty())
        {
            auto& cnv = ctx.canvas;
            auto state = cnv.new_state();
            const auto m = get_font().metrics();
            cnv.add_rect(ctx.bounds);
            cnv.clip();
            cnv.text_align(cycfi::artist::canvas::left | cycfi::artist::canvas::baseline);
            cnv.font(get_font());
            cnv.fill_style(el::get_theme().inactive_font_color);
            cnv.fill_text(mPlaceholder, {ctx.bounds.left, ctx.bounds.top + m.ascent});
        }

        el::basic_text_box::draw(ctx);
    }

    bool text(const el::context& ctx, el::text_info info) override
    {
        // Typing stops at the cap, unless it replaces a selection.
        if (Full())
        {
            return true;
        }

        return el::basic_text_box::text(ctx, info);
    }

    bool key(const el::context& ctx, el::key_info k) override
    {
        // Enter adds a line break, which counts as a character.
        if ((k.key == el::key_code::enter || k.key == el::key_code::kp_enter) &&
            (k.action == el::key_action::press || k.action == el::key_action::repeat) && Full())
        {
            return true;
        }

        return el::basic_text_box::key(ctx, k);
    }

  protected:
    void paste(el::view& v, int start, int end) override
    {
        if (mMaxLength == 0 || start == -1)
        {
            el::basic_text_box::paste(v, start, end);
            return;
        }

        // As much of the clipboard as leaves the text within the cap.
        const auto from = static_cast<std::size_t>(std::min(start, end));
        const auto to = static_cast<std::size_t>(std::max(start, end));
        auto clip = cycfi::to_utf32(el::get_plain_text(el::get_clipboard({"text/plain"})));
        const auto kept = get_text().size() - (to - from);
        const auto room = kept < mMaxLength ? mMaxLength - kept : 0;

        if (clip.size() > room)
        {
            clip.resize(room);
        }

        const auto at = static_cast<int>(from + replace(from, to - from, cycfi::to_utf8(clip)));
        select_start(at);
        select_end(at);
    }

  private:
    [[nodiscard]] bool Full() const
    {
        return mMaxLength > 0 && editable() && select_start() == select_end() && get_text().size() >= mMaxLength;
    }

    std::string mPlaceholder;
    std::size_t mMaxLength;
};
} // namespace nanoq::ui
