#pragma once

// The rows of a preset list and of the folders beside it, as the web UI's (presets/presetRows.ts,
// presets/folderTree.ts): one line a preset, with its folder, tags, heart and "..."; one a folder,
// with how many it lists and its own "...".

#include "ui/widgets/Graphics.h"
#include "ui/widgets/Pressable.h"

#include <functional>
#include <string>
#include <vector>

namespace nanoq::ui
{
/// One preset (.preset-item). A press anywhere but the heart and "..." loads it; the one playing has
/// a bar in the accent down its left edge, and the one loading is dimmed with a spinner.
class PresetRow final : public Pressable
{
  public:
    struct Content
    {
        std::string name, folder, description;
        std::vector<std::string> tags;
        bool favourite = false, active = false, loading = false;
        bool striped = false; // every other row, so the eye keeps to its line
    };

    PresetRow(const Theme& theme, Icons& icons, Content content);

    static float Height();

    std::function<void()> onFavourite;
    /// "..." pressed: its menu hangs from `anchor`. A right click or a hold asks for it at a point (onMenu).
    std::function<void(el::rect anchor)> onMore;

    [[nodiscard]] AccessInfo Describe() const override;
    /// F favourites it, as the heart does.
    bool key(const el::context& ctx, el::key_info k) override;
    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;

    /// Loading, the spinner's turn for now: true when it moved and the row wants drawing.
    bool Tick();

  private:
    void DrawRow(el::canvas& cnv, const el::rect& b) const;
    [[nodiscard]] static el::rect MoreRect(const el::rect& b);
    [[nodiscard]] static el::rect HeartRect(const el::rect& b);

    const Theme& mTheme;
    Icons& mIcons;
    Content mC;
    double mTurn = 0.0;
};

/// One folder (.preset-folder-item): its name, how many presets it lists, and for a folder of the
/// player's the "..." for what can be done to it, which shows on the row under the pointer or chosen.
class PresetFolderRow final : public Pressable
{
  public:
    PresetFolderRow(const Theme& theme, std::string name, std::string count, bool active)
        : mTheme(theme), mName(std::move(name)), mCount(std::move(count)), mActive(active)
    {
    }

    static float Height();

    std::function<void(el::rect anchor)> onMore;

    [[nodiscard]] AccessInfo Describe() const override;
    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;

  private:
    [[nodiscard]] static el::rect MoreRect(const el::rect& b);

    const Theme& mTheme;
    std::string mName, mCount;
    bool mActive;
};

/// Five stars to press, for a preset's details: the one pressed is the rating, and pressing the
/// rating it has clears it. 0 to 5 on the keyboard do the same.
class StarRating final : public Pressable
{
  public:
    StarRating(const Theme& theme, int rating);

    std::function<void(int rating)> onRate;

    [[nodiscard]] AccessInfo Describe() const override;
    bool key(const el::context& ctx, el::key_info k) override;
    el::view_limits limits(const el::basic_context& ctx) const override;
    void draw(const el::context& ctx) override;
    bool click(const el::context& ctx, el::mouse_button btn) override;

  private:
    void Rate(int rating);

    const Theme& mTheme;
    int mRating;
};
} // namespace nanoq::ui
