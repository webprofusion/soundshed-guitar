// How the layout designer shares out the window (LayoutEditor.h): the lists and properties beside
// the canvas in a wide one, the Add list behind a button in a narrower one, tabs under the canvas
// in a small one, and the canvas alone in preview; with the toolbar over it all and the status
// line under it.

#include "ui/effects/LayoutEditor.h"
#include "ui/effects/LayoutEditorForm.h"

#include "ui/shell/Shell.h"

#include "ui/UiText.h"

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;

namespace
{
constexpr float kToolbarHeight = 46.0f;
constexpr float kStatusHeight = 26.0f;
constexpr float kAddWidth = 220.0f;
constexpr float kPanelWidth = 300.0f;
/// Under this the name and Save have a row of their own over the tools.
constexpr float kOneRowWidth = 940.0f;
/// Under this only the tools used all the time are out; the rest are in the menu.
constexpr float kFewToolsWidth = 560.0f;
/// How much of the height the canvas keeps over the tabs.
constexpr float kSmallCanvas = 0.45f;
constexpr std::size_t kMaxNameLength = 60;

/// The first `most` characters of UTF-8 `text`.
std::string FirstCharacters(const std::string& text, std::size_t most)
{
    std::size_t count = 0;

    for (std::size_t i = 0; i < text.size(); ++i)
    {
        if ((static_cast<unsigned char>(text[i]) & 0xC0u) != 0x80u && count++ == most)
        {
            return text.substr(0, i);
        }
    }

    return text;
}
} // namespace

void Shell::SetLayoutEditorPreview(bool on)
{
    const auto st = mLayoutEditor;

    if (!st || st->preview == on)
    {
        return;
    }

    CommitLayoutField();
    st->preview = on;
    st->canvasDirty = st->chromeDirty = true;
}

void Shell::StepLayoutEditorZoom(int step)
{
    if (const auto st = mLayoutEditor)
    {
        // The next stop of 25% that way.
        SetLayoutEditorZoom(step > 0 ? std::floor(st->zoom * 4.0 + 1.0001) / 4.0
                                     : std::ceil(st->zoom * 4.0 - 1.0001) / 4.0);
    }
}

void Shell::FitLayoutEditor()
{
    if (mLayoutEditor && mLayoutCanvas)
    {
        mLayoutEditor->fitLimit = 3.0;
        SetLayoutEditorZoom(mLayoutCanvas->FitZoom(), true);
    }
}

void Shell::SyncLayoutEditorFrame()
{
    const auto st = mLayoutEditor;

    if (!st || !mLayoutFrameSlot)
    {
        return;
    }

    const auto area = PageArea(true);
    const el::extent view{area.width(), area.height()};
    st->width = LayoutEditorWidthFor(view.x);
    const bool small = st->width == LayoutEditorWidth::Small;
    const bool oneRow = view.x >= kOneRowWidth;
    const bool beside = small && LowPage(); // the tabs, beside the canvas rather than under it
    st->panelWidth = beside                                 ? std::clamp(view.x * 0.4f, 230.0f, kPanelWidth)
                     : small                                ? view.x
                     : st->width == LayoutEditorWidth::Wide ? kPanelWidth
                                                            : std::clamp(view.x * 0.32f, 240.0f, kPanelWidth);

    // The error's lines, the tabs and their height turn on the window's size as well.
    const auto signature = std::to_string(static_cast<int>(st->width)) + "|" + (oneRow ? "1" : "2") + "|" +
                           (view.x < kFewToolsWidth ? "few" : "all") + "|" +
                           std::to_string(static_cast<int>(st->panelWidth / 8.0f)) + "|" +
                           std::to_string(static_cast<int>(view.y / 8.0f)) + "|" +
                           (st->saveError.empty() ? "" : std::to_string(static_cast<int>(view.x / 8.0f))) + "|" +
                           (st->preview ? "preview" : std::to_string(static_cast<int>(st->tab))) + "|" + st->saveError;

    if (signature == st->frameSignature)
    {
        return;
    }

    st->frameSignature = signature;
    mLayoutTitleSlot = MakeSlot();
    mLayoutToolbarSlot = MakeSlot();
    mLayoutAddSlot = MakeSlot();
    mLayoutLayersSlot = MakeSlot();
    mLayoutPanelSlot = MakeSlot();
    mLayoutStatusSlot = MakeSlot();
    st->panelDirty = st->layersDirty = st->chromeDirty = true;

    const auto rule = [this](bool vertical) {
        auto line = Fill(mTheme.ModalRule(), std::make_shared<el::element>());
        return vertical ? FixedWidth(1, line) : FixedHeight(1, line);
    };
    const auto heading = [this](const std::string& text) {
        auto t = std::make_shared<Text>(mTheme, Upper(text), 10.0f, Weight::SemiBold);
        t->Colour(mTheme.ModalTextSecondary()).Tracking(0.1f).AccessHeading(2);
        return FixedHeight(30, Pad(12, 6, 12, 0, Middle(t)));
    };

    // ── The toolbar ──
    auto close = std::make_shared<IconButton>(mTheme, mIcons, "ui-close", IconButton::Look::Tool);
    close->Size(30, 30).IconSize(16);
    close->AccessName(Tr("layouts.closeTheLayoutDesignerEsc"));
    close->Tooltip(Tr("layouts.closeTheLayoutDesignerEsc"));
    close->onClick = [this] { CloseLayoutEditor(true); };
    const float nameWidth = std::clamp(view.x * 0.17f, 120.0f, 210.0f);
    std::vector<Ptr> rows;

    if (oneRow)
    {
        rows.push_back(
            FixedHeight(kToolbarHeight, Pad(10, 0, 12, 0,
                                            Row({Middle(close), HGap(6), FixedWidth(nameWidth, Middle(st->nameField)),
                                                 HGap(10), Stretch(mLayoutTitleSlot), HGap(8), mLayoutToolbarSlot}))));
    }
    else
    {
        rows.push_back(
            FixedHeight(40.0f, Pad(10, 4, 12, 0,
                                   Row({Middle(close), HGap(6),
                                        FixedWidth(std::clamp(view.x * 0.3f, 130.0f, 240.0f), Middle(st->nameField)),
                                        HGap(10), Stretch(mLayoutTitleSlot)}))));
        rows.push_back(FixedHeight(40.0f, Pad(10, 0, 12, 0, mLayoutToolbarSlot)));
    }

    rows.push_back(rule(false));

    // ── The canvas and what is round it ──
    if (st->preview)
    {
        rows.push_back(Stretch(mLayoutCanvas));
    }
    else if (small)
    {
        using Tab = LayoutEditorState::Tab;
        std::vector<Ptr> tabs{HGap(6)};

        for (const auto& [tab, name] : std::vector<std::pair<Tab, const char*>>{
                 {Tab::Properties, "common.properties"}, {Tab::Layers, "common.layers"}, {Tab::Add, "common.add"}})
        {
            auto t = std::make_shared<UnderlineTab>(mTheme, Tr(name), st->tab == tab);
            t->onClick = [this, tab = tab] {
                if (mLayoutEditor)
                {
                    CommitLayoutField();
                    mLayoutEditor->tab = tab;
                }
            };
            tabs.push_back(Middle(t));
            tabs.push_back(HGap(4));
        }

        tabs.push_back(Stretch());
        const std::vector<Ptr> panel{FixedHeight(metrics::Hit(32.0f, 42.0f), Row(tabs)), rule(false),
                                     Stretch(st->tab == Tab::Layers ? mLayoutLayersSlot
                                             : st->tab == Tab::Add  ? mLayoutAddSlot
                                                                    : mLayoutPanelSlot)};

        if (beside)
        {
            rows.push_back(Stretch(Row({Stretch(mLayoutCanvas), rule(true), FixedWidth(st->panelWidth, Col(panel))})));
        }
        else
        {
            rows.push_back(FixedHeight(std::max(140.0f, std::round(view.y * kSmallCanvas)), mLayoutCanvas));
            rows.push_back(rule(false));
            rows.insert(rows.end(), panel.begin(), panel.end());
        }
    }
    else
    {
        std::vector<Ptr> across;

        if (st->width == LayoutEditorWidth::Wide)
        {
            across.push_back(FixedWidth(kAddWidth, Col({heading(Tr("common.add")), Stretch(mLayoutAddSlot)})));
            across.push_back(rule(true));
        }

        across.push_back(Stretch(mLayoutCanvas));
        across.push_back(rule(true));
        across.push_back(FixedWidth(st->panelWidth, Col({heading(Tr("common.layers")), mLayoutLayersSlot, rule(false),
                                                         Stretch(mLayoutPanelSlot)})));
        rows.push_back(Stretch(Row(across)));
    }

    // ── What went wrong, and the status line ──
    if (!st->saveError.empty())
    {
        auto error = std::make_shared<Paragraph>(mTheme, st->saveError, view.x - 24.0f, 12.0f);
        error->Colour(mTheme.Error());
        rows.push_back(rule(false));
        rows.push_back(FixedHeight(error->Height() + 12.0f, Pad(12, 6, 12, 6, error)));
    }

    rows.push_back(rule(false));
    rows.push_back(FixedHeight(kStatusHeight, mLayoutStatusSlot));
    Fill(*mLayoutFrameSlot, Col(rows));

    // What had the keys was in the old frame; they stay the canvas's.
    if (!st->typing.keep)
    {
        mSession.View().post([this, weak = std::weak_ptr<LayoutEditorCanvas>(mLayoutCanvas)] {
            if (const auto canvas = weak.lock())
            {
                FocusInView(mSession.View(), *canvas);
            }
        });
    }
}

Ptr Shell::BuildLayoutNameField()
{
    const auto st = mLayoutEditor;
    LayoutForm form(mTheme, mIcons, LayoutEditorFormHost(), 200.0f);
    LayoutForm::Typed typed;
    typed.label = Tr("common.name");
    typed.hint = st->effectName;
    typed.shown = [this] { return mLayoutEditor ? JsonText(mLayoutEditor->draft, "name") : std::string(); };
    typed.enter = typed.follow = [this](const std::string& name) {
        EditLayoutDraft("name", [&](nlohmann::json& d) {
            const auto kept = FirstCharacters(name, kMaxNameLength);
            const bool changed = JsonText(d, "name") != kept;
            d["name"] = kept;
            return changed;
        });
    };
    return form.TypedBox(std::move(typed), &st->nameBox, Tr("layouts.layoutNameShownInThe"));
}

/// The effect the layout is for, and whether it has changes not saved.
Ptr Shell::BuildLayoutEditorTitle()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    auto effect = std::make_shared<Text>(mTheme, st->effectName, 12.0f);
    effect->Colour(mTheme.ModalTextSecondary());
    std::vector<Ptr> row{Stretch(Middle(effect))};

    if (st->Unsaved())
    {
        auto unsaved = std::make_shared<Text>(mTheme, Tr("app.unsaved"), 11.5f, Weight::Medium);
        unsaved->Colour(mTheme.PresetUnsavedInk());
        const float width = MeasureTextWidth(Tr("app.unsaved"), Font(Weight::Medium).size(11.5f)) + 4.0f;
        row.push_back(HGap(8));
        row.push_back(FixedWidth(width, Middle(unsaved)));
    }

    // With the tools on a row of their own, Save stays up here with the name.
    if (PageArea(true).width() < kOneRowWidth)
    {
        row.push_back(HGap(8));
        row.push_back(LayoutSaveButton());
    }

    return Row(row);
}

Ptr Shell::LayoutSaveButton()
{
    const bool saving = mLayoutEditor && mLayoutEditor->saveSerial >= 0;
    auto save = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Primary);
    save->Size(76, 30).Label(saving ? Tr("common.saving") : Tr("common.save"), 12.0f).Disabled(saving);
    save->Tooltip(Tr("layouts.saveTheLayoutCtrlS"));
    save->onClick = [this] { SaveLayoutDraft(); };
    return Middle(save);
}

Ptr Shell::BuildLayoutEditorToolbar()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    const float width = PageArea(true).width();
    const bool oneRow = width >= kOneRowWidth;
    const bool few = width < kFewToolsWidth;
    const bool wide = st->width == LayoutEditorWidth::Wide;
    std::vector<Ptr> row;
    const auto tool = [&](const char* icon, const std::string& tip, std::function<void()> run, bool lit = false,
                          bool off = false) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Tool);
        b->Size(30, 30).IconSize(16).Lit(lit).Disabled(off);
        b->AccessName(tip);
        b->Tooltip(tip);
        b->onClick = std::move(run);
        row.push_back(Middle(b));
        return b;
    };
    const auto words = [&](const std::string& label, const std::string& tip, std::function<void()> run,
                           bool off = false) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Tool);
        b->Size(MeasureTextWidth(label, Font(Weight::Medium).size(12.0f)) + 16.0f, 30).Label(label, 12.0f);
        b->Disabled(off);
        b->Tooltip(tip);
        b->onClick = std::move(run);
        row.push_back(Middle(b));
        return b;
    };
    const auto divider = [&] {
        row.push_back(HGap(4));
        row.push_back(
            Middle(FixedHeight(20, FixedWidth(1, Fill(mTheme.ModalRule(), std::make_shared<el::element>())))));
        row.push_back(HGap(4));
    };
    const auto toggleGrid = [this] {
        if (mLayoutEditor)
        {
            mLayoutEditor->grid = !mLayoutEditor->grid;
            mLayoutEditor->chromeDirty = true;
            mSession.View().refresh();
        }
    };

    if (st->width == LayoutEditorWidth::Narrow)
    {
        auto add = std::make_shared<IconButton>(mTheme, mIcons, "ui-plus", IconButton::Look::Boxed);
        add->Size(MeasureTextWidth(Tr("common.add"), Font(Weight::Medium).size(12.0f)) + 50.0f, 30)
            .IconSize(12)
            .Label(Tr("common.add"), 12.0f)
            .Caret(true)
            .Disabled(st->preview);
        add->Tooltip(Tr("layouts.addToTheLayout"));
        add->onClick = [this, weak = std::weak_ptr<IconButton>(add)] {
            if (const auto self = weak.lock())
            {
                OpenLayoutAddMenu(self->Bounds());
            }
        };
        row.push_back(Middle(add));
        divider();
    }

    const auto undos = st->history.UndoCount(), redos = st->history.RedoCount();
    const auto steps = [](const char* counted, const char* none, std::size_t count) {
        return count > 0 ? std::string(Tr(counted, {{"count", static_cast<int>(count)}})) : std::string(Tr(none));
    };
    tool(
        "ui-undo", steps("layouts.undoCtrlZSteps", "layouts.undoCtrlZ", undos), [this] { StepLayoutHistory(false); },
        false, undos == 0 || st->preview);
    tool(
        "ui-redo", steps("layouts.redoCtrlYSteps", "layouts.redoCtrlY", redos), [this] { StepLayoutHistory(true); },
        false, redos == 0 || st->preview);
    divider();

    if (!few)
    {
        tool("ui-grid", st->grid ? Tr("layouts.gridOnMovesSnapTo") : Tr("layouts.gridOffG"), toggleGrid, st->grid);
    }

    tool(
        "ui-eye", st->preview ? Tr("layouts.previewTheControlsPlayThe") : Tr("layouts.previewTheLayoutP"),
        [this] { SetLayoutEditorPreview(mLayoutEditor && !mLayoutEditor->preview); }, st->preview);
    divider();
    tool("ui-zoom-out", Tr("layouts.zoomOut2"), [this] { StepLayoutEditorZoom(-1); }, false, st->zoom <= 0.2501);
    auto zoom = std::make_shared<Text>(mTheme, std::to_string(static_cast<int>(std::round(st->zoom * 100.0))) + "%",
                                       11.5f, Weight::Medium);
    zoom->Colour(mTheme.ModalText()).Alignment(Text::Align::Centre);
    row.push_back(FixedWidth(42, Middle(zoom)));
    tool("ui-zoom-in", Tr("layouts.zoomIn2"), [this] { StepLayoutEditorZoom(1); }, false, st->zoom >= 2.9999);

    if (!few)
    {
        words(Tr("layouts.fit"), Tr("layouts.showTheWholeLayoutF"), [this] { FitLayoutEditor(); });
        words(Tr("layouts.actualSize"), Tr("layouts.zoomTo1000"), [this] { SetLayoutEditorZoom(1.0); });
    }

    // The file actions, in the toolbar or in its menu.
    struct Action
    {
        std::string label;
        std::string tip;
        std::function<void()> run;
        bool off = false;
    };

    const std::vector<Action> actions = {
        {Tr("common.import"), {}, [this] { ImportLayoutDraft(); }, st->preview},
        {Tr("layouts.export"), {}, [this] { ExportLayoutDraft(); }},
        {Tr("common.reset"), {}, [this] { ResetLayoutDraft(); }, st->preview},
        {Tr("common.duplicate"), {}, [this] { DuplicateLayoutDraft(); }},
        {Tr("common.delete"), Tr("layouts.deleteThisLayout"), [this] { DeleteLayoutDraft(); }, !st->inLibrary},
    };

    if (wide)
    {
        divider();

        for (const auto& action : actions)
        {
            words(action.label, action.tip, action.run, action.off);
        }
    }
    else
    {
        if (!oneRow)
        {
            row.push_back(Stretch());
        }

        auto more = tool("ui-more", Tr("common.more3"), {});
        more->onClick = [this, few, toggleGrid, actions, grid = st->grid, weak = std::weak_ptr<IconButton>(more)] {
            const auto self = weak.lock();

            if (!self)
            {
                return;
            }

            std::vector<MenuItem> items;
            const auto add = [&items](std::string label, std::function<void()> run, bool off = false, bool on = false) {
                MenuItem item;
                item.label = std::move(label);
                item.onChoose = std::move(run);
                item.disabled = off;
                item.selected = on;
                items.push_back(std::move(item));
            };

            if (few)
            {
                add(Tr("layouts.fit"), [this] { FitLayoutEditor(); });
                add(Tr("layouts.actualSize"), [this] { SetLayoutEditorZoom(1.0); });
                add(Tr("layouts.grid"), toggleGrid, false, grid);
            }

            for (const auto& action : actions)
            {
                add(action.label, action.run, action.off);
            }

            OpenDropdown(self->Bounds(), std::move(items), 170.0f);
        };
    }

    if (oneRow)
    {
        row.push_back(HGap(8));
        row.push_back(LayoutSaveButton());
    }

    // In one row with the title, the title takes what room is left.
    return oneRow ? Tight(row) : Row(row);
}

Ptr Shell::BuildLayoutEditorStatus()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    const bool keys = st->width != LayoutEditorWidth::Small;
    const auto rounded = [](double v) { return std::to_string(static_cast<int>(std::round(v))); };
    std::string what;

    if (st->preview)
    {
        what = st->inChain ? Tr("layouts.previewTheControlsPlayTheEffect") : Tr("app.addThisEffectToThe");
    }
    else if (st->selected.Empty())
    {
        const std::string size = Tr("layouts.layoutSizeIs", {{"width", rounded(st->parsed.dimensions.width)},
                                                             {"height", rounded(st->parsed.dimensions.height)}});
        what = keys ? std::string(Tr("layouts.rightClickToAddDrag", {{"size", size}})) : size;
    }
    else
    {
        const auto name = layout_edit::NameOf(st->draft, st->selected, mState.FindEffectType(st->effectType));
        what = name.kind.empty() ? name.name : name.kind + ": " + name.name;
        const auto at = layout_edit::PositionOf(st->draft, st->selected);
        const auto* item = st->FindItem(st->selected);

        if (at)
        {
            what += "  \xC2\xB7  x " + rounded(at->x) + "  y " + rounded(at->y);
        }

        if (at && item != nullptr && item->ref.kind != Kind::Label)
        {
            what += "  \xC2\xB7  " + rounded(item->box.width) + "\xC3\x97" + rounded(item->box.height);
        }

        if (at && keys)
        {
            what += Tr("layouts.arrowsNudgeShiftAGrid");
            // A parameter is placed once, so only decoration duplicates.
            what += st->selected.kind == Kind::Control           ? std::string(Tr("layouts.deleteReturnsItToAdd"))
                    : st->selected.kind == Kind::DefaultControls ? std::string()
                                                                 : std::string(Tr("layouts.ctrlDDuplicates"));
        }
    }

    auto text = std::make_shared<Text>(mTheme, what, 11.0f);
    text->Colour(mTheme.ModalTextSecondary());
    return Pad(12, 0, 12, 0, Row({Stretch(Middle(text))}));
}
} // namespace nanoq::ui
