// The layout designer's commands (LayoutEditor.h), the shell's side: the clipboard, the element
// menu, the keys, the thumbnail, saving, deleting, resetting and duplicating the layout, and its
// files, as the web UI's layoutDesigner.ts and layoutDesigner/layoutStore.ts do. Opening, closing
// and drawing the draft are LayoutEditor.cpp's.

#include "ui/effects/LayoutEditor.h"

#include "ui/shell/Shell.h"

#include "ui/UiText.h"
#include "uiclient/EffectLayouts.h"
#include "util/Base64.h"
#include "util/PathEncoding.h"

#include <filesystem>
#include <fstream>
#include <random>
#include <utility>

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

    CommitLayoutField();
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

    if (const auto drawn = DrawnLayoutSize(st->selected))
    {
        EditLayoutDraft(
            {}, [&](nlohmann::json& d) { return layout_edit::AlignElement(d, st->selected, *drawn, edge); }, true);
    }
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
    const auto add = [&items](std::string label, std::function<void()> run, std::string detail = {}) {
        MenuItem item;
        item.label = std::move(label);
        item.onChoose = std::move(run);
        item.detail = std::move(detail);
        items.push_back(std::move(item));
    };
    const auto restack = [this, ref](int delta) {
        return [this, ref, delta] {
            EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Restack(d, ref, delta); }, true);
        };
    };
    // Only what can be done with it is offered.
    const bool copyable = ref.kind == Kind::Control || ref.kind == Kind::Label || ref.kind == Kind::Overlay;

    if (copyable)
    {
        add(Tr("layouts.cut"), [this] { CopyLayoutElement(true); }, "Ctrl+X");
        add(Tr("common.copy2"), [this] { CopyLayoutElement(false); }, "Ctrl+C");
    }

    if (!st->clipboard.is_null())
    {
        add(Tr("layouts.paste"), [this] { PasteLayoutElement(); }, "Ctrl+V");
    }

    // A parameter is placed once, so a control has no duplicate.
    if (copyable && ref.kind != Kind::Control)
    {
        add(Tr("common.duplicate"), [this] { DuplicateLayoutElement(); }, "Ctrl+D");
    }

    if (layout_edit::CanRestack(st->draft, ref, +1))
    {
        add(Tr("layouts.bringForward"), restack(+1), "]");
    }

    if (layout_edit::CanRestack(st->draft, ref, -1))
    {
        add(Tr("layouts.sendBackward"), restack(-1), "[");
    }

    if (!ref.Empty() && ref.kind != Kind::DefaultControls)
    {
        add(Tr("common.delete"), [this] { DeleteLayoutElement(); }, "Del");
    }

    // The canvas itself, and a background, which there is always something of under the pointer.
    if (!copyable)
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
        // One step back: out of the size preview, a drag or a field, then preview, then off the
        // selection, then out of the designer.
        const auto* router = KeyRouter::Focused(mSession.View());

        if (st->sizePreviewOpen)
        {
            CloseLayoutSizePreview();
        }
        else if (mLayoutCanvas && mLayoutCanvas->CancelGesture())
        {
            mSession.View().refresh();
        }
        else if (st->typing.drop || (router != nullptr && router->Typing()))
        {
            if (const auto typing = std::exchange(st->typing, {}); typing.drop)
            {
                typing.drop();
            }

            mSession.View().post([this, weak = std::weak_ptr<LayoutEditorCanvas>(mLayoutCanvas)] {
                if (const auto canvas = weak.lock())
                {
                    FocusInView(mSession.View(), *canvas);
                }
            });
        }
        else if (st->preview)
        {
            SetLayoutEditorPreview(false);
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

    // In preview there is nothing picked out to cut, move or delete, and undo waits with the rest.
    const auto editing = [st](auto run) {
        if (!st->preview)
        {
            run();
        }

        return true;
    };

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
            return editing([&] { CopyLayoutElement(false); });
        case key_code::x:
            return editing([&] { CopyLayoutElement(true); });
        case key_code::v:
            return editing([&] { PasteLayoutElement(); });
        case key_code::d:
            return editing([&] { DuplicateLayoutElement(); });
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
        return editing([&] { DeleteLayoutElement(); });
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
        CommitLayoutField();
        EditLayoutDraft(
            "nudge",
            [&](nlohmann::json& d) {
                const auto at = layout_edit::PositionOf(d, ref);
                return at && layout_edit::SetPosition(d, ref, at->x + dx, at->y + dy, DrawnLayoutSize(ref));
            },
            true);
        return true;
    }
    case key_code::g:
        st->grid = !st->grid;
        st->canvasDirty = st->chromeDirty = true;
        return true;
    case key_code::p:
        SetLayoutEditorPreview(!st->preview);
        return true;
    case key_code::equal:
    case key_code::kp_add:
        StepLayoutEditorZoom(1);
        return true;
    case key_code::minus:
    case key_code::kp_subtract:
        StepLayoutEditorZoom(-1);
        return true;
    case key_code::_0:
    case key_code::kp_0:
        SetLayoutEditorZoom(1.0);
        return true;
    case key_code::f:
        FitLayoutEditor();
        return true;
    case key_code::right_bracket:
    case key_code::left_bracket: {
        const auto ref = st->selected;
        const int delta = k.key == key_code::right_bracket ? 1 : -1;
        return editing(
            [&] { EditLayoutDraft({}, [&](nlohmann::json& d) { return layout_edit::Restack(d, ref, delta); }, true); });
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

    const auto parsed = ParseEffectLayout(layout);
    const double longest = std::max(parsed.dimensions.width, parsed.dimensions.height);
    const auto input = LayoutEditorView(parsed, longest > 0.0 ? std::min(1.0, 240.0 / longest) : 1.0);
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

    CommitLayoutField();
    st->saveError.clear();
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

    AskDeleteLayout(st->effectType, st->blendId, st->draft.value("layoutId", std::string()),
                    st->draft.value("name", std::string(Tr("layouts.thisLayout"))), [this] {
                        if (mLayoutEditor)
                        {
                            CloseLayoutEditor(false);
                        }
                    });
}

void Shell::AskDeleteLayout(const std::string& effectType, const std::string& blendId, const std::string& layoutId,
                            const std::string& name, std::function<void()> onDeleted)
{
    const auto namesIt = [layoutId](const auto& rule) { return rule.layoutId == layoutId; };
    const auto rules = ParseLayoutPreferenceRules(mState.appSettings);
    const auto count = std::count_if(rules.begin(), rules.end(), namesIt);
    const std::string question = count > 0 ? Tr("layouts.savedChoicesGoWithIt", {{"name", name}, {"count", count}})
                                           : Tr("common.deleteLayoutThisCannotBe", {{"name", name}});
    OpenDelete(Tr("common.deleteLayout"), question,
               [this, effectType, blendId, layoutId, name, namesIt, onDeleted = std::move(onDeleted)] {
                   mSession.Commands().DeleteEffectLayout(effectType, blendId, layoutId);

                   // The rules that chose it would name a layout that is gone.
                   const auto rules = ParseLayoutPreferenceRules(mState.appSettings);

                   if (std::any_of(rules.begin(), rules.end(), namesIt))
                   {
                       mSession.Commands().SetSetting(kLayoutPreferencesSetting,
                                                      RulesWithoutLayout(mState.appSettings, layoutId));
                   }

                   ShowToast(Tr("layouts.layoutDeleted", {{"layoutName", name}}), "", false);

                   if (onDeleted)
                   {
                       onDeleted();
                   }
               });
}

void Shell::ResetLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    // It stays the same layout, by its name and id, and undo brings the rest back: no question.
    const auto* type = mState.FindEffectType(st->effectType);
    EditLayoutDraft(
        {},
        [&](nlohmann::json& d) {
            d = layout_edit::ResetLayout(d, type != nullptr ? type->parameters : std::vector<EffectParamInfo>{},
                                         LayoutNowIso());
            return true;
        },
        true);
    SelectLayoutElement({});
    ShowToast(Tr("layouts.layoutResetToDefault"), "", false);
}

void Shell::DuplicateLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();
    // The copy is edited from here; the layout as it was saved stays as it is.
    const auto names = LayoutLibraryNames(mState.layouts.library, st->effectType, st->blendId);
    auto copy = layout_edit::CopyOfLayout(st->draft, names, LayoutNowIso());
    copy.erase("thumbnailDataUrl");
    st->draft = std::move(copy);
    st->inLibrary = false;
    st->fromFactory = false;
    st->savedDump.clear();
    st->history.Clear();
    st->canvasDirty = st->panelDirty = st->layersDirty = st->chromeDirty = true;
    ShowToast(Tr("layouts.editingACopy"),
              Tr("layouts.nowEditingSaveToKeep", {{"name", st->draft.value("name", std::string())}}), false);
}

void Shell::ExportLayoutDraft()
{
    const auto st = mLayoutEditor;

    if (!st)
    {
        return;
    }

    CommitLayoutField();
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
} // namespace nanoq::ui
