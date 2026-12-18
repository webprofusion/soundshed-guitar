// The layout designer's library image picker (layoutDesigner/imagePicker.ts) and inline
// thumbnail picker row: browse factory and user images by category, refile user images between
// categories, clear a slot, or browse for a new file from disk.

#include "ui/effects/LayoutEditor.h"

#include "ui/UiText.h"
#include "ui/dialogs/DialogChrome.h"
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

/// Draws a layout image fitted inside a rounded box.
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
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(b, 4.0f);

        if (!mImageId.empty())
        {
            if (const auto pix = mImages.Find(mImageId, mImages.DevicePixels(cnv, b.width())))
            {
                auto state = cnv.new_state();
                cnv.begin_path();
                cnv.add_round_rect(b.inset(1.0f, 1.0f), 3.0f);
                cnv.clip();

                const auto sz = pix->size();

                if (sz.x > 0.0f && sz.y > 0.0f)
                {
                    const auto inner = b.inset(2.0f, 2.0f);
                    const float scale = std::min(inner.width() / sz.x, inner.height() / sz.y);
                    const float dw = sz.x * scale;
                    const float dh = sz.y * scale;
                    const float dx = inner.left + (inner.width() - dw) * 0.5f;
                    const float dy = inner.top + (inner.height() - dh) * 0.5f;
                    cnv.draw(*pix, el::rect{dx, dy, dx + dw, dy + dh});
                }
            }
        }

        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(b.inset(0.5f, 0.5f), 4.0f);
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
        cnv.fill_style(mTheme.Input());
        cnv.fill_round_rect(thumb, 4.0f);

        if (const auto pix = mImages.Find(mRef.imageId, mImages.DevicePixels(cnv, thumb.width())))
        {
            auto state = cnv.new_state();
            cnv.begin_path();
            cnv.add_round_rect(thumb.inset(1.0f, 1.0f), 3.0f);
            cnv.clip();
            const auto sz = pix->size();

            if (sz.x > 0.0f && sz.y > 0.0f)
            {
                const auto inner = thumb.inset(2.0f, 2.0f);
                const float scale = std::min(inner.width() / sz.x, inner.height() / sz.y);
                const float dw = sz.x * scale;
                const float dh = sz.y * scale;
                const float dx = inner.left + (inner.width() - dw) * 0.5f;
                const float dy = inner.top + (inner.height() - dh) * 0.5f;
                cnv.draw(*pix, el::rect{dx, dy, dx + dw, dy + dh});
            }
        }

        cnv.stroke_style(mTheme.Border());
        cnv.line_width(1.0f);
        cnv.stroke_round_rect(thumb.inset(0.5f, 0.5f), 4.0f);

        const float tx = thumb.right + 10.0f;
        const float tr = b.right - 8.0f;
        const std::string title = mRef.fileName.empty() ? mRef.imageId : mRef.fileName;
        FillText(cnv, title, Font(Weight::Medium).size(12.0f), mTheme.Text(),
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

        FillText(cnv, facts, Font(Weight::Regular).size(10.5f), mTheme.TextMuted(),
                 el::rect{tx, b.top + 27.0f, tr, b.bottom - 6.0f}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    LayoutImages& mImages;
    LayoutImageRef mRef;
    std::string mCategoryLabel;
    bool mSelected;
};
} // namespace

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
    pickBtn->onClick = [this, label, purpose, currentImageId, onPick, allowClear] {
        OpenLayoutImagePicker(Tr("common.choose", {{"label", label}}), purpose, currentImageId, onPick, allowClear);
    };

    std::vector<Ptr> parts;

    if (!label.empty())
    {
        auto lbl = std::make_shared<Text>(mTheme, label, 11.0f);
        lbl->Colour(mTheme.ModalTextSecondary());
        parts.push_back(FixedWidth(96.0f, Middle(lbl)));
    }

    if (!currentImageId.empty() && mLayoutImages)
    {
        parts.push_back(Middle(std::make_shared<LayoutThumbBox>(mTheme, *mLayoutImages, currentImageId, 24.0f)));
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

    struct PickerState
    {
        std::string activeCategory;
    };

    auto ps = std::make_shared<PickerState>();

    // Match imagePicker.ts initial tab: current image's category -> purpose (if non-empty) -> "all".
    const auto inferAll = [this]() {
        std::map<std::string, std::string> cats;

        for (const auto& [id, ref] : mState.layouts.images)
        {
            cats[id] = layout_edit::InferImageCategory(ref, mState.layouts.rawLayouts);
        }

        return cats;
    };

    {
        const auto cats = inferAll();

        if (const auto it = cats.find(currentImageId); it != cats.end())
        {
            ps->activeCategory = it->second;
        }
        else if (!purpose.empty())
        {
            const bool any =
                std::any_of(cats.begin(), cats.end(), [&](const auto& kv) { return kv.second == purpose; });
            ps->activeCategory = any ? purpose : "all";
        }
        else
        {
            ps->activeCategory = "all";
        }
    }

    auto render = std::make_shared<std::function<void()>>();
    std::weak_ptr<std::function<void()>> weakRender = render;
    *render = [this, title, purpose, currentImageId, onPick, allowClear, ps, weakRender, inferAll] {
        auto render = weakRender.lock();

        if (!render)
        {
            return;
        }

        const auto cats = inferAll();
        std::map<std::string, int> counts;
        counts["all"] = static_cast<int>(mState.layouts.images.size());

        for (const auto& [id, cat] : cats)
        {
            ++counts[cat];
        }

        // Category tabs bar.
        std::vector<Ptr> tabRow;

        for (const auto& tab : Categories())
        {
            const bool active = ps->activeCategory == tab.id;
            const int count = counts.count(tab.id) ? counts[tab.id] : 0;
            const std::string cap = std::string(Tr(tab.labelKey)) + " (" + std::to_string(count) + ")";
            auto btn = std::make_shared<IconButton>(mTheme, mIcons, "",
                                                    active ? IconButton::Look::Primary : IconButton::Look::Boxed);
            btn->Size(std::max(58.0f, MeasureTextWidth(cap, Font(Weight::Medium).size(11.0f)) + 16.0f), 26.0f)
                .Label(cap, 11.0f);
            btn->onClick = [ps, id = std::string(tab.id), weakRender] {
                ps->activeCategory = id;

                if (const auto r = weakRender.lock())
                {
                    (*r)();
                }
            };
            tabRow.push_back(Middle(btn));
            tabRow.push_back(HGap(4));
        }

        tabRow.push_back(Stretch());

        // Split matching images into Your images and Factory, sorted by display name.
        std::vector<const LayoutImageRef*> userImgs, factoryImgs;

        for (const auto& [id, ref] : mState.layouts.images)
        {
            const auto catIt = cats.find(id);
            const std::string cat = catIt != cats.end() ? catIt->second : "general";

            if (ps->activeCategory != "all" && cat != ps->activeCategory)
            {
                continue;
            }

            (ref.factory ? factoryImgs : userImgs).push_back(&ref);
        }

        const auto byName = [](const LayoutImageRef* a, const LayoutImageRef* b) {
            const std::string na = LowerText(a->fileName.empty() ? a->imageId : a->fileName);
            const std::string nb = LowerText(b->fileName.empty() ? b->imageId : b->fileName);
            return na < nb;
        };
        std::sort(userImgs.begin(), userImgs.end(), byName);
        std::sort(factoryImgs.begin(), factoryImgs.end(), byName);

        std::vector<Ptr> listRows;

        if (allowClear && !currentImageId.empty())
        {
            auto noneBtn = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Boxed);
            noneBtn->Size(130.0f, 28.0f).IconSize(11.0f).Label(Tr("layouts.noImage"), 11.5f);
            noneBtn->onClick = [this, onPick] {
                CloseOverlay();

                if (onPick)
                {
                    onPick({});
                }
            };
            listRows.push_back(FixedHeight(32.0f, Row({Middle(noneBtn), Stretch()})));
            listRows.push_back(VGap(4));
        }

        const auto appendGroup = [&](const std::string& heading, const std::vector<const LayoutImageRef*>& group) {
            if (group.empty())
            {
                return;
            }

            if (!userImgs.empty() && !factoryImgs.empty())
            {
                auto h = std::make_shared<Text>(mTheme, heading, 10.0f, Weight::SemiBold);
                h->Colour(mTheme.ModalTextSecondary()).Tracking(0.08f);
                listRows.push_back(FixedHeight(20.0f, Middle(h)));
                listRows.push_back(VGap(2));
            }

            for (const auto* ref : group)
            {
                const auto catIt = cats.find(ref->imageId);
                const std::string cat = catIt != cats.end() ? catIt->second : "general";
                auto item = std::make_shared<ImagePickerItem>(mTheme, *mLayoutImages, *ref, CategoryLabel(cat),
                                                              ref->imageId == currentImageId);
                item->onClick = [this, id = ref->imageId, onPick] {
                    CloseOverlay();

                    if (onPick)
                    {
                        onPick(id);
                    }
                };

                if (!ref->factory)
                {
                    // File under a category (click/keyboard equivalent of web's drag-to-tab).
                    auto catBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
                    catBtn->Size(72.0f, 24.0f).Label(CategoryLabel(cat), 10.5f).Caret(true);
                    catBtn->Tooltip(Tr("layouts.fileImageUnderCategory"));
                    catBtn->onClick = [this, imageId = ref->imageId, cat, weakRender,
                                       weak = std::weak_ptr<IconButton>(catBtn)] {
                        const auto self = weak.lock();

                        if (!self)
                        {
                            return;
                        }

                        std::vector<MenuItem> items;

                        for (const auto& opt : Categories())
                        {
                            if (std::string(opt.id) == "all")
                            {
                                continue;
                            }

                            MenuItem mi;
                            mi.label = Tr(opt.labelKey);
                            mi.selected = (cat == opt.id);
                            mi.onChoose = [this, imageId, target = std::string(opt.id), weakRender] {
                                mSession.Commands().SetLayoutImageCategory(imageId, target);

                                if (const auto it = mState.layouts.images.find(imageId);
                                    it != mState.layouts.images.end())
                                {
                                    it->second.category = target;
                                }

                                if (const auto r = weakRender.lock())
                                {
                                    (*r)();
                                }
                            };
                            items.push_back(std::move(mi));
                        }

                        OpenDropdown(self->Bounds(), std::move(items), 140.0f);
                    };
                    listRows.push_back(FixedHeight(54.0f, Row({Stretch(item), HGap(6), Middle(catBtn)})));
                }
                else
                {
                    listRows.push_back(FixedHeight(54.0f, item));
                }

                listRows.push_back(VGap(2));
            }
        };

        appendGroup(TrUpper("layouts.yourImages"), userImgs);
        appendGroup(TrUpper("common.factory"), factoryImgs);

        if (userImgs.empty() && factoryImgs.empty())
        {
            listRows.push_back(VGap(12));
            auto empty = std::make_shared<Text>(mTheme, Tr("layouts.noImagesInThisCategory"), 12.0f);
            empty->Colour(mTheme.ModalTextMuted());
            listRows.push_back(FixedHeight(24.0f, Middle(empty)));
        }

        auto browseBtn = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Boxed);
        browseBtn->Size(116.0f, 32.0f).Label(Tr("common.browseFile"), 12.0f);
        browseBtn->onClick = [this, ps, purpose, onPick] {
            const std::string targetPurpose =
                ps->activeCategory != "all" ? ps->activeCategory : (purpose.empty() ? "general" : purpose);
            CloseOverlay();
            BrowseLayoutImageFor(targetPurpose, onPick);
        };

        auto body =
            Col({FixedHeight(32.0f, Row(std::move(tabRow))), VGap(8), Stretch(VScroll(Col(std::move(listRows))))});

        DialogParts parts;
        parts.title = title;
        parts.body = std::move(body);
        parts.footerLeft = Middle(browseBtn);
        parts.actions = {DialogButton(Tr("common.close"), [this] { CloseOverlay(); }, false)};
        parts.width = 540.0f;
        parts.height = 540.0f;
        parts.stretch = true;
        ShowDialog(std::move(parts));
        mOnOverlayClosed = [render] { *render = nullptr; };
    };

    (*render)();
}
} // namespace nanoq::ui
