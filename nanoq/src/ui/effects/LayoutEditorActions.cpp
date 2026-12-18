// The layout designer's commands (LayoutEditor.h), the shell's side: the clipboard, the element
// menu, the keys, the thumbnail, saving, deleting, resetting and duplicating the layout, and the
// toolbar and status line that run them, as the web UI's layoutDesigner.ts and
// layoutDesigner/layoutStore.ts do. Opening, closing and drawing the draft are LayoutEditor.cpp's.

#include "ui/effects/LayoutEditor.h"

#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"

#include <filesystem>
#include <fstream>
#include <random>

namespace nanoq::ui
{
using namespace guitarfx::uiclient;
using layout_edit::Kind;
using layout_edit::Ref;

namespace
{
constexpr double kSaveAnswerSeconds = 15.0;

bool CommandKey(int modifiers)
{
#if defined(__APPLE__)
    return (modifiers & (el::mod_command | el::mod_action)) != 0;
#else
    return (modifiers & (el::mod_control | el::mod_action)) != 0;
#endif
}

std::string Trimmed(std::string text)
{
    const auto first = text.find_first_not_of(" \t\r\n");
    const auto last = text.find_last_not_of(" \t\r\n");
    return first == std::string::npos ? std::string() : text.substr(first, last - first + 1);
}
} // namespace

void Shell::CopyLayoutElement(bool cut)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    const auto copied = layout_edit::CopyElement(st->draft, st->selected);

    if (copied.is_null())
    {
        return;
    }

    st->clipboard = copied;
    st->pasteInPlace = cut;

    if (cut)
    {
        DeleteLayoutElement();
    }
}

void Shell::PasteLayoutElement()
{
    const auto st = mLayoutEditor;

    if (!st || st->clipboard.is_null())
    {
        return;
    }

    // A grid step down and across from the original, so the copy is seen as one; what was cut
    // goes back where it was the first time, as moving it by cut and paste expects.
    const double step = st->pasteInPlace ? 0.0 : layout_edit::GridSize(st->draft) * 2.0;
    Ref pasted;
    EditLayoutDraft(
        {},
        [&](nlohmann::json& d) {
            pasted = layout_edit::Paste(d, st->clipboard, step, step);
            return !pasted.Empty();
        },
        true);

    if (pasted.Empty())
    {
        if (st->clipboard.value("kind", std::string()) == "control")
        {
            ShowToast(Tr("layouts.thatControlIsAlreadyOn"), Tr("layouts.aParameterIsPlacedOnce"), false);
        }

        return;
    }

    // The next paste steps on again from this copy.
    st->clipboard = layout_edit::CopyElement(st->draft, pasted);
    st->pasteInPlace = false;
    SelectLayoutElement(pasted);
}

void Shell::DuplicateLayoutElement()
{
    const auto st = mLayoutEditor;

    if (!st || st->selected.kind == Kind::Control)
    {
        return;
    }

    const auto keep = st->clipboard;
    const bool keepInPlace = st->pasteInPlace;
    CopyLayoutElement(false);
    PasteLayoutElement();

    st->clipboard = keep;
    st->pasteInPlace = keepInPlace;
}

void Shell::AlignLayoutElement(layout_edit::AlignEdge edge)
{
    const auto st = mLayoutEditor;

    if (!st || st->selected.Empty())
    {
        return;
    }

    const auto* item = st->FindItem(st->selected);

    if (item == nullptr)
    {
        return;
    }

    EditLayoutDraft(
        {},
        [&](nlohmann::json& d) {
            return layout_edit::AlignElement(d, st->selected, {item->box.width, item->box.height}, edge);
        },
        true);
}

void Shell::DeleteLayoutElement()
{
    const auto st = mLayoutEditor;

    if (!st || st->selected.Empty())
    {
        return;
    }

    if (st->selected.kind == Kind::DefaultControls)
    {
        ShowToast(Tr("layouts.theStandardControlsStayOn"), Tr("layouts.turnTheBackdropOffIn"), false);
        return;
    }

    const auto ref = st->selected;
    EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Remove(d, ref); }, true);
    SelectLayoutElement({});
}

void Shell::OpenLayoutElementMenu(const Ref& ref, el::point at)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    std::vector<MenuItem> items;
    const auto add = [&items](std::string label, std::function<void()> run, std::string detail = {}, bool off = false) {
        MenuItem item;
        item.label = std::move(label);
        item.onChoose = std::move(run);
        item.detail = std::move(detail);
        item.disabled = off;
        items.push_back(std::move(item));
    };
    const bool copyable = ref.kind == Kind::Control || ref.kind == Kind::Label || ref.kind == Kind::Overlay;
    const bool stackable = copyable || ref.kind == Kind::Background;

    if (copyable)
    {
        add(Tr("layouts.cut"), [this] { CopyLayoutElement(true); }, "Ctrl+X");
        add(Tr("common.copy2"), [this] { CopyLayoutElement(false); }, "Ctrl+C");
    }

    add(Tr("layouts.paste"), [this] { PasteLayoutElement(); }, "Ctrl+V", st->clipboard.is_null());

    // A parameter is placed once, so a control has no duplicate.
    if (copyable && ref.kind != Kind::Control)
    {
        add(Tr("common.duplicate"), [this] { DuplicateLayoutElement(); }, "Ctrl+D");
    }

    if (stackable)
    {
        add(
            Tr("layouts.bringForward"),
            [this, ref] {
                EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Restack(d, ref, +1); }, true);
            },
            "]");
        add(
            Tr("layouts.sendBackward"),
            [this, ref] {
                EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Restack(d, ref, -1); }, true);
            },
            "[");
    }

    if (!ref.Empty() && ref.kind != Kind::DefaultControls)
    {
        add(Tr("common.delete"), [this] { DeleteLayoutElement(); }, "Del");
    }

    if (ref.Empty())
    {
        add(Tr("layouts.add"), [this, at] { OpenLayoutAddMenu(el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f}); });
    }

    OpenDropdown(el::rect{at.x, at.y, at.x + 1.0f, at.y + 1.0f}, std::move(items), 190.0f);
}

bool Shell::LayoutEditorKey(const el::key_info& k)
{
    using el::key_code;
    const auto st = mLayoutEditor;

    if (!st || (k.action != el::key_action::press && k.action != el::key_action::repeat))
    {
        return false;
    }

    const bool repeat = k.action == el::key_action::repeat;

    if (k.key == key_code::escape)
    {
        // Out of size preview, then preview, then off the selection, then out of the designer.
        if (st->sizePreviewOpen)
        {
            CloseLayoutSizePreview();
        }
        else if (st->preview)
        {
            st->preview = false;
            st->canvasDirty = st->chromeDirty = true;
        }
        else if (!st->selected.Empty())
        {
            SelectLayoutElement({});
        }
        else
        {
            CloseLayoutEditor(true);
        }

        return true;
    }

    if (CommandKey(k.modifiers))
    {
        const bool shift = (k.modifiers & el::mod_shift) != 0;

        switch (k.key)
        {
        case key_code::z:
            StepLayoutHistory(shift);
            return true;
        case key_code::y:
            StepLayoutHistory(true);
            return true;
        case key_code::s:

            if (!repeat)
            {
                SaveLayoutDraft();
            }

            return true;
        case key_code::c:
            CopyLayoutElement(false);
            return true;
        case key_code::x:
            CopyLayoutElement(true);
            return true;
        case key_code::v:
            PasteLayoutElement();
            return true;
        case key_code::d:
            DuplicateLayoutElement();
            return true;
        default:
            return false;
        }
    }

    if ((k.modifiers & (el::mod_alt | el::mod_super)) != 0)
    {
        return false;
    }

    const bool shift = (k.modifiers & el::mod_shift) != 0;

    switch (k.key)
    {
    case key_code::_delete:
    case key_code::backspace:
        DeleteLayoutElement();
        return true;
    case key_code::left:
    case key_code::right:
    case key_code::up:
    case key_code::down: {
        if (st->selected.Empty() || st->selected.kind == Kind::Background || st->preview)
        {
            return false;
        }

        // A pixel, or a grid step with Shift; held keys join one undo step.
        const double step = shift ? layout_edit::GridSize(st->draft) : 1.0;
        const double dx = k.key == key_code::left ? -step : (k.key == key_code::right ? step : 0.0);
        const double dy = k.key == key_code::up ? -step : (k.key == key_code::down ? step : 0.0);
        const auto ref = st->selected;
        EditLayoutDraft(
            "nudge",
            [&](nlohmann::json& d) {
                const auto at = layout_edit::PositionOf(d, ref);
                return at && layout_edit::SetPosition(d, ref, at->x + dx, at->y + dy);
            },
            true);
        return true;
    }
    case key_code::g:
        st->grid = !st->grid;
        st->canvasDirty = st->chromeDirty = true;
        return true;
    case key_code::p:
        st->preview = !st->preview;
        st->canvasDirty = st->chromeDirty = true;
        return true;
    case key_code::equal:
    case key_code::kp_add:
        SetLayoutEditorZoom(std::floor(st->zoom * 4.0 + 1.0001) / 4.0);
        return true;
    case key_code::minus:
    case key_code::kp_subtract:
        SetLayoutEditorZoom(std::ceil(st->zoom * 4.0 - 1.0001) / 4.0);
        return true;
    case key_code::_0:
    case key_code::kp_0:
        SetLayoutEditorZoom(1.0);
        return true;
    case key_code::f:

        if (mLayoutCanvas)
        {
            SetLayoutEditorZoom(mLayoutCanvas->FitZoom(), true);
        }

        return true;
    case key_code::right_bracket:
    case key_code::left_bracket: {
        const auto ref = st->selected;
        const int delta = k.key == key_code::right_bracket ? 1 : -1;
        EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Restack(d, ref, delta); }, true);
        return true;
    }
    default:
        return false;
    }
}

std::string Shell::LayoutThumbnail(const nlohmann::json& layout)
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return {};
    }

    const auto* found = mState.activePreset ? mState.activePreset->graph.FindNode(st->nodeId) : nullptr;
    const auto& node = found != nullptr ? *found : LayoutStandIn(st->effectType);
    const auto parsed = ParseEffectLayout(layout);
    const double longest = std::max(parsed.dimensions.width, parsed.dimensions.height);

    LayoutViewInput input;
    input.layout = &parsed;
    input.node = &node;
    input.type = mState.FindEffectType(st->effectType);
    input.scale = longest > 0.0 ? std::min(1.0, 240.0 / longest) : 1.0;

    if (found != nullptr)
    {
        input.resourceSlot = LayoutSlotRows(node);
    }

    auto parts = BuildLayoutView(mTheme, *mLayoutImages, input, LayoutActions{});

    if (!parts.element || parts.size.x < 1.0f || parts.size.y < 1.0f)
    {
        return {};
    }

    const float w = std::ceil(parts.size.x), h = std::ceil(parts.size.y);
    artist::image picture{w, h};
    {
        artist::offscreen_image offscreen{picture};
        artist::canvas cnv{offscreen.context()};
        el::context ctx{mSession.View(), cnv, parts.element.get(), el::rect{0.0f, 0.0f, w, h}};
        parts.element->layout(ctx);
        parts.element->draw(ctx);
    }

    // Through a file, the one way the picture is written as a PNG.
    std::mt19937 random{std::random_device{}()};
    std::error_code ec;
    const auto file =
        std::filesystem::temp_directory_path(ec) / ("soundshed-layout-" + std::to_string(random()) + ".png");

    if (ec)
    {
        return {};
    }

    picture.save_png(guitarfx::util::PathToUtf8(file));
    std::vector<std::uint8_t> bytes;
    {
        std::ifstream in(file, std::ios::binary);
        bytes.assign(std::istreambuf_iterator<char>(in), std::istreambuf_iterator<char>());
    }
    std::filesystem::remove(file, ec);
    return bytes.size() > 8 ? "data:image/png;base64," + guitarfx::util::EncodeBase64(bytes) : std::string();
}

void Shell::SaveLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st || st->saveSerial >= 0)
    {
        return;
    }

    auto& d = st->draft;
    auto name = Trimmed(d.value("name", std::string()));
    d["name"] = name.empty() ? st->effectName : name;

    if (d.value("layoutId", std::string()).empty())
    {
        d["layoutId"] = layout_edit::NewId("layout");
    }

    d["effectType"] = st->effectType;
    d["modifiedAt"] = LayoutNowIso();

    if (!st->blendId.empty())
    {
        d["blendId"] = st->blendId;
    }

    // Version 1 unless the layout uses what an older app cannot draw.
    layout_edit::StampRequirements(d);

    if (const auto thumbnail = LayoutThumbnail(d); !thumbnail.empty())
    {
        d["thumbnailDataUrl"] = thumbnail;
    }

    st->history.Break();
    st->savingDump = d.dump();
    st->saveSerial = mState.layouts.lastSave.serial;
    st->saveDeadline = UiSession::Now() + kSaveAnswerSeconds;
    st->chromeDirty = true;
    mSession.Commands().SaveEffectLayout(st->effectType, st->blendId, d.value("layoutId", std::string()), d);
}

void Shell::DeleteLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st || !st->inLibrary)
    {
        return;
    }

    const auto name = st->draft.value("name", std::string(Tr("layouts.thisLayout")));
    OpenConfirm(Tr("common.delete4", {{"name", name}}), Tr("layouts.theLayoutIsRemovedFrom"),
                Tr("layouts.deleteLayout"), [this] {
                    const auto st = mLayoutEditor;

                    if (!st)
                    {
                        return;
                    }

                    const auto id = st->draft.value("layoutId", std::string());
                    mSession.Commands().DeleteEffectLayout(st->effectType, st->blendId, id);

                    // The rules that chose it would name a layout that is gone.
                    const auto rules = ParseLayoutPreferenceRules(mState.appSettings);

                    if (std::any_of(rules.begin(), rules.end(), [&id](const auto& r) { return r.layoutId == id; }))
                    {
                        mSession.Commands().SetSetting(kLayoutPreferencesSetting,
                                                       RulesWithoutLayout(mState.appSettings, id));
                    }

                    ShowToast(Tr("layouts.layoutDeleted2"), st->draft.value("name", std::string()), false);
                    CloseLayoutEditor(false);
                });
}

void Shell::ResetLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    OpenConfirm(
        Tr("layouts.startThisLayoutAgain"), Tr("layouts.everythingOnTheCanvasGoes"), Tr("common.reset"), [this] {
            const auto st = mLayoutEditor;
            const auto* type = st ? mState.FindEffectType(st->effectType) : nullptr;

            if (!st)
            {
                return;
            }

            std::vector<EffectParamInfo> params;

            if (type != nullptr)
            {
                for (const auto& p : type->parameters)
                {
                    if (!p.advanced)
                    {
                        params.push_back(p);
                    }
                }

                if (params.empty())
                {
                    params = type->parameters;
                }
            }

            // It stays the same layout: its id, name, blend, author and creation kept.
            EditLayoutDraft(
                {},
                [&](nlohmann::json& d) {
                    auto fresh = layout_edit::NewLayout(st->effectType, st->blendId, d.value("name", std::string()),
                                                        params, d.value("createdAt", LayoutNowIso()));

                    for (const char* key : {"layoutId", "author", "createdAt"})
                    {
                        if (d.contains(key))
                        {
                            fresh[key] = d[key];
                        }
                    }

                    d = std::move(fresh);
                    return true;
                },
                true);
            SelectLayoutElement({});
        });
}

void Shell::DuplicateLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    // The copy is edited from here; the layout as it was saved stays as it is.
    const auto names = LayoutLibraryNames(mState.layouts.library, st->effectType, st->blendId);
    auto copy = layout_edit::CopyOfLayout(st->draft, names, LayoutNowIso());
    copy.erase("thumbnailDataUrl");
    st->draft = std::move(copy);
    st->inLibrary = false;
    st->fromFactory = false;
    st->savedDump.clear();
    st->history.Clear();
    st->canvasDirty = st->panelDirty = st->chromeDirty = true;
    ShowToast(Tr("layouts.editingACopy"), st->draft.value("name", std::string()), false);
}

void Shell::ExportLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    nlohmann::json copy = st->draft;
    layout_edit::StampRequirements(copy);
    std::string base = st->effectType;

    if (!st->blendId.empty())
    {
        base += "--" + st->blendId;
    }

    for (char& c : base)
    {
        const auto uc = static_cast<unsigned char>(c);

        if (!std::isalnum(uc) && c != '-' && c != '_')
        {
            c = '_';
        }
    }

    mSession.Commands().ExportEffectLayout(copy, base + ".sgfxlayout.zip");
}

void Shell::ImportLayoutDraft()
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
    }

    mSession.Commands().ImportEffectLayout(layoutId, st->effectType, st->blendId);
}

Ptr Shell::BuildLayoutEditorToolbar()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    const auto tool = [this](const std::string& icon, const std::string& name, std::function<void()> run,
                             bool lit = false, bool off = false) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, icon, IconButton::Look::Tool);
        b->Size(30, 30).IconSize(16).Lit(lit).Disabled(off);
        b->AccessName(name);
        b->Tooltip(name);
        b->onClick = std::move(run);
        return Middle(b);
    };
    const auto labelled = [this](const std::string& label, std::function<void()> run, IconButton::Look look,
                                 float width, bool off = false) {
        auto b = std::make_shared<IconButton>(mTheme, mIcons, "", look);
        b->Size(width, 30).Label(label, 12.0f).Disabled(off);
        b->onClick = std::move(run);
        return Middle(b);
    };
    const auto divider = [this] {
        return Middle(FixedHeight(20, FixedWidth(1, Fill(mTheme.ModalRule(), std::make_shared<el::element>()))));
    };

    auto title = std::make_shared<Text>(mTheme, Tr("layouts.layoutDesigner"), 13.0f, Weight::SemiBold);
    title->Colour(mTheme.ModalText()).AccessHeading(1);
    const auto name = st->draft.value("name", std::string());
    // The layout's own name first (what a long name loses to the cut is the effect's), and the
    // effect only when the name does not already say it.
    auto what = name.empty() ? st->effectName : name;

    if (!name.empty() && name.rfind(st->effectName, 0) != 0)
    {
        what += Tr("layouts.for", {{"effectName", st->effectName}});
    }

    // The unsaved mark goes first so a long name cannot push it out of sight.
    auto subtitle = std::make_shared<Text>(mTheme, (st->Unsaved() ? Tr("layouts.unsaved") : "") + what, 11.0f);
    subtitle->Colour(st->Unsaved() ? mTheme.PresetUnsavedInk() : mTheme.ModalTextSecondary());

    const bool saving = st->saveSerial >= 0;
    char zoomText[16];
    std::snprintf(zoomText, sizeof(zoomText), "%d%%", static_cast<int>(std::round(st->zoom * 100.0)));
    auto zoomLabel = std::make_shared<IconButton>(mTheme, mIcons, "", IconButton::Look::Tool);
    zoomLabel->Size(52, 30).Label(zoomText, 11.5f);
    zoomLabel->AccessName(Tr("layouts.zoomToFit"));
    zoomLabel->Tooltip("Zoom to fit (F); 0 for 100%");
    zoomLabel->onClick = [this] {
        if (mLayoutCanvas)
        {
            SetLayoutEditorZoom(mLayoutCanvas->FitZoom(), true);
        }
    };

    const bool narrowToolbar = ViewSize().x < 920.0f;

    std::vector<Ptr> row{
        tool("ui-close", Tr("layouts.closeTheLayoutDesignerEsc"), [this] { CloseLayoutEditor(true); }),
        HGap(6),
        FixedWidth(std::clamp(ViewSize().x * (narrowToolbar ? 0.22f : 0.3f), 110.0f, 420.0f),
                   Middle(Col({FixedHeight(18, title), FixedHeight(16, subtitle)}))),
        Stretch(),
        tool(
            "ui-undo", Tr("layouts.undoCtrlZ"), [this] { StepLayoutHistory(false); }, false,
            st->history.UndoCount() == 0),
        tool(
            "ui-redo", Tr("layouts.redoCtrlY"), [this] { StepLayoutHistory(true); }, false,
            st->history.RedoCount() == 0),
        HGap(4),
        divider(),
        HGap(4),
        tool(
            "ui-grid", st->grid ? Tr("layouts.gridOnMovesSnapTo") : Tr("layouts.gridOffG"),
            [this] {
                if (mLayoutEditor)
                {
                    mLayoutEditor->grid = !mLayoutEditor->grid;
                    mLayoutEditor->canvasDirty = mLayoutEditor->chromeDirty = true;
                }
            },
            st->grid),
        tool(
            "ui-eye", st->preview ? Tr("layouts.previewTheControlsPlayThe") : Tr("layouts.previewTheLayoutP"),
            [this] {
                if (mLayoutEditor)
                {
                    mLayoutEditor->preview = !mLayoutEditor->preview;
                    mLayoutEditor->canvasDirty = mLayoutEditor->chromeDirty = true;
                }
            },
            st->preview),
        HGap(4),
        divider(),
        HGap(4),
        tool("ui-zoom-out", Tr("layouts.zoomOut2"),
             [this] {
                 if (mLayoutEditor)
                 {
                     SetLayoutEditorZoom(std::ceil(mLayoutEditor->zoom * 4.0 - 1.0001) / 4.0);
                 }
             }),
        Middle(zoomLabel),
        tool("ui-zoom-in", Tr("layouts.zoomIn2"),
             [this] {
                 if (mLayoutEditor)
                 {
                     SetLayoutEditorZoom(std::floor(mLayoutEditor->zoom * 4.0 + 1.0001) / 4.0);
                 }
             }),
        Stretch(),
    };

    if (narrowToolbar)
    {
        auto more = std::make_shared<IconButton>(mTheme, mIcons, "ui-menu", IconButton::Look::Tool);
        more->Size(30, 30).IconSize(16);
        more->AccessName(Tr("common.options"));
        more->Tooltip(Tr("common.options"));
        more->onClick = [this, weakMore = std::weak_ptr<IconButton>(more)] {
            const auto btn = weakMore.lock();

            if (!btn || !mLayoutEditor)
            {
                return;
            }

            std::vector<MenuItem> items;
            items.push_back({Tr("common.import2"), false, false, [this] { ImportLayoutDraft(); }});
            items.push_back({Tr("common.export"), false, false, [this] { ExportLayoutDraft(); }});
            items.push_back({Tr("common.reset"), false, false, [this] { ResetLayoutDraft(); }});
            items.push_back({Tr("common.duplicate"), false, false, [this] { DuplicateLayoutDraft(); }});

            if (mLayoutEditor->inLibrary)
            {
                items.push_back({Tr("common.delete"), false, false, [this] { DeleteLayoutDraft(); }});
            }

            OpenDropdown(btn->Bounds(), std::move(items), 160.0f);
        };
        row.push_back(Middle(more));
        row.push_back(HGap(6));
    }
    else
    {
        if (st->inLibrary)
        {
            row.push_back(tool("ui-trash", Tr("layouts.deleteThisLayout"), [this] { DeleteLayoutDraft(); }));
            row.push_back(HGap(2));
        }

        row.push_back(labelled(Tr("common.import2"), [this] { ImportLayoutDraft(); }, IconButton::Look::Tool, 60));
        row.push_back(HGap(2));
        row.push_back(labelled(Tr("common.export"), [this] { ExportLayoutDraft(); }, IconButton::Look::Tool, 60));
        row.push_back(HGap(2));
        row.push_back(labelled(Tr("common.reset"), [this] { ResetLayoutDraft(); }, IconButton::Look::Tool, 54));
        row.push_back(HGap(2));
        row.push_back(labelled(Tr("common.duplicate"), [this] { DuplicateLayoutDraft(); }, IconButton::Look::Tool, 74));
        row.push_back(HGap(8));
    }

    row.push_back(labelled(
        saving ? Tr("common.saving") : Tr("common.save"), [this] { SaveLayoutDraft(); }, IconButton::Look::Primary, 72,
        saving));
    return Pad(10, 0, 12, 0, Row(row));
}

Ptr Shell::BuildLayoutEditorStatus()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return std::make_shared<el::element>();
    }

    std::string what;
    const auto* type = mState.FindEffectType(st->effectType);

    if (st->preview)
    {
        what = Tr("layouts.previewTheControlsPlayTheEffect");
    }
    else if (st->selected.Empty())
    {
        char size[48];
        std::snprintf(size, sizeof(size), "Canvas %d\xC3\x97%d",
                      static_cast<int>(std::round(st->parsed.dimensions.width)),
                      static_cast<int>(std::round(st->parsed.dimensions.height)));
        what = Tr("layouts.rightClickToAddDrag", {{"size", std::string(size)}});
    }
    else
    {
        const auto name = layout_edit::NameOf(st->draft, st->selected, type);
        what = name.kind + ": " + name.name;

        if (const auto at = layout_edit::PositionOf(st->draft, st->selected))
        {
            char pos[64];
            std::snprintf(pos, sizeof(pos), "  \xC2\xB7  x %d  y %d", static_cast<int>(std::round(at->x)),
                          static_cast<int>(std::round(at->y)));
            what += pos;
        }

        if (const auto* item = st->FindItem(st->selected); item != nullptr && item->ref.kind != Kind::Label)
        {
            char size[48];
            std::snprintf(size, sizeof(size), "  %d\xC3\x97%d", static_cast<int>(std::round(item->box.width)),
                          static_cast<int>(std::round(item->box.height)));
            what += size;
        }

        what += Tr("layouts.arrowsNudgeShiftAGrid");
        // A parameter is placed once, so only decoration duplicates.
        what += st->selected.kind == Kind::Control ? Tr("layouts.deleteReturnsItToAdd") : Tr("layouts.ctrlDDuplicates");
    }

    auto text = std::make_shared<Text>(mTheme, what, 11.0f);
    text->Colour(mTheme.ModalTextSecondary());
    return Pad(12, 0, 12, 0, Row({Middle(text), Stretch()}));
}
} // namespace nanoq::ui
