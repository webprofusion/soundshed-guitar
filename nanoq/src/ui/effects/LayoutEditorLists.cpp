// The layout designer's two lists (LayoutEditor.h): everything that can be added to the layout, and
// what is on it already, as the web UI's layoutDesigner/addList.ts and layersList.ts. The Add list
// stands beside the canvas, opens from a button where there is less room, and is a tab in a small
// window: one set of rows for all three.

#include "ui/effects/LayoutEditor.h"

#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/ExposedResources.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;
using json = nlohmann::json;

namespace
{
float RowHeight()
{
    return metrics::Hit(26.0f, 40.0f);
}

/// A row of either list: an icon or none, a name, and what it is at the right.
class EditorRow final : public Pressable
{
  public:
    struct Look
    {
        std::string name, kind, icon;
        bool selected = false;
        bool accent = false;  // the row that stands for several (All remaining controls)
        bool warning = false; // a control the effect does not have
    };

    EditorRow(const Theme& theme, Icons& icons, Look look) : mTheme(theme), mIcons(icons), mLook(std::move(look))
    {
    }

    [[nodiscard]] AccessInfo Describe() const override
    {
        AccessInfo info = Pressable::Describe();
        info.role = AccessRole::ListItem;
        info.name = mLook.kind.empty() ? mLook.name : mLook.name + ", " + mLook.kind;
        info.selected = mLook.selected;
        return info;
    }

    el::view_limits limits(const el::basic_context&) const override
    {
        return {{80.0f, RowHeight()}, {el::full_extent, RowHeight()}};
    }

    void draw(const el::context& ctx) override
    {
        NoteDrawn(ctx);
        auto& cnv = ctx.canvas;
        const auto b = ctx.bounds;

        if (mLook.selected || (mHover && mEnabled))
        {
            cnv.fill_style(mLook.selected ? mTheme.Accent().opacity(0.18f) : mTheme.Text().opacity(0.06f));
            cnv.fill_round_rect(b, 5.0f);
        }

        const float fade = mEnabled ? 1.0f : 0.45f;
        const auto ink = mLook.warning ? mTheme.Warning() : mLook.accent ? mTheme.Accent() : mTheme.ModalText();
        float left = b.left + 8.0f, right = b.right - 8.0f;

        if (!mLook.icon.empty())
        {
            const float mid = b.top + b.height() * 0.5f;
            mIcons.Draw(cnv, mLook.icon, el::rect{left, mid - 7.0f, left + 14.0f, mid + 7.0f},
                        ink.opacity(0.8f * fade));
            left += 21.0f;
        }

        if (!mLook.kind.empty())
        {
            const auto font = Font(Weight::Regular).size(10.5f);
            const auto kind = Ellipsize(cnv, mLook.kind, font, (right - left) * 0.55f);
            const float w = el::measure_text(cnv, kind, font).x;
            FillText(cnv, kind, font, mTheme.ModalTextMuted().opacity(fade),
                     el::rect{right - w, b.top, right, b.bottom}, HAlign::Left);
            right -= w + 8.0f;
        }

        const auto font = Font(mLook.selected ? Weight::Medium : Weight::Regular).size(12.0f);
        FillText(cnv, Ellipsize(cnv, mLook.name, font, right - left), font, ink.opacity(fade),
                 el::rect{left, b.top, right, b.bottom}, HAlign::Left);
    }

  private:
    const Theme& mTheme;
    Icons& mIcons;
    Look mLook;
};

const char* GroupName(layout_edit::LayerGroup group)
{
    switch (group)
    {
    case layout_edit::LayerGroup::Labels:
        return "layouts.labels";
    case layout_edit::LayerGroup::Controls:
        return "common.controls";
    case layout_edit::LayerGroup::Rectangles:
        return "layouts.rectangles";
    default:
        return "layouts.backgrounds";
    }
}

/// The room a new model or IR selector is given: as wide as it is saved, and as high as it is
/// drawn with its label.
constexpr double kSelectorWidth = 180.0, kSelectorHeight = 64.0;

/// What is on the layout already, for what is added to keep clear of.
std::vector<layout_edit::Box> TakenBoxes(const LayoutEditorState& state)
{
    std::vector<layout_edit::Box> taken;

    for (const auto& item : state.items)
    {
        taken.push_back(item.box);
    }

    return taken;
}
} // namespace

std::vector<layout_edit::ResourceCandidate> Shell::LayoutEditorSlots() const
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return {};
    }

    const auto* node = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
    return layout_edit::ResourceCandidates(mState.FindEffectType(st->effectType),
                                           node != nullptr ? NodeExposedResources(mState, *node)
                                                           : std::vector<ExposedResourceInfo>{});
}

void Shell::AddLayoutControls(bool all, const std::string& key)
{
    const auto st = mLayoutEditor;
    const auto* type = st ? mState.FindEffectType(st->effectType) : nullptr;

    if (!st || type == nullptr)
    {
        return;
    }

    auto taken = TakenBoxes(*st);
    const auto slots = LayoutEditorSlots();
    Ref last;

    EditLayoutDraft(
        {},
        [&](json& d) {
            const auto used = layout_edit::UsedControlKeys(d);
            const auto wanted = [&](const std::string& k) {
                return (all || k == key) && std::find(used.begin(), used.end(), k) == used.end();
            };

            for (const auto& slot : slots)
            {
                if (wanted(slot.controlKey))
                {
                    const auto at = layout_edit::FreeSpot(d, kSelectorWidth, kSelectorHeight, taken);
                    last = layout_edit::AddResourceControl(d, slot, at);
                    taken.push_back({at.x, at.y, kSelectorWidth, kSelectorHeight});
                }
            }

            for (const auto& param : type->parameters)
            {
                if (wanted(param.key))
                {
                    // About a knob's size with its label and value; a switch is no bigger.
                    const auto at = layout_edit::FreeSpot(d, 80.0, 72.0, taken);
                    last = layout_edit::AddParamControl(d, param, at);
                    taken.push_back({at.x, at.y, 80.0, 72.0});
                }
            }

            return !last.Empty();
        },
        true);

    if (!last.Empty())
    {
        SelectLayoutElement(all ? Ref{} : last);
    }
}

void Shell::AddToLayout(const std::function<Ref(json&)>& add)
{
    Ref added;
    EditLayoutDraft(
        {},
        [&](json& d) {
            added = add(d);
            return !added.Empty();
        },
        true);

    if (!added.Empty())
    {
        SelectLayoutElement(added);
    }
}

std::vector<MenuItem> Shell::LayoutAddRows()
{
    const auto st = mLayoutEditor;
    std::vector<MenuItem> rows;

    if (!st)
    {
        return rows;
    }

    const auto heading = [&rows](std::string label) {
        MenuItem item;
        item.label = std::move(label);
        item.heading = true;
        rows.push_back(std::move(item));
    };
    const auto add = [&rows](std::string label, std::string icon, std::string kind, std::function<void()> run) {
        MenuItem item;
        item.label = std::move(label);
        item.icon = std::move(icon);
        item.detail = std::move(kind);
        item.disabled = !run;
        item.onChoose = std::move(run);
        rows.push_back(std::move(item));
    };

    // Text goes where there is room for it; a rectangle, which may go behind anything, where the
    // user is looking.
    const auto centred = [this](double width, double height) {
        const auto centre = mLayoutCanvas ? mLayoutCanvas->ViewCentre() : el::point{200.0f, 140.0f};
        const int grid = mLayoutEditor ? layout_edit::GridSize(mLayoutEditor->draft) : layout_edit::kDefaultGridSize;
        return LayoutPoint{layout_edit::Snap(centre.x - width * 0.5, grid),
                           layout_edit::Snap(centre.y - height * 0.5, grid)};
    };

    heading(Tr("layouts.decoration"));
    add(Tr("common.textLabel"), "ui-text", {}, [this, st] {
        AddToLayout(
            [&](json& d) { return layout_edit::AddLabel(d, layout_edit::FreeSpot(d, 80.0, 20.0, TakenBoxes(*st))); });
    });
    add(Tr("layouts.rectangle2"), "ui-add-rectangle", {},
        [this, centred] { AddToLayout([&](json& d) { return layout_edit::AddOverlay(d, centred(160.0, 100.0)); }); });
    add(Tr("app.bypassFootswitch"), "ui-power", {}, [this, centred] {
        constexpr double size = layout_edit::kFootswitchSize;
        AddToLayout([&](json& d) { return layout_edit::AddFootswitch(d, centred(size, size)); });
    });

    const auto free = layout_edit::NextFreeBackgroundLayer(st->draft);
    const auto full = free ? std::string() : std::string(Tr("layouts.bothLayersUsed"));
    const auto whenFree = [&free](std::function<void()> run) {
        return free ? std::move(run) : std::function<void()>{};
    };
    add(Tr("layouts.backgroundImage"), "ui-image", full, whenFree([this, layer = free.value_or(0)] {
            OpenLayoutImagePicker(
                Tr("layouts.chooseBackgroundImage"), "background", {},
                [this, layer](const std::string& imageId) {
                    if (!imageId.empty())
                    {
                        AddToLayout([&](json& d) { return layout_edit::SetImageBackground(d, layer, imageId); });
                    }
                },
                false);
        }));
    add(Tr("layouts.background"), "ui-add-background", full,
        whenFree([this] { AddToLayout([](json& d) { return layout_edit::AddColourBackground(d); }); }));
    heading(Tr("common.controls"));

    if (st->draft.value("useDefaultControls", false))
    {
        add(Tr("layouts.theStandardControlsStayOn"), {}, {}, {});
        return rows;
    }

    const auto used = layout_edit::UsedControlKeys(st->draft);
    const auto unused = [&used](const std::string& k) { return std::find(used.begin(), used.end(), k) == used.end(); };
    auto slots = LayoutEditorSlots();
    slots.erase(std::remove_if(slots.begin(), slots.end(), [&](const auto& slot) { return !unused(slot.controlKey); }),
                slots.end());
    std::vector<const EffectParamInfo*> params;

    if (const auto* type = mState.FindEffectType(st->effectType))
    {
        for (const auto& param : type->parameters)
        {
            if (unused(param.key))
            {
                params.push_back(&param);
            }
        }
    }

    const int remaining = static_cast<int>(slots.size() + params.size());

    if (remaining == 0)
    {
        add(Tr("layouts.everyControlIsPlaced"), {}, {}, {});
    }
    else if (remaining > 1)
    {
        add(Tr("layouts.allRemainingControls", {{"remaining", remaining}}), "ui-plus", {},
            [this] { AddLayoutControls(true); });
    }

    for (const auto& slot : slots)
    {
        add(slot.displayName, {}, Tr("common.slot"), [this, key = slot.controlKey] { AddLayoutControls(false, key); });
    }

    for (const auto* param : params)
    {
        add(param->name.empty() ? param->key : param->name, {},
            param->unit == "toggle" ? Tr("layouts.switch")
            : param->advanced       ? Tr("common.advanced")
                                    : Tr("common.knob"),
            [this, key = param->key] { AddLayoutControls(false, key); });
    }

    return rows;
}

void Shell::OpenLayoutAddMenu(el::rect anchor)
{
    OpenDropdown(anchor, LayoutAddRows(), 240.0f);
}

Ptr Shell::BuildLayoutAddList(float width)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    std::vector<Ptr> rows{VGap(4)};

    for (const auto& item : LayoutAddRows())
    {
        if (item.heading)
        {
            auto t = std::make_shared<Text>(mTheme, item.label, 10.5f, Weight::SemiBold);
            t->Colour(mTheme.ModalTextMuted()).AccessHeading(3);
            rows.push_back(VGap(rows.size() > 1 ? 8.0f : 0.0f));
            rows.push_back(FixedHeight(20, Pad(8, 0, 0, 0, Middle(t))));
        }
        else if (item.disabled && item.detail.empty())
        {
            // A line about the list, not something in it.
            auto p = std::make_shared<Paragraph>(mTheme, item.label, std::max(80.0f, width - 32.0f), 11.0f);
            p->Colour(mTheme.ModalTextMuted());
            rows.push_back(FixedHeight(p->Height() + 6.0f, Pad(8, 2, 0, 0, p)));
        }
        else
        {
            EditorRow::Look look;
            look.name = item.label;
            look.kind = item.detail;
            look.icon = item.icon;
            look.accent = item.icon == "ui-plus";
            auto row = std::make_shared<EditorRow>(mTheme, mIcons, look);
            row->Enabled(!item.disabled);
            row->onClick = item.onChoose;
            rows.push_back(row);
        }
    }

    rows.push_back(VGap(12));
    return KeptVScroll(Pad(8, 0, 12, 0, Col(rows)), st->addScroll);
}

Ptr Shell::BuildLayoutLayersList(float& height)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    const auto* type = mState.FindEffectType(st->effectType);
    const auto slots = LayoutEditorSlots();
    std::vector<Ptr> rows;
    height = 8.0f;

    const auto add = [&](EditorRow::Look look, const Ref& ref) {
        look.selected = ref == st->selected;
        auto row = std::make_shared<EditorRow>(mTheme, mIcons, look);

        if (look.warning)
        {
            row->Tooltip(Tr("layouts.notShownInThePanel"));
        }

        row->onClick = [this, ref] { SelectLayoutElement(ref); };
        row->onMenu = [this, ref](el::point at) {
            SelectLayoutElement(ref);
            OpenLayoutElementMenu(ref, at);
        };
        // Brought into view when it is picked, and left where the list is scrolled to after that.
        rows.push_back(look.selected && st->revealLayer ? Ptr(std::make_shared<RevealedRow>(row)) : Ptr(row));
        height += RowHeight();
    };

    EditorRow::Look whole;
    whole.name = Tr("common.layout");
    add(whole, Ref{});

    for (const auto& group : layout_edit::LayerGroups(st->draft))
    {
        auto t = std::make_shared<Text>(mTheme, Tr(GroupName(group.group)), 10.5f, Weight::SemiBold);
        t->Colour(mTheme.ModalTextMuted()).AccessHeading(4);
        rows.push_back(FixedHeight(20, Pad(8, 0, 0, 0, Middle(t))));
        height += 20.0f;

        for (const auto& ref : group.refs)
        {
            const auto name = layout_edit::NameOf(st->draft, ref, type);
            EditorRow::Look look;
            look.name = name.name;
            look.kind = name.kind;
            look.warning = layout_edit::IsMissingControl(st->draft, ref, type, slots);
            add(look, ref);
        }
    }

    st->revealLayer = false;
    return AnchoredVScroll(Pad(8, 4, 12, 4, Col(rows)), st->layersScroll);
}
} // namespace nanoq::ui
