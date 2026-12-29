// The layout designer's library image picker (layoutDesigner/imagePicker.ts) and inline
// thumbnail picker row: browse factory and user images by category, refile user images between
// categories (by their list, or by dragging one onto a tab), clear a slot, or browse for a new file
// from disk.

#include "ui/effects/LayoutEditor.h"

#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
#include "ui/input/KeyRouter.h"
#include "ui/presets/PresetDrag.h"
#include "ui/shell/Shell.h"
#include "uiclient/EffectLayouts.h"

#include <algorithm>
#include <cctype>
#include <cstdio>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;

namespace
{
struct CategoryTab
{
    const char* id;
    const char* labelKey;
};

const auto& Categories()
{
    static const CategoryTab kCategories[] = {
        {"all", "common.all"},        {"knob", "common.knob"},     {"background", "layouts.background"},
        {"switch", "layouts.switch"}, {"general", "layouts.misc"},
    };
    return kCategories;
}

std::string CategoryLabel(const std::string& id)
{
    for (const auto& cat : Categories())
    {
        if (id == cat.id)
        {
            return Tr(cat.labelKey);
        }
    }

    return Tr("layouts.misc");
}

std::string LowerText(std::string s)
{
    std::transform(s.begin(), s.end(), s.begin(), [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return s;
}

/// Draws a library image whole inside a rounded box.
void DrawThumb(const el::context& ctx, const Theme& theme, LayoutImages& images, const std::string& imageId,
               el::rect box)
{
    auto& cnv = ctx.canvas;
    cnv.fill_style(theme.Input());
    cnv.fill_round_rect(box, 4.0f);

    if (const auto pix =
            imageId.empty() ? nullptr : images.Find(imageId, images.DevicePixels(cnv, std::max(1.0f, box.width()))))
    {
        auto state = cnv.new_state();
        cnv.begin_path();
        cnv.add_round_rect(box.inset(1.0f, 1.0f), 3.0f);
        cnv.clip();
        const auto size = pix->size();

        if (size.x > 0.0f && size.y > 0.0f)
        {
            const auto inner = box.inset(2.0f, 2.0f);
            const float scale = std::min(inner.width() / size.x, inner.height() / size.y);
            const float w = size.x * scale, h = size.y * scale;
            const float x = inner.left + (inner.width() - w) * 0.5f;
            const float y = inner.top + (inner.height() - h) * 0.5f;
            cnv.draw(*pix, el::rect{x, y, x + w, y + h});
        }
    }

    cnv.stroke_style(theme.Border());
    cnv.line_width(1.0f);
    cnv.stroke_round_rect(box.inset(0.5f, 0.5f), 4.0f);
}

class LayoutThumbBox final : public el::element
{
  public:
    LayoutThumbBox(const Theme& theme, LayoutImages& images, std::string imageId, float side)
        : mTheme(theme), mImages(images), mImageId(std::move(imageId)), mSide(side)
    {
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{mSide, mSide}, {mSide, mSide}};
    }

    void draw(const el::context& ctx) override
    {
        DrawThumb(ctx, mTheme, mImages, mImageId, ctx.bounds);
    }

  private:
    const Theme& mTheme;
    LayoutImages& mImages;
    std::string mImageId;
    float mSide;
};

/// One clickable image row inside the library picker.
class ImagePickerItem final : public Pressable
{
  public:
    ImagePickerItem(const Theme& theme, LayoutImages& images, const LayoutImageRef& ref, std::string categoryLabel,
                    bool selected)
        : mTheme(theme), mImages(images), mRef(ref), mCategoryLabel(std::move(categoryLabel)), mSelected(selected)
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ListItem; // the arrows move through the list
        info.selected = mSelected;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{180.0f, 52.0f}, {el::full_extent, 52.0f}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        if (mSelected)
        {
            cnv.fill_style(mTheme.Accent().opacity(0.16f));
            cnv.fill_round_rect(b, 6.0f);
            cnv.stroke_style(mTheme.Accent());
            cnv.line_width(1.5f);
            cnv.stroke_round_rect(b.inset(0.75f, 0.75f), 6.0f);
        }
        else if (mHover)
        {
            cnv.fill_style(mTheme.Panel());
            cnv.fill_round_rect(b, 6.0f);
        }

        const el::rect thumb{b.left + 6.0f, b.top + 6.0f, b.left + 46.0f, b.bottom - 6.0f};
        DrawThumb(ctx, mTheme, mImages, mRef.imageId, thumb);

        const float tx = thumb.right + 10.0f;
        const float tr = b.right - 8.0f;
        const auto title = mRef.fileName.empty() ? mRef.imageId : mRef.fileName;
        const auto font = Font(Weight::Medium).size(12.0f);
        FillText(cnv, Ellipsize(cnv, title, font, tr - tx), font, mTheme.Text(),
                 el::rect{tx, b.top + 7.0f, tr, b.top + 25.0f}, HAlign::Left);

        std::string facts = mCategoryLabel;

        if (mRef.width > 0 && mRef.height > 0)
        {
            char dims[32];
            std::snprintf(dims, sizeof(dims), " \xC2\xB7 %d\xC3\x97%d", mRef.width, mRef.height);
            facts += dims;
        }

        if (mRef.factory)
        {
            facts += Tr("common.factory3");
        }

        FillText(cnv, facts, Font(Weight::Regular).size(11.0f), mTheme.TextMuted(),
                 el::rect{tx, b.top + 27.0f, tr, b.bottom - 6.0f}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    LayoutImages& mImages;
    LayoutImageRef mRef;
    std::string mCategoryLabel;
    bool mSelected;
};

/// What an image is listed under, and by.
std::string ImageTitle(const LayoutImageRef& image)
{
    return image.fileName.empty() ? image.imageId : image.fileName;
}
} // namespace

/// The picker while it is open: what it is for, and the category on show.
struct LayoutImagePick
{
    std::string title, purpose, current;
    std::function<void(const std::string& imageId)> onPick;
    bool allowClear = true;
    std::string category; // "all", or one of Categories()
    std::weak_ptr<el::port_base> scroll;
    std::weak_ptr<el::element> start;                                    // the row the arrow keys start on
    std::vector<std::pair<std::string, std::shared_ptr<DropSpot>>> tabs; // where a drag can file an image

    void Pick(const std::string& imageId) const
    {
        if (onPick)
        {
            onPick(imageId);
        }
    }
};

Ptr Shell::LayoutImageThumb(const std::string& imageId, float side)
{
    return std::make_shared<LayoutThumbBox>(mTheme, *mLayoutImages, imageId, side);
}

void Shell::BrowseLayoutImageFor(const std::string& purpose, std::function<void(const std::string& imageId)> onPick)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    std::string layoutId = st->draft.value("layoutId", std::string());

    if (layoutId.empty())
    {
        layoutId = layout_edit::NewId("layout");
        st->draft["layoutId"] = layoutId;
    }

    const std::string pickerId = layout_edit::NewId("pick");
    st->pendingPickerId = pickerId;
    st->onImagePicked = std::move(onPick);
    mSession.Commands().BrowseLayoutImage(layoutId, purpose.empty() ? "general" : purpose, 0, {}, pickerId);
}

Ptr Shell::BuildLayoutImagePickerRow(const std::string& label, const std::string& purpose,
                                     const std::string& currentImageId,
                                     std::function<void(const std::string& imageId)> onPick, bool allowClear)
{
    std::string display = Tr("common.none");

    if (!currentImageId.empty())
    {
        if (const auto it = mState.layouts.images.find(currentImageId);
            it != mState.layouts.images.end() && !it->second.fileName.empty())
        {
            display = it->second.fileName;
        }
        else
        {
            display = currentImageId;
        }
    }

    auto pickBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    pickBtn->Size(110.0f, 26.0f).Label(display, 11.0f);
    pickBtn->AccessName(label + ": " + display);
    pickBtn->Tooltip(display);
    pickBtn->onClick = [this, label, purpose, currentImageId, onPick, allowClear] {
        OpenLayoutImagePicker(Tr("common.choose", {{"label", label}}), purpose, currentImageId, onPick, allowClear);
    };

    std::vector<Ptr> parts;

    if (!label.empty())
    {
        auto lbl = std::make_shared<Text>(mTheme, label, 11.0f);
        lbl->Colour(mTheme.ModalTextSecondary());
        parts.push_back(FixedWidth(92.0f, Middle(lbl)));
    }

    if (!currentImageId.empty() && mLayoutImages)
    {
        parts.push_back(Middle(LayoutImageThumb(currentImageId, 24.0f)));
        parts.push_back(HGap(4));
    }

    parts.push_back(Stretch(Middle(pickBtn)));

    if (allowClear && !currentImageId.empty())
    {
        auto clearBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Boxed);
        clearBtn->Size(24.0f, 26.0f).IconSize(11.0f);
        clearBtn->AccessName(Tr("common.clear2", {{"label", label}}));
        clearBtn->Tooltip(Tr("layouts.clearImage"));
        clearBtn->onClick = [onPick] {
            if (onPick)
            {
                onPick({});
            }
        };
        parts.push_back(HGap(4));
        parts.push_back(Middle(clearBtn));
    }

    return FixedHeight(30.0f, Row(std::move(parts)));
}

void Shell::OpenLayoutImagePicker(const std::string& title, const std::string& purpose,
                                  const std::string& currentImageId,
                                  std::function<void(const std::string& imageId)> onPick, bool allowClear)
{
    mSession.Client().RequestLayoutImages();
    auto pick = std::make_shared<LayoutImagePick>();
    pick->title = title;
    pick->purpose = purpose;
    pick->current = currentImageId;
    pick->onPick = std::move(onPick);
    pick->allowClear = allowClear;

    // It opens on the image's own category, else the one it is for, else, with nothing there, on all.
    const auto& images = mState.layouts.images;
    const auto categoryOf = [this](const LayoutImageRef& ref) {
        return layout_edit::InferImageCategory(ref, mState.layouts.rawLayouts);
    };

    if (const auto it = images.find(currentImageId); it != images.end())
    {
        pick->category = categoryOf(it->second);
    }
    else
    {
        const bool any = !purpose.empty() && std::any_of(images.begin(), images.end(), [&](const auto& entry) {
            return categoryOf(entry.second) == purpose;
        });
        pick->category = any ? purpose : "all";
    }

    ShowLayoutImagePicker(pick);
}

/// Files an image of the user's own under a category, shown at once.
void Shell::FileLayoutImage(const std::shared_ptr<LayoutImagePick>& pick, const std::string& imageId,
                            const std::string& category)
{
    mSession.Commands().SetLayoutImageCategory(imageId, category);

    if (const auto it = mState.layouts.images.find(imageId); it != mState.layouts.images.end())
    {
        it->second.category = category;
    }

    ShowLayoutImagePicker(pick);
}

Ptr Shell::LayoutImagePickerRow(const std::shared_ptr<LayoutImagePick>& pick, const LayoutImageRef& ref,
                                const std::string& category)
{
    auto item = std::make_shared<ImagePickerItem>(mTheme, *mLayoutImages, ref, CategoryLabel(category),
                                                  ref.imageId == pick->current);
    item->AccessName(ImageTitle(ref));

    if (pick->start.expired() || ref.imageId == pick->current)
    {
        pick->start = item;
    }

    item->onClick = [this, id = ref.imageId, pick] {
        CloseOverlay();
        pick->Pick(id);
    };

    if (ref.factory)
    {
        return FixedHeight(54.0f, item); // it keeps the category it ships under
    }

    item->Tooltip(Tr("layouts.dragOntoACategoryTo"));
    auto source = std::make_shared<DragSource>(item);
    source->onDrag = [this, pick, id = ref.imageId, category](el::point to, bool done) {
        std::string onto;

        for (const auto& [name, spot] : pick->tabs)
        {
            const bool over = name != "all" && spot->bounds.includes(to);
            spot->lit = over && !done;

            if (over)
            {
                onto = name;
            }
        }

        mSession.View().refresh();

        if (done && !onto.empty() && onto != category)
        {
            FileLayoutImage(pick, id, onto);
        }
    };

    auto file = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    file->Size(96.0f, 24.0f).Label(CategoryLabel(category), 11.0f).Caret(true);
    file->Tooltip(Tr("layouts.fileImageUnderCategory"));
    file->onClick = [this, pick, id = ref.imageId, category, weak = std::weak_ptr<IconButton>(file)] {
        const auto self = weak.lock();

        if (!self)
        {
            return;
        }

        std::vector<MenuItem> items;

        for (const auto& option : Categories())
        {
            if (std::string(option.id) != "all")
            {
                MenuItem choice;
                choice.label = Tr(option.labelKey);
                choice.selected = category == option.id;
                choice.onChoose = [this, pick, id, to = std::string(option.id)] { FileLayoutImage(pick, id, to); };
                items.push_back(std::move(choice));
            }
        }

        OpenDropdown(self->Bounds(), std::move(items), 140.0f);
    };
    return FixedHeight(54.0f, Row({Stretch(source), HGap(6), Middle(file)}));
}

void Shell::ShowLayoutImagePicker(const std::shared_ptr<LayoutImagePick>& pick)
{
    std::map<std::string, int> counts;
    std::vector<std::pair<const LayoutImageRef*, std::string>> own, factory; // with their categories

    for (const auto& [id, ref] : mState.layouts.images)
    {
        const auto category = layout_edit::InferImageCategory(ref, mState.layouts.rawLayouts);
        ++counts["all"];
        ++counts[category];

        if (pick->category == "all" || category == pick->category)
        {
            (ref.factory ? factory : own).emplace_back(&ref, category);
        }
    }

    const auto byName = [](const auto& a, const auto& b) {
        return LowerText(ImageTitle(*a.first)) < LowerText(ImageTitle(*b.first));
    };
    std::sort(own.begin(), own.end(), byName);
    std::sort(factory.begin(), factory.end(), byName);

    const float width = std::min(540.0f, ViewSize().x - 24.0f);
    std::vector<Ptr> tabs, tabs2;
    float used = 0.0f;
    pick->tabs.clear();
    pick->start.reset();

    for (const auto& tab : Categories())
    {
        const auto text = std::string(Tr(tab.labelKey)) + " (" + std::to_string(counts[tab.id]) + ")";
        const float w = std::max(58.0f, MeasureTextWidth(text, Font(Weight::Medium).size(11.0f)) + 16.0f);
        auto button = std::make_shared<IconButton>(
            mTheme, mIcons, "", pick->category == tab.id ? IconButton::Look::Primary : IconButton::Look::Boxed);
        button->Size(w, 26.0f).Label(text, 11.0f);
        button->onClick = [this, pick, id = std::string(tab.id)] {
            pick->category = id;
            pick->scroll.reset();
            ShowLayoutImagePicker(pick);
        };
        auto spot = std::make_shared<DropSpot>();
        pick->tabs.emplace_back(tab.id, spot);
        used += w + 4.0f;
        auto& row = used > width - 40.0f ? tabs2 : tabs; // a second row where a small window needs it
        row.push_back(Middle(std::make_shared<DropArea>(mTheme, spot, button)));
        row.push_back(HGap(4));
    }

    std::vector<Ptr> rows;

    if (pick->allowClear && !pick->current.empty())
    {
        auto none = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Boxed);
        none->Size(130.0f, 28.0f).IconSize(11.0f).Label(Tr("layouts.noImage"), 11.5f);
        none->onClick = [this, pick] {
            CloseOverlay();
            pick->Pick({});
        };
        rows.push_back(FixedHeight(32.0f, Row({Middle(none), Stretch()})));
        rows.push_back(VGap(4));
    }

    const auto addGroup = [&](const std::string& heading, const auto& group) {
        if (!group.empty() && !own.empty() && !factory.empty())
        {
            auto h = std::make_shared<Text>(mTheme, heading, 11.0f, Weight::SemiBold);
            h->Colour(mTheme.ModalTextSecondary()).Tracking(0.08f).AccessHeading(3);
            rows.push_back(FixedHeight(20.0f, Middle(h)));
            rows.push_back(VGap(2));
        }

        for (const auto& [ref, category] : group)
        {
            rows.push_back(LayoutImagePickerRow(pick, *ref, category));
            rows.push_back(VGap(2));
        }
    };
    addGroup(TrUpper("layouts.yourImages"), own);
    addGroup(TrUpper("common.factory"), factory);

    if (own.empty() && factory.empty())
    {
        const bool all = pick->category == "all";
        auto empty = std::make_shared<Paragraph>(
            mTheme,
            Tr("layouts.noImagesYet",
               {{"what", all ? std::string() : LowerText(CategoryLabel(pick->category)) + " "},
                {"filter", std::string(Tr(all ? "layouts.useBrowseToAddOne" : "layouts.dragOneOntoThisTab"))}}),
            width - 48.0f, 12.0f);
        empty->Colour(mTheme.ModalTextMuted());
        rows.push_back(VGap(12));
        rows.push_back(FixedHeight(empty->Height(), empty));
    }

    auto browse = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
    browse->Size(116.0f, 32.0f).Label(Tr("common.browse3"), 12.0f);
    browse->Tooltip(Tr("layouts.addAnImageFileTo"));
    browse->onClick = [this, pick] {
        // The file is filed under the tab that is open.
        const auto category = pick->category != "all" ? pick->category : pick->purpose;
        CloseOverlay();
        BrowseLayoutImageFor(category, pick->onPick);
    };

    std::vector<Ptr> body{FixedHeight(32.0f, Row(tabs))};

    if (!tabs2.empty())
    {
        body.push_back(FixedHeight(32.0f, Row(tabs2)));
    }

    body.push_back(VGap(8));
    body.push_back(Stretch(KeptVScroll(Pad(0, 0, 14, 0, Col(rows)), pick->scroll)));

    DialogParts parts;
    parts.title = pick->title;
    parts.body = Col(body);
    parts.footerLeft = Row({Middle(browse), Stretch()});
    parts.actions = {DialogButton(Tr("common.close"), [this] { CloseOverlay(); }, false)};
    parts.width = width;
    parts.height = 540.0f;
    parts.stretch = true;
    ShowDialog(std::move(parts));

    // Up or Down with nothing in the list focused yet starts on the chosen image, or the first.
    if (auto* router = dynamic_cast<KeyRouter*>(mOverlay.get()))
    {
        router->onKey = [this, pick, others = router->onKey](const el::key_info& k) {
            if ((k.key != el::key_code::up && k.key != el::key_code::down) || k.action == el::key_action::release ||
                pick->start.expired())
            {
                return others && others(k);
            }

            mSession.View().post([this, alive = std::weak_ptr<bool>(mAlive), start = pick->start] {
                if (const auto item = start.lock(); item && !alive.expired())
                {
                    Focusable::SetFocusVisible(true);
                    FocusInView(mSession.View(), *item);
                }
            });
            return true;
        };
    }
}
} // namespace nanoq::ui
